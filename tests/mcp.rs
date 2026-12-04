use app::models::{AgentRun, InputKind, InputRequest, RunState, RunTask};
use laravel::model::update;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

fn short_timeout() -> Application {
    app::testing::configure()
        .with_env("JAR_PERMISSION_TIMEOUT_SECS", "3")
        .create()
}

async fn run_with_token() -> laravel::Result<AgentRun> {
    let run = AgentRun::factory().create().await?;
    let mut run = AgentRun::find_or_fail(run.id).await?;
    update!(run {
        mcp_token: Some("tok".to_string()),
        state: RunState::Running
    })
    .await?;
    Ok(run)
}

fn rpc(method: &str, params: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params })
}

fn tool(name: &str, arguments: Value) -> Value {
    rpc("tools/call", json!({ "name": name, "arguments": arguments }))
}

#[laravel::test]
async fn an_unknown_token_is_not_found(app: Application) {
    app.post("/api/mcp/runs/nope")
        .json(rpc("ping", json!({})))
        .await
        .assert_not_found();
}

#[laravel::test]
async fn initialize_and_list_tools(app: Application) -> laravel::Result<()> {
    run_with_token().await?;

    app.post("/api/mcp/runs/tok")
        .json(rpc("initialize", json!({ "protocolVersion": "2025-03-26" })))
        .await
        .assert_ok()
        .assert_json_path("result.protocolVersion", "2025-03-26")
        .assert_json_path("result.serverInfo.name", "leucobryum");
    app.post("/api/mcp/runs/tok")
        .json(rpc("tools/list", json!({})))
        .await
        .assert_ok()
        .assert_json_count_at("result.tools", 4);
    Ok(())
}

#[laravel::test]
async fn notifications_are_accepted_without_a_body(app: Application) -> laravel::Result<()> {
    run_with_token().await?;

    app.post("/api/mcp/runs/tok")
        .json(json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }))
        .await
        .assert_status(202);
    Ok(())
}

#[laravel::test]
async fn ask_user_records_an_open_question(app: Application) -> laravel::Result<()> {
    let run = run_with_token().await?;

    app.post("/api/mcp/runs/tok")
        .json(tool(
            "ask_user",
            json!({ "question": "Which branch?", "options": ["a", "b"] }),
        ))
        .await
        .assert_ok();

    let question = InputRequest::query().first().await?.unwrap();
    assert_eq!((question.run_id, question.kind), (run.id, InputKind::Question));
    assert_eq!(question.question, "Which branch?");
    assert!(question.answer.is_none());
    Ok(())
}

#[laravel::test]
async fn report_progress_replaces_the_task_list(app: Application) -> laravel::Result<()> {
    let run = run_with_token().await?;

    app.post("/api/mcp/runs/tok")
        .json(tool(
            "report_progress",
            json!({ "summary": "going", "tasks": [{ "title": "One", "status": "done" }, { "title": "Two" }] }),
        ))
        .await
        .assert_ok();

    let tasks = RunTask::query()
        .filter(RunTask::run_id.eq(run.id))
        .order_by(RunTask::position)
        .get()
        .await?;
    assert_eq!(tasks.len(), 2);
    assert_eq!(tasks[0].title, "One");
    Ok(())
}

#[laravel::test]
async fn submit_result_is_stored_on_the_run(app: Application) -> laravel::Result<()> {
    let run = run_with_token().await?;

    app.post("/api/mcp/runs/tok")
        .json(tool(
            "submit_result",
            json!({ "kind": "explore", "summary_md": "s", "findings_md": "f" }),
        ))
        .await
        .assert_ok();

    let run = AgentRun::find_or_fail(run.id).await?;
    assert_eq!(run.result.unwrap()["findings_md"], "f");
    Ok(())
}

