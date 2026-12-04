use laravel::inertia::{self, Page, props};

use crate::models::{AgentRun, InboxState, Ticket};

pub async fn show() -> laravel::Result<Page> {
    let runs = AgentRun::query()
        .with(AgentRun::ticket)
        .order_by(AgentRun::id.desc())
        .limit(100)
        .get()
        .await?;
    let pending = Ticket::query()
        .filter(Ticket::inbox_state.eq(InboxState::Pending))
        .count()
        .await?;
    Ok(inertia::render("Dashboard", props! { runs, pending }))
}
