use laravel::http::client::{self, PendingRequest};
use serde_json::{Value, json};

use crate::config::services::Jira;
use crate::jira::adf;

const FIELDS: [&str; 6] = ["summary", "description", "status", "assignee", "issuetype", "updated"];
const PAGE_SIZE: u32 = 100;

#[derive(Clone, Debug, PartialEq)]
pub struct JiraIssue {
    pub key: String,
    pub summary: String,
    pub description: Option<String>,
    pub status: String,
    pub assignee: Option<String>,
    pub issue_type: String,
    pub url: String,
    pub raw: Value,
}

pub(crate) fn request(config: &Jira) -> laravel::Result<(PendingRequest, String)> {
    let (Some(base), Some(email), Some(token)) = (&config.base_url, &config.email, &config.api_token) else {
        return Err(laravel::Error::msg(
            "JIRA_BASE_URL, JIRA_EMAIL and JIRA_API_TOKEN must be set",
        ));
    };
    let base = base.trim_end_matches('/').to_string();
    let pending = client::base_url(&base)
        .basic_auth(email, token)
        .accept_json()
        .ensure_successful();
    Ok((pending, base))
}

/// Runs a JQL search and follows `nextPageToken` until Jira reports the last page.
pub async fn fetch_issues(config: &Jira, jql: &str) -> laravel::Result<Vec<JiraIssue>> {
    let (jira, base) = request(config)?;
    let mut issues = Vec::new();
    let mut page_token: Option<String> = None;

    loop {
        let mut body = json!({ "jql": jql, "fields": FIELDS, "maxResults": PAGE_SIZE });
        if let Some(token) = &page_token {
            body["nextPageToken"] = json!(token);
        }
        let page: Value = jira.post("/rest/api/3/search/jql").json(body).await?.json()?;

        issues.extend(
            page["issues"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|i| parse_issue(i, &base)),
        );

        match page["nextPageToken"].as_str() {
            Some(token) if page["isLast"] != json!(true) => page_token = Some(token.to_string()),
            _ => return Ok(issues),
        }
    }
}

pub fn parse_issue(issue: &Value, base_url: &str) -> Option<JiraIssue> {
    let key = issue["key"].as_str()?.to_string();
    let fields = &issue["fields"];
    let description = Some(adf::to_text(&fields["description"])).filter(|text| !text.is_empty());

    Some(JiraIssue {
        url: format!("{}/browse/{key}", base_url.trim_end_matches('/')),
        summary: fields["summary"].as_str()?.to_string(),
        description,
        status: fields["status"]["name"].as_str().unwrap_or_default().to_string(),
        assignee: fields["assignee"]["displayName"].as_str().map(str::to_string),
        issue_type: fields["issuetype"]["name"].as_str().unwrap_or_default().to_string(),
        raw: issue.clone(),
        key,
    })
}
