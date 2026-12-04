use serde_json::json;

use crate::models::AgentRun;

pub const DEFAULT_ALLOWED_TOOLS: &str = "Read,Glob,Grep,Edit,Write,TodoWrite,\
mcp__runner__ask_user,mcp__runner__report_progress,mcp__runner__submit_result,\
Bash(git status:*),Bash(git diff:*),Bash(git log:*),Bash(git add:*),Bash(git commit:*),Bash(git show:*)";

pub struct AgentArgs<'a> {
    pub run: &'a AgentRun,
    pub session_id: &'a str,
    pub resume: bool,
    pub mcp_url: &'a str,
    pub allowed_tools: &'a str,
    /// Skip every permission check. The agent may run any tool without asking.
    pub yolo: bool,
    pub system_prompt: &'a str,
}

/// Arguments for the main agent process. The prompt goes in on stdin.
pub fn agent_args(a: &AgentArgs) -> Vec<String> {
    let mcp = json!({ "mcpServers": { "runner": { "type": "http", "url": a.mcp_url } } });
    let mut args = vec![
        "-p".to_string(),
        "--output-format".into(),
        "stream-json".into(),
        "--verbose".into(),
    ];
    args.extend(
        if a.resume {
            ["--resume", a.session_id]
        } else {
            ["--session-id", a.session_id]
        }
        .map(String::from),
    );
    if a.yolo {
        args.push("--dangerously-skip-permissions".into());
    } else {
        args.extend(
            [
                "--permission-mode",
                "acceptEdits",
                "--allowedTools",
                a.allowed_tools,
                "--permission-prompt-tool",
                "mcp__runner__approve",
            ]
            .map(String::from),
        );
    }
    args.extend(
        [
            "--mcp-config",
            &mcp.to_string(),
            "--strict-mcp-config",
            "--append-system-prompt",
            a.system_prompt,
        ]
        .map(String::from),
    );
    if let Some(model) = &a.run.model {
        args.extend(["--model".to_string(), model.clone()]);
    }
    args
}

/// Read-only triage: the agent may look around but not change anything.
pub fn triage_args() -> Vec<String> {
    ["-p", "--output-format", "json", "--allowedTools", "Read,Glob,Grep"]
        .map(String::from)
        .to_vec()
}
