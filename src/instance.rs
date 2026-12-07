//! A named runner instance: its own database, port, root directory and settings, on a shared Postgres server.
use std::path::{Path, PathBuf};

use laravel::db::sqlx::{self, Connection, PgConnection};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Listen on 127.0.0.1 only.
    Local,
    /// Listen on every interface, so other machines in the network can open the UI.
    Remote,
}

impl Mode {
    pub fn parse(value: &str) -> Result<Self, String> {
        match value {
            "local" => Ok(Self::Local),
            "remote" => Ok(Self::Remote),
            other => Err(format!("unknown mode `{other}`, use `local` or `remote`")),
        }
    }

    pub fn host(self) -> &'static str {
        match self {
            Self::Local => "127.0.0.1",
            Self::Remote => "0.0.0.0",
        }
    }
}

/// Instance names become database names and directory names, so they stay plain.
pub fn validate_name(name: &str) -> Result<(), String> {
    let plain = !name.is_empty()
        && name.len() <= 40
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_');
    if plain {
        Ok(())
    } else {
        Err(format!(
            "instance name `{name}` must be 1-40 characters of a-z, 0-9, `-` or `_`"
        ))
    }
}

pub fn database_name(instance: &str) -> String {
    format!("jar_{}", instance.replace('-', "_"))
}

/// `base` with its database replaced, for example `postgres://u:p@h:5433/jar` and `jar_x` give `postgres://u:p@h:5433/jar_x`.
pub fn with_database(base: &str, database: &str) -> Result<String, String> {
    let (scheme, rest) = base.split_once("://").ok_or("DATABASE_URL has no scheme")?;
    let (authority, tail) = rest.split_once('/').unwrap_or((rest, ""));
    let query = tail.split_once('?').map(|(_, q)| format!("?{q}")).unwrap_or_default();
    Ok(format!("{scheme}://{authority}/{database}{query}"))
}

/// The database name in a URL.
pub fn database_of(url: &str) -> Option<&str> {
    let rest = url.split_once("://")?.1;
    let path = rest.split_once('/')?.1;
    Some(path.split('?').next().unwrap_or(path)).filter(|d| !d.is_empty())
}

pub fn state_dir(root: &Path) -> PathBuf {
    root.join(".jar")
}

/// `KEY=value` lines. Blank lines and `#` comments are skipped, surrounding quotes are removed.
pub fn parse_env(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|line| {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                return None;
            }
            let (key, value) = line.split_once('=')?;
            let value = value.trim();
            let value = value
                .strip_prefix('"')
                .and_then(|v| v.strip_suffix('"'))
                .or_else(|| value.strip_prefix('\'').and_then(|v| v.strip_suffix('\'')))
                .unwrap_or(value);
            Some((key.trim().to_string(), value.to_string()))
        })
        .collect()
}

pub struct Instance {
    pub name: String,
    pub root: PathBuf,
    pub mode: Mode,
    pub port: u16,
    pub database_url: String,
}

impl Instance {
    /// The environment for every child process. Later entries win: defaults, then the instance's own
    /// `<root>/.jar/.env` (Jira credentials and so on), then what the command line fixed.
    pub fn env(&self) -> Vec<(String, String)> {
        let state = state_dir(&self.root);
        let mut env = vec![(
            "JAR_WORKSPACE_ROOT".to_string(),
            self.root.join("workspaces").display().to_string(),
        )];
        if let Ok(text) = std::fs::read_to_string(state.join(".env")) {
            env.extend(parse_env(&text));
        }
        env.extend([
            ("JAR_INSTANCE".to_string(), self.name.clone()),
            ("JAR_LOG_FILE".to_string(), self.log_file().display().to_string()),
            ("DATABASE_URL".to_string(), self.database_url.clone()),
            ("SERVER_HOST".to_string(), self.mode.host().to_string()),
            ("SERVER_PORT".to_string(), self.port.to_string()),
            ("APP_URL".to_string(), format!("http://localhost:{}", self.port)),
        ]);
        env
    }

    pub fn log_file(&self) -> PathBuf {
        state_dir(&self.root).join("runtime.log")
    }

    /// Creates the root directories and the instance database when they are missing.
    pub async fn prepare(&self) -> Result<(), String> {
        std::fs::create_dir_all(state_dir(&self.root))
            .map_err(|e| format!("cannot create {}: {e}", self.root.display()))?;
        std::fs::create_dir_all(self.root.join("workspaces")).map_err(|e| e.to_string())?;
        ensure_database(&self.database_url).await
    }
}

