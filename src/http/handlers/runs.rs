use laravel::config::Section;
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use serde_json::json;
use tokio::process::Command;

use crate::agents::{stream, workspace};
use crate::config::services::Agents;
use crate::models::{AgentRun, DesiredState, InputKind, InputRequest, RunEvent, RunState, RunTask, Ticket};

const EVENT_LIMIT: u64 = 400;

pub async fn show(run: AgentRun, agents: Section<Agents>) -> laravel::Result<Page> {
    let ticket = match run.ticket_id {
        Some(id) => Ticket::find(id).await?,
        None => None,
    };
    // Tickets a combined run works on besides the first.
    let extra_tickets: Vec<Ticket> = run.tickets().await?.into_iter().skip(1).collect();
    let tasks = RunTask::query()
        .filter(RunTask::run_id.eq(run.id))
        .order_by(RunTask::position)
        .get()
        .await?;
    let mut events = RunEvent::query()
        .filter(RunEvent::run_id.eq(run.id))
        .order_by(RunEvent::seq.desc())
        .limit(EVENT_LIMIT)
        .get()
        .await?;
    events.reverse();
    let inputs = InputRequest::query()
        .filter(InputRequest::run_id.eq(run.id))
        .order_by(InputRequest::id)
        .get()
        .await?;
    let diff_stat = diff_stat(&agents, &run).await;

    Ok(inertia::render(
        "Runs/Show",
        props! { run, ticket, extra_tickets, tasks, events, inputs, diff_stat },
    ))
}

/// Where git commands for the run's branch go: its worktree, or the repository once the worktree is gone.
fn work_dir(agents: &Agents, run: &AgentRun) -> Option<String> {
    run.worktree_path.clone().or_else(|| workspace::repo_dir(agents, run))
}

