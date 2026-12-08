//! Workspace pages. Every handler here runs inside the workspace's scope: its own database, on
//! its own login role.

use laravel::http::Json;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel_rust_tenancy::jobs::JobTenant;
use laravel_rust_tenancy::{TenancyError, tenancy};
use serde_json::{Value, json};

use crate::demo::jobs::{WAITING_KEY, WriteBack};
use crate::demo::lab::{self, Sides};
use crate::demo::{DemoConfig, SHOWCASES, events, invoice, kick_worker};
use crate::tenancy::Team;

/// The key the "Jobs and cache" card reads and writes.
const CACHE_KEY: &str = "demo:note";

/// The workspace's projects, newest first.
async fn projects() -> laravel::Result<Vec<Value>> {
    let rows = laravel::db::default_connection()?
        .query("SELECT id, name, created_at FROM projects ORDER BY id DESC LIMIT 50")
        .select()
        .await?;
    rows.iter()
        .map(|row| {
            Ok(json!({
                "id": row.try_get::<i64>("id")?,
                "name": row.try_get::<String>("name")?,
                "created_at": row.try_get::<laravel::time::Timestamp>("created_at")?,
            }))
        })
        .collect()
}

/// The jobs card: what the queued jobs wrote back, how many still wait, and the cache entry.
async fn jobs_card() -> laravel::Result<Value> {
    let rows = laravel::db::default_connection()?
        .query(
            "SELECT id, message, ran_as_database, ran_as_user, queued_at, created_at \
             FROM job_results ORDER BY id DESC LIMIT 5",
        )
        .select()
        .await?;
    let results = rows
        .iter()
        .map(|row| {
            Ok(json!({
                "id": row.try_get::<i64>("id")?,
                "message": row.try_get::<String>("message")?,
                "ran_as_database": row.try_get::<String>("ran_as_database")?,
                "ran_as_user": row.try_get::<String>("ran_as_user")?,
                "queued_at": row.try_get::<laravel::time::Timestamp>("queued_at")?,
                "created_at": row.try_get::<laravel::time::Timestamp>("created_at")?,
            }))
        })
        .collect::<laravel::Result<Vec<_>>>()?;
    let store = laravel::cache::manager().default_store()?;
    let waiting: i64 = store.get(WAITING_KEY).await?.unwrap_or(0);
    let value: Option<String> = store.get(CACHE_KEY).await?;
    Ok(json!({
        "results": results,
        "waiting": waiting.max(0),
        "cache": { "key": CACHE_KEY, "value": value },
    }))
}

async fn settings_card() -> laravel::Result<Value> {
    let team = tenancy::current::<Team>()?;
    let demo = DemoConfig::current();
    let accent: Option<String> = laravel_rust_tenancy::settings::get("accent").await?;
    Ok(json!({
        "accent": accent.unwrap_or_else(|| "#22B3AE".into()),
        "primary_domain": demo.workspace_host(&team.slug),
    }))
}

async fn life() -> laravel::Result<Value> {
    let team = tenancy::current::<Team>()?;
    let key = team.slug.clone();
    let (events, deletion) = tenancy::central(async move {
        Ok::<_, laravel::Error>((
            events::recent(Some(&key), 20).await?,
            laravel_rust_tenancy::deletion::scheduled(&key).await?,
        ))
    })
    .await?;
    Ok(json!({
        "created_at": team.created_at,
        "deletes_at": deletion.map(|deletion| deletion.delete_after),
        "events": events,
    }))
}

/// `GET /`: a workspace's home is its overview.
pub async fn home() -> Redirect {
    Redirect::to(format!("{}/dashboard", base()))
}

/// `GET /dashboard`: the overview (served by `dashboard::show`, the auth home page).
pub async fn dashboard() -> laravel::Result<Page> {
    Ok(inertia::render(
        "Dashboard",
        props! {
            projects => projects().await?,
            jobs => jobs_card().await?,
            settings => settings_card().await?,
            life => life().await?,
        },
    ))
}

pub async fn projects_page() -> laravel::Result<Page> {
    Ok(inertia::render("Projects", props! { projects => projects().await? }))
}

#[laravel::input]
#[validate(authenticated)]
pub struct NewProject {
    #[validate(required, max_length(80))]
    name: String,
}

pub async fn store_project(Valid(form): Valid<NewProject>) -> laravel::Result<Redirect> {
    let now = laravel::now().timestamp();
    laravel::db::default_connection()?
        .query("INSERT INTO projects (name, created_at, updated_at) VALUES ($1, $2, $2)")
        .bind(form.name.trim())
        .bind(now)
        .insert()
        .await?;
    Ok(Redirect::back())
}

pub async fn jobs_page() -> laravel::Result<Page> {
    Ok(inertia::render("Jobs", props! { jobs => jobs_card().await? }))
}

