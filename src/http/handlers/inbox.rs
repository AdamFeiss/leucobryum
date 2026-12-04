use laravel::config::Section;
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;

use crate::config::services::Jira;
use crate::jira::sync_tickets;
use crate::models::{AgentRun, InboxState, Ticket};

pub async fn index() -> laravel::Result<Page> {
    let tickets = Ticket::query()
        .filter(Ticket::inbox_state.eq(InboxState::Pending))
        .order_by(Ticket::first_seen_at.desc())
        .get()
        .await?;

    Ok(inertia::render("Inbox", props! { tickets }))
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
