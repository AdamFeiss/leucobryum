//! Keeps the merge request state on runs up to date: a merge request that was open at the push is merged later.

use laravel::model::update;

use crate::agents::workspace;
use crate::config::services::Agents;
use crate::gitlab::{GitLab, parse_remote};
use crate::models::AgentRun;

/// Merge request states that cannot change any more.
fn is_final(state: &str) -> bool {
    matches!(state, "merged" | "closed")
}

/// Asks GitLab for the state of every run's merge request that is not final yet. Returns how many changed.
pub async fn refresh(agents: &Agents) -> laravel::Result<usize> {
    let runs = AgentRun::query().order_by(AgentRun::id.desc()).limit(200).get().await?;
    let gitlab = GitLab::new(agents.glab()).await;
    let mut changed = 0;
    for mut run in runs {
        let Some(existing) = run.existing.clone() else { continue };
        let (Some(iid), Some(state)) = (existing["mr"]["iid"].as_i64(), existing["mr"]["state"].as_str()) else {
            continue;
        };
        if is_final(state) {
            continue;
        }
        let Some(repo) = workspace::repo_dir(agents, &run) else {
            continue;
        };
        let Some((host, project)) = workspace::remote_of(&repo).await.and_then(|url| parse_remote(&url)) else {
            continue;
        };
        let mr = match gitlab.mr(&host, &project, iid).await {
            Ok(mr) => mr,
            Err(e) => {
                tracing::warn!(run = run.id, iid, error = %e, "Cannot read the merge request");
                continue;
            }
        };
        if mr.state != state {
            tracing::info!(run = run.id, iid, from = state, to = %mr.state, "Merge request changed state");
            let mut existing = existing;
            existing["mr"]["state"] = mr.state.clone().into();
            update!(run {
                existing: Some(existing)
            })
            .await?;
            changed += 1;
        }
    }
    Ok(changed)
}
