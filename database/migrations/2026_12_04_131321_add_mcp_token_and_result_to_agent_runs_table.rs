use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("agent_runs", |table| {
            table.string("mcp_token").nullable();
            table.jsonb("result").nullable();
            table.string("base_ref").nullable();
        })
        .await
}
