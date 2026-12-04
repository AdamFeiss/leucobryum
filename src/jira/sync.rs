use laravel::model::{create, update};
use serde_json::Value;

use crate::config::services::Jira;
use crate::jira::{JiraIssue, fetch_issues};
use crate::models::{Setting, Ticket};

pub const DEFAULT_JQL: &str =
    "assignee = currentUser() AND statusCategory != Done AND issuetype != Epic ORDER BY updated DESC";

/// Polls Jira and upserts the assigned tickets. New tickets land in the inbox as `pending`.
/// Existing tickets keep their `inbox_state`. Returns how many tickets are new.
pub async fn sync_tickets(config: &Jira) -> laravel::Result<usize> {
    let jql = jql().await?;
    tracing::debug!(%jql, "Polling Jira");
    let issues = fetch_issues(config, &jql)
        .await
        .inspect_err(|e| tracing::error!(error = %e, "Jira poll failed"))?;
    let fetched = issues.len();
    let new = upsert(issues).await?;
    tracing::info!(fetched, new, "Jira poll done");
    Ok(new)
}

async fn jql() -> laravel::Result<String> {
    let setting = Setting::query().filter(Setting::key.eq("jira.jql")).first().await?;
    Ok(setting
        .and_then(|s| s.value.as_str().map(str::to_string))
        .unwrap_or_else(|| DEFAULT_JQL.to_string()))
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
