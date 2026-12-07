use std::collections::HashMap;

use laravel::config::Section;
use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::{Value, json};

use crate::config::services::{Agents, Jira};
use crate::connectors::{self, Step};
use crate::models::Connector;

/// What a person types to confirm a change of credentials: the instance name, else `confirm`.
fn confirm_word() -> String {
    std::env::var("JAR_INSTANCE").unwrap_or_else(|_| "confirm".into())
}

async fn find(kind: &str) -> laravel::Result<Connector> {
    Connector::of(kind).await?.ok_or_else(|| laravel::abort(404))
}

fn known(kind: &str) -> laravel::Result<()> {
    if connectors::catalog()["kinds"].get(kind).is_some() {
        Ok(())
    } else {
        Err(laravel::abort(404))
    }
}

pub async fn index(jira: Section<Jira>, agents: Section<Agents>) -> laravel::Result<Page> {
    let catalog = connectors::catalog();
    let mut list = Vec::new();
    for (kind, def) in catalog["kinds"].as_object().into_iter().flatten() {
        list.push(json!({
            "kind": kind,
            "label": def["label"],
            "connector": Connector::of(kind).await?.map(|c| c.public()),
        }));
    }
    // Without a connector the runner still works from what it finds: `JIRA_*` and the login of `glab`.
    let detected = json!({ "jira": detect_jira(&jira), "gitlab": detect_gitlab(&agents).await });
    let confirm = confirm_word();
    Ok(inertia::render(
        "Connectors",
        props! { catalog, connectors => list, detected, confirm },
    ))
}

fn detect_jira(jira: &Jira) -> Value {
    match (&jira.base_url, &jira.email, &jira.api_token) {
        (Some(base), email, Some(_)) => json!({
            "source": "environment (JIRA_*)",
            "summary": format!("{base}{}", email.as_ref().map(|e| format!(" as {e}")).unwrap_or_default()),
        }),
        _ => Value::Null,
    }
}

/// `glab` keeps its own login. `glab auth status` lists the hosts it is logged in to.
async fn detect_gitlab(agents: &Agents) -> Value {
    let output = tokio::process::Command::new(agents.glab())
        .args(["auth", "status"])
        .output();
    let Ok(Ok(output)) = tokio::time::timeout(std::time::Duration::from_secs(3), output).await else {
        return Value::Null;
    };
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let logins: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|l| l.contains("Logged in"))
        .collect();
    if logins.is_empty() {
        return Value::Null;
    }
    json!({ "source": "glab login", "summary": logins.join("; ").replace('✓', "").trim() })
}

/// Adds a connector with the preset workflow: what the runner did before connectors existed.
pub async fn store(Params(kind): Params<String>, jira: Section<Jira>) -> laravel::Result<Redirect> {
    known(&kind)?;
    if Connector::of(&kind).await?.is_none() {
        let (config, steps) = connectors::preset(&kind, &jira)
            .await
            .ok_or_else(|| laravel::abort(404))?;
        Connector::create_with(&kind, config, json!(steps)).await?;
    }
    Ok(Redirect::back())
}

#[laravel::input]
#[validate(anyone)]
pub struct UpdateSettings {
    #[serde(default)]
    enabled: bool,
    config: HashMap<String, Option<String>>,
}

pub async fn update_settings(
    Params(kind): Params<String>,
    Valid(form): Valid<UpdateSettings>,
) -> laravel::Result<Redirect> {
    known(&kind)?;
    let mut connector = find(&kind).await?;
    let allowed: Vec<String> = connectors::catalog()["kinds"][&kind]["config"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|f| f["key"].as_str().map(String::from))
        .collect();
    let config: serde_json::Map<String, Value> = form
        .config
        .into_iter()
        .filter(|(key, _)| allowed.contains(key))
        .map(|(key, value)| (key, json!(value.unwrap_or_default().trim())))
        .collect();
    update!(connector {
        enabled: form.enabled,
        config: Value::Object(config)
    })
    .await?;
    Ok(Redirect::back())
}

/// The token has its own form: it is write-only, and changing it needs the confirmation word.
#[laravel::input]
#[validate(anyone)]
pub struct UpdateToken {
    #[validate(required)]
    token: String,
    #[validate(required)]
    confirm: String,
}

pub async fn update_token(Params(kind): Params<String>, Valid(form): Valid<UpdateToken>) -> laravel::Result<Redirect> {
    known(&kind)?;
    let mut connector = find(&kind).await?;
    if form.confirm.trim() != confirm_word() {
        invalid!(confirm => format!("Type \"{}\" to confirm.", confirm_word()));
    }
    connector.set_token(form.token.trim()).await?;
    tracing::info!(kind = %kind, "Connector token changed");
    Ok(Redirect::back())
}

#[laravel::input]
#[validate(anyone)]
pub struct UpdateWorkflow {
    steps: Value,
}

pub async fn update_workflow(
    Params(kind): Params<String>,
    Valid(form): Valid<UpdateWorkflow>,
) -> laravel::Result<Redirect> {
    known(&kind)?;
    let mut connector = find(&kind).await?;
    let steps: Vec<Step> = match serde_json::from_value(form.steps) {
        Ok(steps) => steps,
        Err(e) => invalid!(steps => format!("The steps are not valid: {e}")),
    };
    if let Err(message) = connectors::validate_workflow(&kind, &steps) {
        invalid!(steps => message);
    }
    update!(connector { workflow: json!(steps) }).await?;
    Ok(Redirect::back())
}

/// Starts the workflow over with the preset.
pub async fn reset_workflow(Params(kind): Params<String>, jira: Section<Jira>) -> laravel::Result<Redirect> {
    known(&kind)?;
    let mut connector = find(&kind).await?;
    let (_, steps) = connectors::preset(&kind, &jira)
        .await
        .ok_or_else(|| laravel::abort(404))?;
    update!(connector { workflow: json!(steps) }).await?;
    Ok(Redirect::back())
}

/// Removes the connector and its token. Jira falls back to `JIRA_*` and the old settings.
pub async fn destroy(Params(kind): Params<String>) -> laravel::Result<Redirect> {
    known(&kind)?;
    if let Some(connector) = Connector::of(&kind).await? {
        connector.delete().await?;
    }
    Ok(Redirect::back())
}
