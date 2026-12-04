use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("run_events", |table| {
            table.id();
            table.foreign_id("run_id").references("agent_runs").cascade_on_delete();
            table.integer("seq");
            table.string("kind");
            table.jsonb("payload").default("{}");
            table.timestamp("created_at");

            table.unique(["run_id", "seq"]);
        })
        .await
}
