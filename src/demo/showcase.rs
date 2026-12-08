//! The two showcases (acme, globex): made once with `demo:setup`, reset every night with
//! `demo:nightly`, which also starts the rolling migration.

use laravel::console::{Console, command};
use laravel::container::Inject;
use laravel_rust_tenancy::{Tenants, tenancy};

use super::{SHOWCASES, central, events, invoice, jobs, lab};
use crate::tenancy::Team;

/// Each showcase's Invoice #42: client, amount in cents, currency.
fn invoice_for(key: &str) -> (&'static str, i64, &'static str) {
    if key == "acme" {
        ("Harbour & Finch Design", 128_000, "GBP")
    } else {
        ("Blue Heron Bakery", 64_050, "EUR")
    }
}

fn projects_for(key: &str) -> [&'static str; 3] {
    if key == "acme" {
        ["Spring catalogue", "Logo refresh", "Studio website"]
    } else {
        ["Warehouse move", "Q1 supplier review", "New billing system"]
    }
}

async fn find(key: &str) -> laravel::Result<Option<Team>> {
    Ok(Team::query().filter(Team::slug.eq(key)).get().await?.into_iter().next())
}

/// Make the showcases that don't exist yet, provision them, and reset them.
#[command("demo:setup")]
async fn setup(tenants: Inject<Tenants>, console: &mut Console) -> laravel::Result<u8> {
    for (key, name) in SHOWCASES {
        let team = match find(key).await? {
            Some(team) => team,
            None => {
                Team::create()
                    .slug(key)
                    .name(name)
                    .showcase(true)
                    .created_at(laravel::now().timestamp())
                    .await?
            }
        };
        let team = if team.database_identity.is_none() {
            let report = tenants.provision(&team).await?;
            console.line(format!("{key}: {report}"));
            // Provisioning stored the database's identity on the row: read it again.
            find(key)
                .await?
                .ok_or_else(|| laravel::Error::msg("showcase row vanished"))?
        } else {
            team
        };
        reset(&team).await?;
        console.line(format!("{key}: reset"));
    }
    super::kick_worker();
    Ok(0)
}

/// Every night: reset both showcases (their users, projects, settings and Invoice #42 run),
/// prune the events feed, then start the rolling migration of tonight's harmless migration.
#[command("demo:nightly")]
async fn nightly(console: &mut Console) -> laravel::Result<u8> {
    let mut failed = false;
    for (key, _) in SHOWCASES {
        match find(key).await? {
            Some(team) => match reset(&team).await {
                Ok(()) => console.line(format!("{key}: reset")),
                Err(error) => {
                    failed = true;
                    console.error(format!("{key}: {error}"));
                }
            },
            None => console.error(format!("{key}: missing; run demo:setup")),
        }
    }
    let pruned = events::prune().await?;
    console.line(format!("pruned {pruned} old events"));
    // acme first as the canary, then batches of five. The rollout itself is a workflow, which
    // the on-demand worker advances.
    super::background(&["tenants:migrate", "--rolling", "--canary-tenant=acme", "--batch=5"]);
    // Give the rollout a moment to be queued, then drain it.
    tokio::time::sleep(std::time::Duration::from_secs(5)).await;
    super::kick_worker();
    record_rollout_start().await;
    Ok(u8::from(failed))
}

async fn record_rollout_start() {
    let result = central().map(|connection| {
        connection
            .query("INSERT INTO demo_rolling_runs (migration, status_json, started_at) VALUES ($1, '', $2)")
            .bind(super::nightly::tonight())
            .bind(laravel::now().timestamp())
    });
    if let Ok(query) = result
        && let Err(error) = query.insert().await
    {
        laravel::report(error);
    }
}

/// Put a showcase back as it starts: no users, three projects, no settings, a fresh Invoice #42
/// run waiting for approval, and its lab cache entry.
pub async fn reset(team: &Team) -> laravel::Result<()> {
    let key = team.slug.clone();
    tenancy::run(team, async move {
        let connection = laravel::db::default_connection()?;
        connection.query("DELETE FROM users").delete().await?;
        connection.query("DELETE FROM projects").delete().await?;
        connection.query("DELETE FROM job_results").delete().await?;
        let now = laravel::now().timestamp();
        for name in projects_for(&key) {
            connection
                .query("INSERT INTO projects (name, created_at, updated_at) VALUES ($1, $2, $2)")
                .bind(name)
                .bind(now)
                .insert()
                .await?;
        }
        laravel_rust_tenancy::settings::forget("accent").await?;
        let store = laravel::cache::manager().default_store()?;
        store.forget(jobs::WAITING_KEY).await?;
        store
            .put(lab::CACHE_KEY, lab::cache_value(&key), laravel::time::ToSpan::hours(48))
            .await?;
        let (client, amount, currency) = invoice_for(&key);
        invoice::seed_and_start(client, amount, currency).await
    })
    .await?
}
