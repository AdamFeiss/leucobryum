use std::collections::HashSet;
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use laravel::model::{create, update};
use laravel::prelude::*;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::process::Command;

use crate::agents::claude::{self, AgentArgs, DEFAULT_ALLOWED_TOOLS};
use crate::agents::{Kind, skills, stream, triage, workspace};
use crate::config::services::{Agents, Jira};
use crate::connectors::{self, Step};
use crate::jira;
use crate::models::{AgentRun, DesiredState, InputKind, InputRequest, RunEvent, RunState, Setting, Ticket};

#[derive(Clone)]
pub struct Context {
    pub agents: Agents,
    pub jira: Jira,
    /// Ids of runs that have a live task in this supervisor.
    driven: Arc<Mutex<HashSet<i64>>>,
    shutting_down: Arc<AtomicBool>,
}

impl Context {
    pub fn new(agents: Agents, jira: Jira) -> Self {
        Self {
            agents,
            jira,
            driven: Default::default(),
            shutting_down: Default::default(),
        }
    }

    /// Jira credentials: the connector's, with `JIRA_*` filling what it lacks. Read per call, so a token saved in the
    /// UI applies without a restart.
    async fn jira(&self) -> Jira {
        connectors::jira(&self.jira).await
    }

    fn claim(&self, id: i64) -> bool {
        self.driven.lock().unwrap().insert(id)
    }

    fn release(&self, id: i64) {
        self.driven.lock().unwrap().remove(&id);
    }

    fn driven_count(&self) -> usize {
        self.driven.lock().unwrap().len()
    }

    /// Stops starting runs and parks the running ones as `paused`; they resume on the next start.
    pub fn begin_shutdown(&self) {
        self.shutting_down.store(true, Ordering::SeqCst);
    }

    pub fn is_shutting_down(&self) -> bool {
        self.shutting_down.load(Ordering::SeqCst)
    }

