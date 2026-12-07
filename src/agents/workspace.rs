use std::path::Path;

use serde_json::Value;
use tokio::process::Command;

use crate::agents::triage::Triage;
use crate::config::services::Agents;
use crate::gitlab::{GitLab, Mr, best_mr, find_existing_branch, parse_remote};
use crate::models::AgentRun;
use laravel::model::update;

pub struct Prepared {
    pub worktree: String,
    pub branch: String,
    pub base_ref: String,
    pub container: Option<String>,
    pub db: Option<String>,
    /// Environment notes appended to the agent's system prompt.
    pub instructions: String,
    /// Work that already existed for the ticket (remote branch, merge request). Stored on the run.
    pub existing: Option<serde_json::Value>,
    /// Open review threads and comments from the existing merge request, for the agent's first prompt.
    pub review_context: String,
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
    let started = std::time::Instant::now();
    let out = cmd
        .output()
        .await
        .map_err(|e| err(format!("cannot run {program}: {e}")))?;
    tracing::debug!(
        program,
        args = %args.join(" "),
        cwd = cwd.unwrap_or("."),
        ok = out.status.success(),
        ms = started.elapsed().as_millis() as u64,
        "Ran command"
    );
    if !out.status.success() {
        return Err(err(format!(
            "{program} {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr).trim()
        )));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// Words that make a poor end of a branch name once the title is cut short.
const FILLER: [&str; 22] = [
    "a", "an", "the", "of", "to", "for", "in", "on", "with", "and", "or", "der", "die", "das", "und", "in", "im", "am",
    "mit", "von", "zu", "bei",
];

/// German letters become ASCII, other non-ASCII letters are dropped.
fn ascii_word(word: &str) -> String {
    word.chars()
        .flat_map(|c| match c {
            'ä' => vec!['a', 'e'],
            'ö' => vec!['o', 'e'],
            'ü' => vec!['u', 'e'],
            'Ä' => vec!['A', 'e'],
            'Ö' => vec!['O', 'e'],
            'Ü' => vec!['U', 'e'],
            'ß' => vec!['s', 's'],
            c if c.is_ascii_alphanumeric() => vec![c],
            _ => vec![],
        })
        .collect()
}

/// `PROJ-12` and a title become `PROJ-12_Fix_Login_Bug`: the key, then at most five words and 40 letters, each
/// capitalised, joined with `_`. This is the style of the branches the team already has.
pub fn branch_name(key: &str, title: &str) -> String {
    let mut words: Vec<String> = Vec::new();
    let mut length = 0;
    for word in title.split(|c: char| !c.is_alphanumeric()).map(ascii_word) {
        if word.is_empty() {
            continue;
        }
        if words.len() == 5 || length + word.len() > 40 {
            break;
        }
        length += word.len() + 1;
        let mut chars = word.chars();
        let first = chars.next().map(|c| c.to_ascii_uppercase()).unwrap_or_default();
        words.push(format!("{first}{}", chars.as_str()));
    }
    // Do not end on "in", "der" and the like.
    while words
        .last()
        .is_some_and(|w| FILLER.contains(&w.to_lowercase().as_str()))
    {
        words.pop();
    }
    if words.is_empty() {
        key.to_string()
    } else {
        format!("{key}_{}", words.join("_"))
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

/// Remote branches, newest commit first, without the `origin/` prefix.
async fn remote_branches(repo: &str) -> Vec<String> {
    let out = run(
        "git",
        &[
            "for-each-ref",
            "--sort=-committerdate",
            "--format=%(refname:short)",
            "refs/remotes/origin",
        ],
        Some(repo),
    )
    .await
    .unwrap_or_default();
    out.lines()
        .filter_map(|l| l.strip_prefix("origin/"))
        .filter(|b| *b != "HEAD")
        .map(str::to_string)
        .collect()
}

/// Checks the existing remote branch out into a new worktree. A local branch of that name is reused as it is.
async fn add_existing_worktree(repo: &str, worktree: &str, branch: &str) -> laravel::Result<()> {
    let remote = format!("origin/{branch}");
    let local_exists = run(
        "git",
        &["rev-parse", "--verify", "--quiet", &format!("refs/heads/{branch}")],
        Some(repo),
    )
    .await
    .is_ok();
    if local_exists {
        run("git", &["worktree", "add", worktree, branch], Some(repo)).await?;
        let _ = run("git", &["merge", "--ff-only", &remote], Some(worktree)).await;
    } else {
        run("git", &["worktree", "add", "-b", branch, worktree, &remote], Some(repo)).await?;
    }
    Ok(())
}

pub async fn prepare(agents: &Agents, key: &str, summary: &str, triage: &Triage) -> laravel::Result<Prepared> {
    tracing::info!(ticket = key, repo = %triage.repo, app = triage.app.as_deref(), "Preparing the workspace");
    let repo = format!("{}/{}", agents.repos(), triage.repo);
    if !Path::new(&repo).join(".git").exists() {
        return Err(err(format!("{repo} is not a git repository")));
    }
    let worktree = format!(
        "{}/{}/{}",
        agents.workspace(),
        ident(key).replace('_', "-"),
        triage.repo
    );
    let base = base_ref(&repo).await;

    // Is there work on this ticket already? An open merge request names the branch; else look for a branch with the key.
    let (mr, mr_note) = existing_mr(agents, &repo, key).await;
    let branches = remote_branches(&repo).await;
    let existing_branch = mr
        .as_ref()
        .filter(|m| m.is_open() && branches.contains(&m.source_branch))
        .map(|m| m.source_branch.clone())
        .or_else(|| find_existing_branch(&branches, key));

    let branch = existing_branch.clone().unwrap_or_else(|| {
        format!(
            "feature/{}",
            branch_name(key, triage.branch.as_deref().unwrap_or(summary))
        )
    });
    if !Path::new(&worktree).exists() {
        std::fs::create_dir_all(Path::new(&worktree).parent().unwrap()).map_err(|e| err(e.to_string()))?;
        if existing_branch.is_some() {
            add_existing_worktree(&repo, &worktree, &branch).await?;
        } else if run(
            "git",
            &["worktree", "add", "-b", &branch, &worktree, &base],
            Some(&repo),
        )
        .await
        .is_err()
        {
            run("git", &["worktree", "add", &worktree, &branch], Some(&repo)).await?;
        }
    }

    let mut instructions =
        format!("You work in a git worktree at {worktree} on branch {branch}. Commit your work there. Do not push.");
    let mut review_context = String::new();
    if existing_branch.is_some() {
        instructions.push_str(&format!(
            "\n\nThis ticket already has work: branch `{branch}` exists on the remote and is checked out for you. \
             Continue from it. Read `git log` and the diff against `{base}` first. Do not start over, do not create another branch."
        ));
    }
    if let Some(mr) = &mr {
        instructions.push_str(&format!(
            "\nIts merge request is !{} ({}, {}): {}. Address open review threads by committing to the same branch.",
            mr.iid, mr.state, mr.title, mr.web_url
        ));
        review_context = mr_note;
    }
    let existing =
        (existing_branch.is_some() || mr.is_some()).then(|| serde_json::json!({ "branch": existing_branch, "mr": mr }));

    let mut prepared = Prepared {
        worktree: worktree.clone(),
        branch: branch.clone(),
        base_ref: base,
        container: None,
        db: None,
        instructions,
        existing,
        review_context,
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
    // Dump to a file first. Piping straight into `mysql` deadlocks on MariaDB: the dump holds
    // a read lock on the routines table while the import tries to DROP FUNCTION.
    let pipe = format!(
        "f=$(mktemp) && mysqldump -uroot -p\"$MYSQL_ROOT_PASSWORD\" --no-data --routines --skip-lock-tables {source} > \"$f\" && mysql -uroot -p\"$MYSQL_ROOT_PASSWORD\" {target} < \"$f\"; rc=$?; rm -f \"$f\"; exit $rc"
    );
    run("docker", &["exec", mysql, "sh", "-c", &pipe], None).await?;
    Ok(())
}

/// The repository directory of a run: where its branch lives once the worktree is gone.
pub fn repo_dir(agents: &Agents, run: &AgentRun) -> Option<String> {
    let repo = run.triage.as_ref()?["repo"].as_str()?;
    Some(format!("{}/{repo}", agents.repos()))
}

/// Turns the run's branch back into a normal branch of the repository: removes the worktree, keeps the branch.
/// Git refuses to remove a worktree with uncommitted changes. Then it stays and the run says so.
pub async fn release_worktree(agents: &Agents, run: &mut AgentRun) {
    let (Some(dir), Some(repo), Some(branch)) = (run.worktree_path.clone(), repo_dir(agents, run), run.branch.clone())
    else {
        return;
    };
    match self::run("git", &["worktree", "remove", &dir], Some(&repo)).await {
        Ok(_) => {
            tracing::info!(run = run.id, %branch, %repo, "Worktree removed; the branch is a normal branch again");
            let _ = update!(run {
                worktree_path: None::<String>
            })
            .await;
            let _ = crate::agents::stream::note(
                run,
                "workspace",
                &format!("Worktree removed. `{branch}` is a normal branch in {repo}: check it out there."),
            )
            .await;
        }
        Err(e) => {
            tracing::warn!(run = run.id, error = %e, "Worktree kept");
            let _ = crate::agents::stream::note(run, "workspace", &format!("Worktree kept at {dir}: {e}")).await;
        }
    }
}

/// Removes the sidecar container and its database. Failed and cancelled runs keep their worktree for review.
pub async fn teardown(run_row: &AgentRun) {
    tracing::info!(
        run = run_row.id,
        container = run_row.container_name.as_deref(),
        db = run_row.db_name.as_deref(),
        "Tearing down the environment"
    );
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

/// The ticket's merge request and its open discussions. Failures only cost context, so they are reported as text.
/// The push URL of the repository's `origin`.
pub async fn remote_of(repo: &str) -> Option<String> {
    run("git", &["remote", "get-url", "--push", "origin"], Some(repo))
        .await
        .ok()
}

pub async fn existing_mr(agents: &Agents, repo: &str, key: &str) -> (Option<Mr>, String) {
    let Ok(url) = run("git", &["remote", "get-url", "--push", "origin"], Some(repo)).await else {
        return (None, String::new());
    };
    let Some((host, project)) = parse_remote(&url) else {
        return (None, String::new());
    };
    let gitlab = GitLab::new(agents.glab()).await;
    let mrs = match gitlab.mrs_for(&host, &project, key).await {
        Ok(mrs) => mrs,
        Err(e) => return (None, format!("(Could not look up the merge request: {e})")),
    };
    let Some(mr) = best_mr(&mrs).cloned() else {
        return (None, String::new());
    };
    let text = match gitlab.discussions(&host, &project, mr.iid).await {
        Ok(text) if text.is_empty() => "(no open review threads)".to_string(),
        Ok(text) => text,
        Err(e) => format!("(Could not read the review threads: {e})"),
    };
    (Some(mr), text)
}
