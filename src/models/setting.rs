use laravel::model::model;
use laravel::time::Timestamp;

/// Key/value runtime settings: JQL, poll interval, concurrency cap, transition names, workspace root.
#[model]
pub struct Setting {
    pub id: i64,
    pub key: String,
    pub value: serde_json::Value,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
