use std::process::Stdio;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::io::AsyncWriteExt;
use tokio::process::Command;

use crate::agents::claude;
use crate::config::services::Agents;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Explore,
    Implement,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Triage {
    /// Directory name of the repository below the repos root.
    pub repo: String,
    pub kind: Kind,
    /// pymiddleware app name, when the repository runs there.
    #[serde(default)]
    pub app: Option<String>,
    #[serde(default)]
    pub plan: String,
    /// Three to five English words that name the change, for the branch name.
    #[serde(default)]
    pub branch: Option<String>,
}

pub fn prompt(ticket_text: &str, repos_root: &str) -> String {
    format!(
        "You triage a work ticket for an automated coding agent. Repositories live as directories in {repos_root}.\n\
         Look around read-only, then decide:\n\
         - repo: the directory name of the repository the ticket belongs to\n\
         - kind: \"explore\" if the ticket asks to investigate, analyse or document something; \"implement\" if it asks to change code\n\
         - app: the pymiddleware app name if the repository is a Laravel app run there (usually equal to repo), else null\n\
         - plan: two or three sentences, in English even when the ticket is not\n\
         - branch: three to five English words that name the change, for a git branch name, for example \"Show document description\". No ticket key, no punctuation\n\
         Answer with one JSON object and nothing else: {{\"repo\":..., \"kind\":..., \"app\":..., \"plan\":..., \"branch\":...}}\n\n\
         TICKET:\n{ticket_text}"
    )
}

/// Pulls the first JSON object out of the agent's answer, which may be wrapped in prose or a code fence.
pub fn parse(output: &str) -> Result<Triage, String> {
    let envelope: Value = serde_json::from_str(output.trim()).map_err(|e| format!("triage output is not JSON: {e}"))?;
    if envelope["is_error"] == true {
        return Err(format!(
            "triage failed: {}",
            envelope["result"].as_str().unwrap_or("unknown error")
        ));
    }
    let text = envelope["result"].as_str().unwrap_or_default();
    let (start, end) = (text.find('{'), text.rfind('}'));
    let json = match (start, end) {
        (Some(s), Some(e)) if s < e => &text[s..=e],
        _ => return Err(format!("triage answer has no JSON object: {text}")),
    };
    serde_json::from_str(json).map_err(|e| format!("triage answer does not match the schema: {e}"))
}

pub async fn run(agents: &Agents, ticket_text: &str) -> Result<Triage, String> {
    let mut child = Command::new(agents.claude())
        .args(claude::triage_args())
        .current_dir(agents.repos())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("cannot start {}: {e}", agents.claude()))?;
    let mut stdin = child.stdin.take().ok_or("no stdin")?;
    stdin
        .write_all(prompt(ticket_text, &agents.repos()).as_bytes())
        .await
        .map_err(|e| e.to_string())?;
    drop(stdin);
    let output = child.wait_with_output().await.map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err(format!(
            "triage exited with {}: {}",
            output.status,
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    parse(&String::from_utf8_lossy(&output.stdout))
}
