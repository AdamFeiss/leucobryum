mod drop_instance;
mod inspire;
mod jira_sync;
mod start;
mod supervise;

use laravel::schedule::{self, Schedule};

use laravel::config::Section;

use crate::agents::supervisor::detect_stalls;
use crate::config::services::{Agents, Jira};
use crate::jira::sync_tickets;
use crate::models::Setting;

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    schedule.command("inspire").hourly();
    schedule.call(check_stalls).name("detect-stalls").every_minute();
    schedule
        .call(refresh_mrs)
        .name("refresh-mrs")
        .every_five_minutes()
        .without_overlapping();
    schedule
        .call(poll_jira)
        .name("poll-jira")
        .every_five_minutes()
        .without_overlapping();
}

async fn poll_jira(config: Section<Jira>) -> laravel::Result<()> {
    sync_tickets(&config).await.map(|_| ())
}

async fn refresh_mrs(agents: Section<Agents>) -> laravel::Result<()> {
    crate::agents::merge_requests::refresh(&agents).await.map(|_| ())
}

async fn check_stalls() -> laravel::Result<()> {
    let minutes = Setting::number("agents.stall_minutes", 5).await?;
    detect_stalls(minutes).await.map(|_| ())
}
