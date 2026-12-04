use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("agent_runs", |table| {
            // Work that already existed for the ticket: remote branch and merge request.
            table.jsonb("existing").nullable();
        })
        .await
}
