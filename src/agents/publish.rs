//! Publishing a run's branch to GitLab: the push, and remembering the merge request it opened.

use laravel::model::update;
use serde_json::json;
use tokio::process::Command;

use crate::agents::{stream, workspace};
use crate::config::services::Agents;
use crate::models::{AgentRun, Ticket};

/// Where git commands for the run's branch go: its worktree, or the repository once the worktree is gone.
pub fn work_dir(agents: &Agents, run: &AgentRun) -> Option<String> {
    run.worktree_path.clone().or_else(|| workspace::repo_dir(agents, run))
}

/// Pushes the run's branch. A new branch also asks GitLab to open a merge request (push options);
/// a branch that already has an open merge request only updates it. Returns whether the push worked.
pub async fn push_branch(agents: &Agents, run: AgentRun) -> laravel::Result<bool> {
    let (Some(dir), Some(branch)) = (work_dir(agents, &run), &run.branch) else {
        return Ok(false);
    };
    let source = if run.worktree_path.is_some() {
        "HEAD"
    } else {
        branch.as_str()
    };
    let has_open_mr = run.existing.as_ref().is_some_and(|e| e["mr"]["state"] == "opened");
    let mut args = vec![
        "push".to_string(),
        "-u".into(),
        "origin".into(),
        format!("{source}:refs/heads/{branch}"),
    ];
    if !has_open_mr {
        args.extend(["-o".to_string(), "merge_request.create".into()]);
    }
    let out = Command::new("git")
        .args(&args)
        .current_dir(&dir)
        .output()
        .await
        .map_err(|e| laravel::Error::msg(e.to_string()))?;
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    stream::note(
        &run,
        if out.status.success() { "push" } else { "push_failed" },
        text.trim(),
    )
    .await?;
    let pushed = out.status.success();
    if pushed {
        record_mr(agents, run, &text).await?;
    }
    Ok(pushed)
}

/// Remembers the merge request of the pushed branch, so the run page can link to it. GitLab prints its address when
/// the push opens one; a later push says nothing, so then GitLab is asked.
async fn record_mr(agents: &Agents, mut run: AgentRun, push_output: &str) -> laravel::Result<()> {
    let mr = match mr_in_output(push_output) {
        Some((iid, web_url)) => Some(json!({
            "iid": iid, "title": "", "state": "opened", "web_url": web_url,
            "source_branch": run.branch.clone().unwrap_or_default()
        })),
        None => {
            let key = match run.ticket_id {
                Some(id) => Ticket::find(id).await?.map(|t| t.jira_key),
                None => None,
            };
            match (key, workspace::repo_dir(agents, &run)) {
                (Some(key), Some(repo)) => workspace::existing_mr(agents, &repo, &key)
                    .await
                    .0
                    .filter(|mr| Some(&mr.source_branch) == run.branch.as_ref())
                    .map(|mr| {
                        json!({
                            "iid": mr.iid, "title": mr.title, "state": mr.state, "web_url": mr.web_url,
                            "source_branch": mr.source_branch
                        })
                    }),
                _ => None,
            }
        }
    };
    let mut existing = run.existing.clone().unwrap_or_else(|| json!({ "branch": run.branch }));
    existing["pushed_at"] = json!(laravel::now().to_string());
    if let Some(mr) = mr {
        existing["mr"] = mr;
    }
    update!(run {
        existing: Some(existing)
    })
    .await?;
    Ok(())
}

/// The merge request address in GitLab's push output: `.../merge_requests/290`.
pub fn mr_in_output(output: &str) -> Option<(i64, String)> {
    output.split_whitespace().find_map(|word| {
        let (_, iid) = word.rsplit_once("/merge_requests/")?;
        let iid: i64 = iid.trim_end_matches(|c: char| !c.is_ascii_digit()).parse().ok()?;
        Some((iid, word.to_string()))
    })
}
