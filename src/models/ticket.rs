use laravel::model::{Faker, HasMany, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::AgentRun;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum InboxState {
    Pending,
    Approved,
    Dismissed,
    /// Jira finished the ticket (done, won't do, duplicate, ...) while it waited in the inbox.
    Closed,
}

#[model]
pub struct Ticket {
    pub id: i64,
    pub jira_key: String,
    pub summary: String,
    pub description: Option<String>,
    pub jira_status: String,
    pub assignee: Option<String>,
    pub url: String,
    #[default]
    pub raw: serde_json::Value,
    #[default]
    pub inbox_state: InboxState,
    pub first_seen_at: Timestamp,
    pub last_synced_at: Timestamp,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[has_many]
    pub runs: HasMany<AgentRun>,
}

#[factory(Ticket)]
pub struct TicketFactory;

impl TicketFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Ticket> {
        let key = format!("PROJ-{}", fake.unique().number(1..100_000));
        create!(Ticket {
            url: format!("https://example.atlassian.net/browse/{key}"),
            jira_key: key,
            summary: fake.sentence(),
            jira_status: "To Do",
            first_seen_at: laravel::now(),
            last_synced_at: laravel::now(),
        })
    }
}
