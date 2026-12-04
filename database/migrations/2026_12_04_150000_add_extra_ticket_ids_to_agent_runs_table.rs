use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("agent_runs", |table| {
            // A combined run works several tickets at once. `ticket_id` is the first one; these are the others.
            table.jsonb("extra_ticket_ids").nullable();
        })
        .await
}
