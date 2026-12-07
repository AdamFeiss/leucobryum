use std::collections::HashSet;

use laravel::model::{create, update};
use serde_json::Value;

use crate::config::services::Jira;
use crate::jira::{JiraIssue, fetch_issues};
use crate::models::{InboxState, Ticket};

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
    let seen: HashSet<String> = issues.iter().map(|i| i.key.clone()).collect();
    let new = upsert(issues).await?;
    // The poll does not break on this: the inbox is only a little stale until the next poll.
    let closed = match refresh_stale(&config, &seen).await {
        Ok(closed) => closed,
        Err(e) => {
            tracing::warn!(error = %e, "Cannot refresh the tickets the poll no longer returns");
            0
        }
    };
    tracing::info!(fetched, new, closed, "Jira poll done");
    Ok(new)
}

/// Whether Jira counts the issue as finished: its status category is "Done", whatever the status is called
/// (Done, Won't Do, Duplicate, ...).
pub fn is_finished(raw: &Value) -> bool {
    raw["fields"]["status"]["statusCategory"]["key"] == "done"
}

/// The poll's JQL leaves finished tickets out, so a ticket that Jira finished while it waited in the inbox is never
/// updated by it. Looks those tickets up by key, stores their current status and takes the finished ones out of the
/// inbox. Returns how many were closed.
async fn refresh_stale(config: &Jira, seen: &HashSet<String>) -> laravel::Result<usize> {
    let stale: Vec<String> = Ticket::query()
        .filter(Ticket::inbox_state.eq(InboxState::Pending))
        .get()
        .await?
        .into_iter()
        .map(|t| t.jira_key)
        .filter(|key| !seen.contains(key) && key.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'))
        .collect();
    let mut closed = 0;
    for chunk in stale.chunks(50) {
        let quoted: Vec<String> = chunk.iter().map(|k| format!("\"{k}\"")).collect();
        let issues = fetch_issues(config, &format!("key in ({})", quoted.join(","))).await?;
        for issue in issues {
            let (key, finished) = (issue.key.clone(), is_finished(&issue.raw));
            upsert(vec![issue]).await?;
            if finished && let Some(mut ticket) = Ticket::query().filter(Ticket::jira_key.eq(&key)).first().await? {
                tracing::info!(ticket = %key, status = %ticket.jira_status, "Jira finished the ticket; it leaves the inbox");
                update!(ticket {
                    inbox_state: InboxState::Closed
                })
                .await?;
                closed += 1;
            }
        }
    }
    Ok(closed)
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