#[laravel::test(app = short_timeout)]
async fn a_permission_prompt_denies_when_nobody_answers(app: Application) -> laravel::Result<()> {
    let run = run_with_token().await?;

    let response = app
        .post("/api/mcp/runs/tok")
        .json(tool(
            "approve",
            json!({ "tool_name": "Bash", "input": { "command": "ls" } }),
        ))
        .await;

    let text = response.json()["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(text.contains("\"deny\""), "{text}");
    assert_eq!(AgentRun::find_or_fail(run.id).await?.state, RunState::Running);
    Ok(())
}

#[laravel::test(app = short_timeout)]
async fn a_permission_prompt_allows_once_the_user_says_so(app: Application) -> laravel::Result<()> {
    let run = run_with_token().await?;
    let answerer = laravel::task::spawn(async move {
        loop {
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
            if let Some(mut request) = InputRequest::query().first().await.unwrap() {
                assert_eq!(request.kind, InputKind::Permission);
                assert_eq!(
                    AgentRun::find_or_fail(run.id).await.unwrap().state,
                    RunState::WaitingInput
                );
                update!(request {
                    answer: Some("allow".to_string()),
                    answered_at: Some(laravel::now())
                })
                .await
                .unwrap();
                break;
            }
        }
    });

    let response = app
        .post("/api/mcp/runs/tok")
        .json(tool(
            "approve",
            json!({ "tool_name": "Bash", "input": { "command": "ls" } }),
        ))
        .await;
    answerer.await.unwrap();

    let text = response.json()["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .to_string();
    let verdict: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(verdict["behavior"], "allow");
    assert_eq!(verdict["updatedInput"]["command"], "ls");
    assert_eq!(AgentRun::find_or_fail(run.id).await?.state, RunState::Running);
    Ok(())
}

#[laravel::test]
async fn two_permission_prompts_at_once_leave_the_run_waiting_until_both_are_answered(
    app: Application,
) -> laravel::Result<()> {
    let run = run_with_token().await?;
    let call = |command: &'static str| {
        let app = app.clone();
        laravel::task::spawn(async move {
            app.post("/api/mcp/runs/tok")
                .json(tool(
                    "approve",
                    json!({ "tool_name": "Bash", "input": { "command": command } }),
                ))
                .await
                .json()["result"]["content"][0]["text"]
                .as_str()
                .unwrap()
                .to_string()
        })
    };
    let first = call("ls");
    let second = call("pwd");

    let answer = |index: usize, value: &'static str| async move {
        let mut open = InputRequest::query().get().await.unwrap();
        open.retain(|i| i.answer.is_none());
        let mut request = open.remove(index);
        update!(request {
            answer: Some(value.to_string()),
            answered_at: Some(laravel::now())
        })
        .await
        .unwrap();
    };
    // Wait until both requests exist.
    for _ in 0..50 {
        if InputRequest::query().get().await?.len() == 2 {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    answer(0, "allow").await;
    first.await.unwrap();
    assert_eq!(AgentRun::find_or_fail(run.id).await?.state, RunState::WaitingInput);

    answer(0, "allow").await;
    second.await.unwrap();
    assert_eq!(AgentRun::find_or_fail(run.id).await?.state, RunState::Running);
    Ok(())
}

#[laravel::test(app = short_timeout)]
async fn allow_always_covers_the_same_tool_for_the_rest_of_the_run(app: Application) -> laravel::Result<()> {
    let run = run_with_token().await?;
    let mut earlier = InputRequest::factory()
        .create()
        .await?;
    update!(earlier {
        run_id: run.id,
        kind: InputKind::Permission,
        question: "Allow Bash? {\"command\":\"ls\"}".to_string(),
        answer: Some("allow_always".to_string())
    })
    .await?;

    let text = app
        .post("/api/mcp/runs/tok")
        .json(tool(
            "approve",
            json!({ "tool_name": "Bash", "input": { "command": "git status" } }),
        ))
        .await
        .json()["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(text.contains("\"allow\""), "{text}");

    // Another tool still needs an answer.
    let other = app
        .post("/api/mcp/runs/tok")
        .json(tool("approve", json!({ "tool_name": "WebFetch", "input": {} })))
        .await
        .json()["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(other.contains("\"deny\""), "{other}");
    Ok(())
}
