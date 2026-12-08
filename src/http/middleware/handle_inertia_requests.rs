use laravel::inertia::{self, Props, props};
use laravel::prelude::*;
use laravel_rust_tenancy::tenancy;
use serde_json::{Value, json};

use crate::demo::{DemoConfig, SHOWCASES, showcase_name};
use crate::models::User;
use crate::tenancy::Team;

pub struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        let demo = DemoConfig::current();
        // Inside a workspace the user is the workspace's own: its users table, its database.
        let user: Option<User> = match tenancy::current_key() {
            Some(_) => request.user().await?,
            None => None,
        };
        let (workspace, resolved, other) = match tenancy::current::<Team>() {
            Ok(team) => (
                workspace(&demo, &team).await?,
                resolved(&demo, request, &team).await?,
                other_showcase(&demo, &team.slug),
            ),
            Err(_) => (Value::Null, Value::Null, Value::Null),
        };

        Ok(props! {
            name => laravel::config().app.name.clone(),
            auth => json!({ "user": user }),
            status => request.session().ok().and_then(|session| session.get::<String>("status")),
            central_url => demo.central_url(),
            repository_url => demo.repository_url.clone(),
            package_version => "0.2.0-beta.8",
            workspace => workspace,
            resolved => resolved,
            other_showcase => other,
        })
    }

    fn error_page(&self) -> Option<&str> {
        Some("Error")
    }
}

/// The workspace this request runs as.
async fn workspace(demo: &DemoConfig, team: &Team) -> laravel::Result<Value> {
    let accent: Option<String> = laravel_rust_tenancy::settings::get("accent").await?;
    let key = team.slug.clone();
    // Scheduled deletions are central data: read them outside the workspace's scope.
    let deletes_at = tenancy::central(async move { laravel_rust_tenancy::deletion::scheduled(&key).await })
        .await?
        .map(|deletion| deletion.delete_after);
    Ok(json!({
        "key": team.slug,
        "name": team.name,
        "host": demo.workspace_address(&team.slug),
        "url": demo.workspace_url(&team.slug),
        "base": request_base(demo, &team.slug),
        "showcase": team.showcase,
        "accent": accent,
        "deletes_at": deletes_at,
    }))
}

/// The path in front of this workspace's pages on this request: `/t/{key}` on the path
/// fallback, nothing on the subdomain.
fn request_base(demo: &DemoConfig, key: &str) -> String {
    if demo.subdomains {
        String::new()
    } else {
        format!("/t/{key}")
    }
}

/// "How this request was resolved": every value read from this request.
async fn resolved(demo: &DemoConfig, request: &Request, team: &Team) -> laravel::Result<Value> {
    let config = laravel::config();
    let row = laravel::db::default_connection()?
        .query("SELECT current_database()::text AS db, current_user::text AS usr")
        .select_one()
        .await?
        .ok_or_else(|| laravel::Error::msg("no row"))?;
    let database: String = row.try_get("db")?;
    let database_user: String = row.try_get("usr")?;

    let host = request.host();
    let identified_by = if request.path().starts_with("/t/") && host == demo.base_domain {
        format!("path /t/{} on {host} (PathTenantResolver)", team.slug)
    } else {
        format!("subdomain of {host} (SubdomainResolver)")
    };
    let session = &config.session;
    // In path mode ScopeSessionCookies renames the cookie per workspace in the browser.
    let cookie_name = if demo.subdomains {
        session.cookie.clone()
    } else {
        format!("{}_{} (ScopeSessionCookies)", session.cookie, team.slug)
    };
    let cookie_scope = format!(
        "{} · {} · path {}",
        cookie_name,
        session
            .domain
            .as_deref()
            .map_or_else(|| format!("host-only ({host})"), |domain| format!("domain {domain}")),
        session.path
    );
    let cache_store = format!("{} (keys under tenant:{}:)", config.cache.default, team.slug);
    let queue_tag = format!("{} · jobs carry JobTenant \"{}\"", config.queue.default, team.slug);
    Ok(json!({
        "tenant": team.slug,
        "identified_by": identified_by,
        "database": database,
        "database_user": database_user,
        "session_cookie": cookie_scope,
        "cache_store": cache_store,
        "queue_tag": queue_tag,
        "trace_span": format!("tenant{{tenant={}}}", team.slug),
    }))
}

/// The other showcase, for the side menu's note.
fn other_showcase(demo: &DemoConfig, key: &str) -> Value {
    let other = DemoConfig::lab_target(key);
    let name = showcase_name(other).unwrap_or(other);
    debug_assert!(SHOWCASES.iter().any(|(showcase, _)| *showcase == other));
    json!({ "key": other, "name": name, "url": demo.workspace_url(other) })
}
