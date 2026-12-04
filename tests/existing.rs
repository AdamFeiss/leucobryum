mod common;

use app::agents::triage::{Kind, Triage};
use app::agents::{tick, workspace};
use app::config::services::Agents;
use app::gitlab::{best_mr, contains_key, find_existing_branch, parse_mrs, parse_remote, summarize_discussions};
use app::jira::{Comment, format_comments, status_in};
use app::models::{AgentRun, InboxState, RunState, Ticket};
use common::{agent_app, context, dir, jira_transitions, push_remote_branch, wait_for, write};
use laravel::http::client;
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use serde_json::json;

fn branches(names: &[&str]) -> Vec<String> {
    names.iter().map(|n| n.to_string()).collect()
}

#[test]
fn remote_urls_name_host_and_project() {
    let expect = Some(("gitlab.example.com".to_string(), "acme/apps/invoicehub".to_string()));
    assert_eq!(
        parse_remote("ssh://git@gitlab.example.com:2244/acme/apps/invoicehub.git"),
        expect
    );
    assert_eq!(parse_remote("git@gitlab.example.com:acme/apps/invoicehub.git"), expect);
    assert_eq!(
        parse_remote("https://gitlab.example.com/acme/apps/invoicehub.git\n"),
        expect
    );
    assert_eq!(parse_remote("/home/x/origin.git"), None);
}

#[test]
fn a_ticket_key_must_match_whole() {
    assert!(contains_key("feature/AUGDEV-2278-mail-search", "AUGDEV-2278"));
    assert!(contains_key("augdev-2278", "AUGDEV-2278"));
    assert!(contains_key("Resolve AUGDEV-2278: x", "AUGDEV-2278"));
    assert!(!contains_key("feature/augdev-22780-other", "AUGDEV-2278"));
    assert!(!contains_key("feature/xaugdev-2278", "AUGDEV-2278"));
    assert!(!contains_key("feature/augdev-227", "AUGDEV-2278"));
}

#[test]
fn the_newest_branch_with_the_key_wins() {
    let found = find_existing_branch(
        &branches(&[
            "develop",
            "feature/AUGDEV-22780-x",
            "feature/AUGDEV-2278-new",
            "bugfix/augdev-2278-old",
        ]),
        "AUGDEV-2278",
    );

    assert_eq!(found.as_deref(), Some("feature/AUGDEV-2278-new"));
    assert_eq!(
        find_existing_branch(&branches(&["develop", "main"]), "AUGDEV-2278"),
        None
    );
}

#[test]
fn merge_requests_are_matched_by_branch_or_jira_link_and_open_ones_win() {
    let list = json!([
        { "iid": 9, "title": "unrelated", "state": "opened", "source_branch": "feature/other", "target_branch": "develop", "web_url": "u9",
          "description": "mentions AUGDEV-2278 in passing" },
        { "iid": 8, "title": "old try", "state": "merged", "source_branch": "feature/augdev-2278-a", "target_branch": "develop", "web_url": "u8", "description": "" },
        { "iid": 7, "title": "augdev 2278 search", "state": "opened", "source_branch": "mail-search", "target_branch": "develop", "web_url": "u7",
          "description": "### Jira\\nhttps://x.atlassian.net/browse/AUGDEV-2278\\n" },
    ]);

    let mrs = parse_mrs(&list, "AUGDEV-2278");

    assert_eq!(
        mrs.iter().map(|m| m.iid).collect::<Vec<_>>(),
        [8, 7],
        "the passing mention is not a match"
    );
    assert_eq!(best_mr(&mrs).unwrap().iid, 7);
    assert_eq!(
        best_mr(&mrs[..1]).unwrap().iid,
        8,
        "a merged MR is still reported when it is the only one"
    );
}

