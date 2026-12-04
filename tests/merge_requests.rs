mod common;

use app::agents::merge_requests::refresh;
use app::config::services::Agents;
use app::models::AgentRun;
use common::{agent_app, write};
use laravel::model::update;
use laravel::testing::prelude::*;
use serde_json::json;

fn mr_app() -> Application {
    agent_app("mr-refresh", "ok")
}

async fn run_with_mr(state: &str) -> laravel::Result<AgentRun> {
    let mut run = AgentRun::factory().create().await?;
    update!(run {
        triage: Some(json!({ "repo": "demo", "kind": "implement" })),
        existing: Some(json!({ "branch": "feature/X", "pushed_at": "now", "mr": { "iid": 290, "state": state, "title": "t", "web_url": "u", "source_branch": "feature/X" } }))
    })
    .await?;
    Ok(run)
}

#[laravel::test(app = mr_app)]
async fn an_open_merge_request_that_was_merged_updates_the_run(app: Application) -> laravel::Result<()> {
    let run = run_with_mr("opened").await?;
    write(
        "mr-refresh",
        "mr.json",
        &json!({ "iid": 290, "title": "t", "state": "merged", "source_branch": "feature/X", "target_branch": "develop", "web_url": "u" }),
    );
    let agents = app.config().section::<Agents>().clone();

    assert_eq!(refresh(&agents).await?, 1);
    let run = AgentRun::find_or_fail(run.id).await?;
    assert_eq!(run.existing.unwrap()["mr"]["state"], "merged");

    // A merged request is final: it is not asked about again.
    assert_eq!(refresh(&agents).await?, 0);
    Ok(())
}
