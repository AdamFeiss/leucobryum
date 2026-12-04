use std::time::Duration;

use laravel::config::Section;
use laravel::console::{Console, command};

use crate::agents::{Context, recover_orphans, tick};
use crate::config::services::{Agents, Jira};

/// Run the agent supervisor: start approved runs, resume answered ones, until stopped...
#[command("agents:supervise")]
async fn supervise(console: &mut Console, agents: Section<Agents>, jira: Section<Jira>) -> laravel::Result<()> {
    let ctx = Context::new((*agents).clone(), (*jira).clone());
    recover_orphans(&ctx).await?;
    console.line("Supervising agent runs. Press Ctrl+C to stop.");
    loop {
        if let Err(e) = tick(&ctx).await {
            console.line(format!("tick failed: {e}"));
        }
        tokio::time::sleep(Duration::from_secs(2)).await;
    }
}