/// `POST /jobs`: queue a job that runs as this workspace and writes back.
pub async fn queue_job() -> laravel::Result<Redirect> {
    let key = format!("jobs:{}", tenancy::require_key()?);
    rate_limit::attempt(&key, Limit::per_minute(6)).await??;
    let store = laravel::cache::manager().default_store()?;
    store.increment_or_add(WAITING_KEY, 1, 1.hours()).await?;
    WriteBack {
        tenant: JobTenant::require()?,
        queued_at: laravel::now().timestamp(),
    }
    .dispatch()
    .await?;
    kick_worker();
    Ok(Redirect::back())
}

#[laravel::input]
#[validate(authenticated)]
pub struct CacheValue {
    #[validate(required, max_length(60))]
    value: String,
}

/// `POST /cache`: put a value under the shared key, in this workspace's cache.
pub async fn put_cache(Valid(form): Valid<CacheValue>) -> laravel::Result<Redirect> {
    let store = laravel::cache::manager().default_store()?;
    store.put(CACHE_KEY, form.value.trim(), 24.hours()).await?;
    Ok(Redirect::back())
}

pub async fn settings_page() -> laravel::Result<Page> {
    Ok(inertia::render(
        "Settings",
        props! { settings => settings_card().await?, life => life().await? },
    ))
}

#[laravel::input]
#[validate(authenticated)]
pub struct NewSettings {
    #[validate(required, hex_color)]
    accent: String,
}

/// `POST /settings`: the workspace's accent colour, in the package's settings store.
pub async fn update_settings(Valid(form): Valid<NewSettings>) -> laravel::Result<Redirect> {
    laravel_rust_tenancy::settings::set("accent", &form.accent.to_uppercase())?.await?;
    Ok(Redirect::back())
}

/// `GET /lab`: the isolation lab.
pub async fn lab_page() -> laravel::Result<Page> {
    let key = tenancy::require_key()?;
    let sides = Sides::for_source(&key)?;
    let demo = DemoConfig::current();
    Ok(inertia::render(
        "Lab",
        props! {
            attempts => lab::attempts(&sides),
            target => json!({
                "key": sides.target,
                "name": crate::demo::showcase_name(&sides.target).unwrap_or(&sides.target),
                "host": demo.workspace_address(&sides.target),
            }),
            runs_per_minute => lab::RUNS_PER_MINUTE,
        },
    ))
}

/// `POST /lab/attempts/{id}`: run one attempt; 10 a minute per workspace.
/// `{id}` by name: in path mode the route has `{tenant}` in front of it.
#[derive(Debug, serde::Deserialize)]
pub struct AttemptParams {
    id: u8,
}

pub async fn run_attempt(Params(AttemptParams { id }): Params<AttemptParams>) -> laravel::Result<Json<lab::Outcome>> {
    let key = tenancy::require_key()?;
    // The default cache store is the workspace's own, so this counts per workspace.
    rate_limit::attempt("isolation-lab", Limit::per_minute(lab::RUNS_PER_MINUTE)).await??;
    let sides = Sides::for_source(&key)?;
    Ok(Json(lab::run(id, &sides).await?))
}

/// `GET /invoice`: Invoice #42 in both showcases, side by side.
pub async fn invoice_page() -> laravel::Result<Page> {
    let key = tenancy::require_key()?;
    let mut views = Vec::new();
    for (showcase, _) in SHOWCASES {
        match invoice::read(showcase).await {
            Ok(view) => views.push(json!(view)),
            Err(error) if error.downcast_ref::<TenancyError>().is_some() => {
                views.push(json!({ "workspace": showcase, "error": "not available right now" }));
            }
            Err(error) => return Err(error),
        }
    }
    Ok(inertia::render(
        "Invoice",
        props! {
            invoices => views,
            steps => invoice::STEPS,
            can_approve => SHOWCASES.iter().any(|(showcase, _)| *showcase == key),
        },
    ))
}

/// `POST /invoice/approve`: the manager approves this workspace's Invoice #42. The resume
/// reaches only this workspace's run, whatever the other showcase is waiting on.
pub async fn approve_invoice() -> laravel::Result<Redirect> {
    let resumed = laravel::workflow::resume(invoice::APPROVAL_TOKEN, true).await?;
    kick_worker();
    tracing::info!(?resumed, "Invoice #42 approval");
    Ok(Redirect::back())
}

/// `GET /t/{key}/{*rest}` on a workspace's own subdomain: where `RedirectToPrimaryDomain` lands
/// a path-fallback request. Drop the `/t/{key}` prefix.
pub async fn strip_path_prefix(request: Request) -> laravel::Result<Redirect> {
    let key = tenancy::require_key()?;
    let prefix = format!("/t/{key}");
    let Some(rest) = request.path().strip_prefix(&prefix) else {
        return Err(laravel::abort(404));
    };
    let rest = if rest.is_empty() { "/" } else { rest };
    let query = request
        .uri()
        .query()
        .map(|query| format!("?{query}"))
        .unwrap_or_default();
    Ok(Redirect::to(format!("{rest}{query}")))
}

/// The path in front of this workspace's pages on this request.
/// The current workspace's URL prefix: `/t/{key}` in path mode, empty on a subdomain.
pub fn base() -> String {
    let demo = DemoConfig::current();
    tenancy::current_key()
        .map(|key| demo.workspace_base(&key))
        .unwrap_or_default()
}
