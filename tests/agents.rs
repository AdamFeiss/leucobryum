use app::agents::claude::{AgentArgs, agent_args};
use app::agents::stream::{parse_line, todos};
use app::agents::triage::{self, Kind};
use app::agents::workspace::{branch_name, container_name, env_value, ident, patch_env_template, sidecar_run_args};
use app::jira::adf_to_text;
use app::models::{AgentRun, TaskStatus};
use laravel::testing::prelude::*;
use serde_json::json;

#[test]
fn parse_line_names_events_by_type_and_subtype() {
    let event = parse_line(r#"{"type":"system","subtype":"init","session_id":"s1"}"#).unwrap();
    assert_eq!(event.kind, "system.init");
    assert_eq!(parse_line(r#"{"type":"assistant"}"#).unwrap().kind, "assistant");
    assert!(parse_line("not json").is_none());
    assert!(parse_line("").is_none());
}

#[test]
fn todo_write_calls_become_tasks() {
    let event = parse_line(
        &json!({ "type": "assistant", "message": { "content": [
            { "type": "text", "text": "hi" },
            { "type": "tool_use", "name": "TodoWrite", "input": { "todos": [
                { "content": "A", "status": "completed" },
                { "content": "B", "status": "in_progress" },
                { "content": "C", "status": "pending" } ] } } ] } })
        .to_string(),
    )
    .unwrap();

    let tasks = todos(&event).unwrap();

    assert_eq!(
        tasks,
        [
            ("A".into(), TaskStatus::Done),
            ("B".into(), TaskStatus::InProgress),
            ("C".into(), TaskStatus::Pending)
        ]
    );
}

#[test]
fn branch_names_are_short_english_and_branch_safe() {
    assert_eq!(
        branch_name("PROJ-12", "Fix the Login-Bug!"),
        "PROJ-12_Fix_The_Login_Bug"
    );
    assert_eq!(branch_name("PROJ-12", "???"), "PROJ-12");
    // At most five words, and never a dangling filler word at the end.
    assert_eq!(
        branch_name(
            "AUGDEV-2285",
            "Dokumentensuche -> Kurzbeschreibung in der Übersicht mit anzeigen"
        ),
        "AUGDEV-2285_Dokumentensuche_Kurzbeschreibung"
    );
    assert_eq!(
        branch_name("A-1", "Show document description"),
        "A-1_Show_Document_Description"
    );
    assert_eq!(branch_name("A-1", "Größe prüfen"), "A-1_Groesse_Pruefen");
    assert!(branch_name("PROJ-12", &"word ".repeat(30)).len() <= 8 + 41);
    assert_eq!(
        container_name("AUGDEV-2275", "invoicehub"),
        "jar-augdev-2275-invoicehub"
    );
    assert_eq!(ident("Augdev-1; DROP"), "augdev_1__drop");
}

#[test]
fn triage_answers_may_be_wrapped_in_prose_and_fences() {
    let output = json!({ "type": "result", "result": "Here you go:\n```json\n{\"repo\":\"invoicehub\",\"kind\":\"explore\",\"app\":\"invoicehub\",\"plan\":\"look\"}\n```" });

    let found = triage::parse(&output.to_string()).unwrap();

    assert_eq!(
        (found.repo.as_str(), found.kind, found.app.as_deref()),
        ("invoicehub", Kind::Explore, Some("invoicehub"))
    );
}

#[test]
fn bad_triage_answers_are_errors() {
    assert!(triage::parse("nope").is_err());
    assert!(triage::parse(&json!({ "result": "no json here" }).to_string()).is_err());
    assert!(triage::parse(&json!({ "result": "{\"repo\":1}" }).to_string()).is_err());
    assert!(
        triage::parse(&json!({ "is_error": true, "result": "rate limited" }).to_string())
            .unwrap_err()
            .contains("rate limited")
    );
}

#[laravel::test]
async fn agent_args_start_or_resume_a_session_and_route_permissions_to_the_runner(
    _app: Application,
) -> laravel::Result<()> {
    let run = AgentRun::factory().create().await?;
    let mk = |resume| AgentArgs {
        yolo: false,
        run: &run,
        session_id: "abc",
        resume,
        mcp_url: "http://x/api/mcp/runs/t",
        allowed_tools: "Read,Edit",
        system_prompt: "sys",
    };

    let first = agent_args(&mk(false));
    let mut flagged = run.clone();
    flagged.flags = Some("--model opus --effort 'very high'".into());
    let with_flags = agent_args(&AgentArgs {
        run: &flagged,
        ..mk(false)
    });
    assert_eq!(
        with_flags[with_flags.len() - 4..],
        ["--model", "opus", "--effort", "very high"]
    );
    let again = agent_args(&mk(true));

    let value = |args: &[String], flag: &str| args.iter().position(|a| a == flag).map(|i| args[i + 1].clone());
    assert_eq!(value(&first, "--session-id").as_deref(), Some("abc"));
    assert!(!first.contains(&"--resume".to_string()));
    assert_eq!(value(&again, "--resume").as_deref(), Some("abc"));
    assert_eq!(
        value(&first, "--permission-prompt-tool").as_deref(),
        Some("mcp__runner__approve")
    );
    assert_eq!(value(&first, "--allowedTools").as_deref(), Some("Read,Edit"));
    assert!(
        value(&first, "--mcp-config")
            .unwrap()
            .contains("http://x/api/mcp/runs/t")
    );
    assert!(first.contains(&"--strict-mcp-config".to_string()));
    assert!(!first.contains(&"--dangerously-skip-permissions".to_string()));
    Ok(())
}

#[laravel::test]
async fn yolo_mode_skips_permission_checks_but_keeps_the_runner_tools(_app: Application) -> laravel::Result<()> {
    let run = AgentRun::factory().create().await?;
    let args = agent_args(&AgentArgs {
        yolo: true,
        run: &run,
        session_id: "abc",
        resume: false,
        mcp_url: "http://x/api/mcp/runs/t",
        allowed_tools: "Read,Edit",
        system_prompt: "sys",
    });

    assert!(args.contains(&"--dangerously-skip-permissions".to_string()));
    for flag in ["--permission-mode", "--allowedTools", "--permission-prompt-tool"] {
        assert!(!args.contains(&flag.to_string()), "{flag}");
    }
    assert!(args.contains(&"--mcp-config".to_string()));
    Ok(())
}

#[test]
fn env_files_are_read_and_the_template_gets_its_own_database() {
    let env = "A=1\nINVOICEHUB_PHP_BACKEND_CODE_OVERRIDE=/home/x/gitlab/invoicehub/laravel\n#B=2\n";
    assert_eq!(
        env_value(env, "INVOICEHUB_PHP_BACKEND_CODE_OVERRIDE").as_deref(),
        Some("/home/x/gitlab/invoicehub/laravel")
    );
    assert_eq!(env_value(env, "B"), None);

    let patched = patch_env_template(
        "APP_ENV=local\nDB_DATABASE=invoicehub\nDB_HOST=h\n",
        "invoicehub_proj_1",
    );
    assert!(patched.contains("DB_DATABASE=invoicehub_proj_1\n") && patched.contains("DB_HOST=h"));
}

#[test]
fn the_sidecar_mounts_the_worktree_instead_of_the_shared_checkout() {
    let inspect = json!({
        "Config": { "Image": "registry/acme/apps/invoicehub:develop", "Env": ["DATABASE_HOST=mysql", "APP_ENV=dev"] },
        "HostConfig": { "ExtraHosts": ["portal.example.dev:host-gateway"] },
        "NetworkSettings": { "Networks": { "pymiddleware_default": {} } },
        "Mounts": [
            { "Type": "bind", "Source": "/cfg/invoicehub-app.env.tmpl", "Destination": "/opt/invoicehub-app/laravel/.env.tmpl", "RW": false },
            { "Type": "bind", "Source": "/state/sockets/aug_invoicehub", "Destination": "/run/aug_invoicehub", "RW": true },
            { "Type": "bind", "Source": "/home/x/gitlab/invoicehub/laravel/app", "Destination": "/opt/invoicehub-app/laravel/app", "RW": true },
            { "Type": "volume", "Source": "vol", "Destination": "/data", "RW": true },
        ]
    });

    let args = sidecar_run_args(
        &inspect,
        "jar-p-1-invoicehub",
        "/home/x/gitlab/invoicehub/laravel",
        "/ws/P-1/invoicehub/laravel",
        "/ws/P-1/.sidecar.tmpl",
    );

    let joined = args.join(" ");
    assert!(joined.starts_with("run -d --name jar-p-1-invoicehub --network pymiddleware_default"));
    assert!(joined.contains("--add-host portal.example.dev:host-gateway"));
    assert!(joined.contains("-e DATABASE_HOST=mysql"));
    assert!(joined.contains("-v /ws/P-1/invoicehub/laravel/app:/opt/invoicehub-app/laravel/app"));
    assert!(joined.contains("-v /ws/P-1/.sidecar.tmpl:/opt/invoicehub-app/laravel/.env.tmpl:ro"));
    assert!(!joined.contains("/run/aug_invoicehub"), "no ingress socket");
    assert!(!joined.contains("/home/x/gitlab"), "never mounts the shared checkout");
    assert!(!joined.contains("/data"), "only bind mounts are copied");
    assert!(joined.ends_with("registry/acme/apps/invoicehub:develop"));
}

#[test]
fn adf_flattens_to_text() {
    let doc = json!({ "type": "doc", "content": [
        { "type": "paragraph", "content": [{ "type": "text", "text": "One" }] },
        { "type": "bulletList", "content": [{ "type": "listItem", "content": [{ "type": "paragraph", "content": [{ "type": "text", "text": "Two" }] }] }] } ] });
    assert_eq!(adf_to_text(&doc), "One\nTwo");
}

#[laravel::test]
async fn concurrent_event_appends_get_distinct_sequence_numbers(_app: Application) -> laravel::Result<()> {
    use app::agents::stream::append;
    use app::models::RunEvent;
    let run = AgentRun::factory().create().await?;

    let writers: Vec<_> = (0..4)
        .map(|w| {
            let id = run.id;
            laravel::task::spawn(async move {
                for n in 0..6 {
                    append(id, format!("w{w}"), json!({ "n": n })).await.unwrap();
                }
            })
        })
        .collect();
    for writer in writers {
        writer.await.unwrap();
    }

    let mut seqs: Vec<i32> = RunEvent::query().get().await?.iter().map(|e| e.seq).collect();
    seqs.sort();
    assert_eq!(seqs, (0..24).collect::<Vec<_>>());
    Ok(())
}

#[test]
fn front_matter_is_not_part_of_a_style_guide() {
    use app::agents::skills::strip_frontmatter;
    assert_eq!(strip_frontmatter("---\nname: x\n---\nBody"), "Body");
    assert_eq!(strip_frontmatter("No front matter"), "No front matter");
    assert_eq!(strip_frontmatter("---\nunclosed"), "---\nunclosed");
}

#[test]
fn no_guides_add_nothing_to_the_prompt() {
    assert_eq!(app::agents::skills::load(&[]), "");
    assert_eq!(app::agents::skills::load(&["/no/such/file.md".to_string()]), "");
}