    /// Waits until no run is driven any more. Returns `false` on timeout.
    pub async fn wait_idle(&self, timeout: Duration) -> bool {
        let deadline = tokio::time::Instant::now() + timeout;
        while self.driven_count() > 0 {
            if tokio::time::Instant::now() >= deadline {
                return false;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        true
    }

    pub fn is_driven(&self, id: i64) -> bool {
        self.driven.lock().unwrap().contains(&id)
    }
}

/// Runs left in an active state by a previous supervisor have no process any more. Park them as paused.
pub async fn recover_orphans(ctx: &Context) -> laravel::Result<()> {
    for state in [
        RunState::Triaging,
        RunState::Preparing,
        RunState::Running,
        RunState::Finalizing,
    ] {
        for mut run in AgentRun::query().filter(AgentRun::state.eq(state)).get().await? {
            if !ctx.is_driven(run.id) {
                tracing::warn!(run = run.id, state = ?state, "Run was active when the supervisor started; parked as paused");
                update!(run {
                    state: RunState::Paused,
                    error: Some("Supervisor restarted. Resume to continue.".to_string())
                })
                .await?;
            }
        }
    }
    Ok(())
}

/// One reconcile pass: start approved runs (up to the cap), resume paused runs the user wants running,
/// and resume runs whose questions are all answered.
pub async fn tick(ctx: &Context) -> laravel::Result<()> {
    if ctx.is_shutting_down() {
        return Ok(());
    }
    let cap = Setting::number("agents.max_concurrent", 2).await? as usize;

    let mut candidates = AgentRun::query()
        .filter(AgentRun::state.eq(RunState::Approved))
        .order_by(AgentRun::id)
        .get()
        .await?;
    candidates.extend(
        AgentRun::query()
            .filter(AgentRun::state.eq(RunState::Paused) & AgentRun::desired_state.eq(DesiredState::Run))
            .order_by(AgentRun::id)
            .get()
            .await?,
    );
    for run in AgentRun::query()
        .filter(AgentRun::state.eq(RunState::WaitingInput))
        .order_by(AgentRun::id)
        .get()
        .await?
    {
        if !ctx.is_driven(run.id) && questions_answered(run.id).await? {
            candidates.push(run);
        }
    }

    for run in candidates {
        if run.desired_state == DesiredState::Cancel {
            cancel_idle(run).await?;
            continue;
        }
        if ctx.driven_count() >= cap {
            tracing::debug!(run = run.id, cap, "Concurrency cap reached; run waits");
            break;
        }
        if !ctx.claim(run.id) {
            continue;
        }
        tracing::info!(run = run.id, state = ?run.state, "Starting run");
        let ctx = ctx.clone();
        laravel::task::spawn(async move {
            let id = run.id;
            if let Err(e) = drive(&ctx, run).await {
                fail(id, &e.to_string()).await;
            }
            ctx.release(id);
        });
    }
    Ok(())
}

async fn questions_answered(run_id: i64) -> laravel::Result<bool> {
    let questions = InputRequest::query()
        .filter(InputRequest::run_id.eq(run_id) & InputRequest::kind.eq(InputKind::Question))
        .get()
        .await?;
    Ok(!questions.is_empty() && questions.iter().all(|q| q.answer.is_some()))
}

async fn cancel_idle(mut run: AgentRun) -> laravel::Result<()> {
    tracing::info!(run = run.id, "Cancelling a run that was not running");
    workspace::teardown(&run).await;
    update!(run {
        state: RunState::Cancelled,
        finished_at: Some(laravel::now())
    })
    .await?;
    Ok(())
}

async fn fail(run_id: i64, message: &str) {
    tracing::error!(run = run_id, error = message, "Run failed");
    if let Ok(mut run) = AgentRun::find_or_fail(run_id).await {
        let _ = stream::note(&run, "error", message).await;
        let _ = update!(run {
            state: RunState::Failed,
            error: Some(message.to_string()),
            finished_at: Some(laravel::now())
        })
        .await;
        workspace::teardown(&run).await;
    }
}

enum Exit {
    Finished(bool),
    Paused,
    Cancelled,
}

async fn drive(ctx: &Context, mut run: AgentRun) -> laravel::Result<()> {
    let resuming = run.session_id.is_some() && matches!(run.state, RunState::Paused | RunState::WaitingInput);

    if !resuming {
        let ticket = match run.ticket_id {
            Some(id) => Some(Ticket::find_or_fail(id).await?),
            None => None,
        };
        let key = ticket
            .as_ref()
            .map_or_else(|| format!("run-{}", run.id), |t| t.jira_key.clone());
        let summary = ticket.as_ref().map_or_else(
            || run.prompt.lines().next().unwrap_or("").to_string(),
            |t| t.summary.clone(),
        );

        if run.triage.is_none() {
            update!(run {
                state: RunState::Triaging,
                error: None::<String>
            })
            .await?;
            let found = triage::run(&ctx.agents, &run.prompt)
                .await
                .map_err(laravel::Error::msg)?;
            let value = serde_json::to_value(&found).map_err(|e| laravel::Error::msg(e.to_string()))?;
            update!(run { triage: Some(value) }).await?;
        }
        let found: triage::Triage = serde_json::from_value(run.triage.clone().unwrap_or_default())
            .map_err(|e| laravel::Error::msg(e.to_string()))?;

        update!(run {
            state: RunState::Preparing,
            error: None::<String>
        })
        .await?;
        let prepared = workspace::prepare(&ctx.agents, &key, &summary, &found).await?;
        let token = run
            .mcp_token
            .clone()
            .unwrap_or_else(|| uuid::Uuid::new_v4().simple().to_string());
        update!(run {
            worktree_path: Some(prepared.worktree.clone()),
            branch: Some(prepared.branch.clone()),
            base_ref: Some(prepared.base_ref.clone()),
            container_name: prepared.container.clone(),
            db_name: prepared.db.clone(),
            mcp_token: Some(token),
            existing: prepared.existing.clone(),
        })
        .await?;
        run_workflow(ctx, &run, "run.started").await;
        let system = format!(
            "{}{}",
            system_prompt(&found, &prepared.instructions),
            skills::load(&ctx.agents.skills())
        );
        // A message the user sent to a finished run: the agent's session continues in the recreated worktree.
        if run.session_id.is_some() && last_is_follow_up(run.id).await? {
            let prompt = resume_prompt(run.id).await?;
            return finish(ctx, run, &system, &prompt, true).await;
        }
        let mut prompt = run.prompt.clone();
        let extra = first_prompt_context(ctx, &run, &prepared.review_context).await;
        if !extra.is_empty() {
            prompt.push_str("\n\n---\n");
            prompt.push_str(&extra);
        }
        return finish(ctx, run, &system, &prompt, false).await;
    }

    let found: triage::Triage = serde_json::from_value(run.triage.clone().unwrap_or_default())
        .map_err(|e| laravel::Error::msg(e.to_string()))?;
    let system = format!("{}{}", system_prompt(&found, ""), skills::load(&ctx.agents.skills()));
    if accepted_no_changes(run.id).await? {
        tracing::info!(run = run.id, "The user closed a run that made no changes");
        return complete(ctx, &mut run).await;
    }
    let prompt = resume_prompt(run.id).await?;
    finish(ctx, run, &system, &prompt, true).await
}

/// The question the user sees when an implement run ends without a commit.
pub const NO_CHANGES_QUESTION: &str = "The agent finished, but it made no commit.";
/// The answer that closes such a run as it is. Any other answer is sent to the agent.
pub const ACCEPT_NO_CHANGES: &str = "Nothing to change. Close the run.";

fn is_implement(run: &AgentRun) -> bool {
    run.triage
        .as_ref()
        .and_then(|t| t["kind"].as_str())
        .unwrap_or("implement")
        == "implement"
}

/// An implement run that produced nothing is not done. Ask the user what to do instead of completing it.
async fn ask_about_no_changes(run: &AgentRun) -> laravel::Result<()> {
    let reported = reported_by_agent(run).await?;
    let question = format!(
        "{NO_CHANGES_QUESTION}\n\nWhat the agent reported:\n\n{reported}\n\nTell it what to do next, or close the run."
    );
    let options = Some(serde_json::json!([ACCEPT_NO_CHANGES]));
    create!(InputRequest {
        run_id: run.id,
        kind: InputKind::Question,
        question,
        options
    })
    .await?;
    tracing::info!(run = run.id, "No commit on the branch; the run waits for the user");
    let mut run = AgentRun::find_or_fail(run.id).await?;
    update!(run {
        state: RunState::WaitingInput
    })
    .await?;
    Ok(())
}

/// What the agent said at the end: its submitted summary, else the final text of its last turn. An agent that ends
/// with a question to the user in plain text (not through `ask_user`) never submits a summary.
async fn reported_by_agent(run: &AgentRun) -> laravel::Result<String> {
    if let Some(summary) = run.result.as_ref().and_then(|r| r["summary_md"].as_str()) {
        return Ok(summary.to_string());
    }
    let recent = RunEvent::query()
        .filter(RunEvent::run_id.eq(run.id))
        .order_by(RunEvent::seq.desc())
        .limit(20)
        .get()
        .await?;
    let last_text = recent
        .iter()
        .filter(|e| e.kind.starts_with("result"))
        .find_map(|e| e.payload["result"].as_str().map(str::trim).filter(|t| !t.is_empty()));
    Ok(last_text.unwrap_or("The agent gave no summary.").to_string())
}

async fn accepted_no_changes(run_id: i64) -> laravel::Result<bool> {
    let last = InputRequest::query()
        .filter(InputRequest::run_id.eq(run_id) & InputRequest::kind.eq(InputKind::Question))
        .order_by(InputRequest::id.desc())
        .first()
        .await?;
    Ok(last.is_some_and(|q| q.answer.as_deref() == Some(ACCEPT_NO_CHANGES)))
}

async fn finish(ctx: &Context, mut run: AgentRun, system: &str, prompt: &str, resume: bool) -> laravel::Result<()> {
    if ctx.is_shutting_down() {
        update!(run {
            state: RunState::Paused
        })
        .await?;
        return Ok(());
    }
    match run_agent(ctx, &mut run, system, prompt, resume).await? {
        Exit::Cancelled => {
            tracing::info!(run = run.id, "Run cancelled");
            workspace::teardown(&run).await;
            update!(run {
                state: RunState::Cancelled,
                finished_at: Some(laravel::now())
            })
            .await?;
        }
        Exit::Paused => {
            tracing::info!(run = run.id, "Run paused");
            update!(run {
                state: RunState::Paused
            })
            .await?;
        }
        Exit::Finished(false) => {
            let error = last_error(run.id).await?;
            return Err(laravel::Error::msg(error));
        }
        Exit::Finished(true) => {
            let open = InputRequest::query()
                .filter(
                    InputRequest::run_id.eq(run.id)
                        & InputRequest::kind.eq(InputKind::Question)
                        & InputRequest::answer.is_null(),
                )
                .count()
                .await?;
            if open > 0 {
                tracing::info!(run = run.id, open, "Agent asked a question; run waits for the user");
                update!(run {
                    state: RunState::WaitingInput
                })
                .await?;
            } else if is_implement(&run) && commits_ahead(&run).await == Some(0) {
                ask_about_no_changes(&run).await?;
            } else {
                complete(ctx, &mut run).await?;
            }
        }
    }
    Ok(())
}

async fn complete(ctx: &Context, run: &mut AgentRun) -> laravel::Result<()> {
    tracing::info!(run = run.id, "Agent finished; finalizing");
    update!(run {
        state: RunState::Finalizing
    })
    .await?;
    run_workflow(ctx, run, "run.completed").await;
    workspace::teardown(run).await;
    workspace::release_worktree(&ctx.agents, run).await;
    update!(run {
        state: RunState::Completed,
        finished_at: Some(laravel::now())
    })
    .await?;
    tracing::info!(run = run.id, cost_usd = run.cost_usd, "Run completed");
    Ok(())
}

async fn last_error(run_id: i64) -> laravel::Result<String> {
    let events = crate::models::RunEvent::query()
        .filter(crate::models::RunEvent::run_id.eq(run_id))
        .order_by(crate::models::RunEvent::seq.desc())
        .limit(20)
        .get()
        .await?;
    Ok(events
        .iter()
        .find_map(|e| {
            let text = e.payload["text"].as_str().or_else(|| e.payload["result"].as_str())?;
            (e.kind == "runner.stderr" || e.payload["is_error"] == true).then(|| text.to_string())
        })
        .unwrap_or_else(|| "agent process failed".to_string()))
}

fn system_prompt(triage: &triage::Triage, environment: &str) -> String {
    let goal = match triage.kind {
        Kind::Explore => {
            "This ticket asks you to investigate. Document your findings in `findings_md` when you submit the result."
        }
        Kind::Implement => "This ticket asks you to change code. Implement it, run the relevant tests and commit.",
    };
    format!(
        "You are an automated agent run by leucobryum. {goal}\n\
         {RULES}\n\
         Plan from triage: {}\n{environment}",
        triage.plan
    )
}

/// Rules every agent gets, whatever the ticket says.
pub const RULES: &str = "Rules:\n\
    - Write everything in English: progress updates, questions, results, commit messages, code comments and Jira \
    comments. The ticket and the code base may be German; your own text is not.\n\
    - Use the `runner` MCP tools: `report_progress` for short status updates, `ask_user` to ask the human, \
    `submit_result` when the work is finished.\n\
    - Do not hand a ticket back. When the requirements are unclear, when the ticket seems to be done already, \
    when what you find does not match the ticket, or when you must choose between options, call `ask_user` with \
    your finding and the options, then end your turn immediately. You are resumed with the answer.\n\
    - Nobody reads your plain text replies while you work. Never end a turn with a question, a proposal or a \
    request for approval in plain text, whatever a skill or instruction says (\"Approve X?\", \"Which number?\"). \
    Put it in `ask_user`, with the proposal in the question and the choices as options.\n\
    - Call `submit_result` only when you did what the ticket asks and committed it (implement tickets), or \
    documented your findings (explore tickets).";

/// The "question" under which a message to a finished run is stored. Its answer is the message.
pub const FOLLOW_UP: &str = "Message from the user to the finished run.";

async fn last_question(run_id: i64) -> laravel::Result<Option<InputRequest>> {
    InputRequest::query()
        .filter(InputRequest::run_id.eq(run_id) & InputRequest::kind.eq(InputKind::Question))
        .order_by(InputRequest::id.desc())
        .first()
        .await
}

async fn last_is_follow_up(run_id: i64) -> laravel::Result<bool> {
    Ok(last_question(run_id)
        .await?
        .is_some_and(|q| q.question == FOLLOW_UP && q.answer.is_some()))
}

async fn resume_prompt(run_id: i64) -> laravel::Result<String> {
    if let Some(q) = last_question(run_id).await?.filter(|q| q.question == FOLLOW_UP)
        && let Some(message) = q.answer
    {
        return Ok(format!("The user wrote to you after your last turn:\n\n{message}"));
    }
    let answered = InputRequest::query()
        .filter(InputRequest::run_id.eq(run_id) & InputRequest::kind.eq(InputKind::Question))
        .order_by(InputRequest::id)
        .get()
        .await?;
    let answers: Vec<String> = answered
        .iter()
        .filter_map(|q| Some(format!("Q: {}\nA: {}", q.question, q.answer.as_ref()?)))
        .collect();
    Ok(if answers.is_empty() {
        "Continue where you left off.".to_string()
    } else {
        format!("The user answered your questions:\n\n{}", answers.join("\n\n"))
    })
}

/// The ticket's live Jira status, falling back to the one stored at the last poll.
async fn live_status(ctx: &Context, ticket: &Ticket) -> String {
    jira::status(&ctx.jira().await, &ticket.jira_key)
        .await
        .unwrap_or_else(|_| ticket.jira_status.clone())
}

/// Jira status and comments plus review threads of an existing merge request, for the agent's first prompt.
async fn first_prompt_context(ctx: &Context, run: &AgentRun, review: &str) -> String {
    let mut out = String::new();
    for ticket in run.tickets().await.unwrap_or_default() {
        out.push_str(&format!(
            "{} Jira status: {}\n",
            ticket.jira_key,
            live_status(ctx, &ticket).await
        ));
        if let Ok(comments) = jira::comments(&ctx.jira().await, &ticket.jira_key, 15).await
            && !comments.is_empty()
        {
            out.push_str(&format!(
                "\n{} Jira comments, oldest first:\n{}\n",
                ticket.jira_key,
                jira::format_comments(&comments)
            ));
        }
    }
    if !review.is_empty() {
        out.push_str(&format!("\nMerge request review:\n{review}"));
    }
    out
}

pub use crate::connectors::DEFAULT_VIA;

/// Runs the workflow steps of the connectors for an event, in order. A step that fails only leaves a note on the run:
/// a Jira or GitLab problem must not fail the work the agent did.
async fn run_workflow(ctx: &Context, run: &AgentRun, event: &str) {
    for step in connectors::steps_for(event).await {
        match step.action.as_str() {
            "jira.transition" => {
                for ticket in run.tickets().await.unwrap_or_default() {
                    jira_transition(ctx, run, &ticket, &step).await;
                }
            }
            "jira.comment_findings" => {
                for ticket in run.tickets().await.unwrap_or_default() {
                    jira_comment_findings(ctx, run, &ticket, &step).await;
                }
            }
            "gitlab.open_merge_request" => open_merge_request(ctx, run).await,
            other => tracing::warn!(action = other, "Unknown workflow action"),
        }
    }
}

fn triage_kind(run: &AgentRun) -> &str {
    run.triage
        .as_ref()
        .and_then(|t| t["kind"].as_str())
        .unwrap_or("implement")
}

async fn jira_transition(ctx: &Context, run: &AgentRun, ticket: &Ticket, step: &Step) {
    let Some(target) = step.param("to") else { return };
    let status = live_status(ctx, ticket).await;
    if status.eq_ignore_ascii_case(&target) {
        tracing::debug!(ticket = %ticket.jira_key, status, "Ticket already in the target status");
        return;
    }
    if let Some(skip) = step.param("skip_if_in")
        && jira::status_in(&status, &skip)
    {
        let _ = stream::note(
            run,
            "jira",
            &format!("{} is in '{status}'; its status stays as it is.", ticket.jira_key),
        )
        .await;
        return;
    }
    if step.flag("skip_unless_commits") && triage_kind(run) == "implement" && commits_ahead(run).await == Some(0) {
        let _ = stream::note(
            run,
            "jira",
            &format!(
                "No commits on the branch, so {} keeps its Jira status.",
                ticket.jira_key
            ),
        )
        .await;
        return;
    }
    match jira::transition_via(
        &ctx.jira().await,
        &ticket.jira_key,
        &target,
        &connectors::transition_via().await,
    )
    .await
    {
        Ok(true) => tracing::info!(ticket = %ticket.jira_key, from = status, to = %target, "Jira transition done"),
        Ok(false) => {
            let _ = stream::note(
                run,
                "jira",
                &format!("No transition to '{target}' available for {}", ticket.jira_key),
            )
            .await;
        }
        Err(e) => {
            let _ = stream::note(run, "jira", &format!("Transition to '{target}' failed: {e}")).await;
        }
    }
}

async fn jira_comment_findings(ctx: &Context, run: &AgentRun, ticket: &Ticket, step: &Step) {
    let kinds = step.param("kinds").unwrap_or_else(|| "explore".into());
    if !kinds.split(',').any(|k| k.trim() == triage_kind(run)) {
        return;
    }
    let result = run.result.clone().unwrap_or_default();
    let text = result["findings_md"]
        .as_str()
        .or_else(|| result["summary_md"].as_str())
        .unwrap_or_default();
    if text.is_empty() {
        return;
    }
    match jira::comment(&ctx.jira().await, &ticket.jira_key, text).await {
        Ok(_) => tracing::info!(ticket = %ticket.jira_key, chars = text.len(), "Findings posted to Jira"),
        Err(e) => {
            let _ = stream::note(run, "jira", &format!("Comment failed: {e}")).await;
        }
    }
}

/// Pushes the run's branch. GitLab opens a merge request for a new branch.
async fn open_merge_request(ctx: &Context, run: &AgentRun) {
    if triage_kind(run) != "implement" || commits_ahead(run).await == Some(0) {
        return;
    }
    if let Err(e) = crate::agents::publish::push_branch(&ctx.agents, run.clone()).await {
        let _ = stream::note(run, "gitlab", &format!("Push failed: {e}")).await;
    }
}

/// Commits on the run's branch that the base does not have. `None` when it cannot be told.
async fn commits_ahead(run: &AgentRun) -> Option<u32> {
    let (dir, base) = (run.worktree_path.as_ref()?, run.base_ref.as_ref()?);
    let out = tokio::process::Command::new("git")
        .args(["rev-list", "--count", &format!("{base}..HEAD")])
        .current_dir(dir)
        .output()
        .await
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().parse().ok())?
}

async fn signal_term(pid: u32) {
    // The agent leads its own process group, so this also reaches the tools it started.
    let _ = Command::new("kill")
        .args(["-TERM", "--", &format!("-{pid}")])
        .status()
        .await;
}

async fn run_agent(
    ctx: &Context,
    run: &mut AgentRun,
    system: &str,
    prompt: &str,
    resume: bool,
) -> laravel::Result<Exit> {
    let session_id = run
        .session_id
        .clone()
        .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
    let token = run.mcp_token.clone().unwrap_or_default();
    let mcp_url = format!("{}/api/mcp/runs/{token}", ctx.agents.public().trim_end_matches('/'));
    let allowed = Setting::string("agents.allowed_tools", DEFAULT_ALLOWED_TOOLS).await?;
    let yolo = Setting::bool("agents.yolo", false).await?;
    let args = claude::agent_args(&AgentArgs {
        run,
        session_id: &session_id,
        resume,
        mcp_url: &mcp_url,
        allowed_tools: &allowed,
        yolo,
        system_prompt: system,
    });

    let cwd = run
        .worktree_path
        .clone()
        .ok_or_else(|| laravel::Error::msg("run has no worktree"))?;
    let mut command = Command::new(ctx.agents.claude());
    command
        .args(&args)
        .current_dir(&cwd)
        .process_group(0)
        .env_remove("JIRA_API_TOKEN")
        .env_remove("JIRA_EMAIL")
        .env_remove("DATABASE_URL");
    // The agent's own `glab` calls use the connector's token too.
    if let Some(token) = connectors::gitlab_token().await {
        command.env("GITLAB_TOKEN", token);
    }
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| laravel::Error::msg(format!("cannot start {}: {e}", ctx.agents.claude())))?;

