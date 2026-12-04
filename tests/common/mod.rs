#![allow(dead_code)]
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

use app::agents::Context;
use app::config::services::{Agents, Jira};
use app::models::{AgentRun, RunState};
use laravel::testing::prelude::*;

pub fn dir(mode: &str) -> PathBuf {
    std::env::temp_dir().join(format!("jar-test-{mode}-{}", std::process::id()))
}

fn script(mode: &str) -> String {
    let slow = if mode.contains("slow") { "sleep 30" } else { "" };
    let commit = if mode.contains("commit") {
        "git -c user.email=t@example.com -c user.name=T commit -q --allow-empty -m work"
    } else {
        ""
    };
    let fail = if mode.contains("fail") {
        "echo boom >&2; exit 1"
    } else {
        ""
    };
    format!(
        r##"#!/bin/bash
cat > "$(dirname "$0")/last-prompt.txt"
args="$*"
if [[ "$args" == *"stream-json"* ]]; then
  printf '%s' "$args" > "$(dirname "$0")/last-args.txt"
  sid=$(echo "$args" | grep -o -E -- '--(session-id|resume) [^ ]+' | awk '{{print $2}}')
  echo "{{\"type\":\"system\",\"subtype\":\"init\",\"session_id\":\"$sid\"}}"
  if [[ "$args" == *"--resume"* ]]; then
    echo "{{\"type\":\"result\",\"subtype\":\"success\",\"is_error\":false,\"result\":\"resumed\",\"total_cost_usd\":0.01,\"usage\":{{\"input_tokens\":1,\"output_tokens\":1}}}}"
    exit 0
  fi
  {fail}
  echo "{{\"type\":\"assistant\",\"message\":{{\"content\":[{{\"type\":\"tool_use\",\"name\":\"TodoWrite\",\"input\":{{\"todos\":[{{\"content\":\"Write code\",\"status\":\"completed\"}},{{\"content\":\"Run tests\",\"status\":\"in_progress\"}}]}}}}]}}}}"
  {commit}
  {slow}
  echo "{{\"type\":\"result\",\"subtype\":\"success\",\"is_error\":false,\"result\":\"done\",\"total_cost_usd\":0.25,\"usage\":{{\"input_tokens\":100,\"output_tokens\":50}}}}"
else
  echo '{{"type":"result","subtype":"success","is_error":false,"result":"```json\n{{\"repo\":\"demo\",\"kind\":\"implement\",\"app\":null,\"plan\":\"Do it\"}}\n```"}}'
fi
"##
    )
}

/// Builds an app wired to a fake `claude` script and a throwaway git repo called `demo`.
/// `name` keeps each test's directory apart; `mode` picks the fake agent's behaviour (`ok`, `commit`, `slow`, `fail`).
pub fn agent_app(name: &str, mode: &str) -> Application {
    let root = dir(name);
    let _ = std::fs::remove_dir_all(&root);
    let repos = root.join("repos");
    let repo = repos.join("demo");
    std::fs::create_dir_all(&repo).unwrap();
    let git = |args: &[&str]| {
        let ok = Command::new("git")
            .args(["-c", "user.email=t@example.com", "-c", "user.name=T"])
            .args(args)
            .current_dir(&repo)
            .status()
            .unwrap();
        assert!(ok.success());
    };
    git(&["init", "-q"]);
    std::fs::write(repo.join("README.md"), "demo").unwrap();
    git(&["add", "."]);
    git(&["commit", "-q", "-m", "init"]);

    // A bare remote, so branches can exist on "origin". Its push URL looks like the real GitLab so the project can be derived.
    let bare = root.join("origin.git");
    assert!(
        Command::new("git")
            .args(["init", "-q", "--bare", bare.to_str().unwrap()])
            .status()
            .unwrap()
            .success()
    );
    git(&["remote", "add", "origin", bare.to_str().unwrap()]);
    git(&["push", "-q", "origin", "HEAD:refs/heads/main"]);
    git(&[
        "remote",
        "set-url",
        "--push",
        "origin",
        "ssh://git@gitlab.test:2244/acme/apps/demo.git",
    ]);

    // A fake `glab`: serves merge_requests.json / discussions.json from the test directory (default: empty).
    let glab = root.join("glab");
    std::fs::write(
        &glab,
        r#"#!/bin/sh
dir="$(dirname "$0")"
case "$4" in
  *discussions*) cat "$dir/discussions.json" 2>/dev/null || echo '[]' ;;
  *merge_requests/[0-9]*) cat "$dir/mr.json" 2>/dev/null || echo '{}' ;;
  *merge_requests*) cat "$dir/merge_requests.json" 2>/dev/null || echo '[]' ;;
  *) echo '[]' ;;
