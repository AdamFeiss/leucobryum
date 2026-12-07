use laravel::config::Section;
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::json;
use tokio::process::Command;

pub use crate::agents::publish::mr_in_output;
use crate::agents::publish::work_dir;
use crate::agents::{claude, publish, stream, supervisor, workspace};
use crate::config::services::Agents;
use crate::models::{AgentRun, DesiredState, InboxState, InputKind, InputRequest, RunEvent, RunState, RunTask, Ticket};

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

/// `?ticket=<id>` makes it the form for a custom run on that ticket.
#[laravel::query]
pub struct NewRunQuery {
    ticket: Option<i64>,
}

pub async fn create_form(Query(query): Query<NewRunQuery>) -> laravel::Result<Page> {
    let ticket = match query.ticket {
        Some(id) => Ticket::find(id).await?.filter(|t| t.inbox_state == InboxState::Pending),
        None => None,
    };
    Ok(inertia::render("Runs/New", props! { ticket }))
}

#[laravel::input]
#[validate(anyone)]
pub struct NewRun {
    #[validate(required)]
    prompt: String,
    repo: Option<String>,
    app: Option<String>,
    kind: Option<String>,
    /// A pending inbox ticket: the run works on it, and `prompt` holds the extra instructions.
    ticket_id: Option<i64>,
    /// Extra `claude` flags for the run's agent, for example `--model opus`.
    flags: Option<String>,
}

/// The flags to store: none when the field is empty, and an error when they cannot be split into arguments.
fn clean_flags(flags: Option<&str>) -> laravel::Result<Option<String>> {
    let flags = flags.map(str::trim).filter(|f| !f.is_empty());
    if let Some(Err(message)) = flags.map(claude::split_flags) {
        invalid!(flags => message);
    }
    Ok(flags.map(str::to_string))
}

/// The triage a form describes. No repo means triage has to run first.
fn form_triage(form: &NewRun, plan: &str) -> Option<serde_json::Value> {
    let repo = form.repo.as_deref().map(str::trim).filter(|r| !r.is_empty())?;
    let app = form.app.as_deref().map(str::trim).filter(|a| !a.is_empty());
    Some(json!({ "repo": repo, "kind": form.kind.as_deref().unwrap_or("implement"), "app": app, "plan": plan }))
}

/// A free-form run, not tied to a ticket. Giving a repo skips the triage step.
pub async fn store(Valid(form): Valid<NewRun>) -> laravel::Result<Redirect> {
    let triage = form_triage(&form, "");
    let flags = clean_flags(form.flags.as_deref())?;
    let ticket = match form.ticket_id {
        Some(id) => Ticket::find(id).await?.filter(|t| t.inbox_state == InboxState::Pending),
        None => None,
    };
    let run = match ticket {
        Some(mut ticket) => {
            let prompt = format!(
                "{}\n\nAdditional instructions:\n{}",
                AgentRun::prompt_for(&ticket),
                form.prompt.trim()
            );
            let run = create!(AgentRun {
                ticket_id: ticket.id,
                prompt,
                triage,
                flags
            })
            .await?;
            update!(ticket {
                inbox_state: InboxState::Approved
            })
            .await?;
            run
        }
        None => {
            create!(AgentRun {
                prompt: form.prompt,
                triage,
                flags
            })
            .await?
        }
    };
    Ok(Redirect::to(format!("/runs/{}", run.id)))
}

#[laravel::input]
#[validate(anyone)]
pub struct EditRun {
    #[validate(required)]
    prompt: String,
    repo: Option<String>,
    app: Option<String>,
    kind: Option<String>,
    flags: Option<String>,
    restart: Option<bool>,
}

/// States in which a run can be edited: nothing is working on it.
fn editable(state: RunState) -> bool {
    matches!(state, RunState::Approved | RunState::Failed | RunState::Cancelled)
}

