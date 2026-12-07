use std::sync::Arc;
use std::time::Duration;

use laravel::config::Section;

use laravel::console::{Console, command};
use tokio::signal::unix::{SignalKind, signal};
use tokio::sync::watch;

use crate::config::services::Agents;
use crate::instance::{self, Instance, Mode};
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
    /// Name of this instance. It sets the database (`jar_<name>`) and needs `--root`.
    #[arg(long)]
    instance: Option<String>,
    /// Root directory of the instance: workspaces, logs and its own `.jar/.env`.
    #[arg(long)]
    root: Option<String>,
    /// `local` listens on 127.0.0.1, `remote` on all interfaces (no access control yet).
    #[arg(long, default_value = "local")]
    mode: String,
    /// Port of the web UI. Default: `SERVER_PORT`, else 8000.
    #[arg(long)]
    port: Option<u16>,
    /// Use this database instead of `jar_<name>` on the server of `DATABASE_URL`.
    #[arg(long)]
    database_url: Option<String>,
    agents: Section<Agents>,
) -> laravel::Result<()> {
    let instance = instance_from_args(instance, root, &mode, port, database_url, &agents)?;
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

    let mut child_env = Vec::new();
    if let Some(instance) = &instance {
        instance.prepare().await.map_err(laravel::Error::msg)?;
        child_env = instance.env();
        console.line(format!(
            "Instance {} ({}) on port {}, database {}",
            instance.name,
            instance.root.display(),
            instance.port,
            crate::instance::database_of(&instance.database_url).unwrap_or("?"),
        ));
        if instance.mode == Mode::Remote {
            console.line("Warning: remote mode has no access control. Use it on a trusted network only.");
        }
    }
    // Also without an instance, for the database of `DATABASE_URL`: a new release may add columns.
    migrate(&exe, &child_env).await?;

    if !no_web && !no_browser {
        let url = match &instance {
            Some(i) => format!("http://localhost:{}", i.port),
            None => (*agents).ui_url(),
        };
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
    let log_file = instance
        .as_ref()
        .map_or_else(runtime_log::default_path, |i| i.log_file());
    runtime_log::rotate(&log_file);
    let sink = Arc::new(move |line: String| {
        let entry = runtime_log::Entry::from_line(&line);
        println!("{}", entry.display());
        runtime_log::write(&log_file, &entry);
    });
    // Children log as JSON so the Logs page gets levels and fields. `JAR_LOG_LEVEL` picks what they write.
    let level = std::env::var("JAR_LOG_LEVEL").unwrap_or_else(|_| "info,app=debug".to_string());
    let mut env = child_env;
    env.push(("LOG_FORMAT".to_string(), "json".to_string()));
    env.push(("RUST_LOG".to_string(), level));
    launcher::run_with_env(specs, Options::default(), sink, shutdown, env).await;
    Ok(())
}

/// `--instance` and `--root` go together. Without them the command runs as before, from `.env`.
fn instance_from_args(
    name: Option<String>,
    root: Option<String>,
    mode: &str,
    port: Option<u16>,
    database_url: Option<String>,
    agents: &Agents,
) -> laravel::Result<Option<Instance>> {
    let (name, root) = match (name, root) {
        (None, None) => return Ok(None),
        (Some(name), Some(root)) => (name, root),
        _ => return Err(laravel::Error::msg("--instance and --root must be used together")),
    };
    instance::validate_name(&name).map_err(laravel::Error::msg)?;
    let mode = Mode::parse(mode).map_err(laravel::Error::msg)?;
    let database_url = match database_url {
        Some(url) => url,
        None => {
            let base = std::env::var("DATABASE_URL")
                .map_err(|_| laravel::Error::msg("DATABASE_URL is not set; it names the Postgres server"))?;
            instance::with_database(&base, &instance::database_name(&name)).map_err(laravel::Error::msg)?
        }
    };
    let root = std::path::PathBuf::from(root);
    let root = std::path::absolute(&root).unwrap_or(root);
    Ok(Some(Instance {
        name,
        root,
        mode,
        port: port.or(agents.server_port).unwrap_or(8000),
        database_url,
    }))
}

/// Applies pending migrations before the parts start.
async fn migrate(exe: &std::path::Path, env: &[(String, String)]) -> laravel::Result<()> {
    let status = tokio::process::Command::new(exe)
        .arg("migrate")
        .envs(env.iter().map(|(k, v)| (k, v)))
        .status()
        .await
        .map_err(|e| laravel::Error::msg(format!("cannot run migrate: {e}")))?;
    if status.success() {
        Ok(())
    } else {
        Err(laravel::Error::msg(format!("migrate failed: {status}")))
    }
}