/// Connects to the server's `postgres` database and creates the target database when it does not exist.
pub async fn ensure_database(url: &str) -> Result<(), String> {
    let database = database_of(url).ok_or("DATABASE_URL has no database name")?;
    if database == "postgres" {
        return Ok(());
    }
    // The name goes into a statement, which cannot bind identifiers.
    if !database.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return Err(format!(
            "database name `{database}` has characters other than a-z, 0-9 and `_`"
        ));
    }
    let admin = with_database(url, "postgres")?;
    let mut conn = PgConnection::connect(&admin)
        .await
        .map_err(|e| format!("cannot reach Postgres: {e}"))?;
    let exists: Option<i32> = sqlx::query_scalar("SELECT 1 FROM pg_database WHERE datname = $1")
        .bind(database)
        .fetch_optional(&mut conn)
        .await
        .map_err(|e| e.to_string())?;
    if exists.is_none() {
        sqlx::query(sqlx::AssertSqlSafe(format!("CREATE DATABASE \"{database}\"")))
            .execute(&mut conn)
            .await
            .map_err(|e| format!("cannot create database {database}: {e}"))?;
    }
    Ok(())
}

/// The database name for `jar_<name>` after the checks that make it safe to put into a statement.
fn checked_database(url: &str) -> Result<&str, String> {
    let database = database_of(url).ok_or("DATABASE_URL has no database name")?;
    if database == "postgres" || !database.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return Err(format!("refusing to drop database `{database}`"));
    }
    Ok(database)
}

/// Drops the instance database. It fails while a runner is connected to it, which is the safety check.
/// Returns whether the database existed.
pub async fn drop_database(url: &str) -> Result<bool, String> {
    let database = checked_database(url)?;
    let admin = with_database(url, "postgres")?;
    let mut conn = PgConnection::connect(&admin)
        .await
        .map_err(|e| format!("cannot reach Postgres: {e}"))?;
    let exists: Option<i32> = sqlx::query_scalar("SELECT 1 FROM pg_database WHERE datname = $1")
        .bind(database)
        .fetch_optional(&mut conn)
        .await
        .map_err(|e| e.to_string())?;
    if exists.is_none() {
        return Ok(false);
    }
    sqlx::query(sqlx::AssertSqlSafe(format!("DROP DATABASE \"{database}\"")))
        .execute(&mut conn)
        .await
        .map_err(|e| format!("cannot drop database {database}: {e}. Is a runner of this instance still running?"))?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_instance_databases_can_be_dropped() {
        assert!(checked_database("postgres://u:p@h/jar_team_a").is_ok());
        assert!(checked_database("postgres://u:p@h/postgres").is_err());
        assert!(checked_database("postgres://u:p@h/a;drop").is_err());
    }

    #[test]
    fn names() {
        assert!(validate_name("team-a_1").is_ok());
        for bad in ["", "Team", "a b", "a;drop", "../x"] {
            assert!(validate_name(bad).is_err(), "{bad}");
        }
        assert_eq!(database_name("team-a"), "jar_team_a");
    }

    #[test]
    fn database_in_url() {
        assert_eq!(
            with_database("postgres://jar:jar@127.0.0.1:5433/jar", "jar_x").unwrap(),
            "postgres://jar:jar@127.0.0.1:5433/jar_x"
        );
        assert_eq!(
            with_database("postgres://h/jar?sslmode=disable", "jar_x").unwrap(),
            "postgres://h/jar_x?sslmode=disable"
        );
        assert_eq!(with_database("postgres://h", "d").unwrap(), "postgres://h/d");
        assert_eq!(database_of("postgres://u@h:1/jar_x?a=b"), Some("jar_x"));
        assert_eq!(database_of("postgres://h"), None);
    }

    #[test]
    fn env_file() {
        let env = parse_env("# c\n\nA=1\nB=\"two words\"\nC='x'\nbad\n");
        assert_eq!(
            env,
            vec![
                ("A".into(), "1".into()),
                ("B".into(), "two words".into()),
                ("C".into(), "x".into())
            ]
        );
    }

    #[test]
    fn mode_binds() {
        assert_eq!(Mode::parse("remote").unwrap().host(), "0.0.0.0");
        assert_eq!(Mode::parse("local").unwrap().host(), "127.0.0.1");
        assert!(Mode::parse("x").is_err());
    }

    #[test]
    fn command_line_wins_over_instance_env() {
        let root = std::env::temp_dir().join(format!("jar-inst-{}", std::process::id()));
        std::fs::create_dir_all(root.join(".jar")).unwrap();
        std::fs::write(root.join(".jar/.env"), "SERVER_PORT=1\nJIRA_EMAIL=a@b\n").unwrap();
        let instance = Instance {
            name: "t".into(),
            root: root.clone(),
            mode: Mode::Remote,
            port: 9001,
            database_url: "postgres://h/jar_t".into(),
        };
        let env = instance.env();
        let last = |k: &str| env.iter().rev().find(|(key, _)| key == k).map(|(_, v)| v.clone());
        assert_eq!(last("SERVER_PORT").as_deref(), Some("9001"));
        assert_eq!(last("JIRA_EMAIL").as_deref(), Some("a@b"));
        assert_eq!(last("SERVER_HOST").as_deref(), Some("0.0.0.0"));
        std::fs::remove_dir_all(root).ok();
    }
}
