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
    let slow = if mode == "slow" { "sleep 30" } else { "" };
    let fail = if mode == "fail" { "echo boom >&2; exit 1" } else { "" };
    format!(
        r##"#!/bin/bash
cat > "$(dirname "$0")/last-prompt.txt"
args="$*"
if [[ "$args" == *"stream-json"* ]]; then
  sid=$(echo "$args" | grep -o -E -- '--(session-id|resume) [^ ]+' | awk '{{print $2}}')
  echo "{{\"type\":\"system\",\"subtype\":\"init\",\"session_id\":\"$sid\"}}"
  if [[ "$args" == *"--resume"* ]]; then
    echo "{{\"type\":\"result\",\"subtype\":\"success\",\"is_error\":false,\"result\":\"resumed\",\"total_cost_usd\":0.01,\"usage\":{{\"input_tokens\":1,\"output_tokens\":1}}}}"
    exit 0
  fi
  {fail}
  echo "{{\"type\":\"assistant\",\"message\":{{\"content\":[{{\"type\":\"tool_use\",\"name\":\"TodoWrite\",\"input\":{{\"todos\":[{{\"content\":\"Write code\",\"status\":\"completed\"}},{{\"content\":\"Run tests\",\"status\":\"in_progress\"}}]}}}}]}}}}"
  {slow}
  echo "{{\"type\":\"result\",\"subtype\":\"success\",\"is_error\":false,\"result\":\"done\",\"total_cost_usd\":0.25,\"usage\":{{\"input_tokens\":100,\"output_tokens\":50}}}}"
else
  echo '{{"type":"result","subtype":"success","is_error":false,"result":"```json\n{{\"repo\":\"demo\",\"kind\":\"implement\",\"app\":null,\"plan\":\"Do it\"}}\n```"}}'
fi
"##
    )
}

/// Builds an app wired to a fake `claude` script and a throwaway git repo called `demo`.
/// `name` keeps each test's directory apart; `mode` picks the fake agent's behaviour (`ok`, `slow`, `fail`).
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

    let bin = root.join("claude");
    std::fs::write(&bin, script(mode)).unwrap();
    Command::new("chmod")
        .args(["+x", bin.to_str().unwrap()])
        .status()
        .unwrap();

    app::testing::configure()
        .with_env("CLAUDE_BIN", bin.to_str().unwrap())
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
