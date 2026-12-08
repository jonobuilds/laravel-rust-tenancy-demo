use laravel::db::AnyTransaction;

/// The tenants: one row each, found by `slug`.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("teams", |table| {
            table.id();
            table.string("slug").length(64).unique();
            table.string("name");
            table.string("database_identity").length(64).nullable();
            // The demo's own columns: the two showcases are kept; visitors' are deleted.
            table.boolean("showcase").default(false);
            table.timestamp("created_at").nullable();
        })
        .await?;
    Ok(())
}
