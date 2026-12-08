//! Making a visitor's workspace: claim a pending database, name it, schedule its deletion, and
//! refill the pool in the background.

use std::time::Duration;

use laravel_rust_tenancy::{TenancyError, TenantKey, Tenants};

use super::{DemoConfig, central, names};
use crate::tenancy::Team;

/// Live visitor workspaces (the showcases don't count).
pub async fn in_use() -> laravel::Result<i64> {
    Ok(central()?
        .query("SELECT COUNT(*) FROM teams WHERE showcase = false")
        .scalar::<i64>()
        .await?
        .unwrap_or(0))
}

/// Pending databases ready to be claimed.
pub async fn ready_pending() -> laravel::Result<i64> {
    Ok(central()?
        .query("SELECT COUNT(*) FROM tenant_pending_databases WHERE state = 'available'")
        .scalar::<i64>()
        .await?
        .unwrap_or(0))
}

/// Why a workspace couldn't be made, in words for the visitor.
#[derive(Debug)]
pub enum Refused {
    Full,
    Failed(laravel::Error),
}

/// Make a visitor's workspace and return its key.
pub async fn create(tenants: &Tenants) -> Result<String, Refused> {
    let demo = DemoConfig::current();
    if in_use().await.map_err(Refused::Failed)? >= demo.max_workspaces {
        return Err(Refused::Full);
    }

    // A free adjective-animal key; with a number on the end if the plain ones keep colliding.
    let mut attempt = 0;
    let team = loop {
        attempt += 1;
        let candidate = if attempt <= 6 {
            names::random_key()
        } else {
            names::random_key_with_number()
        };
        let Ok(key) = TenantKey::parse(&candidate) else {
            continue;
        };
        let taken = central()
            .map_err(Refused::Failed)?
            .query("SELECT COUNT(*) FROM teams WHERE slug = $1")
            .bind(key.as_str())
            .scalar::<i64>()
            .await
            .map_err(Refused::Failed)?
            .unwrap_or(0)
            > 0;
        if taken {
            if attempt > 20 {
                return Err(Refused::Failed(laravel::Error::msg("no free workspace key")));
            }
            continue;
        }
        let created = Team::create()
            .slug(key.to_string())
            .name(names::display_name(key.as_str()))
            .showcase(false)
            .created_at(laravel::now().timestamp())
            .await;
        match created {
            Ok(team) => break team,
            // Someone took it between the check and the insert: try another.
            Err(_) if attempt <= 20 => continue,
            Err(error) => return Err(Refused::Failed(error)),
        }
    };

    // Claim a pending database (a rename), or make one if the pool is empty.
    if let Err(error) = tenants.provision_from_pending(&team).await {
        let exists = matches!(
            error.downcast_ref::<TenancyError>(),
            Some(TenancyError::DatabaseExists { .. })
        );
        // Nothing of the workspace's own is left behind by a failed provisioning (beta.8): drop
        // the row so the key can be used again.
        if let Err(cleanup) = Team::query().filter(Team::id.eq(team.id)).delete().await {
            laravel::report(cleanup);
        }
        tracing::error!(workspace = %team.slug, %error, exists, "a workspace couldn't be provisioned");
        return Err(Refused::Failed(error));
    }

    // Deleted 24 hours from now by the hourly `tenants:delete-due`.
    let grace = Duration::from_secs(demo.workspace_hours * 3600);
    if let Err(error) = laravel_rust_tenancy::deletion::schedule(tenants, &team.slug, grace).await {
        // A workspace without a deletion would live for ever: take it down now instead.
        tracing::error!(workspace = %team.slug, %error, "a workspace's deletion couldn't be scheduled");
        if let Err(cleanup) = remove_now(tenants, &team).await {
            laravel::report(cleanup);
        }
        return Err(Refused::Failed(error));
    }

    refill_in_background();
    Ok(team.slug)
}

/// Deprovision a workspace and delete its row now.
pub async fn remove_now(tenants: &Tenants, team: &Team) -> laravel::Result<()> {
    tenants.deprovision(team).await?;
    Team::query().filter(Team::id.eq(team.id)).delete().await?;
    Ok(())
}

/// Top the pending pool back up, in a child process so the visitor's request doesn't wait.
/// The package has no in-code refill; `tenants:pending-create --fill` is its command.
pub fn refill_in_background() {
    super::background(&["tenants:pending-create", "--fill"]);
}
