use laravel::foundation::ApplicationBuilder;
use laravel::{Application, model};

use laravel_rust_tenancy::middleware::ScopeSessionCookies;

use crate::demo::DemoConfig;
use crate::demo::resolvers::PathTenantResolver;
use crate::models::User;
use crate::routes;
use crate::tenancy::Teams;

laravel::db::migrations!(fn migrations = "database/migrations");

/// The proxies whose `X-Forwarded-*` headers the app trusts, from `TRUSTED_PROXIES`.
#[derive(Debug, Clone, Default)]
struct TrustedProxies(Vec<String>);

pub fn configure() -> ApplicationBuilder {
    crate::tenancy::configure(Application::configure())
        .with_migrations(migrations())
        .with_schema(laravel::db::schema!("database/schema"))
        .with_config(|config, env| {
            let demo = DemoConfig::from_env(env, config);
            // The central site is the base domain; every other host is a workspace's.
            config
                .section_mut::<laravel_rust_tenancy::TenancyConfig>()
                .central_domains = vec![demo.base_domain.clone()];
            config.set(demo);
            if let Some(proxies) = env.get::<String>("TRUSTED_PROXIES") {
                config.set(TrustedProxies(
                    proxies
                        .split(',')
                        .map(str::trim)
                        .filter(|proxy| !proxy.is_empty())
                        .map(str::to_owned)
                        .collect(),
                ));
            }
        })
        .with_auth(|auth, _| {
            auth.session::<model::Users<User>>();
        })
        .with_routing(|routing, config| {
            let demo = config.get::<DemoConfig>().cloned().unwrap_or_default();
            routing
                .web(move |route| routes::web::routes(route, &demo))
                .api(routes::api::routes)
                .channels(routes::channels::routes)
                // Outside tenancy: answers on every host, touches no database.
                .health("/up");
        })
        .with_middleware(|middleware, config| {
            // Behind Laravel Cloud's edge, which terminates HTTPS, trust its forwarded headers.
            if let Some(TrustedProxies(proxies)) = config.get::<TrustedProxies>()
                && let Err(error) = middleware.try_trust_proxies(proxies)
            {
                eprintln!("TRUSTED_PROXIES: {error}");
            }
            // Path mode puts every workspace on one host: give each its own session and
            // XSRF cookie, so the central session never reaches a workspace and two
            // workspaces in one browser don't overwrite each other's session.
            if let Some(demo) = config.get::<DemoConfig>()
                && !demo.subdomains
                && demo.path_tenants
            {
                middleware.web(|web| {
                    web.prepend(ScopeSessionCookies::new(PathTenantResolver, Teams));
                });
            }
            // HandleInertiaRequests is added to each route group after the tenancy middleware
            // (src/routes/web.rs), never to the whole web group, where it would run before the
            // workspace is known.
        })
}

pub fn create() -> Application {
    configure().create()
}
