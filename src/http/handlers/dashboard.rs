use std::collections::HashMap;

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use crate::http::filters::{RunFilter, clean, matches_text};
use crate::models::{AgentRun, InboxState, Ticket};

/// Runs are searched and filtered among the newest `LOADED`; at most `SHOWN` are listed.
const LOADED: u64 = 500;
const SHOWN: usize = 100;

#[laravel::query]
pub struct RunFilters {
    q: Option<String>,
    state: Option<String>,
}

pub async fn show(Query(filters): Query<RunFilters>) -> laravel::Result<Page> {
    let runs = AgentRun::query()
        .with(AgentRun::ticket)
        .order_by(AgentRun::id.desc())
        .limit(LOADED)
        .get()
        .await?;
    let ids: Vec<i64> = runs.iter().filter_map(|r| r.ticket_id).collect();
    let tickets: HashMap<i64, Ticket> = Ticket::query()
        .filter(Ticket::id.is_in(ids))
        .get()
        .await?
        .into_iter()
        .map(|t| (t.id, t))
        .collect();

    // Text first, so the state counts always describe what the search found.
    let by_text: Vec<AgentRun> = match clean(&filters.q) {
        Some(q) => runs
            .into_iter()
            .filter(|run| {
                let ticket = run.ticket_id.and_then(|id| tickets.get(&id));
                matches_text(
                    &[
                        ticket.map_or("", |t| &t.jira_key),
                        ticket.map_or("", |t| &t.summary),
                        &run.prompt,
                        run.branch.as_deref().unwrap_or(""),
                    ],
                    q,
                )
            })
            .collect(),
        None => runs,
    };
    let counts: HashMap<&str, usize> = RunFilter::ALL
        .iter()
        .map(|(filter, name)| (*name, by_text.iter().filter(|r| filter.matches(r)).count()))
        .collect();
    let state = clean(&filters.state).and_then(RunFilter::parse);
    let total = by_text.len();
    let runs: Vec<AgentRun> = by_text
        .into_iter()
        .filter(|run| state.is_none_or(|s| s.matches(run)))
        .take(SHOWN)
        .collect();

    let pending = Ticket::query()
        .filter(Ticket::inbox_state.eq(InboxState::Pending))
        .count()
        .await?;
    let filters = json!({ "q": clean(&filters.q), "state": state.and_then(|s| RunFilter::ALL.iter().find(|(f, _)| *f == s).map(|(_, n)| *n)) });
    Ok(inertia::render(
        "Dashboard",
        props! { runs, pending, filters, counts, total },
    ))
}
