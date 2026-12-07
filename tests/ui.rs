use app::models::{AgentRun, DesiredState, RunState, Setting};
use laravel::model::update;
use laravel::testing::prelude::*;

#[laravel::test]
async fn the_dashboard_lists_runs_newest_first(app: Application) -> laravel::Result<()> {
    let older = AgentRun::factory().create().await?;
    let newer = AgentRun::factory().create().await?;

    app.get("/")
        .await
        .assert_inertia()
        .component("Dashboard")
        .has_count("runs", 2)
        .equals("runs.0.id", newer.id)
        .equals("runs.1.id", older.id)
        .equals("pending", 0);
    Ok(())
}

#[laravel::test]
async fn the_run_page_shows_the_run_with_its_events_and_inputs(app: Application) -> laravel::Result<()> {
    let run = AgentRun::factory().create().await?;

    app.get(format!("/runs/{}", run.id))
        .await
        .assert_inertia()
        .component("Runs/Show")
        .equals("run.id", run.id)
        .has_count("tasks", 0)
        .has_count("events", 0)
        .has_count("inputs", 0);
    Ok(())
}

#[laravel::test]
async fn a_free_form_run_with_a_repo_skips_triage(app: Application) -> laravel::Result<()> {
    app.post("/runs")
        .form([("prompt", "Add a README"), ("repo", "demo"), ("kind", "explore")])
        .await
        .assert_redirect();

    let run = AgentRun::query().first().await?.unwrap();
    assert_eq!(run.state, RunState::Approved);
    assert_eq!(run.ticket_id, None);
    assert_eq!(run.triage.unwrap()["repo"], "demo");
    Ok(())
}

#[laravel::test]
async fn a_free_form_run_without_a_repo_is_left_for_triage(app: Application) -> laravel::Result<()> {
    app.post("/runs")
        .form([("prompt", "Look into the slow dashboard"), ("repo", "")])
        .await
        .assert_redirect();

    assert!(AgentRun::query().first().await?.unwrap().triage.is_none());
    Ok(())
}

#[laravel::test]
async fn a_run_needs_a_prompt(app: Application) -> laravel::Result<()> {
    app.post("/runs").form([("prompt", "")]).await.assert_redirect();

    assert!(AgentRun::query().first().await?.is_none());
    Ok(())
}

#[laravel::test]
async fn pause_resume_and_cancel_only_set_the_desired_state(app: Application) -> laravel::Result<()> {
    let run = AgentRun::factory().create().await?;
    let desired = || async { AgentRun::find_or_fail(run.id).await.unwrap().desired_state };

    app.post(format!("/runs/{}/pause", run.id)).await;
    assert_eq!(desired().await, DesiredState::Pause);
    app.post(format!("/runs/{}/resume", run.id)).await;
    assert_eq!(desired().await, DesiredState::Run);
    app.post(format!("/runs/{}/cancel", run.id)).await;
    assert_eq!(desired().await, DesiredState::Cancel);
    assert_eq!(AgentRun::find_or_fail(run.id).await?.state, RunState::Approved);
    Ok(())
}

#[laravel::test]
async fn retry_restarts_only_failed_runs(app: Application) -> laravel::Result<()> {
    let mut failed = AgentRun::factory().create().await?;
    update!(failed {
        state: RunState::Failed,
        error: Some("boom".to_string())
    })
    .await?;
    let mut done = AgentRun::factory().create().await?;
    update!(done {
        state: RunState::Completed
    })
    .await?;

    app.post(format!("/runs/{}/retry", failed.id)).await;
    app.post(format!("/runs/{}/retry", done.id)).await;

    let failed = AgentRun::find_or_fail(failed.id).await?;
    assert_eq!((failed.state, failed.error), (RunState::Approved, None));
    assert_eq!(AgentRun::find_or_fail(done.id).await?.state, RunState::Completed);
    Ok(())
}

#[laravel::test]
async fn answers_for_another_runs_question_are_rejected(app: Application) -> laravel::Result<()> {
    use app::models::{InputKind, InputRequest};
    use laravel::model::create;
    let one = AgentRun::factory().create().await?;
    let two = AgentRun::factory().create().await?;
    let question = create!(InputRequest {
        run_id: one.id,
        kind: InputKind::Question,
        question: "?".to_string()
    })
    .await?;

    app.post(format!("/runs/{}/inputs/{}/answer", two.id, question.id))
        .form([("answer", "x")])
        .await
        .assert_not_found();

    assert!(InputRequest::find_or_fail(question.id).await?.answer.is_none());
    Ok(())
}

#[laravel::test]
async fn settings_round_trip(app: Application) -> laravel::Result<()> {
    app.get("/settings")
        .await
        .assert_inertia()
        .component("Settings")
        .equals("settings.max_concurrent", 2);

    app.post("/settings")
        .form([
            ("max_concurrent", "3"),
            ("stall_minutes", "9"),
            ("allowed_tools", "Read"),
            ("yolo", "true"),
        ])
        .await
        .assert_redirect();

    assert_eq!(Setting::number("agents.max_concurrent", 0).await?, 3);
    assert!(Setting::bool("agents.yolo", false).await?);
    app.get("/settings")
        .await
        .assert_inertia()
        .equals("settings.stall_minutes", 9);
    Ok(())
}

#[laravel::test]
async fn settings_reject_a_zero_concurrency_cap(app: Application) -> laravel::Result<()> {
    app.post("/settings")
        .form([
            ("max_concurrent", "0"),
            ("stall_minutes", "5"),
            ("allowed_tools", "Read"),
        ])
        .await;

    assert!(Setting::get("agents.max_concurrent").await?.is_none());
    Ok(())
}

