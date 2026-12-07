use app::config::services::Jira;
use app::jira::{DEFAULT_JQL, parse_issue, sync_tickets};
use app::models::{AgentRun, InboxState, Ticket};
use laravel::http::client;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

fn jira_app() -> Application {
    app::testing::configure()
        .with_env("JIRA_BASE_URL", "https://example.atlassian.net")
        .with_env("JIRA_EMAIL", "dev@example.com")
        .with_env("JIRA_API_TOKEN", "secret")
        .create()
}

fn jira_config(app: &Application) -> Jira {
    app.config().section::<Jira>().clone()
}

fn issue(key: &str, summary: &str) -> Value {
    json!({
        "key": key,
        "fields": {
            "summary": summary,
            "description": { "type": "doc", "content": [
                { "type": "paragraph", "content": [{ "type": "text", "text": "First line" }] },
                { "type": "paragraph", "content": [{ "type": "text", "text": "Second line" }] },
            ]},
            "status": { "name": "To Do" },
            "assignee": { "displayName": "Dev" },
            "issuetype": { "name": "Task" },
        }
    })
}

#[test]
fn parse_issue_flattens_the_description_and_builds_the_url() {
    let parsed = parse_issue(&issue("PROJ-1", "Fix it"), "https://example.atlassian.net/").unwrap();

    assert_eq!(parsed.key, "PROJ-1");
    assert_eq!(parsed.url, "https://example.atlassian.net/browse/PROJ-1");
    assert_eq!(parsed.description.as_deref(), Some("First line\nSecond line"));
    assert_eq!(parsed.assignee.as_deref(), Some("Dev"));
}

#[test]
fn parse_issue_skips_entries_without_a_key() {
    assert!(parse_issue(&json!({ "fields": { "summary": "x" } }), "https://x").is_none());
}

#[laravel::test(app = jira_app)]
async fn sync_adds_new_tickets_as_pending(app: Application) -> laravel::Result<()> {
    let http = client::fake().with(
        "example.atlassian.net/rest/api/3/search/jql",
        json!({ "issues": [issue("PROJ-1", "One"), issue("PROJ-2", "Two")], "isLast": true }),
    );

    let created = sync_tickets(&jira_config(&app)).await?;

    assert_eq!(created, 2);
    http.assert_sent(|request| request.has_header("authorization", "Basic ZGV2QGV4YW1wbGUuY29tOnNlY3JldA=="));
    let tickets = Ticket::query().get().await?;
    assert!(tickets.iter().all(|t| t.inbox_state == InboxState::Pending));
    Ok(())
}

#[laravel::test(app = jira_app)]
async fn sync_follows_pagination_and_sends_the_default_jql(app: Application) -> laravel::Result<()> {
    let http = client::fake().with(
        "example.atlassian.net/rest/api/3/search/jql",
        client::sequence()
            .push(json!({ "issues": [issue("PROJ-1", "One")], "nextPageToken": "abc", "isLast": false }))
            .push(json!({ "issues": [issue("PROJ-2", "Two")], "isLast": true })),
    );

    sync_tickets(&jira_config(&app)).await?;

    http.assert_sent_count(2);
    http.assert_sent(|request| request.data()["jql"] == DEFAULT_JQL);
    http.assert_sent(|request| request.data()["nextPageToken"] == "abc");
    assert_eq!(Ticket::query().get().await?.len(), 2);
    Ok(())
}

#[laravel::test(app = jira_app)]
async fn a_second_sync_updates_but_keeps_the_inbox_state(app: Application) -> laravel::Result<()> {
    let page = |summary: &str| json!({ "issues": [issue("PROJ-1", summary)], "isLast": true });
    let _http = client::fake().with("*/search/jql", client::sequence().push(page("Old")).push(page("New")));

    sync_tickets(&jira_config(&app)).await?;
    let mut ticket = Ticket::query().first().await?.unwrap();
    laravel::model::update!(ticket {
        inbox_state: InboxState::Dismissed
    })
    .await?;
    let created = sync_tickets(&jira_config(&app)).await?;

    let ticket = Ticket::query().first().await?.unwrap();
    assert_eq!(created, 0);
    assert_eq!(ticket.summary, "New");
    assert_eq!(ticket.inbox_state, InboxState::Dismissed);
    Ok(())
}