async fn diff_stat(agents: &Agents, run: &AgentRun) -> Option<String> {
    let (dir, base) = (work_dir(agents, run)?, run.base_ref.as_ref()?);
    // Without a worktree `HEAD` is not the run's branch, so name the branch.
    let head = if run.worktree_path.is_some() {
        "HEAD"
    } else {
        run.branch.as_deref()?
    };
    let out = Command::new("git")
        .args(["diff", "--stat", &format!("{base}...{head}")])
        .current_dir(dir)
        .output()
        .await
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

pub async fn create_form() -> Page {
    inertia::render("Runs/New", props! {})
}

#[laravel::input]
#[validate(anyone)]
pub struct NewRun {
    #[validate(required)]
    prompt: String,
    repo: Option<String>,
    app: Option<String>,
    kind: Option<String>,
}

/// A free-form run, not tied to a ticket. Giving a repo skips the triage step.
pub async fn store(Valid(form): Valid<NewRun>) -> laravel::Result<Redirect> {
    let triage = form.repo.filter(|r| !r.trim().is_empty()).map(|repo| {
        json!({ "repo": repo.trim(), "kind": form.kind.as_deref().unwrap_or("implement"), "app": form.app.filter(|a| !a.trim().is_empty()), "plan": "" })
    });
    let run = create!(AgentRun {
        prompt: form.prompt,
        triage
    })
    .await?;
    Ok(Redirect::to(format!("/runs/{}", run.id)))
}

async fn set_desired(mut run: AgentRun, desired: DesiredState) -> laravel::Result<Redirect> {
    update!(run { desired_state: desired }).await?;
    Ok(Redirect::back())
}

pub async fn pause(run: AgentRun) -> laravel::Result<Redirect> {
    set_desired(run, DesiredState::Pause).await
}

pub async fn resume(run: AgentRun) -> laravel::Result<Redirect> {
    set_desired(run, DesiredState::Run).await
}

pub async fn cancel(run: AgentRun) -> laravel::Result<Redirect> {
    set_desired(run, DesiredState::Cancel).await
}

/// Starts a failed run over. The worktree and triage are reused.
pub async fn retry(mut run: AgentRun) -> laravel::Result<Redirect> {
    if run.state == RunState::Failed {
        update!(run {
            state: RunState::Approved,
            desired_state: DesiredState::Run,
            error: None::<String>,
            finished_at: None::<laravel::time::Timestamp>
        })
        .await?;
    }
    Ok(Redirect::back())
}

/// Pushes the run's branch. A new branch also asks GitLab to open a merge request (push options);
/// a branch that already has an open merge request only updates it.
pub async fn push(run: AgentRun, agents: Section<Agents>) -> laravel::Result<Redirect> {
    let (Some(dir), Some(branch)) = (work_dir(&agents, &run), &run.branch) else {
        return Ok(Redirect::back());
    };
    let source = if run.worktree_path.is_some() {
        "HEAD"
    } else {
        branch.as_str()
    };
    let has_open_mr = run.existing.as_ref().is_some_and(|e| e["mr"]["state"] == "opened");
    let mut args = vec![
        "push".to_string(),
        "-u".into(),
        "origin".into(),
        format!("{source}:refs/heads/{branch}"),
    ];
    if !has_open_mr {
        args.extend(["-o".to_string(), "merge_request.create".into()]);
    }
    let out = Command::new("git")
        .args(&args)
        .current_dir(&dir)
        .output()
        .await
        .map_err(|e| laravel::Error::msg(e.to_string()))?;
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    stream::note(
        &run,
        if out.status.success() { "push" } else { "push_failed" },
        text.trim(),
    )
    .await?;
    if out.status.success() {
        record_mr(&agents, run, &text).await?;
    }
    Ok(Redirect::back())
}

/// Remembers the merge request of the pushed branch, so the run page can link to it. GitLab prints its address when
/// the push opens one; a later push says nothing, so then GitLab is asked.
async fn record_mr(agents: &Agents, mut run: AgentRun, push_output: &str) -> laravel::Result<()> {
    let mr = match mr_in_output(push_output) {
        Some((iid, web_url)) => Some(json!({
            "iid": iid, "title": "", "state": "opened", "web_url": web_url,
            "source_branch": run.branch.clone().unwrap_or_default()
        })),
        None => {
            let key = match run.ticket_id {
                Some(id) => Ticket::find(id).await?.map(|t| t.jira_key),
                None => None,
            };
            match (key, workspace::repo_dir(agents, &run)) {
                (Some(key), Some(repo)) => workspace::existing_mr(agents, &repo, &key)
                    .await
                    .0
                    .filter(|mr| Some(&mr.source_branch) == run.branch.as_ref())
                    .map(|mr| {
                        json!({
                            "iid": mr.iid, "title": mr.title, "state": mr.state, "web_url": mr.web_url,
                            "source_branch": mr.source_branch
                        })
                    }),
                _ => None,
            }
        }
    };
    let mut existing = run.existing.clone().unwrap_or_else(|| json!({ "branch": run.branch }));
    existing["pushed_at"] = json!(laravel::now().to_string());
    if let Some(mr) = mr {
        existing["mr"] = mr;
    }
    update!(run {
        existing: Some(existing)
    })
    .await?;
    Ok(())
}

/// The merge request address in GitLab's push output: `.../merge_requests/290`.
pub fn mr_in_output(output: &str) -> Option<(i64, String)> {
    output.split_whitespace().find_map(|word| {
        let (_, iid) = word.rsplit_once("/merge_requests/")?;
        let iid: i64 = iid.trim_end_matches(|c: char| !c.is_ascii_digit()).parse().ok()?;
        Some((iid, word.to_string()))
    })
}

#[laravel::input]
#[validate(anyone)]
pub struct Answer {
    #[validate(required)]
    answer: String,
}

/// Answers every open permission request of the run at once ("Allow all" / "Deny all").
pub async fn answer_permissions(run: AgentRun, Valid(form): Valid<Answer>) -> laravel::Result<Redirect> {
    if !["allow", "deny"].contains(&form.answer.as_str()) {
        return Err(laravel::abort(422));
    }
    let open = InputRequest::query()
        .filter(
            InputRequest::run_id.eq(run.id)
                & InputRequest::kind.eq(InputKind::Permission)
                & InputRequest::answer.is_null(),
        )
        .get()
        .await?;
    for mut input in open {
        update!(input {
            answer: Some(form.answer.clone()),
            answered_at: Some(laravel::now())
        })
        .await?;
    }
    Ok(Redirect::back())
}

pub async fn answer(run: AgentRun, mut input: InputRequest, Valid(form): Valid<Answer>) -> laravel::Result<Redirect> {
    if input.run_id != run.id {
        return Err(laravel::abort(404));
    }
    if input.answer.is_none() {
        update!(input {
            answer: Some(form.answer),
            answered_at: Some(laravel::now())
        })
        .await?;
    }
    let _ = InputKind::Question;
    Ok(Redirect::back())
}

/// What "Open in editor" has to do for a run.
#[derive(Debug, PartialEq)]
pub enum EditorPlan {
    /// The branch is checked out in a worktree: open that.
    Worktree(String),
    /// The branch is already checked out in the repository: open the repository.
    Repository(String),
    /// Check the branch out in the repository, then open it.
    Checkout { repo: String, branch: String },
}

/// Decides where the editor opens. `current` is the branch checked out in the repository.
pub fn editor_plan(worktree: Option<&str>, repo: &str, branch: &str, current: &str) -> EditorPlan {
    match worktree {
        Some(dir) => EditorPlan::Worktree(dir.to_string()),
        None if current == branch => EditorPlan::Repository(repo.to_string()),
        None => EditorPlan::Checkout {
            repo: repo.to_string(),
            branch: branch.to_string(),
        },
    }
}

async fn git_in(dir: &str, args: &[&str]) -> Result<String, String> {
    let out = Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .await
        .map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

/// Opens the run's branch in the editor on this machine. Once the worktree is gone the branch is checked out in the
/// repository first, unless that would lose work: then the run says what is in the way.
pub async fn open_editor(run: AgentRun, agents: Section<Agents>) -> laravel::Result<Redirect> {
    let Some(branch) = run.branch.clone() else {
        return Ok(Redirect::back());
    };
    let result = async {
        let repo = workspace::repo_dir(&agents, &run).ok_or("The run has no repository.")?;
        let current = git_in(&repo, &["branch", "--show-current"]).await.unwrap_or_default();
        let target = match editor_plan(run.worktree_path.as_deref(), &repo, &branch, &current) {
            EditorPlan::Worktree(dir) | EditorPlan::Repository(dir) => dir,
            EditorPlan::Checkout { repo, branch } => {
                let dirty = git_in(&repo, &["status", "--porcelain"]).await?;
                if !dirty.is_empty() {
                    return Err(format!(
                        "{repo} has uncommitted changes on '{current}'. Commit or stash them, then try again."
                    ));
                }
                git_in(&repo, &["checkout", &branch]).await?;
                repo
            }
        };
        Command::new(agents.editor())
            .arg(&target)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .map_err(|e| format!("Cannot start {}: {e}", agents.editor()))?;
        Ok::<_, String>(target)
    }
    .await;
    match result {
        Ok(target) => {
            stream::note(
                &run,
                "workspace",
                &format!("Opened {target} on `{branch}` in the editor."),
            )
            .await?
        }
        Err(e) => stream::note(&run, "error", &format!("Cannot open the editor: {e}")).await?,
    }
    Ok(Redirect::back())
}
