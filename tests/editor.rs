mod common;

use app::http::handlers::runs::{EditorPlan, editor_plan};
use app::models::{AgentRun, RunEvent};
use common::{agent_app, dir};
use laravel::model::update;
use laravel::testing::prelude::*;
use std::process::Command;

#[test]
fn the_editor_opens_where_the_branch_is() {
    use EditorPlan::*;
    assert_eq!(editor_plan(Some("/w"), "/r", "b", "x"), Worktree("/w".into()));
    assert_eq!(editor_plan(None, "/r", "b", "b"), Repository("/r".into()));
    assert_eq!(
        editor_plan(None, "/r", "b", "x"),
        Checkout {
            repo: "/r".into(),
            branch: "b".into()
        }
    );
}

fn editor_app() -> Application {
    agent_app("editor", "ok")
}

fn dirty_app() -> Application {
    agent_app("editor-dirty", "ok")
}

fn git_in(name: &str, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(args)
        .current_dir(dir(name).join("repos").join("demo"))
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn git(args: &[&str]) -> String {
    git_in("editor", args)
}

async fn finished_run(branch: &str) -> laravel::Result<AgentRun> {
    let mut run = AgentRun::factory().create().await?;
    update!(run {
        branch: Some(branch.to_string()),
        triage: Some(serde_json::json!({ "repo": "demo", "kind": "implement" }))
    })
    .await?;
    Ok(run)
}

#[laravel::test(app = editor_app)]
async fn open_in_editor_checks_the_branch_out_and_starts_the_editor(app: Application) -> laravel::Result<()> {
    git(&["branch", "feature/PROJ-1_Done"]);
    let run = finished_run("feature/PROJ-1_Done").await?;

    app.post(format!("/runs/{}/editor", run.id)).await.assert_redirect();

    assert_eq!(git(&["branch", "--show-current"]), "feature/PROJ-1_Done");
    // The fake editor writes its arguments a moment after it starts.
    let args_file = dir("editor").join("editor-args.txt");
    for _ in 0..50 {
        if args_file.exists() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    let opened = std::fs::read_to_string(&args_file).unwrap();
    assert!(opened.trim().ends_with("/repos/demo"), "{opened}");
    Ok(())
}

#[laravel::test(app = dirty_app)]
async fn open_in_editor_does_not_touch_a_repository_with_uncommitted_changes(app: Application) -> laravel::Result<()> {
    git_in("editor-dirty", &["branch", "feature/PROJ-2_Other"]);
    let before = git_in("editor-dirty", &["branch", "--show-current"]);
    std::fs::write(
        dir("editor-dirty").join("repos").join("demo").join("README.md"),
        "changed",
    )
    .unwrap();
    let run = finished_run("feature/PROJ-2_Other").await?;

    app.post(format!("/runs/{}/editor", run.id)).await.assert_redirect();

    assert_eq!(git_in("editor-dirty", &["branch", "--show-current"]), before);
    let note = RunEvent::query().first().await?.unwrap();
    assert_eq!(note.kind, "runner.error");
    assert!(note.payload["text"].as_str().unwrap().contains("uncommitted changes"));
    Ok(())
}
