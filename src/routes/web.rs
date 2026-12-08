use laravel::http::middleware::Throttle;
use laravel::inertia;
use laravel::prelude::*;
use laravel_rust_tenancy::middleware::{
    BindSessionToTenant, EnsureCentral, InitializeTenancy, RedirectToPrimaryDomain,
};
use laravel_rust_tenancy::resolvers::SubdomainResolver;

use crate::demo::DemoConfig;
use crate::demo::resolvers::PathTenantResolver;
use crate::http::handlers::auth::{password_reset_links, password_resets, registrations, sessions};
use crate::http::handlers::{central, dashboard, hood, workspace};
use crate::http::middleware::{HandleInertiaRequests, guest_only, signed_in};
use crate::tenancy::{Team, Teams};

pub fn routes(route: &mut Router, demo: &DemoConfig) {
    let base = demo.base_domain.clone();

    // The central site, on the base domain only.
    route
        .domain(&base)
        .middleware(EnsureCentral)
        .middleware(BindSessionToTenant)
        .middleware(inertia::middleware(HandleInertiaRequests))
        .group(|route| {
            route.get("/", central::landing);
            route.get("/workspaces/count", central::count);
            route.post("/workspaces", central::store);
            route.get("/under-the-hood", hood::show);
        });

    if demo.subdomains {
        // Workspaces on their own subdomains: quiet-otter.{base}.
        route
            .middleware(InitializeTenancy::new(SubdomainResolver::new(), Teams))
            .middleware(BindSessionToTenant)
            .middleware(inertia::middleware(HandleInertiaRequests))
            .group(|route| {
                laravel_rust_tenancy::workflows::routes(route);
                workspace_routes(route);
                // Where the path fallback's redirect lands: drop the /t/{key} prefix.
                route.get("/t/{key}", workspace::strip_path_prefix);
                route.get("/t/{key}/{*rest}", workspace::strip_path_prefix);
            });

        if demo.path_tenants {
            // /t/{key} on the base domain: RedirectToPrimaryDomain sends it to the subdomain.
            route
                .domain(&base)
                .middleware(InitializeTenancy::new(PathTenantResolver, Teams))
                .middleware(RedirectToPrimaryDomain::<Team>::new())
                .group(|route| {
                    route.get("/t/{tenant}", async || laravel::abort(404));
                    route.get("/t/{tenant}/{*rest}", async || laravel::abort(404));
                });
        }
    } else if demo.path_tenants {
        // No subdomains: every workspace at /t/{key} on the base domain.
        route
            .domain(&base)
            .prefix("/t/{tenant}")
            .middleware(InitializeTenancy::new(PathTenantResolver, Teams))
            .middleware(BindSessionToTenant)
            .middleware(inertia::middleware(HandleInertiaRequests))
            .group(|route| {
                laravel_rust_tenancy::workflows::routes(route);
                workspace_routes(route);
            });
    }

    route.fallback(async || laravel::abort(404));
}

/// Every workspace page, in whichever group serves workspaces.
fn workspace_routes(route: &mut Router) {
    route.get("/", workspace::home);

    route.middleware(guest_only).group(|route| {
        route.get("/register", registrations::create);
        route.post("/register", registrations::store);

        route.get("/login", sessions::create);
        route.post("/login", sessions::store);

        route.get("/forgot-password", password_reset_links::create);
        route.post("/forgot-password", password_reset_links::store);

        route.get("/reset-password/{token}", password_resets::create);
        route.post("/reset-password", password_resets::store);
    });

    route.middleware(signed_in).group(|route| {
        route.get("/dashboard", dashboard::show);
        route.get("/projects", workspace::projects_page);
        route.post("/projects", workspace::store_project);
        route.get("/jobs", workspace::jobs_page);
        route.post("/jobs", workspace::queue_job);
        route.post("/cache", workspace::put_cache);
        route.get("/settings", workspace::settings_page);
        route.post("/settings", workspace::update_settings);
        route.get("/lab", workspace::lab_page);
        route
            .middleware(Throttle::per_minute(30).bucket("lab-http"))
            .group(|route| {
                route.post("/lab/attempts/{id}", workspace::run_attempt);
            });
        route.get("/invoice", workspace::invoice_page);
        route.post("/invoice/approve", workspace::approve_invoice);
        route.post("/logout", sessions::destroy);
    });
}
