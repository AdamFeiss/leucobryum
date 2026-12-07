mod common;

use app::agents::supervisor::{ACCEPT_NO_CHANGES, NO_CHANGES_QUESTION};
use app::agents::tick;
use app::models::{
    AgentRun, DesiredState, InboxState, InputKind, InputRequest, RunEvent, RunState, RunTask, Setting, Ticket,
};
use common::{agent_app, context, dir, jira_transitions, wait_for};
use laravel::http::client;
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use serde_json::json;

fn completes_app() -> Application {
    agent_app("completes", "commit")
}
fn follow_up_app() -> Application {
    agent_app("followup", "commit")
}
fn ask_app() -> Application {
    agent_app("ask", "commit")
}
fn pause_app() -> Application {
    agent_app("pause", "slow-commit")
}
fn cancel_app() -> Application {
    agent_app("cancel", "slow")
}
fn fail_app() -> Application {
    agent_app("fail", "fail")
}
fn cap_app() -> Application {
    agent_app("cap", "slow")
}
fn explore_app() -> Application {
    agent_app("explore", "ok")
}
fn stall_app() -> Application {
    agent_app("stall", "ok")
}
fn shutdown_app() -> Application {
    agent_app("shutdown", "slow")
}
fn idle_cancel_app() -> Application {
    agent_app("idle-cancel", "ok")
}

async fn approved_run(key: &str) -> laravel::Result<AgentRun> {
    let ticket = Ticket::factory().create().await?;
    let mut ticket = Ticket::find_or_fail(ticket.id).await?;
    update!(ticket {
        jira_key: key.to_string(),
        summary: "Fix the login bug".to_string(),
        inbox_state: InboxState::Approved
    })
    .await?;
    create!(AgentRun {
        ticket_id: ticket.id,
        prompt: AgentRun::prompt_for(&ticket)
    })
    .await
}

#[laravel::test(app = completes_app)]
async fn an_approved_run_is_triaged_worked_on_and_completed(app: Application) -> laravel::Result<()> {
    let http = client::fake().with("*/transitions", jira_transitions());
    let run = approved_run("PROJ-7").await?;

    tick(&context(&app)).await?;
    let run = wait_for(run.id, RunState::Completed).await;

    assert_eq!(run.triage.as_ref().unwrap()["repo"], "demo");
    assert_eq!(run.branch.as_deref(), Some("feature/PROJ-7_Fix_The_Login_Bug"));
    // The worktree is gone and the branch, with the agent's commit, is a normal branch of the repository.
    assert!(run.worktree_path.is_none());
    assert!(!dir("completes").join("ws").join("proj-7").join("demo").exists());
    let git = |args: &[&str]| {
        let out = std::process::Command::new("git")
            .args(args)
            .current_dir(dir("completes").join("repos").join("demo"))
            .output()
            .unwrap();
        String::from_utf8_lossy(&out.stdout).to_string()
    };
    assert!(git(&["branch", "--list", "feature/PROJ-7_Fix_The_Login_Bug"]).contains("PROJ-7"));
    assert_eq!(
        git(&["rev-list", "--count", "origin/main..feature/PROJ-7_Fix_The_Login_Bug"]).trim(),
        "1"
    );
    assert!(git(&["worktree", "list"]).lines().count() == 1);
    assert_eq!((run.input_tokens, run.output_tokens), (100, 50));
    assert!((run.cost_usd - 0.25).abs() < 1e-9);
    assert!(run.session_id.is_some() && run.finished_at.is_some());

    let tasks = RunTask::query()
        .filter(RunTask::run_id.eq(run.id))
        .order_by(RunTask::position)
        .get()
        .await?;
    assert_eq!(
        tasks.iter().map(|t| t.title.as_str()).collect::<Vec<_>>(),
        ["Write code", "Run tests"]
    );
    let events = RunEvent::query()
        .filter(RunEvent::run_id.eq(run.id))
        .order_by(RunEvent::seq)
        .get()
        .await?;
    assert_eq!(
        events.iter().map(|e| e.kind.as_str()).collect::<Vec<_>>(),
        ["system.init", "assistant", "result.success", "runner.workspace"]
    );

    // Jira: moved to the start status, then to review. Implement tickets get no comment.
    http.assert_sent(|r| r.url().ends_with("/PROJ-7/transitions") && r.data()["transition"]["id"] == "31");
    http.assert_sent(|r| r.url().ends_with("/PROJ-7/transitions") && r.data()["transition"]["id"] == "41");
    http.assert_not_sent(|r| r.url().ends_with("/comment"));

    let prompt = std::fs::read_to_string(dir("completes").join("last-prompt.txt")).unwrap();
    assert!(prompt.contains("PROJ-7"));

    // The style guides are in the system prompt, without their front matter. A missing guide is skipped.
    let args = std::fs::read_to_string(dir("completes").join("last-args.txt")).unwrap();
    assert!(
        args.contains("UNIQUE-CAVEMAN-RULE") && args.contains("UNIQUE-WRITING-RULE"),
        "{args}"
    );
    assert!(!args.contains("name: caveman"));
    assert!(args.contains("Write everything in English"));
    Ok(())
}

