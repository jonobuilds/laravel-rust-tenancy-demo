//! The nightly rolling migration: one harmless tenant migration per night, alternately adding and
//! dropping a nullable column on `projects`, rolled out with `tenants:migrate --rolling`.
//!
//! Each night's migration is registered from midnight UTC that day. `tenant_migrations()` is
//! bound in the container (built on every use), so the web server and the queue workers see the
//! new night's migration without a restart. A workspace made later runs them all in order, which
//! leaves the same schema.

use std::collections::BTreeMap;
use std::sync::{LazyLock, Mutex, PoisonError};

use laravel::db::AnyTransaction;
use laravel::time::civil::Date;
use laravel_rust_tenancy::migrations::TenantMigrations;

/// The first night. Night 0 adds the column, night 1 drops it, and so on.
pub const FIRST_NIGHT: Date = laravel::time::civil::date(2026, 12, 8);

/// The column the nightly migrations add and drop.
pub const COLUMN: &str = "nightly_probe";

/// Migration names, made once per night: `TenantMigrations` wants `&'static str`.
static NAMES: LazyLock<Mutex<BTreeMap<Date, &'static str>>> = LazyLock::new(Mutex::default);

/// Whether night `date`'s migration adds the column (or drops it).
#[must_use]
pub fn adds_on(date: Date) -> bool {
    nights_between(FIRST_NIGHT, date) % 2 == 0
}

fn nights_between(from: Date, to: Date) -> i64 {
    i64::from(from.until(to).map(|span| span.get_days()).unwrap_or(0))
}

/// Night `date`'s migration name: `2026_12_09_235900_nightly_drop_probe`.
#[must_use]
pub fn name_for(date: Date) -> &'static str {
    let mut names = NAMES.lock().unwrap_or_else(PoisonError::into_inner);
    names.entry(date).or_insert_with(|| {
        let verb = if adds_on(date) { "add" } else { "drop" };
        let name = format!(
            "{:04}_{:02}_{:02}_235900_nightly_{verb}_probe",
            date.year(),
            date.month(),
            date.day()
        );
        Box::leak(name.into_boxed_str())
    })
}

/// `migrations` with every night's migration from [`FIRST_NIGHT`] through `today`.
#[must_use]
pub fn add_nightly_migrations(mut migrations: TenantMigrations, today: Date) -> TenantMigrations {
    let mut night = FIRST_NIGHT;
    while night <= today {
        let step = if adds_on(night) {
            laravel_rust_tenancy::tenant_migration!(add_probe)
        } else {
            laravel_rust_tenancy::tenant_migration!(drop_probe)
        };
        migrations = migrations.add(name_for(night), step);
        let Ok(next) = night.tomorrow() else { break };
        night = next;
    }
    migrations
}

/// Tonight's migration name, as the rolling migration panel shows it.
#[must_use]
pub fn tonight() -> &'static str {
    name_for(laravel::time::today())
}

async fn add_probe(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("projects", |table| {
            table.string(COLUMN).nullable();
        })
        .await
}

async fn drop_probe(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("projects", |table| {
            table.drop_column(COLUMN);
        })
        .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nights_alternate() {
        assert!(adds_on(FIRST_NIGHT));
        let next = FIRST_NIGHT.tomorrow().unwrap();
        assert!(!adds_on(next));
        assert_eq!(name_for(next), "2026_12_09_235900_nightly_drop_probe");
        assert_eq!(name_for(FIRST_NIGHT), "2026_12_08_235900_nightly_add_probe");
    }
}
