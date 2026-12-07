//! Connectors (Jira, GitLab): what each one offers, the preset workflow a new one starts with, and the lookups the
//! rest of the runner uses. A connector belongs to the instance database; without one, the runner keeps working from
//! `JIRA_*` and the settings it had before connectors existed.
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::config::services::Jira;
use crate::models::{Connector, Setting};

pub const JIRA: &str = "jira";
pub const GITLAB: &str = "gitlab";

pub const DEFAULT_JQL: &str =
    "assignee = currentUser() AND statusCategory != Done AND issuetype != Epic ORDER BY updated DESC";
/// The default path of the team's workflow: Entwurf, Ready for Development, In Arbeit, Review.
pub const DEFAULT_VIA: &str = "Ready for Development,In Arbeit";

/// One step of a workflow: when it runs, what it does, and its settings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Step {
    pub id: String,
    pub event: String,
    pub action: String,
    #[serde(default = "yes")]
    pub enabled: bool,
    #[serde(default)]
    pub params: Map<String, Value>,
}

fn yes() -> bool {
    true
}

impl Step {
    pub fn param(&self, key: &str) -> Option<String> {
        self.params
            .get(key)
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from)
    }

    pub fn flag(&self, key: &str) -> bool {
        self.params.get(key).and_then(Value::as_bool).unwrap_or(false)
    }
}

/// What the workflow editor offers: the events the runner emits, and per kind the actions with their fields.
pub fn catalog() -> Value {
    json!({
        "events": [
            { "id": "run.started", "label": "A run starts working" },
            { "id": "run.completed", "label": "A run completes" },
        ],
        "kinds": {
            JIRA: {
                "label": "Jira",
                "config": [
                    { "key": "base_url", "label": "Address", "placeholder": "https://example.atlassian.net" },
                    { "key": "email", "label": "Account email", "placeholder": "me@example.com" },
                    { "key": "jql", "label": "Tickets to poll (JQL)", "wide": true },
                    { "key": "transition_via", "label": "Statuses a ticket may pass through", "wide": true },
                ],
                "token_label": "API token",
                "actions": [
                    { "id": "jira.transition", "label": "Move the ticket to a status", "params": [
                        { "key": "to", "label": "Status" },
                        { "key": "skip_if_in", "label": "Leave the ticket alone when it is in", "placeholder": "Review" },
                        { "key": "skip_unless_commits", "label": "Skip an implement run without commits", "type": "bool" },
                    ] },
                    { "id": "jira.comment_findings", "label": "Comment the findings on the ticket", "params": [
                        { "key": "kinds", "label": "Run kinds", "placeholder": "explore" },
                    ] },
                ],
            },
            GITLAB: {
                "label": "GitLab",
                "config": [
                    { "key": "host", "label": "Host (empty: from the repository)", "placeholder": "gitlab.example.com" },
                ],
                "token_label": "Access token",
                "actions": [
                    { "id": "gitlab.open_merge_request", "label": "Push the branch and open a merge request", "params": [] },
                ],
            },
        },
    })
}

fn step(id: &str, event: &str, action: &str, enabled: bool, params: Value) -> Step {
    Step {
        id: id.into(),
        event: event.into(),
        action: action.into(),
        enabled,
        params: params.as_object().cloned().unwrap_or_default(),
    }
}

async fn setting(key: &str, default: &str) -> String {
    Setting::string(key, default).await.unwrap_or_else(|_| default.into())
}

/// The settings and workflow a new connector starts with: what the runner did before connectors existed.
pub async fn preset(kind: &str, env: &Jira) -> Option<(Value, Vec<Step>)> {
    match kind {
        JIRA => Some((
            json!({
                "base_url": env.base_url.clone().unwrap_or_default(),
                "email": env.email.clone().unwrap_or_default(),
                "jql": setting("jira.jql", DEFAULT_JQL).await,
                "transition_via": setting("jira.transition.via", DEFAULT_VIA).await,
            }),
            jira_steps().await,
        )),
        GITLAB => Some((json!({ "host": "" }), gitlab_steps())),
        _ => None,
    }
}

async fn jira_steps() -> Vec<Step> {
    vec![
        step(
            "start",
            "run.started",
            "jira.transition",
            true,
            json!({
                "to": setting("jira.transition.start", "In Arbeit").await,
                // Rework on a ticket that is already in review must not move it backwards.
                "skip_if_in": setting("jira.skip_start_statuses", "Review").await,
            }),
        ),
        step(
            "findings",
            "run.completed",
            "jira.comment_findings",
            true,
            json!({ "kinds": "explore" }),
        ),
        step(
            "review",
            "run.completed",
            "jira.transition",
            true,
            json!({
                "to": setting("jira.transition.review", "Review").await,
                // An implement run that committed nothing has nothing to review.
                "skip_unless_commits": true,
            }),
        ),
    ]
}

/// Today the branch is pushed by hand (Push & open MR on the run page), so the step starts switched off.
fn gitlab_steps() -> Vec<Step> {
    vec![step(
        "merge-request",
        "run.completed",
        "gitlab.open_merge_request",
        false,
        json!({}),
    )]
}