#[laravel::test(app = ask_app)]
async fn a_run_with_an_open_question_waits_and_resumes_with_the_answer(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("*/transitions", jira_transitions());
    let run = approved_run("PROJ-8").await?;
    // The agent called `ask_user` during its turn.
    create!(InputRequest {
        run_id: run.id,
        kind: InputKind::Question,
        question: "Which database?".to_string()
    })
    .await?;

    let ctx = context(&app);
    tick(&ctx).await?;
    let waiting = wait_for(run.id, RunState::WaitingInput).await;
    assert!(waiting.finished_at.is_none());

    // Not resumed until the user answers.
    tick(&ctx).await?;
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    assert_eq!(AgentRun::find_or_fail(run.id).await?.state, RunState::WaitingInput);

    let question = InputRequest::query().first().await?.unwrap();
    app.post(format!("/runs/{}/inputs/{}/answer", run.id, question.id))
        .form([("answer", "Postgres")])
        .await
        .assert_redirect();
    tick(&ctx).await?;
    wait_for(run.id, RunState::Completed).await;

    let prompt = std::fs::read_to_string(dir("ask").join("last-prompt.txt")).unwrap();
    assert!(prompt.contains("Which database?") && prompt.contains("Postgres"));
    Ok(())
}

#[laravel::test(app = pause_app)]
async fn pause_stops_the_agent_and_resume_continues_the_session(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("*/transitions", jira_transitions());
    let run = approved_run("PROJ-9").await?;
    let ctx = context(&app);
    tick(&ctx).await?;
    let running = wait_for(run.id, RunState::Running).await;
    let session = running.session_id.clone();

    app.post(format!("/runs/{}/pause", run.id)).await.assert_redirect();
    let paused = wait_for(run.id, RunState::Paused).await;
    assert_eq!(paused.session_id, session);

    app.post(format!("/runs/{}/resume", run.id)).await.assert_redirect();
    tick(&ctx).await?;
    wait_for(run.id, RunState::Completed).await;
    Ok(())
}

#[laravel::test(app = cancel_app)]
async fn cancel_stops_the_agent(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("*/transitions", jira_transitions());
    let run = approved_run("PROJ-10").await?;
    tick(&context(&app)).await?;
    wait_for(run.id, RunState::Running).await;

    app.post(format!("/runs/{}/cancel", run.id)).await.assert_redirect();

    let run = wait_for(run.id, RunState::Cancelled).await;
    assert!(run.finished_at.is_some());
    Ok(())
}

#[laravel::test(app = fail_app)]
async fn a_failing_agent_marks_the_run_failed_with_its_stderr(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("*/transitions", jira_transitions());
    let run = approved_run("PROJ-11").await?;

    tick(&context(&app)).await?;
    let run = wait_for(run.id, RunState::Failed).await;

    assert!(run.error.unwrap().contains("boom"));
    Ok(())
}