#[test]
fn review_threads_list_unresolved_ones_with_their_place() {
    let discussions = json!([
        { "notes": [{ "system": false, "resolvable": true, "resolved": false, "author": { "name": "Anna" }, "body": "Please rename this.\nIt is unclear.",
                      "position": { "new_path": "app/Mail.php", "new_line": 42 } },
                    { "system": false, "resolvable": true, "resolved": false, "author": { "name": "Bob" }, "body": "Agreed." }] },
        { "notes": [{ "system": false, "resolvable": true, "resolved": true, "author": { "name": "Anna" }, "body": "Fixed typo" }] },
        { "notes": [{ "system": true, "author": { "name": "Anna" }, "body": "added 1 commit" }] },
        { "notes": [{ "system": false, "resolvable": false, "author": { "name": "Cy" }, "body": "Looks good overall" }] },
    ]);

    let text = summarize_discussions(&discussions);

    assert!(text.contains("unresolved thread [app/Mail.php:42]"));
    assert!(text.contains("Anna: Please rename this.\n    It is unclear."));
    assert!(text.contains("Bob: Agreed."));
    assert!(text.contains("comment:\n    Cy: Looks good overall"));
    assert!(!text.contains("Fixed typo") && !text.contains("added 1 commit"));
}

#[test]
fn status_lists_ignore_case_and_spaces() {
    assert!(status_in("review", "Review"));
    assert!(status_in(" In Review ", "Review, in review"));
    assert!(!status_in("In Arbeit", "Review"));
    assert!(!status_in("Review", ""));
}

#[test]
fn comments_are_listed_oldest_first() {
    let comments = [
        Comment {
            author: "Anna".into(),
            created: "2026-12-01".into(),
            body: "first\nsecond line".into(),
        },
        Comment {
            author: "Bob".into(),
            created: "2026-12-02".into(),
            body: "later".into(),
        },
    ];

    assert_eq!(
        format_comments(&comments),
        "- Anna (2026-12-01): first\n  second line\n- Bob (2026-12-02): later\n"
    );
}

fn triage() -> Triage {
    Triage {
        repo: "demo".into(),
        kind: Kind::Implement,
        app: None,
        plan: String::new(),
        branch: Some("Fix the thing".into()),
    }
}

fn fresh_app() -> Application {
    agent_app("ex-fresh", "ok")
}
fn branch_app() -> Application {
    agent_app("ex-branch", "ok")
}
fn mr_app() -> Application {
    agent_app("ex-mr", "ok")
}
fn rework_app() -> Application {
    agent_app("ex-rework", "ok")
}

#[laravel::test(app = fresh_app)]
async fn without_earlier_work_a_new_feature_branch_is_created(app: Application) -> laravel::Result<()> {
    push_remote_branch("ex-fresh", "feature/PROJ-30-unrelated", "other.txt");
    let agents = app.config().section::<Agents>().clone();

    let prepared = workspace::prepare(&agents, "PROJ-3", "Fix the thing", &triage()).await?;

    assert_eq!(prepared.branch, "feature/PROJ-3_Fix_The_Thing");
    assert!(prepared.existing.is_none(), "PROJ-30 is a different ticket");
    assert!(!std::path::Path::new(&prepared.worktree).join("other.txt").exists());
    Ok(())
}

#[laravel::test(app = branch_app)]
async fn a_remote_branch_with_the_ticket_key_is_continued(app: Application) -> laravel::Result<()> {
    push_remote_branch("ex-branch", "feature/PROJ-5-colleague-name", "colleague.txt");
    let agents = app.config().section::<Agents>().clone();

    let prepared = workspace::prepare(&agents, "PROJ-5", "Fix the thing", &triage()).await?;

    assert_eq!(prepared.branch, "feature/PROJ-5-colleague-name");
    assert!(
        std::path::Path::new(&prepared.worktree).join("colleague.txt").exists(),
        "the colleague's commit is checked out"
    );
    assert_eq!(
        prepared.existing.as_ref().unwrap()["branch"],
        "feature/PROJ-5-colleague-name"
    );
    assert!(prepared.existing.as_ref().unwrap()["mr"].is_null());
    assert!(prepared.instructions.contains("Continue from it"));
    Ok(())
}