#[laravel::test]
async fn approving_a_ticket_queues_a_run(app: Application) -> laravel::Result<()> {
    let ticket = Ticket::factory().create().await?;

    let response = app.post(format!("/inbox/{}/approve", ticket.id)).await;
    response.assert_redirect();

    let runs = AgentRun::query().get().await?;
    assert_eq!(runs.len(), 1);
    // The user lands on the run, not back on the inbox.
    assert_eq!(
        response.header("location"),
        Some(format!("/runs/{}", runs[0].id).as_str())
    );
    assert_eq!(runs[0].ticket_id, Some(ticket.id));
    assert!(runs[0].prompt.contains(&ticket.jira_key));
    let ticket = Ticket::find_or_fail(ticket.id).await?;
    assert_eq!(ticket.inbox_state, InboxState::Approved);
    Ok(())
}

#[laravel::test]
async fn approving_twice_queues_only_one_run(app: Application) -> laravel::Result<()> {
    let ticket = Ticket::factory().create().await?;

    app.post(format!("/inbox/{}/approve", ticket.id)).await;
    app.post(format!("/inbox/{}/approve", ticket.id)).await;

    assert_eq!(AgentRun::query().get().await?.len(), 1);
    Ok(())
}

#[laravel::test]
async fn dismissing_a_ticket_hides_it_without_a_run(app: Application) -> laravel::Result<()> {
    let ticket = Ticket::factory().create().await?;

    app.post(format!("/inbox/{}/dismiss", ticket.id))
        .await
        .assert_redirect();

    assert_eq!(
        Ticket::find_or_fail(ticket.id).await?.inbox_state,
        InboxState::Dismissed
    );
    assert!(AgentRun::query().get().await?.is_empty());
    Ok(())
}

#[laravel::test]
async fn the_inbox_lists_only_pending_tickets(app: Application) -> laravel::Result<()> {
    let pending = Ticket::factory().create().await?;
    let mut dismissed = Ticket::factory().create().await?;
    laravel::model::update!(dismissed {
        inbox_state: InboxState::Dismissed
    })
    .await?;

    app.get("/inbox")
        .await
        .assert_inertia()
        .component("Inbox")
        .has_count("tickets", 1)
        .equals("tickets.0.jira_key", pending.jira_key.as_str());
    Ok(())
}

#[laravel::test]
async fn the_inbox_filters_by_text_and_status(app: Application) -> laravel::Result<()> {
    let mut a = Ticket::factory().create().await?;
    laravel::model::update!(a {
        summary: "Fix the zebra".to_string(),
        jira_status: "In Review".to_string()
    })
    .await?;
    Ticket::factory().create().await?;

    app.get("/inbox?q=ZEBRA")
        .await
        .assert_inertia()
        .has_count("tickets", 1)
        .equals("tickets.0.jira_key", a.jira_key.as_str())
        .equals("total", 2);

    app.get("/inbox?status=In%20Review")
        .await
        .assert_inertia()
        .has_count("tickets", 1)
        .has_count("statuses", 2);

    app.get("/inbox?q=nothing-matches")
        .await
        .assert_inertia()
        .has_count("tickets", 0);
    Ok(())
}

#[laravel::test(app = jira_app)]
async fn a_ticket_goes_through_the_statuses_between_draft_and_in_progress(app: Application) -> laravel::Result<()> {
    use app::jira::transition_via;
    use serde_json::json;
    // Entwurf offers only "Ready for Development". After that "In Arbeit" is offered.
    // Each step asks for the transitions (GET) and then posts one (POST); both use the same URL.
    let http = client::fake().with(
        "*/transitions",
        client::sequence()
            .push(
                json!({ "transitions": [{ "id": "11", "name": "Ready", "to": { "name": "Ready for Development" } }] }),
            )
            .push(json!({}))
            .push(json!({ "transitions": [{ "id": "31", "name": "Start", "to": { "name": "In Arbeit" } }] }))
            .push(json!({})),
    );
    let via = vec!["Ready for Development".to_string(), "In Arbeit".to_string()];

    let moved = transition_via(&jira_config(&app), "PROJ-1", "In Arbeit", &via).await?;

    assert!(moved);
    http.assert_sent(|r| r.method() == "POST" && r.data()["transition"]["id"] == "11");
    http.assert_sent(|r| r.method() == "POST" && r.data()["transition"]["id"] == "31");
    Ok(())
}

