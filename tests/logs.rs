use app::runtime_log::{Entry, append, rank, rotate, strip_ansi, tail};
use laravel::testing::prelude::*;

fn temp(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("jar-log-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.join("runtime.log")
}

#[test]
fn lines_keep_their_source_and_order() {
    let path = temp("order");
    append(&path, "[web] listening");
    append(&path, "[agents] run 3 started");
    append(&path, "no source here");

    let entries = tail(&path, 10);
    let seen: Vec<_> = entries.iter().map(|e| (e.source.as_str(), e.text.as_str())).collect();
    assert_eq!(
        seen,
        [
            ("web", "listening"),
            ("agents", "run 3 started"),
            ("", "no source here")
        ]
    );
    assert!(entries.iter().all(|e| e.level == "info"));
    assert!(entries[0].ts > 0);
}

#[test]
fn tail_returns_only_the_newest_lines() {
    let path = temp("tail");
    for i in 0..10 {
        append(&path, &format!("[web] line {i}"));
    }
    let entries = tail(&path, 3);
    assert_eq!(entries.len(), 3);
    assert_eq!(entries[0].text, "line 7");
    assert_eq!(entries[2].text, "line 9");
}

#[test]
fn a_missing_file_is_an_empty_log() {
    assert!(tail(&temp("missing"), 10).is_empty());
}

#[test]
fn rotate_keeps_the_previous_log() {
    let path = temp("rotate");
    append(&path, "[web] old");
    rotate(&path);
    assert!(tail(&path, 10).is_empty());
    let old = std::fs::read_to_string(format!("{}.1", path.display())).unwrap();
    assert!(old.contains("old"));
}

#[test]
fn colour_codes_are_removed() {
    assert_eq!(strip_ansi("\u{1b}[32mINFO\u{1b}[0m ready"), "INFO ready");
}

#[test]
fn json_log_entries_give_level_target_and_fields() {
    let line = r#"[agents] {"time":"2026-12-04T10:00:00Z","level":"warning","message":"Run is silent","target":"app::agents::supervisor","fields":{"run":3,"minutes":5}}"#;
    let entry = Entry::from_line(line);
    assert_eq!(entry.source, "agents");
    assert_eq!(entry.level, "warn");
    assert_eq!(entry.target, "app::agents::supervisor");
    assert!(entry.text.starts_with("Run is silent"));
    assert!(entry.text.contains("run=3") && entry.text.contains("minutes=5"));
    assert_eq!(entry.display(), format!("[agents] WARN  {}", entry.text));
}

#[test]
fn plain_lines_get_a_level_from_their_text() {
    let level = |line: &str| Entry::from_line(line).level;
    assert_eq!(level("[web] GET     200  /runs/3  27.8ms"), "debug");
    assert_eq!(level("[web] GET     404  /nope  1.0ms"), "warn");
    assert_eq!(level("[web] POST    500  /runs  3.0ms"), "error");
    assert_eq!(level("[web] GET     499  /build/app.js  1.0ms"), "debug");
    assert_eq!(level("[agents] exited: exit status: 1"), "warn");
    assert_eq!(level("[web] cannot start /x: not found"), "error");
    assert_eq!(level("[web] Server running at `http://127.0.0.1:8000`."), "info");
    assert_eq!(level("[schedule] poll-jira  446.1ms"), "info");
}

#[test]
fn request_entries_take_their_level_from_the_status() {
    let level = |status: u16| {
        Entry::from_line(&format!(
            r#"[web] {{"level":"info","message":"GET / {status}","target":"laravel::request","fields":{{"status":{status}}}}}"#
        ))
        .level
    };
    assert_eq!(
        (level(200), level(404), level(499), level(500)),
        ("debug".into(), "warn".into(), "debug".into(), "error".into())
    );
    assert_eq!(Entry::from_line("[schedule] detect-stalls  35.0ms").level, "debug");
}

#[test]
fn levels_are_ordered() {
    assert!(rank("debug") < rank("info") && rank("info") < rank("warn") && rank("warn") < rank("error"));
    assert_eq!(rank("nonsense"), rank("info"));
}

#[laravel::test]
async fn the_log_page_filters_by_level_source_and_text(app: Application) {
    let path = temp("page");
    // Only this test reads the default path.
    unsafe { std::env::set_var("JAR_LOG_FILE", &path) };
    app.get("/logs")
        .await
        .assert_inertia()
        .component("Logs")
        .has_count("lines", 0);

    append(&path, "[web] GET     200  /  1.0ms");
    append(&path, "[agents] started");
    append(
        &path,
        r#"[agents] {"level":"error","message":"Run failed","target":"app::agents","fields":{"run":3}}"#,
    );
    append(
        &path,
        r#"[schedule] {"level":"debug","message":"Polling Jira","target":"app::jira"}"#,
    );

    // The default level is info: the debug lines stay out.
    app.get("/logs")
        .await
        .assert_inertia()
        .has_count("lines", 2)
        .equals("filters.level", "info")
        .equals("counts.debug", 2)
        .equals("counts.error", 1)
        .has_count("sources", 3);
    app.get("/logs?level=debug")
        .await
        .assert_inertia()
        .has_count("lines", 4);
    app.get("/logs?level=error")
        .await
        .assert_inertia()
        .has_count("lines", 1);
    app.get("/logs?level=debug&source=agents")
        .await
        .assert_inertia()
        .has_count("lines", 2);
    app.get("/logs?level=debug&q=polling")
        .await
        .assert_inertia()
        .has_count("lines", 1);
    app.get("/logs?level=bogus")
        .await
        .assert_inertia()
        .equals("filters.level", "info");

    // The toast poll: a first call only sets the cursor, later calls return errors newer than it.
    let first = app.get("/api/log-errors").await.json();
    assert_eq!(first["errors"].as_array().unwrap().len(), 0);
    let cursor = first["cursor"].as_u64().unwrap();
    assert!(cursor > 0);
    let none = app.get(format!("/api/log-errors?since={cursor}")).await.json();
    assert_eq!(none["errors"].as_array().unwrap().len(), 0);
    tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    append(&path, "[web] ERROR cannot start");
    let next = app.get(format!("/api/log-errors?since={cursor}")).await.json();
    assert_eq!(next["errors"].as_array().unwrap().len(), 1);
    assert_eq!(next["errors"][0]["text"], "ERROR cannot start");
}
