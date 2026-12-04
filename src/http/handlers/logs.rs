use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use crate::http::filters::{clean, matches_text};
use crate::runtime_log;

/// Entries read from the file, before the filters.
const LOADED: usize = 2000;
/// Entries sent to the page.
const SHOWN: usize = 500;

#[laravel::query]
pub struct LogFilters {
    q: Option<String>,
    source: Option<String>,
}

pub async fn index(Query(filters): Query<LogFilters>) -> laravel::Result<Page> {
    let entries = runtime_log::tail(&runtime_log::default_path(), LOADED);
    let mut sources: Vec<&str> = entries.iter().map(|e| e.source.as_str()).filter(|s| !s.is_empty()).collect();
    sources.sort_unstable();
    sources.dedup();
    let sources = json!(sources);

    let source = clean(&filters.source);
    let q = clean(&filters.q);
    let matching: Vec<_> = entries
        .iter()
        .filter(|e| source.is_none_or(|s| e.source == s))
        .filter(|e| q.is_none_or(|q| matches_text(&[&e.text], q)))
        .collect();
    let skip = matching.len().saturating_sub(SHOWN);
    let lines: Vec<_> = matching.into_iter().skip(skip).collect();

    let filters = json!({ "q": q, "source": source });
    Ok(inertia::render("Logs", props! { lines, sources, filters }))
}
