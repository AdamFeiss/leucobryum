use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use crate::http::filters::{clean, matches_text};
use crate::runtime_log::{self, LEVELS};

/// Entries read from the file, before the filters.
const LOADED: usize = 5000;
/// Entries sent to the page.
const SHOWN: usize = 500;

#[laravel::query]
pub struct LogFilters {
    q: Option<String>,
    source: Option<String>,
    /// The lowest level to show. Defaults to `info`.
    level: Option<String>,
}

pub async fn index(Query(filters): Query<LogFilters>) -> laravel::Result<Page> {
    let entries = runtime_log::tail(&runtime_log::default_path(), LOADED);
    let mut sources: Vec<&str> = entries
        .iter()
        .map(|e| e.source.as_str())
        .filter(|s| !s.is_empty())
        .collect();
    sources.sort_unstable();
    sources.dedup();
    let sources = json!(sources);

    let level = clean(&filters.level).filter(|l| LEVELS.contains(l)).unwrap_or("info");
    let min = runtime_log::rank(level);
    // How many entries each level has, whatever the level filter says.
    let counts: Vec<usize> = LEVELS
        .iter()
        .map(|l| entries.iter().filter(|e| e.level == *l).count())
        .collect();
    let counts = json!(LEVELS.iter().zip(counts).collect::<std::collections::BTreeMap<_, _>>());

    let source = clean(&filters.source);
    let q = clean(&filters.q);
    let matching: Vec<_> = entries
        .iter()
        .filter(|e| runtime_log::rank(&e.level) >= min)
        .filter(|e| source.is_none_or(|s| e.source == s))
        .filter(|e| q.is_none_or(|q| matches_text(&[&e.text, &e.target], q)))
        .collect();
    let skip = matching.len().saturating_sub(SHOWN);
    let lines: Vec<_> = matching.into_iter().skip(skip).collect();

    let filters = json!({ "q": q, "source": source, "level": level });
    Ok(inertia::render("Logs", props! { lines, sources, counts, filters }))
}
