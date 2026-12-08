use laravel::db::AnyTransaction;

/// The demo's own central tables.
///
/// - `demo_events`: the lifecycle events feed, one row per package event, central metadata
///   only (never anything from inside a workspace).
/// - `demo_rolling_runs`: the nightly rolling migration's last status, as JSON.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("demo_events", |table| {
            table.id();
            table.string("tenant_key").length(64).index();
            table.string("event").length(64);
            table.string("detail");
            table.timestamp("created_at").index();
        })
        .await?;

    tx.schema()
        .create("demo_rolling_runs", |table| {
            table.id();
            table.string("migration");
            table.long_text("status_json");
            table.timestamp("started_at");
            table.timestamp("finished_at").nullable();
        })
        .await
}
