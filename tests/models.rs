use app::models::{AgentRun, DesiredState, InboxState, RunState, RunTask, Ticket};
use laravel::testing::prelude::*;

#[laravel::test]
async fn a_new_ticket_is_pending_in_the_inbox(_app: Application) -> laravel::Result<()> {
    let ticket = Ticket::factory().create().await?;

    assert_eq!(ticket.inbox_state, InboxState::Pending);
    Ok(())
}

#[laravel::test]
async fn a_new_run_is_approved_and_wants_to_run(_app: Application) -> laravel::Result<()> {
    let run = AgentRun::factory().create().await?;

    assert_eq!(run.state, RunState::Approved);
    assert_eq!(run.desired_state, DesiredState::Run);
    assert!(!run.stalled);
    assert_eq!(run.ticket_id, None);
    Ok(())
}

#[laravel::test]
async fn a_run_loads_its_tasks(_app: Application) -> laravel::Result<()> {
    let run = AgentRun::factory().create().await?;
    RunTask::factory().for_(RunTask::run, &run).create().await?;

    let tasks = run.tasks().get().await?;

    assert_eq!(tasks.len(), 1);
    Ok(())
}
