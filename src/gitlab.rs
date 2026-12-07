use serde::Serialize;
use serde_json::Value;
use tokio::process::Command;

/// A merge request that belongs to a ticket.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Mr {
    pub iid: i64,
    pub title: String,
    pub state: String,
    pub source_branch: String,
    pub target_branch: String,
    pub web_url: String,
}

impl Mr {
    pub fn is_open(&self) -> bool {
        self.state == "opened"
    }
}

/// Host and project path of a git remote URL. Handles `ssh://git@host:2244/a/b.git`, `git@host:a/b.git` and `https://host/a/b.git`.
pub fn parse_remote(url: &str) -> Option<(String, String)> {
    let url = url.trim();
    let (host, path) = match url.split_once("://") {
        Some((_, rest)) => {
            let (authority, path) = rest.split_once('/')?;
            (authority.rsplit('@').next()?.split(':').next()?, path)
        }
        None => url.rsplit('@').next()?.split_once(':')?,
    };
    let path = path.trim_matches('/').trim_end_matches(".git");
    (!host.is_empty() && !path.is_empty()).then(|| (host.to_string(), path.to_string()))
}

/// `key` appears in `text` as a whole ticket key, so `PROJ-12` does not match `PROJ-123` or `XPROJ-12`.
pub fn contains_key(text: &str, key: &str) -> bool {
    let (text, key) = (text.to_lowercase(), key.to_lowercase());
    text.match_indices(&key).any(|(at, _)| {
        let before = text[..at].chars().next_back();
        let after = text[at + key.len()..].chars().next();
        !before.is_some_and(|c| c.is_ascii_alphanumeric()) && !after.is_some_and(|c| c.is_ascii_digit())
    })
}

/// The first remote branch (newest first) that carries the ticket key.
pub fn find_existing_branch(branches: &[String], key: &str) -> Option<String> {
    branches.iter().find(|b| contains_key(b, key)).cloned()
}

fn is_relevant(mr: &Value, key: &str) -> bool {
    let by_branch = contains_key(mr["source_branch"].as_str().unwrap_or_default(), key);
    let by_link = mr["description"]
        .as_str()
        .is_some_and(|d| d.to_lowercase().contains(&format!("browse/{}", key.to_lowercase())) && contains_key(d, key));
    by_branch || by_link
}

/// One merge request object of the GitLab API.
pub fn parse_mr(mr: &Value) -> Option<Mr> {
    Some(Mr {
        iid: mr["iid"].as_i64()?,
        title: mr["title"].as_str()?.to_string(),
        state: mr["state"].as_str()?.to_string(),
        source_branch: mr["source_branch"].as_str()?.to_string(),
        target_branch: mr["target_branch"].as_str().unwrap_or_default().to_string(),
        web_url: mr["web_url"].as_str().unwrap_or_default().to_string(),
    })
}

pub fn parse_mrs(list: &Value, key: &str) -> Vec<Mr> {
    list.as_array()
        .into_iter()
        .flatten()
        .filter(|mr| is_relevant(mr, key))
        .filter_map(parse_mr)
        .collect()
}

/// Open merge request first, then the newest of the rest.
pub fn best_mr(mrs: &[Mr]) -> Option<&Mr> {
    mrs.iter().find(|m| m.is_open()).or_else(|| mrs.first())
}

/// Unresolved review threads and recent general comments as plain text for the agent.
pub fn summarize_discussions(discussions: &Value) -> String {
    const LIMIT: usize = 6000;
    let mut out = String::new();
    for discussion in discussions.as_array().into_iter().flatten() {
        let notes: Vec<&Value> = discussion["notes"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|n| n["system"] != true)
            .collect();
        let Some(first) = notes.first() else { continue };
        let resolvable = first["resolvable"] == true;
        if resolvable && first["resolved"] == true {
            continue;
        }
        let place = first["position"]["new_path"]
            .as_str()
            .map(|p| format!(" [{p}:{}]", first["position"]["new_line"].as_i64().unwrap_or(0)));
        let kind = if resolvable { "unresolved thread" } else { "comment" };
        out.push_str(&format!("- {kind}{}:\n", place.unwrap_or_default()));
        for note in notes {
            let body = note["body"].as_str().unwrap_or_default().trim().replace('\n', "\n    ");
            out.push_str(&format!(
                "    {}: {body}\n",
                note["author"]["name"].as_str().unwrap_or("someone")
            ));
        }
        if out.len() > LIMIT {
            out.truncate(LIMIT);
            out.push_str("\n(truncated)\n");
            break;
        }
    }
    out
}

/// GitLab access through the `glab` CLI. `glab` uses the login it already holds, unless the GitLab connector has a
/// token: then the token goes to `glab` in `GITLAB_TOKEN`.
pub struct GitLab {
    pub glab: String,
    pub token: Option<String>,
}

impl GitLab {
    pub async fn new(glab: String) -> Self {
        Self {
            glab,
            token: crate::connectors::gitlab_token().await,
        }
    }

    async fn api(&self, host: &str, endpoint: &str) -> laravel::Result<Value> {
        let mut command = Command::new(&self.glab);
        command.args(["api", "--hostname", host, endpoint]);
        if let Some(token) = &self.token {
            command.env("GITLAB_TOKEN", token);
        }
        let out = command
            .output()
            .await
            .map_err(|e| laravel::Error::msg(format!("cannot run {}: {e}", self.glab)))?;
        if !out.status.success() {
            return Err(laravel::Error::msg(format!(
                "glab api {endpoint} failed: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            )));
        }
        serde_json::from_slice(&out.stdout).map_err(|e| laravel::Error::msg(format!("glab api {endpoint}: {e}")))
    }

    pub async fn mrs_for(&self, host: &str, project: &str, key: &str) -> laravel::Result<Vec<Mr>> {
        let project = project.replace('/', "%2F");
        let list = self
            .api(
                host,
                &format!("projects/{project}/merge_requests?state=all&per_page=30&search={key}"),
            )
            .await?;
        Ok(parse_mrs(&list, key))
    }

    /// One merge request by its number.
    pub async fn mr(&self, host: &str, project: &str, iid: i64) -> laravel::Result<Mr> {
        let project = project.replace('/', "%2F");
        let mr = self
            .api(host, &format!("projects/{project}/merge_requests/{iid}"))
            .await?;
        parse_mr(&mr).ok_or_else(|| laravel::Error::msg(format!("merge request {iid} has an unexpected shape")))
    }

    pub async fn discussions(&self, host: &str, project: &str, iid: i64) -> laravel::Result<String> {
        let project = project.replace('/', "%2F");
        let list = self
            .api(
                host,
                &format!("projects/{project}/merge_requests/{iid}/discussions?per_page=100"),
            )
            .await?;
        Ok(summarize_discussions(&list))
    }
}
