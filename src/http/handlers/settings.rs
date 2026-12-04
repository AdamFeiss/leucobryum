use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use crate::agents::claude::DEFAULT_ALLOWED_TOOLS;
use crate::jira::DEFAULT_JQL;
use crate::models::Setting;

pub async fn show() -> laravel::Result<Page> {
    let settings = json!({
        "jql": Setting::string("jira.jql", DEFAULT_JQL).await?,
        "max_concurrent": Setting::number("agents.max_concurrent", 2).await?,
        "stall_minutes": Setting::number("agents.stall_minutes", 5).await?,
        "transition_start": Setting::string("jira.transition.start", "In Arbeit").await?,
        "transition_review": Setting::string("jira.transition.review", "Review").await?,
        "allowed_tools": Setting::string("agents.allowed_tools", DEFAULT_ALLOWED_TOOLS).await?,
    });
    Ok(inertia::render("Settings", props! { settings }))
}

#[laravel::input]
#[validate(anyone)]
pub struct UpdateSettings {
    #[validate(required)]
    jql: String,
    #[validate(required, min_value(1), max_value(10))]
    max_concurrent: u64,
    #[validate(required, min_value(1))]
    stall_minutes: u64,
    #[validate(required)]
    transition_start: String,
    #[validate(required)]
    transition_review: String,
    #[validate(required)]
    allowed_tools: String,
}

pub async fn update(Valid(form): Valid<UpdateSettings>) -> laravel::Result<Redirect> {
    Setting::put("jira.jql", json!(form.jql)).await?;
    Setting::put("agents.max_concurrent", json!(form.max_concurrent)).await?;
    Setting::put("agents.stall_minutes", json!(form.stall_minutes)).await?;
    Setting::put("jira.transition.start", json!(form.transition_start)).await?;
    Setting::put("jira.transition.review", json!(form.transition_review)).await?;
    Setting::put("agents.allowed_tools", json!(form.allowed_tools)).await?;
    Ok(Redirect::back())
}
