use laravel::model::{create, update};
use serde_json::Value;

use crate::config::services::Jira;
use crate::jira::{JiraIssue, fetch_issues};
use crate::models::Ticket;

pub use crate::connectors::DEFAULT_JQL;

/// Polls Jira and upserts the assigned tickets. New tickets land in the inbox as `pending`.
/// Existing tickets keep their `inbox_state`. Returns how many tickets are new.
pub async fn sync_tickets(config: &Jira) -> laravel::Result<usize> {
    let jql = crate::connectors::jql().await;
    // The Jira connector holds the credentials; `JIRA_*` only fills what it lacks.
    let config = crate::connectors::jira(config).await;
    tracing::debug!(%jql, "Polling Jira");
    let issues = fetch_issues(&config, &jql)
        .await
        .inspect_err(|e| tracing::error!(error = %e, "Jira poll failed"))?;
    let fetched = issues.len();
    let new = upsert(issues).await?;
    tracing::info!(fetched, new, "Jira poll done");
    Ok(new)
}

pub async fn upsert(issues: Vec<JiraIssue>) -> laravel::Result<usize> {
    let mut created = 0;
    for issue in issues {
        let existing = Ticket::query().filter(Ticket::jira_key.eq(&issue.key)).first().await?;
        let raw: Value = issue.raw;
        match existing {
            Some(mut ticket) => {
                update!(ticket {
                    summary: issue.summary,
                    description: issue.description,
                    jira_status: issue.status,
                    assignee: issue.assignee,
                    raw,
                    last_synced_at: laravel::now(),
                })
                .await?;
            }
            None => {
                create!(Ticket {
                    jira_key: issue.key,
                    summary: issue.summary,
                    description: issue.description,
                    jira_status: issue.status,
                    assignee: issue.assignee,
                    url: issue.url,
                    raw,
                    first_seen_at: laravel::now(),
                    last_synced_at: laravel::now(),
                })
                .await?;
                created += 1;
            }
        }
    }
    Ok(created)
}