/// The steps to run for an event, in order. Jira steps come from the Jira connector, or from the preset when there is
/// none; GitLab steps only exist with an enabled GitLab connector.
pub async fn steps_for(event: &str) -> Vec<Step> {
    let mut steps = Vec::new();
    match Connector::of(JIRA).await {
        Ok(Some(c)) if c.enabled => steps.extend(workflow_of(&c)),
        Ok(Some(_)) => {}
        _ => steps.extend(jira_steps().await),
    }
    if let Ok(Some(c)) = Connector::active(GITLAB).await {
        steps.extend(workflow_of(&c));
    }
    steps.retain(|s| s.enabled && s.event == event);
    steps
}

pub fn workflow_of(connector: &Connector) -> Vec<Step> {
    serde_json::from_value(connector.workflow.clone()).unwrap_or_default()
}

/// Checks a workflow from the editor: known events and actions for the kind, ids that are unique and not empty.
pub fn validate_workflow(kind: &str, steps: &[Step]) -> Result<(), String> {
    let catalog = catalog();
    let actions: Vec<&str> = catalog["kinds"][kind]["actions"]
        .as_array()
        .map(|a| a.iter().filter_map(|a| a["id"].as_str()).collect())
        .unwrap_or_default();
    let events: Vec<&str> = catalog["events"]
        .as_array()
        .map(|e| e.iter().filter_map(|e| e["id"].as_str()).collect())
        .unwrap_or_default();
    let mut seen = std::collections::HashSet::new();
    for step in steps {
        if step.id.trim().is_empty() || !seen.insert(step.id.as_str()) {
            return Err("Every step needs its own id.".into());
        }
        if !actions.contains(&step.action.as_str()) {
            return Err(format!("`{}` is not an action of this connector.", step.action));
        }
        if !events.contains(&step.event.as_str()) {
            return Err(format!("`{}` is not an event.", step.event));
        }
        if step.action == "jira.transition" && step.param("to").is_none() {
            return Err("A step that moves a ticket needs a status.".into());
        }
    }
    Ok(())
}

/// Jira credentials: what the connector holds, with `JIRA_*` filling what it lacks.
pub async fn jira(env: &Jira) -> Jira {
    let Ok(Some(c)) = Connector::active(JIRA).await else {
        return env.clone();
    };
    Jira {
        base_url: c.setting("base_url").or_else(|| env.base_url.clone()),
        email: c.setting("email").or_else(|| env.email.clone()),
        api_token: c.token().or_else(|| env.api_token.clone()),
    }
}

/// The JQL the poller uses.
pub async fn jql() -> String {
    match Connector::active(JIRA).await {
        Ok(Some(c)) => c.setting("jql"),
        _ => None,
    }
    .unwrap_or(setting("jira.jql", DEFAULT_JQL).await)
}

/// The Jira status for "Mark as done" (`done`) and "Mark as won't do" (`wont_do`).
pub async fn closing_status(kind: &str) -> String {
    match kind {
        "wont_do" => setting("jira.transition.wont_do", "Won't Do").await,
        _ => setting("jira.transition.done", "Fertig").await,
    }
}

/// The statuses a ticket passes on its way to a closing status: the workflow does not allow jumping to it from
/// "Ready for Development" or "In Arbeit".
pub async fn closing_via() -> Vec<String> {
    with_review(
        transition_via().await,
        setting("jira.transition.review", "Review").await,
    )
}

fn with_review(mut via: Vec<String>, review: String) -> Vec<String> {
    if !via.iter().any(|v| v.eq_ignore_ascii_case(&review)) {
        via.push(review);
    }
    via
}

/// The statuses a ticket may pass on its way to a target status.
pub async fn transition_via() -> Vec<String> {
    let from_connector = match Connector::active(JIRA).await {
        Ok(Some(c)) => c.setting("transition_via"),
        _ => None,
    };
    let via = match from_connector {
        Some(via) => via,
        None => setting("jira.transition.via", DEFAULT_VIA).await,
    };
    via.split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

/// The GitLab token for `glab`. Without it, `glab` uses the login it already holds.
pub async fn gitlab_token() -> Option<String> {
    Connector::active(GITLAB).await.ok().flatten().and_then(|c| c.token())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn step_params() {
        let s = step(
            "a",
            "run.started",
            "jira.transition",
            true,
            json!({ "to": " Review ", "x": "", "f": true }),
        );
        assert_eq!(s.param("to").as_deref(), Some("Review"));
        assert_eq!(s.param("x"), None);
        assert!(s.flag("f"));
        assert!(!s.flag("missing"));
    }

    #[test]
    fn workflow_validation() {
        let ok = step("a", "run.started", "jira.transition", true, json!({ "to": "Review" }));
        assert!(validate_workflow(JIRA, std::slice::from_ref(&ok)).is_ok());
        let no_status = step("a", "run.started", "jira.transition", true, json!({}));
        assert!(validate_workflow(JIRA, &[no_status]).is_err());
        assert!(
            validate_workflow(GITLAB, std::slice::from_ref(&ok)).is_err(),
            "jira action on gitlab"
        );
        let bad_event = step("a", "run.exploded", "jira.comment_findings", true, json!({}));
        assert!(validate_workflow(JIRA, &[bad_event]).is_err());
        assert!(validate_workflow(JIRA, &[ok.clone(), ok]).is_err(), "duplicate id");
    }

    #[test]
    fn closing_goes_through_review_once() {
        let via = vec!["Ready for Development".to_string(), "In Arbeit".to_string()];
        assert_eq!(
            with_review(via.clone(), "Review".into()),
            ["Ready for Development", "In Arbeit", "Review"]
        );
        let with = with_review(via, "Review".into());
        assert_eq!(with_review(with.clone(), "review".into()), with);
    }
}