#[laravel::test(app = cap_app)]
async fn only_as_many_runs_start_as_the_concurrency_cap_allows(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("*/transitions", jira_transitions());
    Setting::put("agents.max_concurrent", json!(1)).await?;
    let first = approved_run("PROJ-12").await?;
    let second = approved_run("PROJ-13").await?;

    tick(&context(&app)).await?;
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;

    assert_ne!(AgentRun::find_or_fail(first.id).await?.state, RunState::Approved);
    assert_eq!(AgentRun::find_or_fail(second.id).await?.state, RunState::Approved);

    app.post(format!("/runs/{}/cancel", first.id)).await;
    wait_for(first.id, RunState::Cancelled).await;
    Ok(())
}

#[laravel::test(app = idle_cancel_app)]
async fn cancelling_an_approved_run_never_starts_it(app: Application) -> laravel::Result<()> {
    let mut run = approved_run("PROJ-14").await?;
    update!(run {
        desired_state: DesiredState::Cancel
    })
    .await?;

    tick(&context(&app)).await?;

    assert_eq!(AgentRun::find_or_fail(run.id).await?.state, RunState::Cancelled);
    Ok(())
}

#[laravel::test(app = explore_app)]
async fn an_explore_run_documents_its_findings_in_jira(app: Application) -> laravel::Result<()> {
    let http = client::fake()
        .with("*/transitions", jira_transitions())
        .with("*/comment", json!({ "id": "1" }));
    let mut run = approved_run("PROJ-15").await?;
    let triage = Some(json!({ "repo": "demo", "kind": "explore", "app": null, "plan": "look" }));
    let result =
        Some(json!({ "kind": "explore", "summary_md": "short", "findings_md": "The cache is never cleared." }));
    update!(run { triage, result }).await?;

    tick(&context(&app)).await?;
    wait_for(run.id, RunState::Completed).await;

    http.assert_sent(|r| {
        r.url().ends_with("/PROJ-15/comment") && r.body().windows(26).any(|w| w == b"The cache is never cleared")
    });
    http.assert_sent(|r| r.url().ends_with("/PROJ-15/transitions") && r.data()["transition"]["id"] == "41");
    Ok(())
}

#[laravel::test(app = stall_app)]
async fn a_silent_running_run_is_flagged_as_stalled(_app: Application) -> laravel::Result<()> {
    let quiet = AgentRun::factory().create().await?;
    let fresh = AgentRun::factory().create().await?;
    for (id, minutes) in [(quiet.id, 10), (fresh.id, 1)] {
        let mut run = AgentRun::find_or_fail(id).await?;
        let last_event_at = Some(laravel::now().minus(minutes.minutes()));
        update!(run {
            state: RunState::Running,
            last_event_at
        })
        .await?;
    }

    let flagged = app::agents::supervisor::detect_stalls(5).await?;

    assert_eq!(flagged, 1);
    assert!(AgentRun::find_or_fail(quiet.id).await?.stalled);
    assert!(!AgentRun::find_or_fail(fresh.id).await?.stalled);
    Ok(())
}

#[laravel::test(app = shutdown_app)]
async fn shutting_down_parks_running_agents_as_paused_and_kills_them(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("*/transitions", jira_transitions());
    let run = approved_run("PROJ-16").await?;
    let ctx = context(&app);
    tick(&ctx).await?;
    let running = wait_for(run.id, RunState::Running).await;
    let pid = running.pid.unwrap();

    ctx.begin_shutdown();
    assert!(
        ctx.wait_idle(std::time::Duration::from_secs(10)).await,
        "the run did not stop"
    );

    let run = AgentRun::find_or_fail(run.id).await?;
    assert_eq!(run.state, RunState::Paused);
    assert_eq!(run.desired_state, DesiredState::Run, "it resumes on the next start");
    assert_eq!(run.session_id, running.session_id);
    let alive = std::process::Command::new("kill")
        .args(["-0", &pid.to_string()])
        .stderr(std::process::Stdio::null())
        .status()
        .unwrap()
        .success();
    assert!(!alive, "the agent process is still running");

    // Nothing is started while shutting down.
    let queued = approved_run("PROJ-17").await?;
    tick(&ctx).await?;
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    assert_eq!(AgentRun::find_or_fail(queued.id).await?.state, RunState::Approved);
    Ok(())
}

fn nocommit_app() -> Application {
    agent_app("nocommit", "ok")
}

