use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("agent_runs", |table| {
            table.id();
            table.foreign_id("ticket_id").nullable().references("tickets").null_on_delete();
            table.text("prompt");
            table.string("state").default("approved");
            table.string("desired_state").default("run");
            table.boolean("stalled").default(false);
            table.string("session_id").nullable();
            table.integer("pid").nullable();
            table.string("model").nullable();
            table.jsonb("triage").nullable();
            table.string("worktree_path").nullable();
            table.string("branch").nullable();
            table.string("container_name").nullable();
            table.string("db_name").nullable();
            table.big_integer("input_tokens").default(0);
            table.big_integer("output_tokens").default(0);
            table.double("cost_usd").default(0.0);
            table.text("error").nullable();
            table.timestamp("started_at").nullable();
            table.timestamp("last_event_at").nullable();
            table.timestamp("finished_at").nullable();
            table.timestamps();

            table.index(["state"]);
            table.index(["ticket_id"]);
        })
        .await
}
