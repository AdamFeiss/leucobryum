use serde_json::{Value, json};

use crate::config::services::Jira;
use crate::jira::client::request;

/// Moves the issue to the status called `target` (matched against the transition or its target status name).
/// Returns `false` when no such transition is available, for example when the issue is already there.
pub async fn transition(config: &Jira, key: &str, target: &str) -> laravel::Result<bool> {
    let (jira, _) = request(config)?;
    let available: Value = jira.get(format!("/rest/api/3/issue/{key}/transitions")).await?.json()?;
    let wanted = target.to_lowercase();
    let id = available["transitions"].as_array().into_iter().flatten().find_map(|t| {
        let matches = [&t["name"], &t["to"]["name"]]
            .iter()
            .any(|n| n.as_str().is_some_and(|n| n.to_lowercase() == wanted));
        matches.then(|| t["id"].as_str().map(str::to_string)).flatten()
    });
    let Some(id) = id else {
        tracing::warn!(ticket = key, target, "Jira offers no such transition");
        return Ok(false);
    };
    tracing::debug!(ticket = key, target, transition = %id, "Posting Jira transition");
    jira.post(format!("/rest/api/3/issue/{key}/transitions"))
        .json(json!({ "transition": { "id": id } }))
        .await?;
    Ok(true)
}

pub async fn comment(config: &Jira, key: &str, text: &str) -> laravel::Result<()> {
    let (jira, _) = request(config)?;
    jira.post(format!("/rest/api/3/issue/{key}/comment"))
        .json(json!({ "body": adf(text) }))
        .await?;
    Ok(())
}

/// Plain text to a minimal ADF document: one paragraph per non-empty line.
pub fn adf(text: &str) -> Value {
    let content: Vec<Value> = text
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| json!({ "type": "paragraph", "content": [{ "type": "text", "text": l }] }))
        .collect();
    json!({ "type": "doc", "version": 1, "content": content })
}
