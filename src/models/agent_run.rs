use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{InputRequest, RunEvent, RunTask, Ticket};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum RunState {
    Approved,
    Triaging,
    Preparing,
    Running,
    WaitingInput,
    Paused,
    Finalizing,
    Completed,
    Failed,
    Cancelled,
}

impl RunState {
    pub fn is_terminal(self) -> bool {
        matches!(self, Self::Completed | Self::Failed | Self::Cancelled)
    }

    /// States in which the supervisor has a live task driving the run.
    pub fn is_active(self) -> bool {
        matches!(
            self,
            Self::Triaging | Self::Preparing | Self::Running | Self::Finalizing
        )
    }
}

/// What the UI wants. The supervisor reconciles `state` towards it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum DesiredState {
    Run,
    Pause,
    Cancel,
}

#[model]
pub struct AgentRun {
    pub id: i64,
    pub ticket_id: Option<i64>,
    pub prompt: String,
    #[default]
    pub state: RunState,
    #[default]
    pub desired_state: DesiredState,
    #[default]
    pub stalled: bool,
    pub session_id: Option<String>,
    pub pid: Option<i32>,
    pub model: Option<String>,
    /// Extra `claude` flags for this run, as typed: `--model opus --effort high`.
    pub flags: Option<String>,
    pub triage: Option<serde_json::Value>,
    pub worktree_path: Option<String>,
    pub branch: Option<String>,
    pub container_name: Option<String>,
    pub db_name: Option<String>,
    #[default]
    pub input_tokens: i64,
    #[default]
    pub output_tokens: i64,
    #[default]
    pub cost_usd: f64,
    pub error: Option<String>,
    pub mcp_token: Option<String>,
    pub result: Option<serde_json::Value>,
    pub base_ref: Option<String>,
    pub existing: Option<serde_json::Value>,
    pub extra_ticket_ids: Option<serde_json::Value>,
    pub started_at: Option<Timestamp>,
    pub last_event_at: Option<Timestamp>,
    pub finished_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub ticket: BelongsTo<Option<Ticket>>,
    #[has_many(foreign_key = "run_id")]
    pub tasks: HasMany<RunTask>,
    #[has_many(foreign_key = "run_id")]
    pub events: HasMany<RunEvent>,
    #[has_many(foreign_key = "run_id")]
    pub input_requests: HasMany<InputRequest>,
}

impl AgentRun {
    /// The initial prompt for an agent working on `ticket`.
    pub fn prompt_for(ticket: &Ticket) -> String {
        let description = ticket.description.as_deref().unwrap_or("(no description)");
        format!("Jira ticket {}: {}\n\n{}", ticket.jira_key, ticket.summary, description)
    }

    /// The initial prompt for one agent working on several tickets that belong together.
    pub fn prompt_for_all(tickets: &[Ticket]) -> String {
        let keys: Vec<&str> = tickets.iter().map(|t| t.jira_key.as_str()).collect();
        let body: Vec<String> = tickets.iter().map(Self::prompt_for).collect();
        format!(
            "Work on these {} Jira tickets together, in one branch: {}.\n\n{}",
            tickets.len(),
            keys.join(", "),
            body.join("\n\n---\n\n")
        )
    }

    /// Every ticket the run works on, the first one first.
    pub async fn tickets(&self) -> laravel::Result<Vec<Ticket>> {
        let extra: Vec<i64> =
            serde_json::from_value(self.extra_ticket_ids.clone().unwrap_or_default()).unwrap_or_default();
        let ids: Vec<i64> = self.ticket_id.into_iter().chain(extra).collect();
        let mut found = Ticket::query().filter(Ticket::id.is_in(ids.clone())).get().await?;
        found.sort_by_key(|t| ids.iter().position(|id| *id == t.id));
        Ok(found)
    }
}

#[factory(AgentRun)]
pub struct AgentRunFactory;

impl AgentRunFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<AgentRun> {
        create!(AgentRun {
            prompt: fake.sentence(),
        })
    }

    pub fn in_state(self, state: RunState) -> Self {
        self.state(move |run, _| run.state(state))
    }
}
