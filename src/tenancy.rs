//! Multi-tenancy, as `tenancy:install` wrote it: the tenant model and its finder, the
//! central migration for the `teams` table, and the configuration. Read
//! https://jonobuilds.github.io/laravel-rust-tenancy/guide/how-isolation-works before writing
//! tenant code.

use laravel::config::app::Environment;
use laravel::config::cache::StoreConfig;
use laravel::foundation::ApplicationBuilder;
use laravel::model::model;
use laravel::time::Timestamp;
use laravel_rust_tenancy::deletion::TenantDeletions;
use laravel_rust_tenancy::migrations::TenantMigrations;
use laravel_rust_tenancy::settings::TenantSetting;
use laravel_rust_tenancy::{
    Mode, StoredIdentity, TenancyConfig, TenancyServiceProvider, Tenant, TenantKey, TenantUserPasswords, Tenants,
    tenant_finder,
};

use crate::demo::DemoConfig;

// The central migrations tenancy needs, in `database/tenancy_migrations`, as
// `central_migrations()`.
laravel::db::migrations!(fn central_migrations = "database/tenancy_migrations");

/// A tenant: a row in the central `teams` table. `slug` is its tenant key: `[a-z0-9_-]`,
/// 1 to 64 characters.
#[model(table = "teams")]
pub struct Team {
    pub id: i64,
    pub slug: String,
    pub name: String,
    /// The identity of the tenant's database, stored when it's provisioned. A request is
    /// served only a database whose marker carries this identity.
    pub database_identity: Option<String>,
    /// One of the two showcases (acme, globex): kept, and reset every night.
    pub showcase: bool,
    pub created_at: Option<Timestamp>,
}

impl Tenant for Team {
    fn tenant_key(&self) -> String {
        self.slug.clone()
    }

    fn database_identity(&self) -> StoredIdentity {
        StoredIdentity::from_column(self.database_identity.clone())
    }

    /// With subdomains on, a workspace's home is `{key}.{DEMO_BASE_DOMAIN}`, so
    /// `RedirectToPrimaryDomain` sends `/t/{key}` there. With them off there's no other host.
    fn primary_domain(&self) -> Option<String> {
        let demo = laravel::config().get::<DemoConfig>().cloned().unwrap_or_default();
        demo.subdomains.then(|| format!("{}.{}", self.slug, demo.base_domain))
    }
}

tenant_finder!(
    /// Finds tenants by `slug`, walks them in `slug` order for the `tenants:*` commands, and
    /// stores each one's database identity.
    pub Teams, Team, slug, identity = database_identity
);

/// The migrations every tenant database gets, with `tenants:migrate`. Write each one in
/// `database/tenant_migrations` and add it here:
///
/// ```ignore
/// TenantMigrations::new().add(
///     "2026_01_01_000001_create_projects_table",
///     laravel_rust_tenancy::tenant_migration!(create_projects_table::migrate),
/// )
///
/// #[path = "../database/tenant_migrations/2026_01_01_000001_create_projects_table.rs"]
/// mod create_projects_table;
/// ```
#[must_use]
pub fn tenant_migrations() -> TenantMigrations {
    let migrations = TenantMigrations::new()
        .add(
            "2026_12_08_000001_create_projects_table",
            laravel_rust_tenancy::tenant_migration!(create_projects_table::migrate),
        )
        .add(
            "2026_12_08_000002_create_invoices_table",
            laravel_rust_tenancy::tenant_migration!(create_invoices_table::migrate),
        )
        .add(
            "2026_12_08_000003_create_job_results_table",
            laravel_rust_tenancy::tenant_migration!(create_job_results_table::migrate),
        )
        .add(
            "2026_12_08_030636_create_users_table",
            laravel_rust_tenancy::tenant_migration!(create_users_table::migrate),
        );
    // One harmless migration per night since the demo started, for the rolling migration panel.
    crate::demo::nightly::add_nightly_migrations(migrations, laravel::time::today())
}

