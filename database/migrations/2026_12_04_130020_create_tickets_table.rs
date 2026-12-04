use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("tickets", |table| {
            table.id();
            table.string("jira_key").unique();
            table.string("summary");
            table.text("description").nullable();
            table.string("jira_status");
            table.string("assignee").nullable();
            table.string("url");
            table.jsonb("raw").default("{}");
            table.string("inbox_state").default("pending");
            table.timestamp("first_seen_at");
            table.timestamp("last_synced_at");
            table.timestamps();

            table.index(["inbox_state"]);
        })
        .await
}
