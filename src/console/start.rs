use std::sync::Arc;
use std::time::Duration;

use laravel::config::Section;

use laravel::console::{Console, command};
use tokio::signal::unix::{SignalKind, signal};
use tokio::sync::watch;

use crate::config::services::Agents;
use crate::launcher::{self, Options};
use crate::runtime_log;

/// Run the web UI, the Jira scheduler and the agent supervisor together...
#[command("jar:start", long_running)]
async fn start(
    console: &mut Console,
    /// Do not start the web server.
    #[arg(long)]
    no_web: bool,
    /// Do not start the Jira poller and stall detection.
    #[arg(long)]
    no_schedule: bool,
    /// Do not start the agent supervisor.
    #[arg(long)]
    no_agents: bool,
    /// Do not open the UI in the default browser.
    #[arg(long)]
    no_browser: bool,
    agents: Section<Agents>,
) -> laravel::Result<()> {
    let exe = std::env::current_exe().map_err(|e| laravel::Error::msg(format!("cannot find own executable: {e}")))?;
    let specs = launcher::plan(&exe, !no_web, !no_schedule, !no_agents);
    if specs.is_empty() {
        return Err(laravel::Error::msg("nothing to start"));
    }

    let (stop, shutdown) = watch::channel(false);
    let mut term = signal(SignalKind::terminate()).map_err(|e| laravel::Error::msg(e.to_string()))?;
    tokio::spawn(async move {
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {}
            _ = term.recv() => {}
        }
        let _ = stop.send(true);
    });

    if !no_web && !no_browser {
        let url = (*agents).ui_url();
        let port = launcher::port_of(&url).unwrap_or(8000);
        tokio::spawn(async move {
            if launcher::wait_for_port(port, Duration::from_secs(120)).await {
                println!("[jar] opening {url}");
                if let Err(e) = launcher::open_browser(&url) {
                    println!("[jar] cannot open a browser: {e}. Open {url} yourself.");
                }
            }
        });
    }

    console.line("Starting. Press Ctrl+C to stop everything.");
    let log_file = runtime_log::default_path();
    runtime_log::rotate(&log_file);
    let sink = Arc::new(move |line: String| {
        let entry = runtime_log::Entry::from_line(&line);
        println!("{}", entry.display());
        runtime_log::write(&log_file, &entry);
    });
    // Children log as JSON so the Logs page gets levels and fields. `JAR_LOG_LEVEL` picks what they write.
    let level = std::env::var("JAR_LOG_LEVEL").unwrap_or_else(|_| "info,app=debug".to_string());
    let env = vec![
        ("LOG_FORMAT".to_string(), "json".to_string()),
        ("RUST_LOG".to_string(), level),
    ];
    launcher::run_with_env(specs, Options::default(), sink, shutdown, env).await;
    Ok(())
}