#[laravel::test(app = jira_app)]
async fn a_target_that_cannot_be_reached_is_reported_not_forced(app: Application) -> laravel::Result<()> {
    use app::jira::transition_via;
    use serde_json::json;
    let http = client::fake().with(
        "*/transitions",
        json!({ "transitions": [{ "id": "3", "name": "Back", "to": { "name": "Entwurf" } }] }),
    );
    let via = vec!["Ready for Development".to_string()];

    assert!(!transition_via(&jira_config(&app), "PROJ-1", "In Arbeit", &via).await?);
    http.assert_not_sent(|r| r.method() == "POST");
    Ok(())
}

#[laravel::test]
async fn selected_tickets_are_dismissed_together(app: Application) -> laravel::Result<()> {
    let [a, b, kept] = [
        Ticket::factory().create().await?,
        Ticket::factory().create().await?,
        Ticket::factory().create().await?,
    ];

    app.post("/inbox/dismiss")
        .json(serde_json::json!({ "ids": [a.id, b.id] }))
        .await
        .assert_redirect();

    assert_eq!(Ticket::find_or_fail(a.id).await?.inbox_state, InboxState::Dismissed);
    assert_eq!(Ticket::find_or_fail(b.id).await?.inbox_state, InboxState::Dismissed);
    assert_eq!(Ticket::find_or_fail(kept.id).await?.inbox_state, InboxState::Pending);
    Ok(())
}

#[laravel::test]
async fn selected_tickets_start_one_run_each(app: Application) -> laravel::Result<()> {
    let a = Ticket::factory().create().await?;
    let b = Ticket::factory().create().await?;

    app.post("/inbox/start")
        .json(serde_json::json!({ "ids": [a.id, b.id], "combined": false }))
        .await
        .assert_redirect();

    let runs = AgentRun::query().order_by(AgentRun::id).get().await?;
    assert_eq!(runs.len(), 2);
    assert_eq!(runs[0].ticket_id, Some(a.id));
    assert_eq!(runs[1].ticket_id, Some(b.id));
    assert!(runs.iter().all(|r| r.extra_ticket_ids.is_none()));
    assert_eq!(Ticket::find_or_fail(b.id).await?.inbox_state, InboxState::Approved);
    Ok(())
}

#[laravel::test]
async fn selected_tickets_start_one_combined_run(app: Application) -> laravel::Result<()> {
    let a = Ticket::factory().create().await?;
    let b = Ticket::factory().create().await?;

    let response = app
        .post("/inbox/start")
        .json(serde_json::json!({ "ids": [a.id, b.id], "combined": true }))
        .await;

    let runs = AgentRun::query().get().await?;
    assert_eq!(runs.len(), 1);
    assert_eq!(
        response.header("location"),
        Some(format!("/runs/{}", runs[0].id).as_str())
    );
    assert_eq!(runs[0].ticket_id, Some(a.id));
    assert_eq!(runs[0].extra_ticket_ids, Some(serde_json::json!([b.id])));
    assert!(runs[0].prompt.contains(&a.jira_key) && runs[0].prompt.contains(&b.jira_key));
    assert_eq!(runs[0].tickets().await?.len(), 2);
    assert_eq!(Ticket::find_or_fail(b.id).await?.inbox_state, InboxState::Approved);
    Ok(())
}

#[laravel::test]
async fn starting_selected_tickets_skips_those_no_longer_pending(app: Application) -> laravel::Result<()> {
    let a = Ticket::factory().create().await?;
    app.post(format!("/inbox/{}/approve", a.id)).await;
    let b = Ticket::factory().create().await?;

    app.post("/inbox/start")
        .json(serde_json::json!({ "ids": [a.id, b.id], "combined": true }))
        .await;

    // `a` already has its run; `b` alone is not "combined".
    let runs = AgentRun::query().get().await?;
    assert_eq!(runs.len(), 2);
    assert!(runs.iter().all(|r| r.extra_ticket_ids.is_none()));
    Ok(())
}

