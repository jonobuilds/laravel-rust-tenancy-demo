use laravel::db::AnyTransaction;

/// What the "Jobs and cache" card's queued job writes back, in the workspace's own database.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("job_results", |table| {
            table.id();
            table.string("message");
            table.string("ran_as_database");
            table.string("ran_as_user");
            table.timestamp("queued_at");
            table.timestamp("created_at");
        })
        .await
}