#[laravel::test]
async fn the_dashboard_filters_by_state_and_text(app: Application) -> laravel::Result<()> {
    let mut failed = AgentRun::factory().create().await?;
    update!(failed {
        state: RunState::Failed,
        prompt: "refactor the zebra module".to_string()
    })
    .await?;
    let mut waiting = AgentRun::factory().create().await?;
    update!(waiting {
        state: RunState::WaitingInput
    })
    .await?;

    app.get("/?state=failed")
        .await
        .assert_inertia()
        .has_count("runs", 1)
        .equals("runs.0.id", failed.id)
        .equals("counts.failed", 1)
        .equals("counts.attention", 1)
        .equals("total", 2);

    app.get("/?state=attention")
        .await
        .assert_inertia()
        .has_count("runs", 1)
        .equals("runs.0.id", waiting.id);

    app.get("/?q=ZEBRA")
        .await
        .assert_inertia()
        .has_count("runs", 1)
        .equals("runs.0.id", failed.id);

    app.get("/?q=zebra&state=attention")
        .await
        .assert_inertia()
        .has_count("runs", 0);
    Ok(())
}

#[laravel::test]
async fn allow_all_answers_every_open_permission_of_the_run(app: Application) -> laravel::Result<()> {
    use app::models::{InputKind, InputRequest};
    let run = AgentRun::factory().create().await?;
    let other = AgentRun::factory().create().await?;
    for (run_id, kind) in [
        (run.id, InputKind::Permission),
        (run.id, InputKind::Permission),
        (run.id, InputKind::Question),
        (other.id, InputKind::Permission),
    ] {
        let mut input = InputRequest::factory().create().await?;
        update!(input {
            run_id: run_id,
            kind: kind
        })
        .await?;
    }

    app.post(format!("/runs/{}/permissions/answer", run.id))
        .form([("answer", "allow")])
        .await
        .assert_redirect();

    let all = InputRequest::query().get().await?;
    let answered = |run_id: i64, kind: InputKind| {
        all.iter()
            .filter(|i| i.run_id == run_id && i.kind == kind && i.answer.as_deref() == Some("allow"))
            .count()
    };
    assert_eq!(answered(run.id, InputKind::Permission), 2);
    // Questions and other runs are left alone.
    assert_eq!(answered(run.id, InputKind::Question), 0);
    assert_eq!(answered(other.id, InputKind::Permission), 0);

    app.post(format!("/runs/{}/permissions/answer", run.id))
        .form([("answer", "maybe")])
        .await
        .assert_status(422);
    Ok(())
}

#[test]
fn the_merge_request_address_is_found_in_gitlabs_push_output() {
    use app::http::handlers::runs::mr_in_output;
    let output = "remote: View merge request for feature/x:        \nremote:   https://gitlab.example.de/acme/apps/infohub/-/merge_requests/290        \nTo ssh://gitlab.example.de:2244/acme/apps/infohub.git";
    assert_eq!(
        mr_in_output(output),
        Some((
            290,
            "https://gitlab.example.de/acme/apps/infohub/-/merge_requests/290".to_string()
        ))
    );
    assert_eq!(mr_in_output("Everything up-to-date"), None);
}

#[laravel::test]
async fn a_failed_run_can_be_edited_and_restarted(app: Application) -> laravel::Result<()> {
    let mut run = AgentRun::factory().create().await?;
    update!(run {
        state: RunState::Failed,
        error: Some("not a git repository".to_string())
    })
    .await?;

    app.post(format!("/runs/{}/update", run.id))
        .form([("prompt", "New prompt"), ("repo", " /home/me/app "), ("restart", "1")])
        .await;

    let run = AgentRun::find_or_fail(run.id).await?;
    assert_eq!(run.prompt, "New prompt");
    assert_eq!(run.triage.unwrap()["repo"], "/home/me/app");
    assert_eq!((run.state, run.error), (RunState::Approved, None));
    Ok(())
}

#[laravel::test]
async fn a_running_run_cannot_be_edited_or_deleted(app: Application) -> laravel::Result<()> {
    let mut run = AgentRun::factory().create().await?;
    update!(run {
        state: RunState::Running
    })
    .await?;

    app.post(format!("/runs/{}/update", run.id))
        .form([("prompt", "Changed")])
        .await
        .assert_status(422);
    app.post(format!("/runs/{}/delete", run.id)).await.assert_status(422);

    assert_ne!(AgentRun::find_or_fail(run.id).await?.prompt, "Changed");
    Ok(())
}

#[laravel::test]
async fn a_failed_run_can_be_deleted(app: Application) -> laravel::Result<()> {
    let mut run = AgentRun::factory().create().await?;
    update!(run {
        state: RunState::Failed
    })
    .await?;

    app.post(format!("/runs/{}/delete", run.id)).await.assert_redirect();

    assert!(AgentRun::find(run.id).await?.is_none());
    Ok(())
}

#[laravel::test]
async fn flags_are_stored_with_the_run_and_must_be_splittable(app: Application) -> laravel::Result<()> {
    app.post("/runs")
        .form([("prompt", "Do it"), ("flags", "  --model opus --effort 'very high' ")])
        .await
        .assert_redirect();
    let run = AgentRun::query().first().await?.expect("a run");
    assert_eq!(run.flags.as_deref(), Some("--model opus --effort 'very high'"));

    app.post("/runs")
        .form([("prompt", "Again"), ("flags", "--x 'open")])
        .await;
    assert_eq!(AgentRun::query().get().await?.len(), 1);

    app.post("/runs").form([("prompt", "No flags"), ("flags", "  ")]).await;
    let plain = AgentRun::query()
        .order_by(AgentRun::id.desc())
        .first()
        .await?
        .expect("a run");
    assert_eq!(plain.flags, None);
    Ok(())
}