#[laravel::test(app = mr_app)]
async fn an_open_merge_request_names_the_branch_and_brings_its_review_threads(app: Application) -> laravel::Result<()> {
    push_remote_branch("ex-mr", "mail-search", "search.txt");
    write(
        "ex-mr",
        "merge_requests.json",
        &json!([{
            "iid": 7, "title": "Mail search", "state": "opened", "source_branch": "mail-search", "target_branch": "main",
            "web_url": "https://gitlab.test/acme/apps/demo/-/merge_requests/7", "description": "https://x.atlassian.net/browse/PROJ-6"
        }]),
    );
    write(
        "ex-mr",
        "discussions.json",
        &json!([{ "notes": [{
        "system": false, "resolvable": true, "resolved": false, "author": { "name": "Anna" },
        "body": "This query is slow.", "position": { "new_path": "src/Search.php", "new_line": 12 } }] }]),
    );
    let agents = app.config().section::<Agents>().clone();

    let prepared = workspace::prepare(&agents, "PROJ-6", "Search mails", &triage()).await?;

    assert_eq!(
        prepared.branch, "mail-search",
        "the branch comes from the MR, not from the key"
    );
    assert!(std::path::Path::new(&prepared.worktree).join("search.txt").exists());
    assert_eq!(prepared.existing.as_ref().unwrap()["mr"]["iid"], 7);
    assert!(
        prepared.review_context.contains("src/Search.php:12")
            && prepared.review_context.contains("This query is slow.")
    );
    assert!(prepared.instructions.contains("!7"));
    Ok(())
}

#[laravel::test(app = rework_app)]
async fn a_ticket_in_review_is_continued_without_moving_its_status(app: Application) -> laravel::Result<()> {
    push_remote_branch("ex-rework", "feature/PROJ-20-colleague", "colleague.txt");
    write(
        "ex-rework",
        "merge_requests.json",
        &json!([{
            "iid": 7, "title": "T", "state": "opened", "source_branch": "feature/PROJ-20-colleague", "target_branch": "main", "web_url": "u7", "description": ""
        }]),
    );
    write(
        "ex-rework",
        "discussions.json",
        &json!([{ "notes": [{ "system": false, "resolvable": true, "resolved": false, "author": { "name": "Anna" }, "body": "Please add a test." }] }]),
    );
    let http = client::fake()
        .with("*/PROJ-20/comment*", json!({ "comments": [{ "author": { "displayName": "Reviewer" }, "created": "2026-12-03T10:00:00.000+0000",
            "body": { "type": "doc", "content": [{ "type": "paragraph", "content": [{ "type": "text", "text": "Edge case missing" }] }] } }] }))
        .with("*/issue/PROJ-20?*", json!({ "fields": { "status": { "name": "Review" } } }))
        .with("*/transitions", jira_transitions());
    let ticket = Ticket::factory().create().await?;
    let mut ticket = Ticket::find_or_fail(ticket.id).await?;
    update!(ticket {
        jira_key: "PROJ-20".to_string(),
        summary: "Rework me".to_string(),
        inbox_state: InboxState::Approved
    })
    .await?;
    let run = create!(AgentRun {
        ticket_id: ticket.id,
        prompt: AgentRun::prompt_for(&ticket)
    })
    .await?;

    tick(&context(&app)).await?;
    let run = wait_for(run.id, RunState::Completed).await;

    assert_eq!(run.branch.as_deref(), Some("feature/PROJ-20-colleague"));
    assert_eq!(run.existing.as_ref().unwrap()["mr"]["iid"], 7);
    let prompt = std::fs::read_to_string(dir("ex-rework").join("last-prompt.txt")).unwrap();
    for wanted in [
        "Jira status: Review",
        "Reviewer (2026-12-03): Edge case missing",
        "unresolved thread",
        "Please add a test.",
    ] {
        assert!(prompt.contains(wanted), "prompt lacks {wanted:?}:\n{prompt}");
    }
    http.assert_not_sent(|r| r.url().ends_with("/transitions") && r.method() == laravel::http::Method::POST);
    Ok(())
}
