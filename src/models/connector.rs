use laravel::crypt;
use laravel::model::{create, model, update};
use laravel::time::Timestamp;
use serde_json::{Value, json};

/// A service the runner works with (Jira, GitLab): its settings, its token and the workflow steps for it.
#[model]
pub struct Connector {
    pub id: i64,
    pub kind: String,
    pub enabled: bool,
    #[default]
    pub config: Value,
    pub secret: Option<String>,
    #[default]
    pub workflow: Value,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl Connector {
    pub async fn of(kind: &str) -> laravel::Result<Option<Self>> {
        Self::query().filter(Self::kind.eq(kind)).first().await
    }

    /// An enabled connector of this kind, or nothing.
    pub async fn active(kind: &str) -> laravel::Result<Option<Self>> {
        Ok(Self::of(kind).await?.filter(|c| c.enabled))
    }

    pub async fn create_with(kind: &str, config: Value, workflow: Value) -> laravel::Result<Self> {
        create!(Connector {
            kind: kind.to_string(),
            enabled: true,
            config,
            workflow,
        })
        .await
    }

    pub fn setting(&self, key: &str) -> Option<String> {
        self.config[key]
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from)
    }

    /// The token, decrypted. `None` when none is stored or it cannot be decrypted (APP_KEY changed).
    pub fn token(&self) -> Option<String> {
        let cipher = self.secret.as_deref()?;
        crypt::decrypt_string(cipher)
            .inspect_err(|e| tracing::warn!(kind = %self.kind, error = %e, "Cannot decrypt the connector token"))
            .ok()
    }

    pub async fn set_token(&mut self, token: &str) -> laravel::Result<()> {
        let secret = Some(crypt::encrypt_string(token)?);
        update!(self { secret }).await?;
        Ok(())
    }

    /// What the browser may see: everything but the token, which shows only as set or not set.
    pub fn public(&self) -> Value {
        json!({
            "kind": self.kind,
            "enabled": self.enabled,
            "config": self.config,
            "token_set": self.secret.is_some(),
            "workflow": self.workflow,
        })
    }
}
