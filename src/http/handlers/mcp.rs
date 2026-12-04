use std::time::Duration;

use laravel::config::Section;
use laravel::model::{create, update};
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::agents::stream;
use crate::config::services::Agents;
use crate::models::{AgentRun, InputKind, InputRequest, RunState, TaskStatus};

/// Minimal MCP server over streamable HTTP (JSON responses only). One URL per run; the token is the credential.
pub async fn handle(
    Params(token): Params<String>,
    agents: Section<Agents>,
    request: Request,
) -> laravel::Result<Response> {
    let Some(run) = AgentRun::query().filter(AgentRun::mcp_token.eq(&token)).first().await? else {
        return Err(laravel::abort(404));
    };
    let body: Value = request.json()?;
    let id = body["id"].clone();
    if id.is_null() {
        return Ok((StatusCode::ACCEPTED, "").into_response());
    }

    let result = match body["method"].as_str().unwrap_or_default() {
        "initialize" => json!({
            "protocolVersion": body["params"]["protocolVersion"].as_str().unwrap_or("2025-03-26"),
            "capabilities": { "tools": {} },
            "serverInfo": { "name": "leucobryum", "version": "0.1.0" },
        }),
        "ping" => json!({}),
        "tools/list" => json!({ "tools": tools() }),
        "tools/call" => {
            let name = body["params"]["name"].as_str().unwrap_or_default();
            let args = &body["params"]["arguments"];
            match call(&run, &agents, name, args).await {
                Ok(text) => json!({ "content": [{ "type": "text", "text": text }] }),
                Err(e) => json!({ "content": [{ "type": "text", "text": e.to_string() }], "isError": true }),
            }
        }
        other => {
            let error = json!({ "code": -32601, "message": format!("unknown method {other}") });
            return Ok(Json(json!({ "jsonrpc": "2.0", "id": id, "error": error })).into_response());
        }
    };
    Ok(Json(json!({ "jsonrpc": "2.0", "id": id, "result": result })).into_response())
}

fn tools() -> Value {
    json!([
        {
            "name": "report_progress",
            "description": "Report short progress to the user. Optionally replace the task list.",
            "inputSchema": { "type": "object", "properties": {
                "summary": { "type": "string" },
                "tasks": { "type": "array", "items": { "type": "object", "properties": {
                    "title": { "type": "string" },
                    "status": { "type": "string", "enum": ["pending", "in_progress", "done"] } }, "required": ["title"] } } },
                "required": ["summary"] }
        },
        {
            "name": "ask_user",
            "description": "Ask the human a question, in English. Use it when you are blocked, when requirements are unclear, when the ticket seems already done, or when you must choose between options. Never hand the ticket back instead. After calling this, end your turn immediately; you are resumed with the answer.",
            "inputSchema": { "type": "object", "properties": {
                "question": { "type": "string" }, "options": { "type": "array", "items": { "type": "string" } } },
                "required": ["question"] }
        },
        {
            "name": "submit_result",
            "description": "Submit the final result, in English, only when you did what the ticket asks. If you are unsure, call ask_user instead.",
            "inputSchema": { "type": "object", "properties": {
                "kind": { "type": "string", "enum": ["explore", "implement"] },
                "summary_md": { "type": "string" },
                "findings_md": { "type": "string", "description": "Findings to document in the ticket (explore tickets)" } },
                "required": ["kind", "summary_md"] }
        },
        {
            "name": "approve",
            "description": "Permission prompt: asks the human whether a tool call may run.",
            "inputSchema": { "type": "object", "properties": {
                "tool_name": { "type": "string" }, "input": { "type": "object" }, "tool_use_id": { "type": "string" } },
                "required": ["tool_name", "input"] }
        }
    ])
}

