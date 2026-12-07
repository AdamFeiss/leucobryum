use laravel::config::Section;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::config::services::Jira;
use crate::http::handlers::inbox::close_ticket;
use crate::models::{AgentRun, InboxState, Ticket};

#[laravel::input]
#[validate(anyone)]
pub struct Selection {
    #[validate(required)]
    ids: Vec<i64>,
}

#[laravel::input]
#[validate(anyone)]
pub struct StartSelection {
    #[validate(required)]
    ids: Vec<i64>,
    /// "combined": one agent for all tickets. Anything else: one agent per ticket.
    combined: Option<bool>,
}

async fn pending(ids: &[i64]) -> laravel::Result<Vec<Ticket>> {
    let mut tickets = Ticket::query()
        .filter(Ticket::id.is_in(ids.to_vec()))
        .filter(Ticket::inbox_state.eq(InboxState::Pending))
        .get()
        .await?;
    tickets.sort_by_key(|t| ids.iter().position(|id| *id == t.id));
    Ok(tickets)
}

pub async fn dismiss(Valid(form): Valid<Selection>) -> laravel::Result<Redirect> {
    for mut ticket in pending(&form.ids).await? {
        update!(ticket {
            inbox_state: InboxState::Dismissed
        })
        .await?;
    }
    Ok(Redirect::back())
}

/// Queues runs for the selected tickets: one run for all of them, or one run each.
pub async fn start(Valid(form): Valid<StartSelection>) -> laravel::Result<Redirect> {
    let mut tickets = pending(&form.ids).await?;
    if tickets.is_empty() {
        return Ok(Redirect::back());
    }
    let combined = form.combined.unwrap_or(false) && tickets.len() > 1;
    let groups: Vec<Vec<Ticket>> = if combined {
        vec![std::mem::take(&mut tickets)]
    } else {
        tickets.drain(..).map(|t| vec![t]).collect()
    };

    let mut first_run = None;
    for mut group in groups {
        let extra: Vec<i64> = group.iter().skip(1).map(|t| t.id).collect();
        let run = create!(AgentRun {
            ticket_id: group[0].id,
            extra_ticket_ids: (!extra.is_empty()).then(|| serde_json::json!(extra)),
            prompt: AgentRun::prompt_for_all(&group),
        })
        .await?;
        for ticket in &mut group {
            update!(ticket {
                inbox_state: InboxState::Approved
            })
            .await?;
        }
        first_run.get_or_insert(run.id);
    }
    // One run: show it. Several: the dashboard lists them.
    Ok(match (first_run, combined || form.ids.len() == 1) {
        (Some(id), true) => Redirect::to(format!("/runs/{id}")),
        _ => Redirect::to("/"),
    })
}

/// Moves every selected ticket to its closing status in Jira. Tickets Jira refuses stay selected in the inbox, and the
/// reasons come back together.
async fn close_selection(form: Selection, kind: &str, jira: &Jira) -> laravel::Result<Redirect> {
    let mut failures = Vec::new();
    for ticket in pending(&form.ids).await? {
        if let Err(message) = close_ticket(ticket, kind, jira).await? {
            failures.push(message);
        }
    }
    if !failures.is_empty() {
        invalid!(status => failures.join(" "));
    }
    Ok(Redirect::back())
}

pub async fn done(jira: Section<Jira>, Valid(form): Valid<Selection>) -> laravel::Result<Redirect> {
    close_selection(form, "done", &jira).await
}

pub async fn wont_do(jira: Section<Jira>, Valid(form): Valid<Selection>) -> laravel::Result<Redirect> {
    close_selection(form, "wont_do", &jira).await
}