#[laravel::test(app = jira_app)]
async fn marking_a_ticket_done_moves_it_in_jira_and_keeps_a_finished_run(app: Application) -> laravel::Result<()> {
    let http = client::fake().with(
        "*/transitions",
        json!({ "transitions": [{ "id": "51", "name": "Close", "to": { "name": "Fertig" } }] }),
    );
    let ticket = Ticket::factory().create().await?;

    app.post(format!("/inbox/{}/done", ticket.id)).await.assert_redirect();

    http.assert_sent(|r| r.url().ends_with("/transitions") && r.method() == "POST");
    let run = AgentRun::query().first().await?.expect("a run");
    assert_eq!(run.state, app::models::RunState::Completed);
    assert_eq!(run.ticket_id, Some(ticket.id));
    assert_eq!(Ticket::find_or_fail(ticket.id).await?.inbox_state, InboxState::Approved);
    Ok(())
}

#[laravel::test(app = jira_app)]
async fn a_ticket_stays_in_the_inbox_when_jira_has_no_such_transition(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("*/transitions", json!({ "transitions": [] }));
    let ticket = Ticket::factory().create().await?;

    app.post(format!("/inbox/{}/wont-do", ticket.id)).await;

    assert!(AgentRun::query().first().await?.is_none());
    assert_eq!(Ticket::find_or_fail(ticket.id).await?.inbox_state, InboxState::Pending);
    Ok(())
}

#[laravel::test]
async fn a_custom_run_on_a_ticket_carries_the_extra_instructions(app: Application) -> laravel::Result<()> {
    let ticket = Ticket::factory().create().await?;

    app.get(format!("/runs/new?ticket={}", ticket.id))
        .await
        .assert_inertia()
        .component("Runs/New")
        .equals("ticket.id", ticket.id);
    app.post("/runs")
        .form([("prompt", "Only touch the API."), ("ticket_id", &ticket.id.to_string())])
        .await
        .assert_redirect();

    let run = AgentRun::query().first().await?.expect("a run");
    assert_eq!(run.ticket_id, Some(ticket.id));
    assert!(run.prompt.contains(&ticket.jira_key) && run.prompt.ends_with("Only touch the API."));
    assert_eq!(Ticket::find_or_fail(ticket.id).await?.inbox_state, InboxState::Approved);
    Ok(())
}

#[laravel::test(app = jira_app)]
async fn selected_tickets_are_closed_together(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with(
        "*/transitions",
        json!({ "transitions": [{ "id": "51", "name": "Close", "to": { "name": "Fertig" } }] }),
    );
    let one = Ticket::factory().create().await?;
    let two = Ticket::factory().create().await?;

    app.post("/inbox/done").json(json!({ "ids": [one.id, two.id] })).await;

    assert_eq!(AgentRun::query().get().await?.len(), 2);
    for id in [one.id, two.id] {
        assert_eq!(Ticket::find_or_fail(id).await?.inbox_state, InboxState::Approved);
    }
    Ok(())
}

fn finished(mut issue: Value, status: &str) -> Value {
    issue["fields"]["status"] = json!({ "name": status, "statusCategory": { "key": "done" } });
    issue
}

#[laravel::test(app = jira_app)]
async fn tickets_jira_finished_leave_the_inbox(app: Application) -> laravel::Result<()> {
    // First poll: both tickets are open. Second poll: the JQL no longer returns them. The lookup by key shows that
    // one is a duplicate now (a finished status category) and the other only moved on.
    let _http = client::fake().with(
        "*/search/jql",
        client::sequence()
            .push(json!({ "issues": [issue("PROJ-1", "One"), issue("PROJ-2", "Two")], "isLast": true }))
            .push(json!({ "issues": [], "isLast": true }))
            .push(json!({ "issues": [finished(issue("PROJ-1", "One"), "Duplicate"), {
                "key": "PROJ-2",
                "fields": { "summary": "Two", "status": { "name": "In Review", "statusCategory": { "key": "indeterminate" } } }
            }], "isLast": true })),
    );

    sync_tickets(&jira_config(&app)).await?;
    sync_tickets(&jira_config(&app)).await?;

    let one = Ticket::query()
        .filter(Ticket::jira_key.eq("PROJ-1"))
        .first()
        .await?
        .unwrap();
    let two = Ticket::query()
        .filter(Ticket::jira_key.eq("PROJ-2"))
        .first()
        .await?
        .unwrap();
    assert_eq!(
        (one.inbox_state, one.jira_status.as_str()),
        (InboxState::Closed, "Duplicate")
    );
    assert_eq!(
        (two.inbox_state, two.jira_status.as_str()),
        (InboxState::Pending, "In Review")
    );
    Ok(())
}
