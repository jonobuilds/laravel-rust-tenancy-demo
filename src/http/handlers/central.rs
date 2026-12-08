//! The central landing page and "Create a workspace".

use laravel::container::Inject;
use laravel::http::Json;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel_rust_tenancy::{TenancyConfig, TenantKey, Tenants};
use serde_json::{Value, json};

use crate::demo::workspaces::{self, Refused};
use crate::demo::{DemoConfig, SHOWCASES, central};

/// Workspace creations per visitor IP per hour.
const CREATIONS_PER_HOUR: u32 = 5;

pub async fn landing() -> laravel::Result<Page> {
    let demo = DemoConfig::current();
    Ok(inertia::render(
        "Landing",
        props! {
            in_use => workspaces::in_use().await?,
            limit => demo.max_workspaces,
            showcases => showcases(&demo).await?,
        },
    ))
}

/// Each showcase's host, database and login role.
async fn showcases(demo: &DemoConfig) -> laravel::Result<Vec<Value>> {
    let tenancy = laravel::config().section::<TenancyConfig>().clone();
    let mut cards = Vec::new();
    for (key, name) in SHOWCASES {
        let role: Option<String> = central()?
            .query("SELECT username FROM tenant_database_users WHERE tenant_key = $1")
            .bind(key)
            .scalar::<String>()
            .await?;
        cards.push(json!({
            "key": key,
            "name": name,
            "host": demo.workspace_address(key),
            "url": demo.workspace_url(key),
            "database": tenancy.database_name(&TenantKey::parse(key)?)?,
            "role": role.unwrap_or_else(|| "not provisioned yet".into()),
        }));
    }
    Ok(cards)
}

/// `GET /workspaces/count`: the live count, for the landing page.
pub async fn count() -> laravel::Result<Json<Value>> {
    Ok(Json(json!({ "in_use": workspaces::in_use().await? })))
}

/// `POST /workspaces`: claim a pending workspace and go to its sign-up page.
pub async fn store(tenants: Inject<Tenants>, request: Request) -> laravel::Result<Response> {
    let key = format!("create-workspace:{}", request.ip());
    if rate_limit::attempt(&key, Limit::per_hour(CREATIONS_PER_HOUR))
        .await?
        .is_err()
    {
        return Ok(back_with(
            "You've made several workspaces in the last hour. Try again later, or use the one you have.",
        ));
    }
    match workspaces::create(&tenants).await {
        Ok(key) => {
            let url = format!("{}/register", DemoConfig::current().workspace_url(&key));
            Ok(inertia::location(url).into_response())
        }
        Err(Refused::Full) => Ok(back_with(
            "All 50 workspaces are in use. One frees up as each reaches its 24 hours; try again later.",
        )),
        Err(Refused::Failed(error)) => {
            laravel::report(error);
            Ok(back_with(
                "The workspace couldn't be made just now. Please try again in a minute.",
            ))
        }
    }
}

fn back_with(message: &str) -> Response {
    Redirect::to("/").with("status", message).into_response()
}
