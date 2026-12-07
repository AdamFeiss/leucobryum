use app::config::services::Jira;
use app::connectors::{self, GITLAB, JIRA};
use app::models::Connector;
use laravel::testing::prelude::*;
use serde_json::json;

#[laravel::test]
async fn the_page_lists_both_connectors_as_not_set_up(app: Application) -> laravel::Result<()> {
    let page = app.get("/connectors").await;
    page.assert_inertia()
        .component("Connectors")
        .equals("connectors.0.kind", "jira")
        .equals("connectors.1.kind", "gitlab")
        .equals("connectors.1.connector", serde_json::Value::Null);
    Ok(())
}

#[laravel::test]
async fn a_new_jira_connector_starts_with_the_workflow_the_runner_had(app: Application) -> laravel::Result<()> {
    app.post("/connectors/jira").await.assert_redirect();

    let connector = Connector::of(JIRA).await?.expect("created");
    assert!(connector.enabled);
    let steps = connectors::workflow_of(&connector);
    let summary: Vec<_> = steps
        .iter()
        .map(|s| (s.event.as_str(), s.action.as_str(), s.enabled))
        .collect();
    assert_eq!(
        summary,
        [
            ("run.started", "jira.transition", true),
            ("run.completed", "jira.comment_findings", true),
            ("run.completed", "jira.transition", true),
        ]
    );
    assert_eq!(steps[0].param("to").as_deref(), Some("In Arbeit"));
    assert_eq!(steps[0].param("skip_if_in").as_deref(), Some("Review"));
    assert_eq!(steps[2].param("to").as_deref(), Some("Review"));
    assert!(steps[2].flag("skip_unless_commits"));
    assert_eq!(connector.setting("jql").as_deref(), Some(connectors::DEFAULT_JQL));
    Ok(())
}

#[laravel::test]
async fn a_new_gitlab_connector_keeps_the_merge_request_step_off(app: Application) -> laravel::Result<()> {
    app.post("/connectors/gitlab").await.assert_redirect();

    let connector = Connector::of(GITLAB).await?.expect("created");
    let steps = connectors::workflow_of(&connector);
    assert_eq!(steps.len(), 1);
    assert_eq!(steps[0].action, "gitlab.open_merge_request");
    assert!(!steps[0].enabled, "the branch is pushed by hand today");
    assert!(
        connectors::steps_for("run.completed")
            .await
            .iter()
            .all(|s| s.action != "gitlab.open_merge_request")
    );
    Ok(())
}

#[laravel::test]
async fn an_unknown_connector_is_not_found(app: Application) -> laravel::Result<()> {
    app.post("/connectors/slack").await.assert_not_found();
    Ok(())
}

#[laravel::test]
async fn the_token_needs_the_confirmation_word_and_is_never_sent_back(app: Application) -> laravel::Result<()> {
    app.post("/connectors/jira").await;

    app.post("/connectors/jira/token")
        .form([("token", "s3cret"), ("confirm", "nope")])
        .await;
    assert!(Connector::of(JIRA).await?.unwrap().secret.is_none(), "wrong word");

    app.post("/connectors/jira/token")
        .form([("token", "s3cret"), ("confirm", "confirm")])
        .await
        .assert_redirect();
    let connector = Connector::of(JIRA).await?.unwrap();
    assert_eq!(connector.token().as_deref(), Some("s3cret"));
    assert_ne!(connector.secret.as_deref(), Some("s3cret"), "stored encrypted");

    let page = app.get("/connectors").await;
    page.assert_inertia().equals("connectors.0.connector.token_set", true);
    assert!(!page.text().contains("s3cret"));
    Ok(())
}

#[laravel::test]
async fn settings_save_only_the_known_fields(app: Application) -> laravel::Result<()> {
    app.post("/connectors/jira").await;

    app.post("/connectors/jira/settings")
        .json(json!({ "enabled": true, "config": { "jql": " project = X ", "email": "a@b", "evil": "1" } }))
        .await
        .assert_redirect();

    let connector = Connector::of(JIRA).await?.unwrap();
    assert_eq!(connector.setting("jql").as_deref(), Some("project = X"));
    assert_eq!(connector.setting("email").as_deref(), Some("a@b"));
    assert!(connector.config.get("evil").is_none());
    Ok(())
}