    let pid = child.id();
    tracing::info!(run = run.id, pid, resume, session = %session_id, cwd = %cwd, "Agent process started");
    let session = Some(session_id);
    update!(run {
        state: RunState::Running,
        pid: pid.map(|p| p as i32),
        session_id: session,
        started_at: Some(run.started_at.unwrap_or_else(|| laravel::now().into())),
        last_event_at: Some(laravel::now()),
        stalled: false,
    })
    .await?;

    let mut stdin = child.stdin.take().ok_or_else(|| laravel::Error::msg("no stdin"))?;
    stdin
        .write_all(prompt.as_bytes())
        .await
        .map_err(|e| laravel::Error::msg(e.to_string()))?;
    drop(stdin);

    let mut stderr = child.stderr.take().ok_or_else(|| laravel::Error::msg("no stderr"))?;
    let stderr_task = laravel::task::spawn(async move {
        let mut buf = String::new();
        let _ = (&mut stderr).take(16 * 1024).read_to_string(&mut buf).await;
        buf
    });

    let mut lines = BufReader::new(child.stdout.take().ok_or_else(|| laravel::Error::msg("no stdout"))?).lines();
    let mut ticker = tokio::time::interval(Duration::from_millis(500));
    let mut wanted = DesiredState::Run;

    loop {
        tokio::select! {
            line = lines.next_line() => match line {
                Ok(Some(line)) => {
                    if let Some(event) = stream::parse_line(&line) {
                        tracing::debug!(run = run.id, kind = %event.kind, "Agent event");
                        stream::record(run, event).await?;
                    }
                }
                _ => break,
            },
            _ = ticker.tick() => {
                if ctx.is_shutting_down() {
                    stream::note(run, "supervisor", "Supervisor stopped. The run resumes when it starts again.").await?;
                    wanted = DesiredState::Pause;
                    if let Some(pid) = pid { signal_term(pid).await; }
                    break;
                }
                let current = AgentRun::find_or_fail(run.id).await?;
                if current.desired_state != DesiredState::Run {
                    wanted = current.desired_state;
                    tracing::info!(run = run.id, wanted = ?wanted, "Stopping the agent process");
                    if let Some(pid) = pid { signal_term(pid).await; }
                    break;
                }
                run.result = current.result;
            }
        }
    }

