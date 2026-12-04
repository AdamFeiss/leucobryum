use laravel::model::{create, model, update};
use laravel::time::Timestamp;
use serde_json::Value;

/// Key/value runtime settings: JQL, concurrency cap, transition names, allowed tools.
#[model]
pub struct Setting {
    pub id: i64,
    pub key: String,
    pub value: Value,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl Setting {
    pub async fn get(key: &str) -> laravel::Result<Option<Value>> {
        Ok(Self::query().filter(Self::key.eq(key)).first().await?.map(|s| s.value))
    }

    pub async fn string(key: &str, default: &str) -> laravel::Result<String> {
        Ok(Self::get(key)
            .await?
            .and_then(|v| v.as_str().map(str::to_string))
            .unwrap_or_else(|| default.into()))
    }

    pub async fn number(key: &str, default: u64) -> laravel::Result<u64> {
        Ok(Self::get(key).await?.and_then(|v| v.as_u64()).unwrap_or(default))
    }

    pub async fn bool(key: &str, default: bool) -> laravel::Result<bool> {
        Ok(Self::get(key).await?.and_then(|v| v.as_bool()).unwrap_or(default))
    }

    pub async fn put(key: &str, value: Value) -> laravel::Result<()> {
        match Self::query().filter(Self::key.eq(key)).first().await? {
            Some(mut setting) => {
                update!(setting { value }).await?;
            }
            None => {
                create!(Setting {
                    key: key.to_string(),
                    value
                })
                .await?;
            }
        }
        Ok(())
    }
}
