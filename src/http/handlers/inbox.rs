use laravel::config::Section;
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::json;

use crate::agents::stream;
use crate::config::services::Jira;
use crate::connectors;
use crate::http::filters::{clean, matches_text};
use crate::jira::{sync_tickets, transition_via};
use crate::models::{AgentRun, InboxState, RunState, Ticket};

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
    // Go to the run, so the user sees what happens. A second click finds the run that already exists.
    let run = if ticket.inbox_state == InboxState::Pending {
        let run = create!(AgentRun {
            ticket_id: ticket.id,
            prompt: AgentRun::prompt_for(&ticket),
        })
        .await?;
        update!(ticket {
            inbox_state: InboxState::Approved
        })
        .await?;
        Some(run)
    } else {
        AgentRun::query()
            .filter(AgentRun::ticket_id.eq(ticket.id))
            .order_by(AgentRun::id.desc())
            .first()
            .await?
    };
    Ok(match run {
        Some(run) => Redirect::to(format!("/runs/{}", run.id)),
        None => Redirect::back(),
    })
}

pub async fn dismiss(mut ticket: Ticket) -> laravel::Result<Redirect> {
    update!(ticket {
        inbox_state: InboxState::Dismissed
    })
    .await?;
    Ok(Redirect::back())
}

/// Moves the ticket to its closing status in Jira right away and keeps a finished run as the record. No agent runs.
/// A Jira failure comes back as the message to show; the ticket then stays in the inbox.
pub(crate) async fn close_ticket(
    mut ticket: Ticket,
    kind: &str,
    jira: &Jira,
) -> laravel::Result<std::result::Result<AgentRun, String>> {
    let status = connectors::closing_status(kind).await;
    let config = connectors::jira(jira).await;
    let via = connectors::closing_via().await;
    match transition_via(&config, &ticket.jira_key, &status, &via).await {
        Ok(true) => {}
        Ok(false) => {
            return Ok(Err(format!(
                "Jira offers no transition to '{status}' for {}.",
                ticket.jira_key
            )));
        }
        Err(e) => return Ok(Err(format!("{}: Jira refused: {e}", ticket.jira_key))),
    }
    let mut run = create!(AgentRun {
        ticket_id: ticket.id,
        prompt: format!("Move {} to '{status}'.", ticket.jira_key),
    })
    .await?;
    update!(run {
        state: RunState::Completed,
        finished_at: Some(laravel::now())
    })
    .await?;
    stream::note(&run, "jira", &format!("{} moved to '{status}'.", ticket.jira_key)).await?;
    update!(ticket {
        inbox_state: InboxState::Approved,
        jira_status: status
    })
    .await?;
    Ok(Ok(run))
}

async fn close(ticket: Ticket, kind: &str, jira: &Jira) -> laravel::Result<Redirect> {
    if ticket.inbox_state != InboxState::Pending {
        return Ok(Redirect::back());
    }
    match close_ticket(ticket, kind, jira).await? {
        Ok(run) => Ok(Redirect::to(format!("/runs/{}", run.id))),
        Err(message) => invalid!(status => message),
    }
}

pub async fn done(ticket: Ticket, jira: Section<Jira>) -> laravel::Result<Redirect> {
    close(ticket, "done", &jira).await
}

pub async fn wont_do(ticket: Ticket, jira: Section<Jira>) -> laravel::Result<Redirect> {
    close(ticket, "wont_do", &jira).await
}
