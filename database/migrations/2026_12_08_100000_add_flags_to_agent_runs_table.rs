use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("agent_runs", |table| {
            // Extra command line flags for the run's `claude` process, as the user typed them.
            table.text("flags").nullable();
        })
        .await
}
