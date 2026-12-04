use app::runtime_log::{append, rotate, strip_ansi, tail};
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
        [("web", "listening"), ("agents", "run 3 started"), ("", "no source here")]
    );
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

#[laravel::test]
async fn the_log_page_renders(app: Application) {
    app.get("/logs")
        .await
        .assert_inertia()
        .component("Logs")
        .has_count("sources", 0);
}
