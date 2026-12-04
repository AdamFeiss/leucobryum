use laravel::model::{BelongsTo, model};
use laravel::time::Timestamp;

use crate::models::AgentRun;

/// One parsed line of the agent's `stream-json` output. Append-only.
#[model]
pub struct RunEvent {
    pub id: i64,
    pub run_id: i64,
    pub seq: i32,
    pub kind: String,
    #[default]
    pub payload: serde_json::Value,
    pub created_at: Timestamp,

    #[belongs_to]
    pub run: BelongsTo<AgentRun>,
}
