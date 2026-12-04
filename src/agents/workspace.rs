use std::path::Path;

use serde_json::Value;
use tokio::process::Command;

use crate::agents::triage::Triage;
use crate::config::services::Agents;
use crate::models::AgentRun;

pub struct Prepared {
    pub worktree: String,
    pub branch: String,
    pub base_ref: String,
    pub container: Option<String>,
    pub db: Option<String>,
    /// Environment notes appended to the agent's system prompt.
    pub instructions: String,
}

fn err(msg: impl Into<String>) -> laravel::Error {
    laravel::Error::msg(msg.into())
}

async fn run(program: &str, args: &[&str], cwd: Option<&str>) -> laravel::Result<String> {
    let mut cmd = Command::new(program);
    cmd.args(args);
    if let Some(cwd) = cwd {
        cmd.current_dir(cwd);
    }
    let out = cmd
        .output()
        .await
        .map_err(|e| err(format!("cannot run {program}: {e}")))?;
    if !out.status.success() {
        return Err(err(format!(
            "{program} {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr).trim()
        )));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// `PROJ-12` plus a summary becomes `proj-12-fix-the-login-bug`.
pub fn slug(key: &str, summary: &str) -> String {
    let words: String = summary
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect::<String>()
        .split('-')
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    let words: String = words
        .chars()
        .take(40)
        .collect::<String>()
        .trim_end_matches('-')
        .to_string();
    let key = key.to_lowercase();
    if words.is_empty() {
        key
    } else {
        format!("{key}-{words}")
    }
}

/// Identifier safe in a SQL database name and a docker container name.
pub fn ident(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect()
}

pub fn container_name(key: &str, app: &str) -> String {
    format!("jar-{}-{}", ident(key).replace('_', "-"), ident(app).replace('_', "-"))
}

async fn base_ref(repo: &str) -> String {
    let _ = run("git", &["fetch", "--quiet", "origin"], Some(repo)).await;
    for candidate in ["origin/develop", "origin/main", "origin/master"] {
        if run("git", &["rev-parse", "--verify", "--quiet", candidate], Some(repo))
            .await
            .is_ok()
        {
            return candidate.to_string();
        }
    }
    "HEAD".to_string()
}

pub async fn prepare(agents: &Agents, key: &str, summary: &str, triage: &Triage) -> laravel::Result<Prepared> {
    let repo = format!("{}/{}", agents.repos(), triage.repo);
    if !Path::new(&repo).join(".git").exists() {
        return Err(err(format!("{repo} is not a git repository")));
    }
    let slug = slug(key, summary);
    let branch = format!("feature/{slug}");
    let worktree = format!(
        "{}/{}/{}",
        agents.workspace(),
        ident(key).replace('_', "-"),
        triage.repo
    );
    let base = base_ref(&repo).await;

    if !Path::new(&worktree).exists() {
        std::fs::create_dir_all(Path::new(&worktree).parent().unwrap()).map_err(|e| err(e.to_string()))?;
        let added = run(
            "git",
            &["worktree", "add", "-b", &branch, &worktree, &base],
            Some(&repo),
        )
        .await;
        if added.is_err() {
            run("git", &["worktree", "add", &worktree, &branch], Some(&repo)).await?;
        }
    }

    let mut prepared = Prepared {
        worktree: worktree.clone(),
        branch: branch.clone(),
        base_ref: base,
        container: None,
        db: None,
        instructions: format!(
            "You work in a git worktree at {worktree} on branch {branch}. Commit your work there. Do not push."
        ),
    };

    if let Some(app) = triage
        .app
        .as_deref()
        .filter(|app| container_running(&format!("pymiddleware-{app}-1")))
    {
        // Mount real app code from the worktree into a sidecar so tests do not touch the shared dev container.
        match sidecar(agents, key, app, &worktree).await {
            Ok((container, db, note)) => {
                prepared.container = Some(container);
                prepared.db = Some(db);
                prepared.instructions.push_str(&format!("\n\n{note}"));
            }
            Err(e) => prepared.instructions.push_str(&format!(
                "\n\nNo sidecar container is available ({e}). Run tests only if you can do so without docker."
            )),
        }
    }
    Ok(prepared)
}

fn container_running(name: &str) -> bool {
    std::process::Command::new("docker")
        .args(["inspect", "--format", "{{.State.Running}}", name])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim() == "true")
        .unwrap_or(false)
}

/// Value of `VAR=` in a `.env` file.
pub fn env_value(content: &str, var: &str) -> Option<String> {
    content
        .lines()
        .find_map(|l| l.trim().strip_prefix(&format!("{var}=")))
        .map(|v| v.trim().trim_matches('"').to_string())
}

pub fn patch_env_template(template: &str, db: &str) -> String {
    template
        .lines()
        .map(|l| {
            if l.starts_with("DB_DATABASE=") {
                format!("DB_DATABASE={db}")
            } else {
                l.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
        + "\n"
}

/// `docker run` arguments for a sidecar built from the inspect output of the app's shared dev container.
pub fn sidecar_run_args(
    inspect: &Value,
    name: &str,
    override_dir: &str,
    worktree_dir: &str,
    patched_template: &str,
) -> Vec<String> {
    let mut args: Vec<String> = ["run", "-d", "--name", name].map(String::from).to_vec();
    if let Some(network) = inspect["NetworkSettings"]["Networks"]
        .as_object()
        .and_then(|n| n.keys().next())
    {
        args.extend(["--network".into(), network.clone()]);
    }
    for host in inspect["HostConfig"]["ExtraHosts"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
    {
        args.extend(["--add-host".into(), host.to_string()]);
    }
    for var in inspect["Config"]["Env"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
    {
        args.extend(["-e".into(), var.to_string()]);
    }
    for mount in inspect["Mounts"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|m| m["Type"] == "bind")
    {
        let (src, dst) = (
            mount["Source"].as_str().unwrap_or_default(),
            mount["Destination"].as_str().unwrap_or_default(),
        );
        if dst.starts_with("/run/aug_") {
            continue; // ingress socket: the sidecar is not routed through nginx
        }
        let src = if dst.ends_with(".env.tmpl") {
            patched_template.to_string()
        } else if let Some(rest) = src.strip_prefix(override_dir) {
            format!("{worktree_dir}{rest}")
        } else {
            src.to_string()
        };
        let mode = if mount["RW"] == false { ":ro" } else { "" };
        args.extend(["-v".into(), format!("{src}:{dst}{mode}")]);
    }
    args.push(inspect["Config"]["Image"].as_str().unwrap_or_default().to_string());
    args
}

async fn sidecar(agents: &Agents, key: &str, app: &str, worktree: &str) -> laravel::Result<(String, String, String)> {
    let shared = format!("pymiddleware-{app}-1");
    let inspect: Value =
        serde_json::from_str(&run("docker", &["inspect", &shared], None).await?).map_err(|e| err(e.to_string()))?;
    let inspect = &inspect[0];

    let env_file = std::fs::read_to_string(format!("{}/.env", agents.pymiddleware()))
        .map_err(|e| err(format!("pymiddleware .env: {e}")))?;
    let var = format!("{}_PHP_BACKEND_CODE_OVERRIDE", app.to_uppercase().replace('-', "_"));
    let override_dir =
        env_value(&env_file, &var).ok_or_else(|| err(format!("{var} is not set in pymiddleware .env")))?;
    let repo_dir = format!("{}/{app}", agents.repos());
    let sub = override_dir.strip_prefix(&repo_dir).unwrap_or_default();
    let worktree_dir = format!("{worktree}{sub}");

    let tmpl_mount = inspect["Mounts"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|m| m["Destination"].as_str().is_some_and(|d| d.ends_with(".env.tmpl")))
        .ok_or_else(|| err("shared container has no .env.tmpl mount"))?;
    let template =
        std::fs::read_to_string(tmpl_mount["Source"].as_str().unwrap_or_default()).map_err(|e| err(e.to_string()))?;
    let source_db = env_value(&template, "DB_DATABASE").ok_or_else(|| err("no DB_DATABASE in env template"))?;
    let db = format!("{}_{}", ident(&source_db), ident(key));
    let patched = format!("{worktree}/../.sidecar-{app}.env.tmpl");
    std::fs::write(&patched, patch_env_template(&template, &db)).map_err(|e| err(e.to_string()))?;

    let name = container_name(key, app);
    let _ = run("docker", &["rm", "-f", &name], None).await;
    clone_schema(&source_db, &db).await?;
    let args = sidecar_run_args(inspect, &name, &override_dir, &worktree_dir, &patched);
    run("docker", &args.iter().map(String::as_str).collect::<Vec<_>>(), None).await?;

    let app_dir = tmpl_mount["Destination"]
        .as_str()
        .unwrap_or_default()
        .trim_end_matches("/.env.tmpl")
        .to_string();
    let note = format!(
        "A sidecar container `{name}` runs the app image with your worktree's code mounted and its own database `{db}`. \
         Run tests and artisan commands with `docker exec {name} php {app_dir}/artisan ...`. Never use the shared pymiddleware containers."
    );
    Ok((name, db, note))
}

async fn clone_schema(source: &str, target: &str) -> laravel::Result<()> {
    if !source
        .chars()
        .chain(target.chars())
        .all(|c| c.is_ascii_alphanumeric() || c == '_')
    {
        return Err(err(format!("refusing database names `{source}` / `{target}`")));
    }
    let mysql = "pymiddleware-mysql-1";
    let create = format!("CREATE DATABASE IF NOT EXISTS `{target}`");
    run(
        "docker",
        &[
            "exec",
            mysql,
            "sh",
            "-c",
            &format!("mysql -uroot -p\"$MYSQL_ROOT_PASSWORD\" -e '{create}'"),
        ],
        None,
    )
    .await?;
    let pipe = format!(
        "mysqldump -uroot -p\"$MYSQL_ROOT_PASSWORD\" --no-data --routines {source} | mysql -uroot -p\"$MYSQL_ROOT_PASSWORD\" {target}"
    );
    run("docker", &["exec", mysql, "sh", "-c", &pipe], None).await?;
    Ok(())
}

/// Removes the sidecar container and its database. The worktree stays so the user can review the work.
pub async fn teardown(run_row: &AgentRun) {
    if let Some(name) = &run_row.container_name {
        let _ = run("docker", &["rm", "-f", name], None).await;
    }
    if let Some(db) = &run_row.db_name {
        let drop = format!("DROP DATABASE IF EXISTS `{db}`");
        let _ = run(
            "docker",
            &[
                "exec",
                "pymiddleware-mysql-1",
                "sh",
                "-c",
                &format!("mysql -uroot -p\"$MYSQL_ROOT_PASSWORD\" -e '{drop}'"),
            ],
            None,
        )
        .await;
    }
}