/// Changes the prompt and target of a run that is not running. `restart=1` also starts it over.
pub async fn update(mut run: AgentRun, Valid(edit): Valid<EditRun>) -> laravel::Result<Redirect> {
    let form = NewRun {
        prompt: edit.prompt,
        repo: edit.repo,
        app: edit.app,
        kind: edit.kind,
        ticket_id: None,
        flags: edit.flags,
    };
    let flags = clean_flags(form.flags.as_deref())?;
    if !editable(run.state) {
        return Err(laravel::abort(422));
    }
    let old_repo = run.triage.as_ref().and_then(|t| t["repo"].as_str()).map(str::to_string);
    let plan = run
        .triage
        .as_ref()
        .and_then(|t| t["plan"].as_str())
        .unwrap_or("")
        .to_string();
    let triage = form_triage(&form, &plan);
    let new_repo = triage.as_ref().and_then(|t| t["repo"].as_str()).map(str::to_string);
    if run.worktree_path.is_some() && old_repo != new_repo {
        invalid!(repo => "The run already has a worktree in another repository. Delete the run and create a new one.");
    }
    update!(run {
        prompt: form.prompt,
        triage,
        flags
    })
    .await?;
    if edit.restart.unwrap_or(false) {
        restart(&mut run).await?;
    }
    Ok(Redirect::back())
}

/// Runs in these states can be deleted: nothing is working on them.
fn deletable(state: RunState) -> bool {
    editable(state) || state == RunState::Completed
}

/// Removes the run, its worktree and its environment. Tickets only it used go back to the inbox.
pub async fn destroy(mut run: AgentRun, agents: Section<Agents>) -> laravel::Result<Redirect> {
    if !deletable(run.state) {
        return Err(laravel::abort(422));
    }
    workspace::release_worktree(&agents, &mut run).await;
    workspace::teardown(&run).await;
    let tickets = run.tickets().await?;
    run.delete().await?;
    for mut ticket in tickets {
        let still_used = AgentRun::query()
            .filter(AgentRun::ticket_id.eq(ticket.id))
            .count()
            .await?
            > 0;
        if ticket.inbox_state == InboxState::Approved && !still_used {
            update!(ticket {
                inbox_state: InboxState::Pending
            })
            .await?;
        }
    }
    Ok(Redirect::to("/"))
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
    restart(&mut run).await?;
    Ok(Redirect::back())
}

async fn restart(run: &mut AgentRun) -> laravel::Result<()> {
    if matches!(run.state, RunState::Failed | RunState::Cancelled) {
        update!(run {
            state: RunState::Approved,
            desired_state: DesiredState::Run,
            error: None::<String>,
            finished_at: None::<laravel::time::Timestamp>
        })
        .await?;
    }
    Ok(())
}

#[laravel::input]
#[validate(anyone)]
pub struct Message {
    #[validate(required)]
    text: String,
}

/// Sends a message to a finished run. The agent's session continues with it, in a recreated worktree.
pub async fn message(mut run: AgentRun, Valid(form): Valid<Message>) -> laravel::Result<Redirect> {
    if !deletable(run.state) || run.state == RunState::Approved || run.session_id.is_none() {
        return Err(laravel::abort(422));
    }
    create!(InputRequest {
        run_id: run.id,
        kind: InputKind::Question,
        question: supervisor::FOLLOW_UP.to_string(),
        answer: Some(form.text),
        answered_at: Some(laravel::now())
    })
    .await?;
    update!(run {
        state: RunState::Approved,
        desired_state: DesiredState::Run,
        error: None::<String>,
        finished_at: None::<laravel::time::Timestamp>
    })
    .await?;
    Ok(Redirect::back())
}

/// Pushes the run's branch by hand (the "Push & open MR" button). See [`publish::push_branch`].
pub async fn push(run: AgentRun, agents: Section<Agents>) -> laravel::Result<Redirect> {
    publish::push_branch(&agents, run).await?;
    Ok(Redirect::back())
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