#[path = "../database/tenant_migrations/2026_12_08_000002_create_invoices_table.rs"]
mod create_invoices_table;
#[path = "../database/tenant_migrations/2026_12_08_000003_create_job_results_table.rs"]
mod create_job_results_table;
#[path = "../database/tenant_migrations/2026_12_08_000001_create_projects_table.rs"]
mod create_projects_table;
/// Each tenant's users, in its own database (`tenancy:install --users`).
#[path = "../database/tenant_migrations/2026_12_08_030636_create_users_table.rs"]
mod create_users_table;

/// Add tenancy to the application: the package's provider, the central migrations, the
/// configuration, and the finder.
pub fn configure(app: ApplicationBuilder) -> ApplicationBuilder {
    app.with_providers(|providers| {
        providers.add(TenancyServiceProvider);
    })
    .with_migrations(central_migrations())
    // The package's own central tables: per-workspace settings, scheduled deletions, the tenant
    // login roles' credentials (with their lock table), and the pending pool.
    .with_migrations(laravel_rust_tenancy::settings::migrations())
    .with_migrations(laravel_rust_tenancy::deletion::migrations())
    .with_migrations(laravel_rust_tenancy::tenant_users::migrations())
    .with_migrations(laravel_rust_tenancy::pending::migrations())
    .with_config(|config, env| {
        // The connection DATABASE_URL defines: the central database.
        let central = config.database.default.clone();
        // Tenant connections are copies of this template, each with its tenant's database.
        if let Some(template) = config.database.connections.get(&central).cloned() {
            config.database.add_connection("tenant_template", template);
        }
        // Framework drivers stay on the central connection (the rest are in the environment).
        config.queue.batches.connection = Some(central.clone());
        // The default cache store keeps each tenant's entries apart, and keeps them: password
        // reset tokens, rate limits and locks are rows in the central `cache` tables, so they
        // survive a restart and every server shares them. Tests use the in-memory store.
        let store = if config.app.env == Environment::Testing {
            StoreConfig::custom(laravel_rust_tenancy::cache::MEMORY_DRIVER)
        } else {
            StoreConfig::custom(laravel_rust_tenancy::cache::DATABASE_DRIVER)
        };
        config.cache.add_store("tenant", store);
        config.cache.default = "tenant".into();

        let tenancy = config.section_mut::<TenancyConfig>();
        tenancy.mode = Mode::Database;
        tenancy.central_connection = Some(central);
        // The central host is DEMO_BASE_DOMAIN, set in src/app.rs.
        // Each tenant's users live in its own database: refuse `users` on the central
        // connection while a tenant is in scope.
        tenancy.tenant_tables = vec!["users".into()];
        tenancy.database_prefix = env.get("TENANCY_DATABASE_PREFIX").unwrap_or_else(|| "tenant_".into());
        // A login role per workspace, which can reach only its own database. Laravel Cloud's
        // Postgres (Neon) takes role passwords only as plaintext, so the package sends them as
        // written; it refuses to boot unless DATABASE_URL verifies the server (verify-full) or
        // is on loopback.
        tenancy.tenant_database_users = true;
        tenancy.tenant_user_passwords = TenantUserPasswords::Plaintext;
        // Databases made and migrated ahead of time, so "Create a workspace" is a rename.
        tenancy.pending_pool_size = env.get("TENANCY_PENDING_POOL_SIZE").unwrap_or(3);
        tenancy.pending_database_prefix = env
            .get("TENANCY_PENDING_DATABASE_PREFIX")
            .unwrap_or_else(|| "pending_".into());
        tenancy.reserved_keys.extend(
            crate::demo::names::RESERVED
                .iter()
                .filter(|key| !matches!(**key, "acme" | "globex"))
                .map(|key| (*key).to_owned()),
        );
    })
    .with_services(|app| {
        app.instance(Tenants::new(Teams));
        // Built on every use, not once: tonight's migration appears at midnight without a
        // restart, in the web server and the queue workers alike.
        app.bind(|_| async { Ok(tenant_migrations()) });
        // What `tenants:delete-due` does once a workspace's database and roles are gone.
        app.instance(TenantDeletions::new(|key: TenantKey| async move {
            TenantSetting::query()
                .filter(TenantSetting::tenant_key.eq(key.to_string()))
                .delete()
                .await?;
            Team::query().filter(Team::slug.eq(key.to_string())).delete().await?;
            Ok(())
        }));
    })
}
