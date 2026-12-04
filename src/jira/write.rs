use serde_json::{Value, json};

use crate::config::services::Jira;
use crate::jira::client::request;

/// The id of the transition to the status called `target` (matched against the transition or its target status).
fn find_transition(available: &Value, target: &str) -> Option<String> {
    let wanted = target.to_lowercase();
    available["transitions"].as_array().into_iter().flatten().find_map(|t| {
        let matches = [&t["name"], &t["to"]["name"]]
            .iter()
            .any(|n| n.as_str().is_some_and(|n| n.to_lowercase() == wanted));
        matches.then(|| t["id"].as_str().map(str::to_string)).flatten()
    })
}

/// Moves the issue to the status called `target`.
/// Returns `false` when no such transition is available, for example when the issue is already there.
pub async fn transition(config: &Jira, key: &str, target: &str) -> laravel::Result<bool> {
    transition_via(config, key, target, &[]).await
}

/// Like [`transition`], but a workflow may not allow the jump. Then the issue goes through the statuses in `via`, in
/// the order they are offered: a ticket in "Entwurf" cannot go to "In Arbeit" before it is "Ready for Development".
pub async fn transition_via(config: &Jira, key: &str, target: &str, via: &[String]) -> laravel::Result<bool> {
    let (jira, _) = request(config)?;
    let mut passed: Vec<&String> = Vec::new();
    for _ in 0..=via.len() {
        let available: Value = jira.get(format!("/rest/api/3/issue/{key}/transitions")).await?.json()?;
        let (name, id) = match find_transition(&available, target) {
            Some(id) => (target, id),
            None => {
                let next = via
                    .iter()
                    .filter(|v| !passed.contains(v))
                    .find_map(|v| find_transition(&available, v).map(|id| (v, id)));
                let Some((next, id)) = next else {
                    tracing::warn!(ticket = key, target, "Jira offers no such transition");
                    return Ok(false);
                };
                passed.push(next);
                tracing::info!(ticket = key, target, via = %next, "Target not reachable directly; going through another status");
                (next.as_str(), id)
            }
        };
        tracing::debug!(ticket = key, to = name, transition = %id, "Posting Jira transition");
        jira.post(format!("/rest/api/3/issue/{key}/transitions"))
            .json(json!({ "transition": { "id": id } }))
            .await?;
        if name == target {
            return Ok(true);
        }
    }
    Ok(false)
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
