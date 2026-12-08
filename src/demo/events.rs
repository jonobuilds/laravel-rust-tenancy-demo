//! The lifecycle events feed: one central row per event the package dispatches, under the
//! package's own event names. Metadata only (keys, database names, counts), never anything
//! from inside a workspace.

use laravel::event::{Event, listener};
use laravel::time::Timestamp;
use laravel_rust_tenancy::lifecycle::{
    DatabaseAccountRotated, TenantDeprovisioned, TenantMaintenanceEnded, TenantMaintenanceStarted, TenantProvisioned,
};
use laravel_rust_tenancy::pending::PendingDatabaseDiscarded;
use serde::Serialize;

use super::central;

/// One row of the feed.
#[derive(Debug, Clone, Serialize)]
pub struct FeedEvent {
    pub tenant: String,
    pub event: String,
    pub detail: String,
    pub created_at: Timestamp,
}

/// Record an event in the feed. A failure is only reported: the feed never fails the operation.
pub async fn record(tenant: &str, event: &str, detail: &str) {
    let now = laravel::now().timestamp();
    let detail: String = detail.chars().take(250).collect();
    let result = central().map(|connection| {
        connection
            .query(
                "INSERT INTO demo_events (tenant_key, event, detail, created_at) \
                 VALUES ($1, $2, $3, $4)",
            )
            .bind(tenant)
            .bind(event)
            .bind(detail)
            .bind(now)
    });
    match result {
        Ok(query) => {
            if let Err(error) = query.insert().await {
                laravel::report(error);
            }
        }
        Err(error) => laravel::report(error),
    }
}

/// The most recent events, newest first; for one workspace when `tenant` is given.
pub async fn recent(tenant: Option<&str>, limit: i64) -> laravel::Result<Vec<FeedEvent>> {
    let connection = central()?;
    let rows = match tenant {
        Some(tenant) => {
            connection
                .query(
                    "SELECT tenant_key, event, detail, created_at FROM demo_events \
                     WHERE tenant_key = $1 ORDER BY id DESC LIMIT $2",
                )
                .bind(tenant)
                .bind(limit)
                .select()
                .await?
        }
        None => {
            connection
                .query(
                    "SELECT tenant_key, event, detail, created_at FROM demo_events \
                     ORDER BY id DESC LIMIT $1",
                )
                .bind(limit)
                .select()
                .await?
        }
    };
    rows.iter()
        .map(|row| {
            Ok(FeedEvent {
                tenant: row.try_get("tenant_key")?,
                event: row.try_get("event")?,
                detail: row.try_get("detail")?,
                created_at: row.try_get("created_at")?,
            })
        })
        .collect()
}

/// Keep the feed to the last few days.
pub async fn prune() -> laravel::Result<u64> {
    let cutoff = laravel::now().timestamp() - laravel::time::SignedDuration::from_hours(72);
    central()?
        .query("DELETE FROM demo_events WHERE created_at < $1")
        .bind(cutoff)
        .delete()
        .await
}

#[listener]
pub async fn provisioned(event: Event<TenantProvisioned>) {
    let how = match (event.from_pool, event.created) {
        (true, _) => "claimed a pending database",
        (false, true) => "created its database",
        (false, false) => "carried on with its database",
    };
    let detail = format!(
        "{how}: {} · {} migration{} run",
        event.database,
        event.migrated.len(),
        if event.migrated.len() == 1 { "" } else { "s" }
    );
    record(&event.tenant, "TenantProvisioned", &detail).await;
}

#[listener]
pub async fn deprovisioned(event: Event<TenantDeprovisioned>) {
    let detail = if event.dropped {
        format!("dropped {} and its login roles", event.database)
    } else {
        format!("{} was already gone", event.database)
    };
    record(&event.tenant, "TenantDeprovisioned", &detail).await;
}

#[listener]
pub async fn rotated(event: Event<DatabaseAccountRotated>) {
    let detail = format!("now signs in as {}", event.account);
    record(&event.tenant, "DatabaseAccountRotated", &detail).await;
}

#[listener]
pub async fn maintenance_started(event: Event<TenantMaintenanceStarted>) {
    record(&event.tenant, "TenantMaintenanceStarted", "requests answered 503").await;
}

#[listener]
pub async fn maintenance_ended(event: Event<TenantMaintenanceEnded>) {
    record(&event.tenant, "TenantMaintenanceEnded", "serving requests again").await;
}

#[listener]
pub async fn pending_discarded(event: Event<PendingDatabaseDiscarded>) {
    let detail = format!("{}: {}", event.database, event.reason);
    record("pending pool", "PendingDatabaseDiscarded", &detail).await;
}
