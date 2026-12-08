//! The "Jobs and cache" card's queued job: dispatched from a workspace's request, run on a worker
//! inside that workspace (`TenantAware`), writing a row back to the workspace's own database.

use laravel::queue::job;
use laravel::time::Timestamp;
use laravel_rust_tenancy::jobs::{JobTenant, TenantAware};
use laravel_rust_tenancy::tenancy;

use crate::tenancy::Teams;

/// The cache key counting this workspace's jobs still waiting for a worker.
pub const WAITING_KEY: &str = "jobs:waiting";

#[derive(laravel::queue::Queueable)]
pub struct WriteBack {
    pub tenant: JobTenant,
    pub queued_at: Timestamp,
}

#[job(name = "demo.write_back", tries = 3)]
impl WriteBack {
    fn middleware(&self) -> TenantAware<Teams> {
        TenantAware::new(&self.tenant, Teams)
    }

    async fn handle(self) -> laravel::Result<()> {
        let key = tenancy::require_key()?;
        let row = laravel::db::default_connection()?
            .query("SELECT current_database()::text AS db, current_user::text AS usr")
            .select_one()
            .await?
            .ok_or_else(|| laravel::Error::msg("no row"))?;
        let database: String = row.try_get("db")?;
        let user: String = row.try_get("usr")?;
        let message = format!("Hello from a queue worker, running as {key}");
        let now = laravel::now().timestamp();
        laravel::db::default_connection()?
            .query(
                "INSERT INTO job_results (message, ran_as_database, ran_as_user, queued_at, created_at) \
                 VALUES ($1, $2, $3, $4, $5)",
            )
            .bind(message)
            .bind(database)
            .bind(user)
            .bind(self.queued_at)
            .bind(now)
            .insert()
            .await?;
        let store = laravel::cache::manager().default_store()?;
        let _ = store.decrement(WAITING_KEY, 1).await;
        Ok(())
    }
}
