use laravel::model::{create, update};
use serde_json::Value;

use crate::models::{AgentRun, RunEvent, RunTask, TaskStatus};

pub struct Event {
    pub kind: String,
    pub payload: Value,
}

/// Parses one line of `claude --output-format stream-json`. Returns `None` for blank or non-JSON lines.
pub fn parse_line(line: &str) -> Option<Event> {
    let payload: Value = serde_json::from_str(line.trim()).ok()?;
    let mut kind = payload["type"].as_str()?.to_string();
    if let Some(sub) = payload["subtype"].as_str() {
        kind = format!("{kind}.{sub}");
    }
    Some(Event { kind, payload })
}

/// Todo items from any `TodoWrite` tool call in an assistant message.
pub fn todos(event: &Event) -> Option<Vec<(String, TaskStatus)>> {
    let blocks = event.payload["message"]["content"].as_array()?;
    let call = blocks
        .iter()
        .find(|b| b["type"] == "tool_use" && b["name"] == "TodoWrite")?;
    let items = call["input"]["todos"].as_array()?;
    Some(
        items
            .iter()
            .filter_map(|t| {
                let title = t["content"].as_str()?.to_string();
                let status = match t["status"].as_str() {
                    Some("completed") => TaskStatus::Done,
                    Some("in_progress") => TaskStatus::InProgress,
                    _ => TaskStatus::Pending,
                };
                Some((title, status))
            })
            .collect(),
    )
}

pub async fn replace_tasks(run_id: i64, items: Vec<(String, TaskStatus)>) -> laravel::Result<()> {
    RunTask::query().filter(RunTask::run_id.eq(run_id)).delete().await?;
    for (position, (title, status)) in items.into_iter().enumerate() {
        create!(RunTask {
            run_id,
            title,
            status,
            position: position as i32
        })
        .await?;
    }
    Ok(())
}

pub async fn next_seq(run_id: i64) -> laravel::Result<i32> {
    let last = RunEvent::query()
        .filter(RunEvent::run_id.eq(run_id))
        .order_by(RunEvent::seq.desc())
        .first()
        .await?;
    Ok(last.map_or(0, |e| e.seq + 1))
}

/// Appends an event with the next free `seq`. The agent's stream and the runner's MCP endpoint both write
/// events for one run, so a lost race on `(run_id, seq)` is retried with a fresh number.
pub async fn append(run_id: i64, kind: String, payload: Value) -> laravel::Result<()> {
    let mut attempt: u64 = 0;
    loop {
        let seq = next_seq(run_id).await?;
        let created = create!(RunEvent {
            run_id,
            seq,
            kind: kind.clone(),
            payload: payload.clone(),
            created_at: laravel::now()
        })
        .await;
        match created {
            Ok(_) => return Ok(()),
            Err(_) if attempt < 50 => {
                attempt += 1;
                tokio::time::sleep(std::time::Duration::from_millis(attempt % 7 + 1)).await;
            }
            Err(e) => return Err(e),
        }
    }
}

/// Stores the event and folds session id, usage, cost and todo list into the run.
pub async fn record(run: &mut AgentRun, event: Event) -> laravel::Result<()> {
    if let Some(items) = todos(&event) {
        replace_tasks(run.id, items).await?;
    }
    if let Some(id) = event.payload["session_id"]
        .as_str()
        .filter(|_| run.session_id.is_none())
    {
        let session_id = Some(id.to_string());
        update!(run { session_id }).await?;
    }
    if event.kind.starts_with("result") {
        let usage = &event.payload["usage"];
        let input_tokens = run.input_tokens + usage["input_tokens"].as_i64().unwrap_or(0);
        let output_tokens = run.output_tokens + usage["output_tokens"].as_i64().unwrap_or(0);
        let cost_usd = run.cost_usd + event.payload["total_cost_usd"].as_f64().unwrap_or(0.0);
        update!(run {
            input_tokens,
            output_tokens,
            cost_usd
        })
        .await?;
    }
    update!(run {
        last_event_at: Some(laravel::now()),
        stalled: false
    })
    .await?;
    append(run.id, event.kind, event.payload).await
}

/// A note from the runner itself (not from the agent), shown in the event log.
pub async fn note(run: &AgentRun, kind: &str, text: &str) -> laravel::Result<()> {
    let shown: String = text.chars().take(300).collect();
    match kind {
        "error" | "push_failed" => tracing::error!(run = run.id, kind, "{shown}"),
        "stderr" => tracing::warn!(run = run.id, kind, "{shown}"),
        "result" | "progress" | "jira" | "push" | "workspace" => tracing::info!(run = run.id, kind, "{shown}"),
        _ => tracing::debug!(run = run.id, kind, "{shown}"),
    }
    append(run.id, format!("runner.{kind}"), serde_json::json!({ "text": text })).await
}
