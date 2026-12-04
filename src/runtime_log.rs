//! The combined output of the processes `jar:start` runs, kept in one file so the web UI can show it.

use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;

/// How much of the end of the file the UI can reach.
const TAIL_BYTES: u64 = 2 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Entry {
    /// Milliseconds since the Unix epoch.
    pub ts: u64,
    /// The process that wrote the line, for example `web`, `schedule`, `agents` or `jar`.
    pub source: String,
    pub text: String,
}

/// Where `jar:start` writes. Set `JAR_LOG_FILE` to move it.
pub fn default_path() -> PathBuf {
    std::env::var_os("JAR_LOG_FILE").map_or_else(|| PathBuf::from("storage/logs/runtime.log"), PathBuf::from)
}

/// Keeps the previous run's log as `<file>.1` and starts an empty file.
pub fn rotate(path: &Path) {
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if path.exists() {
        let mut old = path.as_os_str().to_owned();
        old.push(".1");
        let _ = std::fs::rename(path, old);
    }
}

/// Appends one launcher line (`[source] text`). Errors are ignored: logging must not stop the launcher.
pub fn append(path: &Path, line: &str) {
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis());
    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(file, "{ts} {}", strip_ansi(line));
    }
}

/// The newest `max` entries, oldest first. A missing file gives no entries.
pub fn tail(path: &Path, max: usize) -> Vec<Entry> {
    let Ok(mut file) = std::fs::File::open(path) else {
        return Vec::new();
    };
    let len = file.metadata().map_or(0, |m| m.len());
    let start = len.saturating_sub(TAIL_BYTES);
    let mut raw = Vec::new();
    if file.seek(SeekFrom::Start(start)).is_err() || file.read_to_end(&mut raw).is_err() {
        return Vec::new();
    }
    let text = String::from_utf8_lossy(&raw);
    let mut lines = text.lines();
    if start > 0 {
        lines.next(); // the first line is cut in half
    }
    let entries: Vec<Entry> = lines.filter_map(parse).collect();
    let skip = entries.len().saturating_sub(max);
    entries.into_iter().skip(skip).collect()
}

fn parse(line: &str) -> Option<Entry> {
    let (ts, rest) = line.split_once(' ')?;
    let ts = ts.parse().ok()?;
    let (source, text) = match rest.strip_prefix('[').and_then(|r| r.split_once("] ")) {
        Some((source, text)) => (source, text),
        None => ("", rest),
    };
    Some(Entry {
        ts,
        source: source.to_string(),
        text: text.to_string(),
    })
}

/// Removes terminal colour codes, which are noise in a web page.
pub fn strip_ansi(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' && chars.peek() == Some(&'[') {
            chars.next();
            for next in chars.by_ref() {
                if next.is_ascii_alphabetic() {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}
