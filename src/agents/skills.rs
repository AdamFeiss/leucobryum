//! Style guides every agent gets in its system prompt, read from `SKILL.md` style files on disk.

/// The text of `---` front matter at the start of a file is not part of the guide.
pub fn strip_frontmatter(text: &str) -> &str {
    let Some(rest) = text.strip_prefix("---") else {
        return text;
    };
    match rest.find("\n---") {
        Some(end) => rest[end + 4..].trim_start_matches(['\r', '\n']),
        None => text,
    }
}

/// `~/x` becomes `$HOME/x`.
pub fn expand(path: &str) -> String {
    match path.strip_prefix("~/") {
        Some(rest) => format!("{}/{rest}", std::env::var("HOME").unwrap_or_else(|_| ".".into())),
        None => path.to_string(),
    }
}

/// Reads the guides and joins them into one block for the system prompt. A file that cannot be read is skipped
/// with a warning, so a missing guide never stops a run.
pub fn load(paths: &[String]) -> String {
    let mut out = String::new();
    for path in paths {
        let path = expand(path);
        match std::fs::read_to_string(&path) {
            Ok(text) => {
                let name = std::path::Path::new(&path)
                    .parent()
                    .and_then(|p| p.file_name())
                    .map_or_else(|| path.clone(), |n| n.to_string_lossy().into_owned());
                tracing::debug!(%path, "Loaded style guide");
                out.push_str(&format!(
                    "\n\n=== Style guide: {name} ===\n{}",
                    strip_frontmatter(&text).trim()
                ));
            }
            Err(e) => tracing::warn!(%path, error = %e, "Style guide not found; agents run without it"),
        }
    }
    if out.is_empty() {
        return out;
    }
    format!(
        "\n\nStyle guides. Apply them to your own messages to the user: progress updates, questions and results. \
         They are always active for this run. Commit messages, code, code comments and Jira comments are written \
         for other people: use plain technical English there, as the guides say.{out}"
    )
}
