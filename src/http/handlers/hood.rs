//! "Under the hood": central, public and read-only. Stat tiles from `tenants:usage` and the
//! pending pool, the rolling migration from `tenants:migrate --status --json`, the workspaces
//! table from `tenants:list --json`, and the lifecycle events feed. Nothing from inside a
//! workspace: no projects, users, invoices or cache entries.

use std::collections::BTreeSet;
use std::time::Duration;

use laravel::inertia::{self, Page, props};
use laravel::time::ToSpan as _;
use laravel_rust_tenancy::TenantKey;
use serde_json::{Value, json};

use crate::demo::{DemoConfig, central, events, nightly, workspaces};
use crate::tenancy::tenant_migrations;

pub async fn show() -> laravel::Result<Page> {
    let demo = DemoConfig::current();
    let list = cached_command("hood:list", &["tenants:list", "--json"], 60).await;
    let usage = cached_command("hood:usage", &["tenants:usage", "--json"], 60).await;
    let rolling = cached_command("hood:rolling", &["tenants:migrate", "--status", "--json"], 15).await;

    let deletions = laravel_rust_tenancy::deletion::all().await?;
    let roles = roles().await?;
    let created = created_at().await?;
    let schema = schema_status().await;

    let rows: Vec<Value> = list
        .as_ref()
        .and_then(Value::as_array)
        .map(|tenants| {
            tenants
                .iter()
                .map(|tenant| {
                    let key = tenant["key"].as_str().unwrap_or_default().to_owned();
                    let bytes = usage
                        .as_ref()
                        .and_then(Value::as_array)
                        .and_then(|usage| usage.iter().find(|row| row["key"] == tenant["key"]))
                        .and_then(|row| row["database_bytes"].as_u64());
                    json!({
                        "key": key,
                        "database": tenant["database"],
                        "database_exists": tenant["database_exists"],
                        "error": tenant["error"],
                        "role": roles.iter().find(|(k, _)| *k == key).map(|(_, role)| role.clone()),
                        "database_bytes": bytes,
                        "schema": schema.iter().find(|(k, _)| *k == key).map(|(_, status)| status.clone()),
                        "created_at": created.iter().find(|(k, _)| *k == key).and_then(|(_, at)| *at),
                        "deletes_at": deletions.iter().find(|d| d.key.as_str() == key).map(|d| d.delete_after),
                        "showcase": crate::demo::showcase_name(&key).is_some(),
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    let total_bytes: u64 = usage
        .as_ref()
        .and_then(Value::as_array)
        .map(|rows| rows.iter().filter_map(|row| row["database_bytes"].as_u64()).sum())
        .unwrap_or(0);
    let next_deletion = deletions.first().map(|deletion| deletion.delete_after);
    // The schedule runs `tenants:delete-due` at the top of every hour.
    let now = laravel::time::Timestamp::now();
    let next_cleanup = now
        .round(
            laravel::time::TimestampRound::new()
                .smallest(laravel::time::Unit::Hour)
                .mode(laravel::time::RoundMode::Ceil),
        )
        .unwrap_or(now);

    Ok(inertia::render(
        "UnderTheHood",
        props! {
            tiles => json!({
                "in_use": workspaces::in_use().await?,
                "limit": demo.max_workspaces,
                "ready_pending": workspaces::ready_pending().await?,
                "pending_target": laravel::config().section::<laravel_rust_tenancy::TenancyConfig>().pending_pool_size,
                "next_cleanup": next_cleanup,
                "next_deletion": next_deletion,
                "database_server": database_server().await.unwrap_or_else(|_| "unavailable".into()),
                "total_bytes": total_bytes,
            }),
            rolling => json!({
                "status": rolling,
                "tonight": nightly::tonight(),
                "adds_tonight": nightly::adds_on(laravel::time::today()),
                "column": nightly::COLUMN,
            }),
            workspaces => rows,
            events => events::recent(None, 40).await?,
            commands_ok => list.is_some() && usage.is_some(),
        },
    ))
}

/// Run one of the application's own commands and parse its JSON output, cached for `seconds`
/// in the central cache so a busy page doesn't run it on every view.
async fn cached_command(cache_key: &str, args: &[&str], seconds: i64) -> Option<Value> {
    let store = laravel::cache::manager().default_store().ok()?;
    if let Ok(Some(cached)) = store.get::<Value>(cache_key).await {
        return Some(cached);
    }
    let exe = std::env::current_exe().ok()?;
    let output = tokio::time::timeout(
        Duration::from_secs(30),
        tokio::process::Command::new(exe)
            .args(args)
            .stdin(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .output(),
    )
    .await
    .ok()?
    .ok()?;
    let text = String::from_utf8_lossy(&output.stdout);
    // The JSON is the command's output; anything before it (a banner) is skipped.
    let start = text.find(['[', '{', 'n'])?;
    let value: Value = serde_json::from_str(text[start..].trim()).ok()?;
    let _ = store.put(cache_key, &value, seconds.seconds()).await;
    Some(value)
}

/// Each workspace's current login role, from the package's credentials table (names only).
async fn roles() -> laravel::Result<Vec<(String, String)>> {
    let rows = central()?
        .query("SELECT tenant_key, username FROM tenant_database_users")
        .select()
        .await?;
    rows.iter()
        .map(|row| Ok((row.try_get("tenant_key")?, row.try_get("username")?)))
        .collect()
}

async fn created_at() -> laravel::Result<Vec<(String, Option<laravel::time::Timestamp>)>> {
    let rows = central()?.query("SELECT slug, created_at FROM teams").select().await?;
    rows.iter()
        .map(|row| Ok((row.try_get("slug")?, row.try_get("created_at")?)))
        .collect()
}

/// Each workspace's schema: how many registered tenant migrations it hasn't run. It reads only
/// the package's `tenant_migrations` bookkeeping table, as `tenants:migrate:status` does; cached
/// for a minute.
async fn schema_status() -> Vec<(String, String)> {
    let Ok(store) = laravel::cache::manager().default_store() else {
        return Vec::new();
    };
    if let Ok(Some(cached)) = store.get::<Vec<(String, String)>>("hood:schema").await {
        return cached;
    }
    let Ok(teams) = crate::tenancy::Team::query().get().await else {
        return Vec::new();
    };
    let registered: BTreeSet<String> = tenant_migrations().names().into_iter().map(str::to_owned).collect();
    let mut statuses = Vec::new();
    for team in teams {
        if team.database_identity.is_none() {
            continue;
        }
        let Ok(key) = TenantKey::parse(&team.slug) else {
            continue;
        };
        let text = match applied_migrations(&key).await {
            Ok(applied) => match registered.difference(&applied).count() {
                0 => "up to date".to_owned(),
                pending => format!("{pending} pending"),
            },
            Err(error) => {
                tracing::warn!(tenant = %team.slug, %error, "schema status unavailable");
                "unavailable".to_owned()
            }
        };
        statuses.push((team.slug.clone(), text));
    }
    let _ = store.put("hood:schema", &statuses, 60.seconds()).await;
    statuses
}

/// The migrations recorded in a workspace's `tenant_migrations`, read with the template
/// connection's (owner) credentials. `tenants:migrate:status` runs as the workspace's runtime
/// role, which can't read that table when every workspace has its own role.
async fn applied_migrations(key: &TenantKey) -> laravel::Result<BTreeSet<String>> {
    use laravel::db::sqlx::{Connection as _, PgConnection};
    let database = laravel::config()
        .section::<laravel_rust_tenancy::TenancyConfig>()
        .database_name(key)?;
    let options = crate::demo::lab::template_options()?
        .database(&database)
        .application_name("lrt-demo under the hood")
        .options([("statement_timeout", "3000")]);
    let mut connection = PgConnection::connect_with(&options)
        .await
        .map_err(|error| laravel::Error::msg(error.to_string()))?;
    let names: Vec<String> = laravel::db::sqlx::query_scalar("SELECT migration FROM tenant_migrations")
        .fetch_all(&mut connection)
        .await
        .map_err(|error| laravel::Error::msg(error.to_string()))?;
    let _ = connection.close().await;
    Ok(names.into_iter().collect())
}

/// The database server's version, without its address.
async fn database_server() -> laravel::Result<String> {
    let version: Option<String> = central()?.query("SHOW server_version").scalar::<String>().await?;
    Ok(format!(
        "PostgreSQL {}",
        version
            .unwrap_or_default()
            .split_whitespace()
            .next()
            .unwrap_or_default()
    ))
}