esac
"#,
    )
    .unwrap();
    Command::new("chmod")
        .args(["+x", glab.to_str().unwrap()])
        .status()
        .unwrap();

    let bin = root.join("claude");
    std::fs::write(&bin, script(mode)).unwrap();
    Command::new("chmod")
        .args(["+x", bin.to_str().unwrap()])
        .status()
        .unwrap();

    // Style guides for the agents: one with front matter, one without, and one that does not exist.
    let guides = root.join("guides");
    std::fs::create_dir_all(&guides).unwrap();
    std::fs::write(
        guides.join("caveman.md"),
        "---\nname: caveman\n---\nRespond terse like caveman. UNIQUE-CAVEMAN-RULE",
    )
    .unwrap();
    std::fs::write(guides.join("writing.md"), "Write short sentences. UNIQUE-WRITING-RULE").unwrap();
    let skill_files = format!(
        "{},{},{}",
        guides.join("caveman.md").display(),
        guides.join("writing.md").display(),
        guides.join("missing.md").display()
    );

    // A fake editor that records what it was asked to open.
    let editor = root.join("editor");
    std::fs::write(
        &editor,
        "#!/bin/bash\necho \"$@\" > \"$(dirname \"$0\")/editor-args.txt\"\n",
    )
    .unwrap();
    Command::new("chmod")
        .args(["+x", editor.to_str().unwrap()])
        .status()
        .unwrap();

    app::testing::configure()
        .with_env("JAR_EDITOR_BIN", editor.to_str().unwrap())
        .with_env("JAR_SKILL_FILES", &skill_files)
        .with_env("CLAUDE_BIN", bin.to_str().unwrap())
        .with_env("JAR_GLAB_BIN", glab.to_str().unwrap())
        .with_env("JAR_REPOS_ROOT", repos.to_str().unwrap())
        .with_env("JAR_WORKSPACE_ROOT", root.join("ws").to_str().unwrap())
        .with_env("JAR_PERMISSION_TIMEOUT_SECS", "2")
        .with_env("JIRA_BASE_URL", "https://example.atlassian.net")
        .with_env("JIRA_EMAIL", "dev@example.com")
        .with_env("JIRA_API_TOKEN", "secret")
        .create()
}

pub fn context(app: &Application) -> Context {
    Context::new(
        app.config().section::<Agents>().clone(),
        app.config().section::<Jira>().clone(),
    )
}

pub async fn wait_for(run_id: i64, state: RunState) -> AgentRun {
    for _ in 0..200 {
        let run = AgentRun::find_or_fail(run_id).await.unwrap();
        if run.state == state {
            return run;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let run = AgentRun::find_or_fail(run_id).await.unwrap();
    panic!(
        "run {run_id} stayed in {:?} (error: {:?}), wanted {state:?}",
        run.state, run.error
    );
}

pub fn jira_transitions() -> serde_json::Value {
    serde_json::json!({ "transitions": [
        { "id": "31", "name": "Start", "to": { "name": "In Arbeit" } },
        { "id": "41", "name": "Finish", "to": { "name": "Review" } },
    ]})
}

/// Puts a branch with one commit on the test remote, as a colleague would have.
pub fn push_remote_branch(name: &str, branch: &str, file: &str) {
    let root = dir(name);
    let repo = root.join("repos/demo");
    let bare = root.join("origin.git");
    let git = |args: &[&str]| {
        let ok = Command::new("git")
            .args(["-c", "user.email=c@example.com", "-c", "user.name=C"])
            .args(args)
            .current_dir(&repo)
            .status()
            .unwrap();
        assert!(ok.success(), "git {args:?}");
    };
    git(&["checkout", "-q", "-b", branch]);
    std::fs::write(repo.join(file), "work in progress").unwrap();
    git(&["add", "."]);
    git(&["commit", "-q", "-m", "colleague work"]);
    git(&[
        "push",
        "-q",
        bare.to_str().unwrap(),
        &format!("{branch}:refs/heads/{branch}"),
    ]);
    git(&["checkout", "-q", "-"]);
    git(&["branch", "-q", "-D", branch]);
}

pub fn write(name: &str, file: &str, content: &serde_json::Value) {
    std::fs::write(dir(name).join(file), content.to_string()).unwrap();
}