async fn call(run: &AgentRun, agents: &Agents, name: &str, args: &Value) -> laravel::Result<String> {
    tracing::debug!(run = run.id, tool = name, "Agent called a runner tool");
    match name {
        "report_progress" => {
            if let Some(tasks) = args["tasks"].as_array() {
                let items = tasks
                    .iter()
                    .filter_map(|t| {
                        let status = match t["status"].as_str() {
                            Some("done") => TaskStatus::Done,
                            Some("in_progress") => TaskStatus::InProgress,
                            _ => TaskStatus::Pending,
                        };
                        Some((t["title"].as_str()?.to_string(), status))
                    })
                    .collect();
                stream::replace_tasks(run.id, items).await?;
            }
            stream::note(run, "progress", args["summary"].as_str().unwrap_or_default()).await?;
            Ok("ok".into())
        }
        "ask_user" => {
            let question = args["question"].as_str().unwrap_or_default().to_string();
            tracing::info!(run = run.id, "Agent asks the user a question");
            let options = args.get("options").filter(|o| o.is_array()).cloned();
            create!(InputRequest {
                run_id: run.id,
                kind: InputKind::Question,
                question,
                options
            })
            .await?;
            Ok("Question recorded. End your turn now; you will be resumed with the answer.".into())
        }
        "submit_result" => {
            let mut run = AgentRun::find_or_fail(run.id).await?;
            update!(run {
                result: Some(args.clone())
            })
            .await?;
            stream::note(&run, "result", args["summary_md"].as_str().unwrap_or_default()).await?;
            Ok("Result recorded. You may stop now.".into())
        }
        "approve" => approve(run, agents, args).await,
        other => Err(laravel::Error::msg(format!("unknown tool {other}"))),
    }
}

/// The answer that allows a tool for the rest of the run, not only this call.
pub const ALLOW_ALWAYS: &str = "allow_always";

/// Permission prompt tool: blocks until the user answers in the UI or the timeout passes.
async fn approve(run: &AgentRun, agents: &Agents, args: &Value) -> laravel::Result<String> {
    let tool = args["tool_name"].as_str().unwrap_or("tool");
    let input = args["input"].clone();
    let prefix = format!("Allow {tool}? ");
    let question = format!("{prefix}{}", serde_json::to_string(&input).unwrap_or_default());
    let options = Some(json!(["allow", ALLOW_ALWAYS, "deny"]));
    let request = create!(InputRequest {
        run_id: run.id,
        kind: InputKind::Permission,
        question,
        options
    })
    .await?;
    tracing::info!(run = run.id, tool, request = request.id, "Agent asks for permission");

    let mut answer = None;
    let mut waiting = false;
    for _ in 0..agents.permission_timeout() {
        if always_allowed(run.id, &prefix).await? {
            tracing::info!(run = run.id, tool, "Allowed: the user allowed this tool for the run");
            answer = Some("allow".to_string());
            break;
        }
        let current = InputRequest::find_or_fail(request.id).await?;
        if current.answer.is_some() {
            answer = current.answer;
            break;
        }
        if !waiting {
            waiting = true;
            set_state(run.id, RunState::Running, RunState::WaitingInput).await?;
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
    // Calls can wait side by side: only go back to running once none of them is left open.
    if waiting && open_permissions(run.id, request.id).await? == 0 {
        set_state(run.id, RunState::WaitingInput, RunState::Running).await?;
    }

    tracing::info!(
        run = run.id,
        tool,
        request = request.id,
        answer = answer.as_deref(),
        "Permission decided"
    );
    let verdict = match answer.as_deref() {
        Some("allow") | Some(ALLOW_ALWAYS) => json!({ "behavior": "allow", "updatedInput": input }),
        Some("deny") | None => {
            let message = if answer.is_none() {
                "The user did not answer in time."
            } else {
                "The user denied this tool call."
            };
            json!({ "behavior": "deny", "message": message })
        }
        Some(other) => json!({ "behavior": "deny", "message": format!("The user denied this tool call: {other}") }),
    };
    Ok(verdict.to_string())
}

/// Has the user allowed this tool for the whole run? `prefix` is the "Allow <tool>? " start of its questions.
async fn always_allowed(run_id: i64, prefix: &str) -> laravel::Result<bool> {
    let all = InputRequest::query()
        .filter(InputRequest::run_id.eq(run_id))
        .get()
        .await?;
    Ok(all
        .iter()
        .any(|i| i.answer.as_deref() == Some(ALLOW_ALWAYS) && i.question.starts_with(prefix)))
}

/// Permission requests of the run, other than `except`, that nobody answered yet.
async fn open_permissions(run_id: i64, except: i64) -> laravel::Result<usize> {
    let all = InputRequest::query()
        .filter(InputRequest::run_id.eq(run_id))
        .get()
        .await?;
    Ok(all
        .iter()
        .filter(|i| i.kind == InputKind::Permission && i.answer.is_none() && i.id != except)
        .count())
}

async fn set_state(run_id: i64, from: RunState, to: RunState) -> laravel::Result<()> {
    let mut run = AgentRun::find_or_fail(run_id).await?;
    if run.state == from {
        update!(run { state: to }).await?;
    }
    Ok(())
}
