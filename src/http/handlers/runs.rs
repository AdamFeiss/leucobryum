use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use serde_json::json;
use tokio::process::Command;

use crate::agents::stream;
use crate::models::{AgentRun, DesiredState, InputKind, InputRequest, RunEvent, RunState, RunTask, Ticket};

const EVENT_LIMIT: u64 = 400;

pub async fn show(run: AgentRun) -> laravel::Result<Page> {
    let ticket = match run.ticket_id {
        Some(id) => Ticket::find(id).await?,
        None => None,
    };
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
    let diff_stat = diff_stat(&run).await;

    Ok(inertia::render(
        "Runs/Show",
        props! { run, ticket, tasks, events, inputs, diff_stat },
    ))
}

async fn diff_stat(run: &AgentRun) -> Option<String> {
    let (dir, base) = (run.worktree_path.as_ref()?, run.base_ref.as_ref()?);
    let out = Command::new("git")
        .args(["diff", "--stat", &format!("{base}...HEAD")])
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
pub async fn push(run: AgentRun) -> laravel::Result<Redirect> {
    let (Some(dir), Some(branch)) = (&run.worktree_path, &run.branch) else {
        return Ok(Redirect::back());
    };
    let has_open_mr = run.existing.as_ref().is_some_and(|e| e["mr"]["state"] == "opened");
    let mut args = vec![
        "push".to_string(),
        "-u".into(),
        "origin".into(),
        format!("HEAD:refs/heads/{branch}"),
    ];
    if !has_open_mr {
        args.extend(["-o".to_string(), "merge_request.create".into()]);
    }
    let out = Command::new("git")
        .args(&args)
        .current_dir(dir)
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
