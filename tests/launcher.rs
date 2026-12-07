use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use app::launcher::{Options, Sink, Spec, plan, run};
use tokio::sync::watch;

fn sh(name: &'static str, script: &str) -> Spec {
    Spec {
        name,
        program: PathBuf::from("/bin/sh"),
        args: vec!["-c".into(), script.into()],
    }
}

fn fast() -> Options {
    Options {
        backoff: Duration::from_millis(50),
        max_backoff: Duration::from_millis(200),
        healthy_after: Duration::from_secs(60),
        grace: Duration::from_secs(5),
    }
}

fn sink() -> (Sink, Arc<Mutex<Vec<String>>>) {
    let lines = Arc::new(Mutex::new(Vec::new()));
    let copy = lines.clone();
    (Arc::new(move |line| copy.lock().unwrap().push(line)), lines)
}

async fn until(lines: &Arc<Mutex<Vec<String>>>, wanted: impl Fn(&[String]) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !wanted(&lines.lock().unwrap()) {
        assert!(Instant::now() < deadline, "timed out; saw {:?}", lines.lock().unwrap());
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

fn count(lines: &[String], text: &str) -> usize {
    lines.iter().filter(|l| l.contains(text)).count()
}

#[test]
fn the_plan_runs_this_executable_once_per_part() {
    let specs = plan(Path::new("/opt/jar"), true, true, true);

    let summary: Vec<_> = specs.iter().map(|s| (s.name, s.args.join(" "))).collect();
    assert_eq!(
        summary,
        [
            ("web", String::new()),
            ("schedule", "schedule:work".into()),
            ("agents", "agents:supervise".into())
        ]
    );
    assert!(specs.iter().all(|s| s.program == Path::new("/opt/jar")));
}

#[test]
fn parts_can_be_left_out() {
    let names = |web, schedule, agents| {
        plan(Path::new("/x"), web, schedule, agents)
            .iter()
            .map(|s| s.name)
            .collect::<Vec<_>>()
    };

    assert_eq!(names(false, true, true), ["schedule", "agents"]);
    assert_eq!(names(true, false, false), ["web"]);
    assert!(names(false, false, false).is_empty());
}

#[tokio::test]
async fn output_is_prefixed_with_the_part_name_and_shutdown_stops_the_children() {
    let (out, lines) = sink();
    let (stop, shutdown) = watch::channel(false);
    let launcher = tokio::spawn(run(
        vec![
            sh("web", "echo hello; echo oops >&2; sleep 30"),
            sh("agents", "echo ready; sleep 30"),
        ],
        fast(),
        out,
        shutdown,
    ));

    until(&lines, |l| {
        count(l, "[web] hello") == 1 && count(l, "[web] oops") == 1 && count(l, "[agents] ready") == 1
    })
    .await;
    let began = Instant::now();
    stop.send(true).unwrap();
    launcher.await.unwrap();

    assert!(began.elapsed() < Duration::from_secs(5), "children were not stopped");
    let lines = lines.lock().unwrap();
    assert_eq!(count(&lines, "[web] stopped"), 1);
    assert_eq!(count(&lines, "[agents] stopped"), 1);
}

#[tokio::test]
async fn a_crashed_part_is_restarted_without_touching_the_others() {
    let (out, lines) = sink();
    let (stop, shutdown) = watch::channel(false);
    let launcher = tokio::spawn(run(
        vec![sh("flaky", "echo up; exit 3"), sh("steady", "echo steady; sleep 30")],
        fast(),
        out,
        shutdown,
    ));

    until(&lines, |l| count(l, "[flaky] up") >= 3).await;
    stop.send(true).unwrap();
    launcher.await.unwrap();

    let lines = lines.lock().unwrap();
    assert!(count(&lines, "[flaky] exited: exit status: 3") >= 2);
    assert_eq!(count(&lines, "[steady] steady"), 1, "the healthy part must not restart");
    assert_eq!(count(&lines, "[steady] started"), 1);
}

#[tokio::test]
async fn a_part_that_cannot_start_is_retried_and_reported() {
    let (out, lines) = sink();
    let (stop, shutdown) = watch::channel(false);
    let missing = Spec {
        name: "ghost",
        program: PathBuf::from("/no/such/program"),
        args: vec![],
    };
    let launcher = tokio::spawn(run(vec![missing], fast(), out, shutdown));

    until(&lines, |l| count(l, "[ghost] cannot start /no/such/program") >= 2).await;
    stop.send(true).unwrap();
    launcher.await.unwrap();
}

#[tokio::test]
async fn shutdown_reaches_processes_the_child_started() {
    let (out, lines) = sink();
    let (stop, shutdown) = watch::channel(false);
    let marker = std::env::temp_dir().join(format!("jar-launcher-{}", std::process::id()));
    let _ = std::fs::remove_file(&marker);
    let script = format!("(sleep 1; touch {}) & echo spawned; wait", marker.display());
    let launcher = tokio::spawn(run(vec![sh("tree", &script)], fast(), out, shutdown));

    until(&lines, |l| count(l, "[tree] spawned") == 1).await;
    stop.send(true).unwrap();
    launcher.await.unwrap();
    tokio::time::sleep(Duration::from_millis(1500)).await;

    assert!(!marker.exists(), "the grandchild survived shutdown");
}

#[test]
fn the_port_comes_from_the_url() {
    use app::launcher::port_of;
    assert_eq!(port_of("http://localhost:8000"), Some(8000));
    assert_eq!(port_of("http://localhost:9123/inbox"), Some(9123));
    assert_eq!(port_of("https://example.com/x"), Some(443));
    assert_eq!(port_of("http://example.com"), Some(80));
    assert_eq!(port_of("not a url"), None);
}

#[tokio::test]
async fn waiting_for_a_port_ends_when_something_listens() {
    use app::launcher::wait_for_port;
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    assert!(wait_for_port(port, Duration::from_secs(2)).await);
    drop(listener);
}

#[tokio::test]
async fn waiting_for_a_port_gives_up_after_the_timeout() {
    use app::launcher::wait_for_port;
    // Port 1 is privileged and unused: nothing accepts connections there.
    assert!(!wait_for_port(1, Duration::from_millis(400)).await);
}

#[test]
fn the_browser_command_opens_the_url() {
    let (program, args) = app::launcher::browser_command("http://localhost:8000");

    assert_eq!(args.last().map(String::as_str), Some("http://localhost:8000"));
    assert!(["xdg-open", "open", "cmd"].contains(&program));
}

#[test]
fn the_ui_url_follows_app_url_then_the_server_port() {
    use app::config::services::Agents;
    let agents = |app_url: Option<&str>, port, public: Option<&str>| Agents {
        claude_bin: None,
        glab_bin: None,
        workspace_root: None,
        repos_root: None,
        pymiddleware_dir: None,
        public_url: public.map(String::from),
        app_url: app_url.map(String::from),
        server_port: port,
        permission_timeout_secs: None,
        skill_files: None,
        claude_skills_dir: None,
        editor_bin: None,
    };

    assert_eq!(agents(None, None, None).ui_url(), "http://localhost:8000");
    assert_eq!(agents(None, Some(9123), None).ui_url(), "http://localhost:9123");
    assert_eq!(
        agents(Some("http://jar.local:81"), Some(9123), None).ui_url(),
        "http://jar.local:81"
    );
    assert_eq!(agents(None, Some(9123), None).public(), "http://localhost:9123");
    assert_eq!(agents(None, None, Some("http://x:1")).public(), "http://x:1");
}
