use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("connectors", |table| {
            table.id();
            // One connector per kind: `jira`, `gitlab`.
            table.string("kind").unique();
            table.boolean("enabled").default(true);
            // Settings that are not secret, for example the Jira address and the JQL.
            table.jsonb("config").default("{}");
            // The token, encrypted with APP_KEY. Never sent to the browser.
            table.text("secret").nullable();
            // The steps the runner takes for this connector, in order.
            table.jsonb("workflow").default("[]");
            table.timestamps();
        })
        .await
}
