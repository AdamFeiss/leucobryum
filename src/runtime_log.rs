//! The combined output of the processes `jar:start` runs, kept in one file so the web UI can show it.
//!
//! The file has one JSON object per line. Children of `jar:start` log as JSON, so most lines carry a level,
//! a target and fields. Plain lines (the access log, the launcher's own messages) get a level from their text.

use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// How much of the end of the file the UI can reach.
const TAIL_BYTES: u64 = 4 * 1024 * 1024;

pub const LEVELS: [&str; 5] = ["trace", "debug", "info", "warn", "error"];

/// Position of a level name, lowest first. Unknown names count as `info`.
pub fn rank(level: &str) -> usize {
    LEVELS.iter().position(|l| *l == level).unwrap_or(2)
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    /// Milliseconds since the Unix epoch.
    pub ts: u64,
    /// The process that wrote the line, for example `web`, `schedule`, `agents` or `jar`.
    pub source: String,
    pub level: String,
    /// The module that logged, when known.
    #[serde(default)]
    pub target: String,
    pub text: String,
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

impl Entry {
    /// Reads one launcher line: `[source] text`, where the text is a JSON log entry or plain output.
    pub fn from_line(line: &str) -> Self {
        let line = strip_ansi(line);
        let (source, rest) = match line.strip_prefix('[').and_then(|r| r.split_once("] ")) {
            Some((source, rest)) => (source.to_string(), rest.to_string()),
            None => (String::new(), line.clone()),
        };
        if let Some(entry) = Self::from_json(&source, &rest) {
            return entry;
        }
        let level = guess_level(&rest);
        Self {
            ts: now_ms(),
            source,
            level: level.to_string(),
            target: String::new(),
            text: rest,
        }
    }

    fn from_json(source: &str, text: &str) -> Option<Self> {
        let json: Value = serde_json::from_str(text.trim()).ok()?;
        let message = json["message"].as_str()?;
        let level = match json["level"].as_str().unwrap_or("info") {
            "warning" => "warn",
            other if LEVELS.contains(&other) => other,
            _ => "info",
        };
        let target = json["target"].as_str().unwrap_or_default();
        // Requests: errors and client mistakes stand out, ordinary ones are debug detail.
        let level = match (target, json["fields"]["status"].as_u64()) {
            ("laravel::request", Some(499)) => "debug",
            ("laravel::request", Some(500..)) => "error",
            ("laravel::request", Some(400..)) => "warn",
            ("laravel::request", Some(_)) => "debug",
            _ => level,
        };
        let mut text = message.to_string();
        if let Some(fields) = json["fields"].as_object() {
            for (key, value) in fields.iter().filter(|(k, _)| k.as_str() != "message") {
                let value = value.as_str().map_or_else(|| value.to_string(), str::to_string);
                text.push_str(&format!(" {key}={value}"));
            }
        }
        Some(Self {
            ts: now_ms(),
            source: source.to_string(),
            level: level.to_string(),
            target: target.to_string(),
            text,
        })
    }

    /// The line as shown in the terminal.
    pub fn display(&self) -> String {
        format!("[{}] {:5} {}", self.source, self.level.to_uppercase(), self.text)
    }
}

/// Level of a line that is not a JSON log entry.
fn guess_level(text: &str) -> &'static str {
    let mut words = text.split_whitespace();
    // The access log: `GET     200  /runs/3  27.8ms`.
    if let (Some(method), Some(status)) = (words.next(), words.next())
        && matches!(method, "GET" | "POST" | "PUT" | "PATCH" | "DELETE" | "HEAD" | "OPTIONS")
        && let Ok(status) = status.parse::<u16>()
    {
        return match status {
            499 => "debug",
            500.. => "error",
            400.. => "warn",
            _ => "debug",
        };
    }
    if text.contains("cannot start") || text.contains("panicked at") {
        return "error";
    }
    if text.starts_with("detect-stalls ") {
        return "debug"; // runs every minute
    }
    if text.starts_with("exited:") || text.starts_with("restarting in") {
        return "warn";
    }
    if text.contains(" ERROR ") || text.starts_with("ERROR") {
        "error"
    } else if text.contains(" WARN ") || text.starts_with("WARN") {
        "warn"
    } else if text.contains(" DEBUG ") {
        "debug"
    } else {
        "info"
    }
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
    write(path, &Entry::from_line(line));
}

pub fn write(path: &Path, entry: &Entry) {
    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(path)
        && let Ok(json) = serde_json::to_string(entry)
    {
        let _ = writeln!(file, "{json}");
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
    let entries: Vec<Entry> = lines.filter_map(|l| serde_json::from_str(l).ok()).collect();
    let skip = entries.len().saturating_sub(max);
    entries.into_iter().skip(skip).collect()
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
