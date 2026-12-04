use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("run_tasks", |table| {
            table.id();
            table.foreign_id("run_id").references("agent_runs").cascade_on_delete();
            table.string("title");
            table.string("status").default("pending");
            table.integer("position");
            table.timestamps();

            table.index(["run_id", "position"]);
        })
        .await
}