    let status = match tokio::time::timeout(Duration::from_secs(5), child.wait()).await {
        Ok(status) => status.ok(),
        Err(_) => {
            let _ = child.kill().await;
            child.wait().await.ok()
        }
    };
    // A stray grandchild may still hold the pipe open; do not wait for it.
    let stderr_text = tokio::time::timeout(Duration::from_secs(1), stderr_task)
        .await
        .ok()
        .and_then(Result::ok)
        .unwrap_or_default();
    tracing::info!(run = run.id, status = ?status, "Agent process exited");
    if !stderr_text.trim().is_empty() {
        stream::note(run, "stderr", stderr_text.trim()).await?;
    }
    *run = AgentRun::find_or_fail(run.id).await?;

    Ok(match wanted {
        DesiredState::Cancel => Exit::Cancelled,
        DesiredState::Pause => Exit::Paused,
        DesiredState::Run => Exit::Finished(status.is_some_and(|s| s.success())),
    })
}

/// Marks runs that are `running` but silent for too long.
pub async fn detect_stalls(minutes: u64) -> laravel::Result<usize> {
    let cutoff = laravel::now().minus((minutes as i64).minutes());
    let silent = AgentRun::query()
        .filter(
            AgentRun::state.eq(RunState::Running) & AgentRun::stalled.eq(false) & AgentRun::last_event_at.lt(cutoff),
        )
        .get()
        .await?;
    let count = silent.len();
    for mut run in silent {
        tracing::warn!(run = run.id, minutes, "Run is silent; marked as stalled");
        update!(run { stalled: true }).await?;
    }
    Ok(count)
}
