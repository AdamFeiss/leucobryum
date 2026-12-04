use laravel::config::Section;
use laravel::console::{Console, command};

use crate::config::services::Jira;
use crate::jira::sync_tickets;

/// Poll Jira now and add new assigned tickets to the inbox...
#[command("jira:sync")]
async fn jira_sync(console: &mut Console, config: Section<Jira>) -> laravel::Result<()> {
    let created = sync_tickets(&config).await?;
    console.line(format!("{created} new ticket(s) in the inbox"));
    Ok(())
}
