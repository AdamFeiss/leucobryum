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
    // Last, so the user's flags win over the runner's defaults.
    args.extend(split_flags(a.run.flags.as_deref().unwrap_or_default()).unwrap_or_default());
    args
}

/// Splits what the user typed into arguments, as a shell would: whitespace separates, quotes group, `\` escapes.
/// Nothing is run through a shell, so `$(...)` and `;` stay plain text.
pub fn split_flags(text: &str) -> Result<Vec<String>, String> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut started = false;
    let mut quote: Option<char> = None;
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (Some('"'), '\\') | (None, '\\') => match chars.next() {
                Some(next) => current.push(next),
                None => return Err("The flags end with a backslash.".into()),
            },
            (Some(_), c) => current.push(c),
            (None, '"' | '\'') => {
                quote = Some(c);
                started = true;
            }
            (None, c) if c.is_whitespace() => {
                if started || !current.is_empty() {
                    args.push(std::mem::take(&mut current));
                    started = false;
                }
            }
            (None, c) => current.push(c),
        }
    }
    if let Some(q) = quote {
        return Err(format!("The flags have an opening {q} without a closing one."));
    }
    if started || !current.is_empty() {
        args.push(current);
    }
    Ok(args)
}

/// Read-only triage: the agent may look around but not change anything.
pub fn triage_args() -> Vec<String> {
    ["-p", "--output-format", "json", "--allowedTools", "Read,Glob,Grep"]
        .map(String::from)
        .to_vec()
}

#[cfg(test)]
mod tests {
    use super::split_flags;

    #[test]
    fn flags_split_like_a_shell_would() {
        assert_eq!(
            split_flags(r#"--model opus --append-system-prompt "be brief" --x 'a b' c\ d"#).unwrap(),
            [
                "--model",
                "opus",
                "--append-system-prompt",
                "be brief",
                "--x",
                "a b",
                "c d"
            ]
        );
        assert_eq!(split_flags("  ").unwrap(), Vec::<String>::new());
        assert_eq!(split_flags(r#"a "" b"#).unwrap(), ["a", "", "b"]);
        assert_eq!(split_flags("$(rm -rf ~); x").unwrap(), ["$(rm", "-rf", "~);", "x"]);
        assert!(split_flags("--x 'open").is_err());
        assert!(split_flags("end\\").is_err());
    }
}
