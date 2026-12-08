use laravel::db::AnyTransaction;

/// A workspace's projects, in its own database.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("projects", |table| {
            table.id();
            table.string("name");
            table.timestamps();
        })
        .await
}
