use laravel::config::Section;
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use serde_json::json;

use crate::config::services::Jira;
use crate::http::filters::{clean, matches_text};
use crate::jira::sync_tickets;
use crate::models::{AgentRun, InboxState, Ticket};

#[laravel::query]
pub struct InboxFilters {
    q: Option<String>,
    status: Option<String>,
}

pub async fn index(Query(filters): Query<InboxFilters>) -> laravel::Result<Page> {
    let pending = Ticket::query()
        .filter(Ticket::inbox_state.eq(InboxState::Pending))
        .order_by(Ticket::first_seen_at.desc())
        .get()
        .await?;
    let total = pending.len();
    let mut statuses: Vec<String> = pending.iter().map(|t| t.jira_status.clone()).collect();
    statuses.sort();
    statuses.dedup();

    let status = clean(&filters.status).map(str::to_string);
    let q = clean(&filters.q).map(str::to_string);
    let tickets: Vec<Ticket> = pending
        .into_iter()
        .filter(|t| status.as_deref().is_none_or(|s| t.jira_status == s))
        .filter(|t| {
            q.as_deref().is_none_or(|q| {
                matches_text(
                    &[
                        &t.jira_key,
                        &t.summary,
                        t.description.as_deref().unwrap_or(""),
                        t.assignee.as_deref().unwrap_or(""),
                    ],
                    q,
                )
            })
        })
        .collect();

    let filters = json!({ "q": q, "status": status });
    Ok(inertia::render("Inbox", props! { tickets, filters, statuses, total }))
}

pub async fn sync(config: Section<Jira>) -> laravel::Result<Redirect> {
    sync_tickets(&config).await?;
    Ok(Redirect::back())
}

/// Approving a ticket queues an agent run for it. The supervisor picks it up from there.
pub async fn approve(mut ticket: Ticket) -> laravel::Result<Redirect> {
    if ticket.inbox_state == InboxState::Pending {
        create!(AgentRun {
            ticket_id: ticket.id,
            prompt: AgentRun::prompt_for(&ticket),
        })
        .await?;
        update!(ticket {
            inbox_state: InboxState::Approved
        })
        .await?;
    }
    Ok(Redirect::back())
}

pub async fn dismiss(mut ticket: Ticket) -> laravel::Result<Redirect> {
    update!(ticket {
        inbox_state: InboxState::Dismissed
    })
    .await?;
    Ok(Redirect::back())
}
