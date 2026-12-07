use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use crate::agents::claude::DEFAULT_ALLOWED_TOOLS;
use crate::models::Setting;

pub async fn show() -> laravel::Result<Page> {
    let settings = json!({
        "max_concurrent": Setting::number("agents.max_concurrent", 2).await?,
        "stall_minutes": Setting::number("agents.stall_minutes", 5).await?,
        "yolo": Setting::bool("agents.yolo", false).await?,
        "allowed_tools": Setting::string("agents.allowed_tools", DEFAULT_ALLOWED_TOOLS).await?,
    });
    Ok(inertia::render("Settings", props! { settings }))
}

#[laravel::input]
#[validate(anyone)]
pub struct UpdateSettings {
    #[validate(required, min_value(1), max_value(10))]
    max_concurrent: u64,
    #[validate(required, min_value(1))]
    stall_minutes: u64,
    #[validate(required)]
    allowed_tools: String,
    yolo: Option<bool>,
}

pub async fn update(Valid(form): Valid<UpdateSettings>) -> laravel::Result<Redirect> {
    Setting::put("agents.max_concurrent", json!(form.max_concurrent)).await?;
    Setting::put("agents.stall_minutes", json!(form.stall_minutes)).await?;
    Setting::put("agents.allowed_tools", json!(form.allowed_tools)).await?;
    Setting::put("agents.yolo", json!(form.yolo.unwrap_or(false))).await?;
    Ok(Redirect::back())
}
