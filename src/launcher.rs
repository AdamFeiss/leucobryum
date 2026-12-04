use std::path::PathBuf;
use std::process::Stdio;
use std::sync::Arc;
use std::time::{Duration, Instant};

use tokio::io::{AsyncBufReadExt, AsyncRead, BufReader};
use tokio::process::Command;
use tokio::sync::watch;

/// One child process of the launcher, for example the web server or the agent supervisor.
#[derive(Clone, Debug, PartialEq)]
pub struct Spec {
    pub name: &'static str,
    pub program: PathBuf,
    pub args: Vec<String>,
}

pub struct Options {
    /// First wait before restarting a crashed child. Doubles up to `max_backoff`.
    pub backoff: Duration,
    pub max_backoff: Duration,
    /// A child that ran this long counts as healthy and its backoff starts over.
    pub healthy_after: Duration,
    /// How long a child gets to stop after SIGTERM before it is killed.
    pub grace: Duration,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            backoff: Duration::from_secs(1),
            max_backoff: Duration::from_secs(30),
            healthy_after: Duration::from_secs(60),
            grace: Duration::from_secs(20),
        }
    }
}

pub type Sink = Arc<dyn Fn(String) + Send + Sync>;

/// The processes `jar:start` runs: this same executable with a different command each.
pub fn plan(exe: &std::path::Path, web: bool, schedule: bool, agents: bool) -> Vec<Spec> {
    let spec = |name, args: &[&str]| Spec {
        name,
        program: exe.to_path_buf(),
        args: args.iter().map(|a| a.to_string()).collect(),
    };
    let mut specs = Vec::new();
    if web {
        specs.push(spec("web", &[]));
    }
    if schedule {
        specs.push(spec("schedule", &["schedule:work"]));
    }
    if agents {
        specs.push(spec("agents", &["agents:supervise"]));
    }
    specs
}

/// Runs every spec until `shutdown` turns true. A child that exits is restarted with backoff.
/// Output lines are passed to `out` as `[name] line`.
pub async fn run(specs: Vec<Spec>, options: Options, out: Sink, shutdown: watch::Receiver<bool>) {
    run_with_env(specs, options, out, shutdown, Vec::new()).await;
}

/// Like [`run`], with extra environment variables for every child.
pub async fn run_with_env(
    specs: Vec<Spec>,
    options: Options,
    out: Sink,
    shutdown: watch::Receiver<bool>,
    env: Vec<(String, String)>,
) {
    let options = Arc::new(options);
    let env = Arc::new(env);
    let tasks: Vec<_> = specs
        .into_iter()
        .map(|spec| {
            tokio::spawn(supervise(
                spec,
                options.clone(),
                out.clone(),
                shutdown.clone(),
                env.clone(),
            ))
        })
        .collect();
    for task in tasks {
        let _ = task.await;
    }
}

async fn supervise(
    spec: Spec,
    options: Arc<Options>,
    out: Sink,
    mut shutdown: watch::Receiver<bool>,
    env: Arc<Vec<(String, String)>>,
) {
    let mut backoff = options.backoff;
    loop {
        if *shutdown.borrow() {
            return;
        }
        let started = Instant::now();
        let mut child = match Command::new(&spec.program)
            .args(&spec.args)
            .envs(env.iter().map(|(k, v)| (k, v)))
            .process_group(0)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
        {
            Ok(child) => child,
            Err(e) => {
                out(format!("[{}] cannot start {}: {e}", spec.name, spec.program.display()));
                if wait_or_shutdown(backoff, &mut shutdown).await {
                    return;
                }
                backoff = (backoff * 2).min(options.max_backoff);
                continue;
            }
        };
        let pid = child.id();
        out(format!(
            "[{}] started (pid {})",
            spec.name,
            pid.map_or("?".into(), |p| p.to_string())
        ));
        let readers = [
            child
                .stdout
                .take()
                .map(|s| tokio::spawn(forward(spec.name, s, out.clone()))),
            child
                .stderr
                .take()
                .map(|s| tokio::spawn(forward(spec.name, s, out.clone()))),
        ];

        tokio::select! {
            status = child.wait() => {
                out(format!("[{}] exited: {}", spec.name, status.map_or_else(|e| e.to_string(), |s| s.to_string())));
            }
            _ = shutdown.changed() => {
                stop(&mut child, pid, options.grace).await;
                out(format!("[{}] stopped", spec.name));
                return;
            }
        }
        for reader in readers.into_iter().flatten() {
            let _ = tokio::time::timeout(Duration::from_secs(1), reader).await;
        }

        if started.elapsed() >= options.healthy_after {
            backoff = options.backoff;
        }
        out(format!("[{}] restarting in {:.1}s", spec.name, backoff.as_secs_f32()));
        if wait_or_shutdown(backoff, &mut shutdown).await {
            return;
        }
        backoff = (backoff * 2).min(options.max_backoff);
    }
}

/// Sleeps for `delay`. Returns `true` when shutdown arrived first.
async fn wait_or_shutdown(delay: Duration, shutdown: &mut watch::Receiver<bool>) -> bool {
    tokio::select! {
        _ = tokio::time::sleep(delay) => false,
        _ = shutdown.changed() => true,
    }
}

async fn forward(name: &'static str, stream: impl AsyncRead + Unpin, out: Sink) {
    let mut lines = BufReader::new(stream).lines();
    while let Ok(Some(line)) = lines.next_line().await {
        out(format!("[{name}] {line}"));
    }
}

async fn stop(child: &mut tokio::process::Child, pid: Option<u32>, grace: Duration) {
    if let Some(pid) = pid {
        // The child leads its own process group, so this also reaches anything it started.
        let _ = Command::new("kill")
            .args(["-TERM", "--", &format!("-{pid}")])
            .status()
            .await;
    }
    if tokio::time::timeout(grace, child.wait()).await.is_err() {
        let _ = child.kill().await;
    }
}

/// Port of a URL such as `http://localhost:8000/x`, falling back to the scheme's default.
pub fn port_of(url: &str) -> Option<u16> {
    let (scheme, rest) = url.split_once("://")?;
    let authority = rest.split('/').next()?;
    match authority.rsplit_once(':') {
        Some((_, port)) => port.parse().ok(),
        None => Some(if scheme == "https" { 443 } else { 80 }),
    }
}

/// Waits until something accepts connections on `127.0.0.1:port`. Returns `false` on timeout.
pub async fn wait_for_port(port: u16, timeout: Duration) -> bool {
    let deadline = tokio::time::Instant::now() + timeout;
    while tokio::time::Instant::now() < deadline {
        if tokio::net::TcpStream::connect(("127.0.0.1", port)).await.is_ok() {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    false
}

/// The command that opens `url` in the system's default browser.
pub fn browser_command(url: &str) -> (&'static str, Vec<String>) {
    if cfg!(target_os = "macos") {
        ("open", vec![url.to_string()])
    } else if cfg!(target_os = "windows") {
        ("cmd", vec!["/c".into(), "start".into(), String::new(), url.to_string()])
    } else {
        ("xdg-open", vec![url.to_string()])
    }
}

pub fn open_browser(url: &str) -> std::io::Result<()> {
    let (program, args) = browser_command(url);
    std::process::Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
}