#[laravel::test]
async fn the_workflow_is_checked_before_it_is_saved(app: Application) -> laravel::Result<()> {
    app.post("/connectors/gitlab").await;
    let step =
        |action: &str| json!({ "id": "a", "event": "run.completed", "action": action, "enabled": true, "params": {} });

    app.post("/connectors/gitlab/workflow")
        .json(json!({ "steps": [step("jira.transition")] }))
        .await;
    let before = connectors::workflow_of(&Connector::of(GITLAB).await?.unwrap());
    assert!(!before[0].enabled, "a jira action on gitlab is refused");

    app.post("/connectors/gitlab/workflow")
        .json(json!({ "steps": [step("gitlab.open_merge_request")] }))
        .await
        .assert_redirect();
    assert!(
        connectors::steps_for("run.completed")
            .await
            .iter()
            .any(|s| s.action == "gitlab.open_merge_request")
    );
    Ok(())
}

#[laravel::test]
async fn resetting_the_workflow_restores_the_preset(app: Application) -> laravel::Result<()> {
    app.post("/connectors/jira").await;
    app.post("/connectors/jira/workflow").json(json!({ "steps": [] })).await;
    assert!(connectors::workflow_of(&Connector::of(JIRA).await?.unwrap()).is_empty());

    app.post("/connectors/jira/workflow/reset").await.assert_redirect();
    assert_eq!(connectors::workflow_of(&Connector::of(JIRA).await?.unwrap()).len(), 3);
    Ok(())
}

#[laravel::test]
async fn without_a_connector_jira_steps_come_from_the_preset(_app: Application) -> laravel::Result<()> {
    let started = connectors::steps_for("run.started").await;
    assert_eq!(started.len(), 1);
    assert_eq!(started[0].param("to").as_deref(), Some("In Arbeit"));
    assert_eq!(connectors::steps_for("run.completed").await.len(), 2);
    Ok(())
}

#[laravel::test]
async fn the_connector_token_wins_over_the_environment(app: Application) -> laravel::Result<()> {
    let env = Jira {
        base_url: Some("https://env.example".into()),
        email: Some("env@example.com".into()),
        api_token: Some("env-token".into()),
    };
    assert_eq!(connectors::jira(&env).await.api_token.as_deref(), Some("env-token"));

    app.post("/connectors/jira").await;
    // The preset copies the address from the environment; empty it, so the environment has to fill it in.
    app.post("/connectors/jira/settings")
        .json(json!({ "enabled": true, "config": { "base_url": "" } }))
        .await;
    let mut connector = Connector::of(JIRA).await?.unwrap();
    connector.set_token("db-token").await?;

    let merged = connectors::jira(&env).await;
    assert_eq!(merged.api_token.as_deref(), Some("db-token"));
    assert_eq!(
        merged.base_url.as_deref(),
        Some("https://env.example"),
        "filled from the environment"
    );
    Ok(())
}

#[laravel::test]
async fn removing_a_connector_falls_back_to_the_environment(app: Application) -> laravel::Result<()> {
    app.post("/connectors/jira").await;
    app.post("/connectors/jira/remove").await.assert_redirect();
    assert!(Connector::of(JIRA).await?.is_none());
    Ok(())
}

#[laravel::test]
async fn the_page_reports_the_jira_setup_it_found_in_the_environment() -> laravel::Result<()> {
    let app = app::testing::configure()
        .with_env("JIRA_BASE_URL", "https://example.atlassian.net")
        .with_env("JIRA_EMAIL", "dev@example.com")
        .with_env("JIRA_API_TOKEN", "secret")
        .create();

    let page = app.get("/connectors").await;
    page.assert_inertia()
        .equals("detected.jira.source", "environment (JIRA_*)")
        .equals(
            "detected.jira.summary",
            "https://example.atlassian.net as dev@example.com",
        );
    assert!(!page.text().contains("secret"), "the token is not sent");
    Ok(())
}