#[laravel::test(app = nocommit_app)]
async fn an_implement_run_without_commits_asks_the_user_instead_of_completing(app: Application) -> laravel::Result<()> {
    let http = client::fake().with("*/transitions", jira_transitions());
    let run = approved_run("PROJ-9").await?;
    let ctx = context(&app);

    tick(&ctx).await?;
    let run = wait_for(run.id, RunState::WaitingInput).await;
    assert!(run.finished_at.is_none());

    // The question says what happened and offers to close the run.
    let question = InputRequest::query().first().await?.unwrap();
    assert!(question.question.contains(NO_CHANGES_QUESTION));
    // The agent gave no summary, so the question carries the final text of its last turn.
    assert!(question.question.contains("What the agent reported:\n\ndone"));
    assert_eq!(question.options.unwrap()[0], ACCEPT_NO_CHANGES);
    // The ticket moved to the start status only: it never went to review.
    http.assert_sent(|r| r.url().ends_with("/PROJ-9/transitions") && r.data()["transition"]["id"] == "31");
    http.assert_not_sent(|r| r.url().ends_with("/PROJ-9/transitions") && r.data()["transition"]["id"] == "41");

    // Closing the run completes it without calling the agent again and without moving the ticket.
    app.post(format!("/runs/{}/inputs/{}/answer", run.id, question.id))
        .form([("answer", ACCEPT_NO_CHANGES)])
        .await
        .assert_redirect();
    tick(&ctx).await?;
    wait_for(run.id, RunState::Completed).await;
    http.assert_not_sent(|r| r.url().ends_with("/PROJ-9/transitions") && r.data()["transition"]["id"] == "41");
    Ok(())
}

fn nocommit_again_app() -> Application {
    agent_app("nocommit-again", "ok")
}

#[laravel::test(app = nocommit_again_app)]
async fn extra_input_for_a_run_without_commits_goes_to_the_agent(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("*/transitions", jira_transitions());
    let run = approved_run("PROJ-10").await?;
    let ctx = context(&app);
    tick(&ctx).await?;
    wait_for(run.id, RunState::WaitingInput).await;

    let question = InputRequest::query().first().await?.unwrap();
    app.post(format!("/runs/{}/inputs/{}/answer", run.id, question.id))
        .form([("answer", "Add the field to the list view as well.")])
        .await
        .assert_redirect();
    tick(&ctx).await?;
    // The agent is resumed with the answer. It commits nothing again, so the user is asked again.
    for _ in 0..100 {
        if InputRequest::query().get().await?.len() == 2 {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    assert_eq!(InputRequest::query().get().await?.len(), 2);
    let prompt = std::fs::read_to_string(dir("nocommit-again").join("last-prompt.txt")).unwrap();
    assert!(prompt.contains("Add the field to the list view as well."));
    Ok(())
}

#[test]
fn every_agent_is_told_to_write_english_and_not_to_hand_tickets_back() {
    let rules = app::agents::supervisor::RULES;
    assert!(rules.contains("in English"));
    assert!(rules.contains("Do not hand a ticket back"));
    assert!(rules.contains("ask_user"));
}

#[laravel::test(app = follow_up_app)]
async fn a_message_to_a_completed_run_resumes_its_session_in_a_new_worktree(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("*/transitions", jira_transitions());
    let run = approved_run("PROJ-21").await?;
    let ctx = context(&app);
    tick(&ctx).await?;
    let done = wait_for(run.id, RunState::Completed).await;
    assert!(done.worktree_path.is_none());

    app.post(format!("/runs/{}/message", run.id))
        .form([("text", "Approve 4.3")])
        .await
        .assert_redirect();
    assert_eq!(AgentRun::find_or_fail(run.id).await?.state, RunState::Approved);
    tick(&ctx).await?;
    let again = wait_for(run.id, RunState::Completed).await;

    // Same session id, resumed (not started again), and the agent got the message.
    assert_eq!(again.session_id, done.session_id);
    let args = std::fs::read_to_string(dir("followup").join("last-args.txt")).unwrap();
    assert!(
        args.contains(&format!("--resume {}", done.session_id.unwrap())),
        "{args}"
    );
    let prompt = std::fs::read_to_string(dir("followup").join("last-prompt.txt")).unwrap();
    assert!(prompt.contains("Approve 4.3"));
    Ok(())
}
