use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("input_requests", |table| {
            table.id();
            table.foreign_id("run_id").references("agent_runs").cascade_on_delete();
            table.string("kind");
            table.text("question");
            table.jsonb("options").nullable();
            table.text("answer").nullable();
            table.timestamp("answered_at").nullable();
            table.timestamps();

            table.index(["run_id", "answered_at"]);
        })
        .await
}
