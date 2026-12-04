use std::collections::HashMap;

use laravel::prelude::*;
use serde_json::json;

use crate::models::{AgentRun, RunState};
use crate::monitor;

/// The numbers for the dashboard's system monitor. The page polls this every couple of seconds.
pub async fn show() -> laravel::Result<Json<serde_json::Value>> {
    let active = AgentRun::query()
        .filter(AgentRun::state.eq(RunState::Running) | AgentRun::state.eq(RunState::WaitingInput))
        .get()
        .await?;
    let runs: HashMap<u32, i64> = active
        .iter()
        .filter_map(|r| Some((u32::try_from(r.pid?).ok()?, r.id)))
        .collect();
    // Reading /proc takes a few milliseconds of blocking work.
    let snapshot = tokio::task::spawn_blocking(move || monitor::snapshot(&runs))
        .await
        .map_err(|e| laravel::Error::msg(e.to_string()))?;
    Ok(Json(json!(snapshot)))
}
