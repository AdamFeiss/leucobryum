use std::time::Duration;

use laravel::config::Section;
use laravel::console::{Console, command};
use tokio::signal::unix::{SignalKind, signal};

use crate::agents::{Context, recover_orphans, tick};
use crate::config::services::{Agents, Jira};

/// Run the agent supervisor: start approved runs, resume answered ones, until stopped...
#[command("agents:supervise", long_running)]
async fn supervise(console: &mut Console, agents: Section<Agents>, jira: Section<Jira>) -> laravel::Result<()> {
    let ctx = Context::new((*agents).clone(), (*jira).clone());
    recover_orphans(&ctx).await?;
    console.line("Supervising agent runs. Press Ctrl+C to stop.");
    let mut term = signal(SignalKind::terminate()).map_err(|e| laravel::Error::msg(e.to_string()))?;
    loop {
        if let Err(e) = tick(&ctx).await {
            tracing::error!(error = %e, "Supervisor tick failed");
        }
        tokio::select! {
            _ = tokio::time::sleep(Duration::from_secs(2)) => {}
            _ = tokio::signal::ctrl_c() => break,
            _ = term.recv() => break,
        }
    }

    console.line("Stopping agents. Running ones are paused and resume on the next start.");
    ctx.begin_shutdown();
    if !ctx.wait_idle(Duration::from_secs(25)).await {
        console.line("Some runs did not stop in time; they are recovered on the next start.");
    }
    Ok(())
}
