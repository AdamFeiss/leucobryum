use serde_json::Value;

use crate::config::services::Jira;
use crate::jira::adf;
use crate::jira::client::request;

pub struct Comment {
    pub author: String,
    pub created: String,
    pub body: String,
}

/// Current status name, read live because the stored one is only as fresh as the last poll.
pub async fn status(config: &Jira, key: &str) -> laravel::Result<String> {
    let (jira, _) = request(config)?;
    let issue: Value = jira
        .get(format!("/rest/api/3/issue/{key}"))
        .query([("fields", "status")])
        .await?
        .json()?;
    Ok(issue["fields"]["status"]["name"]
        .as_str()
        .unwrap_or_default()
        .to_string())
}

/// The newest comments, oldest first, as plain text.
pub async fn comments(config: &Jira, key: &str, limit: usize) -> laravel::Result<Vec<Comment>> {
    let (jira, _) = request(config)?;
    let page: Value = jira
        .get(format!("/rest/api/3/issue/{key}/comment"))
        .query([("orderBy", "-created"), ("maxResults", &limit.to_string())])
        .await?
        .json()?;
    let mut comments: Vec<Comment> = page["comments"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|c| Comment {
            author: c["author"]["displayName"].as_str().unwrap_or("someone").to_string(),
            created: c["created"].as_str().unwrap_or_default().chars().take(10).collect(),
            body: adf::to_text(&c["body"]),
        })
        .filter(|c| !c.body.is_empty())
        .collect();
    comments.reverse();
    Ok(comments)
}

/// Comma separated status names, matched case-insensitively. Used for the "do not move back" rule.
pub fn status_in(status: &str, list: &str) -> bool {
    list.split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .any(|s| s.eq_ignore_ascii_case(status.trim()))
}

pub fn format_comments(comments: &[Comment]) -> String {
    const LIMIT: usize = 6000;
    let mut out = String::new();
    for c in comments {
        out.push_str(&format!(
            "- {} ({}): {}\n",
            c.author,
            c.created,
            c.body.replace('\n', "\n  ")
        ));
    }
    if out.len() > LIMIT {
        let cut = out
            .char_indices()
            .map(|(i, _)| i)
            .take_while(|&i| i <= LIMIT)
            .last()
            .unwrap_or(0);
        out.truncate(cut);
        out.push_str("\n(truncated)\n");
    }
    out
}
