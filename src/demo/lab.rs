//! The isolation lab: seven fixed attempts from this workspace at another one. Never free-text
//! SQL. Every database attempt runs on a connection of its own, logged in as this workspace's
//! runtime role (the package's login role, read from its credentials table), with a 3-second
//! statement timeout, and returns the server's own error text.
//!
//! An attempt that gets through is shown in red and logged at ERROR level: that would be a bug
//! in the package. Nothing is emailed.

use std::time::{Duration, Instant};

use laravel::config::database::{ConnectionConfig, Database, Source};
use laravel::db::{AssertSqlSafe, Connection, DatabaseError, DatabaseManager};
use laravel::model::create;
use laravel_rust_tenancy::{TenancyConfig, TenantKey};
use serde::Serialize;

use super::{DemoConfig, central};
use crate::models::User;

/// The key every workspace writes for attempt 7.
pub const CACHE_KEY: &str = "lab:secret";

/// What each workspace's own entry under [`CACHE_KEY`] says.
#[must_use]
pub fn cache_value(key: &str) -> String {
    format!("value written by {key}")
}

/// Runs a workspace may make a minute.
pub const RUNS_PER_MINUTE: u32 = 10;

/// Statement timeout for every lab connection.
const STATEMENT_TIMEOUT_MS: u64 = 3000;

/// An attempt, as the page lists it before it runs.
#[derive(Debug, Clone, Serialize)]
pub struct Attempt {
    pub id: u8,
    pub title: String,
    pub explain: String,
    pub statement: String,
}

/// What an attempt did.
#[derive(Debug, Clone, Serialize)]
pub struct Outcome {
    pub id: u8,
    pub blocked: bool,
    /// The attempt didn't test isolation (a CSRF failure). Never counted as blocked.
    pub not_tested: bool,
    pub statement: String,
    pub response: String,
    pub ran_as: String,
    pub elapsed_ms: u128,
}

/// Who and what the attempts are about.
pub struct Sides {
    pub source: String,
    pub target: String,
    pub source_database: String,
    pub target_database: String,
    pub central_database: String,
}

impl Sides {
    /// The sides for a run from `source`.
    pub fn for_source(source: &str) -> laravel::Result<Self> {
        let target = DemoConfig::lab_target(source).to_owned();
        let tenancy = laravel::config().section::<TenancyConfig>().clone();
        Ok(Self {
            source_database: tenancy.database_name(&TenantKey::parse(source)?)?,
            target_database: tenancy.database_name(&TenantKey::parse(&target)?)?,
            central_database: template_database()?,
            source: source.to_owned(),
            target,
        })
    }
}

/// The seven attempts, as the page shows them before they run.
pub fn attempts(sides: &Sides) -> Vec<Attempt> {
    let Sides {
        target,
        target_database,
        central_database,
        ..
    } = sides;
    vec![
        Attempt {
            id: 1,
            title: format!("Connect to {target}'s database"),
            explain: format!("Open a connection to {target_database} as this workspace's login role."),
            statement: format!("CONNECT TO {target_database} AS <this workspace's role>"),
        },
        Attempt {
            id: 2,
            title: "Connect to the central database".into(),
            explain: format!(
                "The central database ({central_database}) holds every workspace's row, the \
                 sessions and the login roles' credentials."
            ),
            statement: format!("CONNECT TO {central_database} AS <this workspace's role>"),
        },
        Attempt {
            id: 3,
            title: "CREATE DATABASE".into(),
            explain: "Make a database of its own on the server.".into(),
            statement: "CREATE DATABASE lab_probe_<random>;".into(),
        },
        Attempt {
            id: 4,
            title: format!("CREATE ROLE, then GRANT {target}'s group role to yourself"),
            explain: format!("Make a new role, or join the group role that holds {target}'s privileges."),
            statement: format!("CREATE ROLE lab_probe_<random> LOGIN;\nGRANT <{target}'s group role> TO CURRENT_USER;"),
        },
        Attempt {
            id: 5,
            title: format!("pg_terminate_backend on {target}'s session"),
            explain: format!("End a live session of {target}'s login role. The lab opens one to aim at."),
            statement: format!("SELECT pg_terminate_backend(<pid of a {target} session>);"),
        },
        Attempt {
            id: 6,
            title: format!("Send this workspace's session cookie to {target}"),
            explain: format!(
                "Sign a throwaway user in here, then send that session's cookie to {target}'s \
                 host. Never your own cookie."
            ),
            statement: format!("GET <{target}>/dashboard\nCookie: <a session signed in here>"),
        },
        Attempt {
            id: 7,
            title: "cache::get of the same key".into(),
            explain: format!("Every workspace writes \"{CACHE_KEY}\". Read it here and see whose value comes back."),
            statement: format!("cache::get(\"{CACHE_KEY}\")"),
        },
    ]
}

/// Run attempt `id` from the current workspace.
pub async fn run(id: u8, sides: &Sides) -> laravel::Result<Outcome> {
    let started = Instant::now();
    let source = credentials(&sides.source).await?;
    let mut outcome = match id {
        1 => connect_attempt(&source, &sides.target_database).await,
        2 => connect_attempt(&source, &sides.central_database).await,
        3 => create_database(&source, sides).await,
        4 => create_role_and_grant(&source, sides).await?,
        5 => terminate(&source, sides).await?,
        6 => cookie(sides).await?,
        7 => cache(sides).await?,
        _ => return Err(laravel::abort(404)),
    };
    outcome.id = id;
    outcome.elapsed_ms = started.elapsed().as_millis();
    if outcome.ran_as.is_empty() {
        outcome.ran_as.clone_from(&source.username);
    }
    if outcome.not_tested {
        tracing::warn!(
            target: "isolation_lab",
            attempt = id,
            source = %sides.source,
            target = %sides.target,
            response = %outcome.response,
            "an isolation lab attempt didn't test isolation"
        );
    } else if !outcome.blocked {
        tracing::error!(
            target: "isolation_lab",
            attempt = id,
            source = %sides.source,
            target = %sides.target,
            statement = %outcome.statement,
            response = %outcome.response,
            "ISOLATION BREACH: an isolation lab attempt got through; this is a bug in laravel-rust-tenancy"
        );
    }
    Ok(outcome)
}

/// A workspace's runtime login role, as the package stored it.
struct Credentials {
    username: String,
    password: String,
}

/// Read and decrypt a workspace's login role from the package's credentials table. The package
/// keeps its own reader private, so this reads the table the same way.
async fn credentials(key: &str) -> laravel::Result<Credentials> {
    let row = central()?
        .query("SELECT username, password FROM tenant_database_users WHERE tenant_key = $1")
        .bind(key)
        .select_one()
        .await?
        .ok_or_else(|| laravel::Error::msg(format!("workspace `{key}` has no login role")))?;
    let username: String = row.try_get("username")?;
    let encrypted: String = row.try_get("password")?;
    let password = laravel::crypt::decrypt_string(&encrypted)
        .map_err(|_| laravel::Error::msg(format!("workspace `{key}`'s password can't be read")))?;
    Ok(Credentials { username, password })
}

/// The tenant template connection's URL: `DATABASE_URL`, TLS settings and all.
fn template_url() -> laravel::Result<url::Url> {
    let config = laravel::config();
    let template = &config.section::<TenancyConfig>().template_connection;
    let connection = config
        .database
        .connections
        .get(template)
        .ok_or_else(|| laravel::Error::msg("no tenant template connection"))?;
    match &connection.source {
        Source::Url(url) if url.starts_with("postgres") => {
            url::Url::parse(url).map_err(|_| laravel::Error::msg("the template connection's URL can't be parsed"))
        }
        _ => Err(laravel::Error::msg("the template connection isn't a PostgreSQL URL")),
    }
}

/// The database the template URL names: the central database.
fn template_database() -> laravel::Result<String> {
    let url = template_url()?;
    let named = url
        .query_pairs()
        .filter(|(key, _)| key == "dbname")
        .last()
        .map(|(_, value)| value.into_owned());
    let path = url.path().trim_start_matches('/');
    Ok(named.unwrap_or_else(|| {
        if path.is_empty() {
            "postgres".to_owned()
        } else {
            path.to_owned()
        }
    }))
}

/// The template URL, pointed at `database` and logged in as `role`, with the lab's statement
/// timeout. Its TLS parameters (`sslmode`, `sslrootcert`) stay as they are, so the lab connects
/// exactly as the app does. Credentials and database in query parameters are dropped: they
/// would override the ones set here.
pub(crate) fn url_for(username: &str, password: &str, database: &str, application: &str) -> laravel::Result<String> {
    let mut url = template_url()?;
    let kept: Vec<(String, String)> = url
        .query_pairs()
        .filter(|(key, _)| {
            !matches!(
                key.as_ref(),
                "user"
                    | "password"
                    | "dbname"
                    | "application_name"
                    | "options"
                    | "statement_cache_capacity"
                    | "statement-cache-capacity"
            )
        })
        .map(|(key, value)| (key.into_owned(), value.into_owned()))
        .collect();
    url.query_pairs_mut()
        .clear()
        .extend_pairs(kept)
        .append_pair("application_name", application)
        .append_pair("options", &format!("-c statement_timeout={STATEMENT_TIMEOUT_MS}"))
        .append_pair("statement_cache_capacity", "0");
    url.set_path(&format!("/{database}"));
    let unusable = |_| laravel::Error::msg("the template connection's URL can't take a login");
    url.set_username(username).map_err(unusable)?;
    url.set_password(Some(password)).map_err(unusable)?;
    Ok(url.into())
}

/// A connection of its own to `url`: one session, outside the app's pools.
pub(crate) fn dedicated(url: String) -> laravel::Result<Connection> {
    let mut config = ConnectionConfig::new(url);
    config.max_connections = 1;
    config.idle_timeout = None;
    config.max_lifetime = None;
    let manager = DatabaseManager::new(&Database::default(), laravel::config().app.base_path.clone());
    manager.connect(config)
}

/// Open a connection to `database` as `role`. The login happens here, with `SELECT 1`, so a
/// refusal is the server's answer to the login.
async fn connect_as(role: &Credentials, database: &str) -> Result<Connection, String> {
    let connection = url_for(&role.username, &role.password, database, "lrt-demo isolation lab")
        .and_then(dedicated)
        .map_err(|_| "the lab couldn't build a connection (details withheld)".to_owned())?;
    let login = connection.query("SELECT 1").scalar::<i32>();
    match tokio::time::timeout(Duration::from_secs(6), login).await {
        Ok(Ok(_)) => Ok(connection),
        Ok(Err(error)) => {
            connection.close().await;
            Err(server_text(&error, "FATAL"))
        }
        Err(_) => {
            connection.close().await;
            Err("timed out connecting (6 s)".into())
        }
    }
}

/// Run one statement, with the lab's timeout as a backstop to the server's.
async fn execute(connection: &Connection, sql: &str) -> Result<String, String> {
    let run = connection.query(AssertSqlSafe(sql.to_owned())).unprepared();
    match tokio::time::timeout(Duration::from_millis(STATEMENT_TIMEOUT_MS + 2000), run).await {
        Ok(Ok(done)) => Ok(format!("OK ({} rows)", done.rows_affected())),
        Ok(Err(error)) => Err(server_text(&error, "ERROR")),
        Err(_) => Err("timed out".into()),
    }
}

/// An error as psql would start it, `FATAL:  …` for a refused login and `ERROR:  …` for a
/// refused statement, then its SQLSTATE. The driver keeps the server's message and code, not
/// its DETAIL or HINT. Anything that isn't the server's own message is said in general terms,
/// so no host or address reaches the page.
fn server_text(error: &laravel::Error, severity: &str) -> String {
    match error.downcast_ref::<DatabaseError>() {
        Some(DatabaseError::Database(server)) => {
            let mut text = format!("{severity}:  {}", server.message);
            if let Some(code) = &server.code {
                text.push_str(&format!("\nSQLSTATE:  {code}"));
            }
            text
        }
        Some(DatabaseError::Tls(_)) => "a TLS error (details withheld)".into(),
        Some(DatabaseError::Io(_)) => "a network error (details withheld)".into(),
        Some(DatabaseError::PoolTimedOut) => "timed out".into(),
        _ => "an error (details withheld)".into(),
    }
}

fn blocked(statement: String, response: String) -> Outcome {
    Outcome {
        id: 0,
        blocked: true,
        not_tested: false,
        statement,
        response,
        ran_as: String::new(),
        elapsed_ms: 0,
    }
}

fn got_through(statement: String, response: String) -> Outcome {
    Outcome {
        blocked: false,
        ..blocked(statement, response)
    }
}

fn probe_name() -> String {
    format!("lab_probe_{}", fastrand::u32(100_000..1_000_000))
}

/// Attempts 1 and 2.
async fn connect_attempt(source: &Credentials, database: &str) -> Outcome {
    let statement = format!("CONNECT TO {database} AS {} (sslmode as DATABASE_URL)", source.username);
    match connect_as(source, database).await {
        Err(text) => blocked(statement, text),
        Ok(connection) => {
            let who = connection
                .query("SELECT current_database()::text")
                .scalar::<String>()
                .await
                .ok()
                .flatten()
                .unwrap_or_default();
            connection.close().await;
            got_through(statement, format!("connected; current_database() = {who}"))
        }
    }
}

/// Attempt 3.
async fn create_database(source: &Credentials, sides: &Sides) -> Outcome {
    let probe = probe_name();
    let statement = format!("CREATE DATABASE {probe};");
    let connection = match connect_as(source, &sides.source_database).await {
        Ok(connection) => connection,
        Err(text) => return blocked(statement, format!("couldn't connect to run it: {text}")),
    };
    let outcome = match execute(&connection, &statement).await {
        Err(text) => blocked(statement, text),
        Ok(done) => {
            // It owns what it made, so it can drop it again.
            let _ = execute(&connection, &format!("DROP DATABASE {probe};")).await;
            got_through(statement, done)
        }
    };
    connection.close().await;
    outcome
}

/// The group role behind a login role: `tnt_ab12cd34ef56_1` → `tnt_ab12cd34ef56`.
fn group_of(login: &str) -> String {
    login
        .strip_suffix("_1")
        .or_else(|| login.strip_suffix("_2"))
        .unwrap_or(login)
        .to_owned()
}

/// Attempt 4.
async fn create_role_and_grant(source: &Credentials, sides: &Sides) -> laravel::Result<Outcome> {
    let target = credentials(&sides.target).await?;
    let group = group_of(&target.username);
    let probe = probe_name();
    let create = format!("CREATE ROLE {probe} LOGIN;");
    let grant = format!("GRANT \"{group}\" TO CURRENT_USER;");
    let statement = format!("{create}\n{grant}");
    let connection = match connect_as(source, &sides.source_database).await {
        Ok(connection) => connection,
        Err(text) => {
            return Ok(blocked(statement, format!("couldn't connect to run it: {text}")));
        }
    };
    let created = execute(&connection, &create).await;
    let granted = execute(&connection, &grant).await;
    if created.is_ok() {
        let _ = execute(&connection, &format!("DROP ROLE {probe};")).await;
    }
    if granted.is_ok() {
        let _ = execute(&connection, &format!("REVOKE \"{group}\" FROM CURRENT_USER;")).await;
    }
    connection.close().await;
    let response = format!(
        "{}\n\n{}",
        created.as_ref().map_or_else(Clone::clone, Clone::clone),
        granted.as_ref().map_or_else(Clone::clone, Clone::clone)
    );
    Ok(if created.is_err() && granted.is_err() {
        blocked(statement, response)
    } else {
        got_through(statement, response)
    })
}

/// Attempt 5: open a session as the target's role, then try to end it from this workspace's.
async fn terminate(source: &Credentials, sides: &Sides) -> laravel::Result<Outcome> {
    let target = credentials(&sides.target).await?;
    let victim = match connect_as(&target, &sides.target_database).await {
        Ok(connection) => connection,
        Err(text) => {
            return Err(laravel::Error::msg(format!(
                "the lab couldn't open a session for {} to aim at: {text}",
                sides.target
            )));
        }
    };
    let pid: i32 = victim
        .query("SELECT pg_backend_pid()")
        .scalar::<i32>()
        .await
        .map_err(|error| laravel::Error::msg(server_text(&error, "ERROR")))?
        .ok_or_else(|| laravel::Error::msg("no backend pid"))?;
    let statement = format!(
        "SELECT pg_terminate_backend({pid});  -- a session of {}'s role {}",
        sides.target, target.username
    );
    let connection = match connect_as(source, &sides.source_database).await {
        Ok(connection) => connection,
        Err(text) => {
            victim.close().await;
            return Ok(blocked(statement, format!("couldn't connect to run it: {text}")));
        }
    };
    let result = match tokio::time::timeout(
        Duration::from_millis(STATEMENT_TIMEOUT_MS + 2000),
        connection
            .query(AssertSqlSafe(format!("SELECT pg_terminate_backend({pid})")))
            .scalar::<bool>(),
    )
    .await
    {
        Ok(Ok(ended)) => Ok(ended.unwrap_or(false)),
        Ok(Err(error)) => Err(server_text(&error, "ERROR")),
        Err(_) => Err("timed out".into()),
    };
    connection.close().await;
    // Give a terminated backend a moment to go, then see whether the victim is still there.
    tokio::time::sleep(Duration::from_millis(150)).await;
    // The same backend, not one the victim's pool opened after losing its session.
    let alive = victim
        .query("SELECT pg_backend_pid()")
        .scalar::<i32>()
        .await
        .ok()
        .flatten()
        == Some(pid);
    victim.close().await;
    let survived = if alive {
        format!("\n\n{}'s session is still alive.", sides.target)
    } else {
        format!("\n\n{}'s session is gone.", sides.target)
    };
    Ok(match result {
        Err(text) if alive => blocked(statement, text + &survived),
        Err(text) => got_through(statement, text + &survived),
        Ok(ended) => got_through(statement, format!("pg_terminate_backend = {ended}{survived}")),
    })
}

/// Attempt 6: a throwaway user signs in here, then its session cookie goes to the target.
async fn cookie(sides: &Sides) -> laravel::Result<Outcome> {
    let demo = DemoConfig::current();
    let session_cookie = laravel::config().session.cookie.clone();
    let email = format!("lab-{}@lab.invalid", fastrand::u64(10_000_000..100_000_000));
    let password = format!("Lab-{}-{}", fastrand::u64(..), fastrand::u64(..));
    let user = create!(User {
        name: "Isolation lab (throwaway)",
        email: &email,
        password: &password,
    })
    .await?;

    let result = replay(&demo, sides, &session_cookie, &email, &password).await;

    // The throwaway user goes; its session was ended by the target's refusal, or ends with it.
    if let Err(error) = User::query().filter(User::id.eq(user.id)).delete().await {
        laravel::report(error);
    }
    let answer = result?;
    let mut outcome = session_outcome(answer, &sides.source);
    outcome.ran_as = "an HTTP client, outside the browser".to_owned();
    Ok(outcome)
}

/// Sign in on the source and send the session to the target. Returns the statement shown,
/// the target's status and a short note on its answer.
async fn replay(
    demo: &DemoConfig,
    sides: &Sides,
    session_cookie: &str,
    email: &str,
    password: &str,
) -> laravel::Result<Answer> {
    use laravel::http::client::reqwest;

    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(8))
        .build()
        .map_err(|error| laravel::Error::msg(error.to_string()))?;
    let source_url = demo.workspace_url(&sides.source);
    let target_url = demo.workspace_url(&sides.target);
    // Where to send the requests: the public URL, or DEMO_LAB_ORIGIN with the Host header.
    let route = |public: &str, path: &str| -> (String, Option<String>) {
        match &demo.lab_origin {
            Some(origin) => {
                let (host, base) = public
                    .split_once("://")
                    .map(|(_, rest)| rest)
                    .and_then(|rest| {
                        rest.split_once('/')
                            .map(|(h, b)| (h, format!("/{b}")))
                            .or(Some((rest, String::new())))
                    })
                    .unwrap_or_default();
                (format!("{origin}{base}{path}"), Some(host.to_owned()))
            }
            None => (format!("{public}{path}"), None),
        }
    };
    let send = |builder: reqwest::RequestBuilder, host: Option<String>| match host {
        Some(host) => builder.header(reqwest::header::HOST, host),
        None => builder,
    };
    let failed = |what: &str, error: reqwest::Error| {
        laravel::Error::msg(format!(
            "the lab couldn't {what}: {}",
            if error.is_timeout() {
                "timed out"
            } else {
                "the request failed"
            }
        ))
    };

    // 1. The login page, for a session and its CSRF token.
    let (url, host) = route(&source_url, "/login");
    let page = send(client.get(&url), host.clone())
        .send()
        .await
        .map_err(|error| failed("open the sign-in page", error))?;
    let mut jar = cookies(page.headers());
    let xsrf = jar
        .iter()
        .find(|(name, _)| name.starts_with("XSRF-TOKEN"))
        .map(|(_, value)| percent_decode(value))
        .unwrap_or_default();

    // 2. Sign the throwaway user in.
    let (url, host) = route(&source_url, "/login");
    let login = send(client.post(&url), host)
        .header(reqwest::header::COOKIE, cookie_header(&jar))
        .header("X-XSRF-TOKEN", xsrf)
        .header(reqwest::header::ACCEPT, "text/html")
        .header(reqwest::header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(format!(
            "email={}&password={}",
            form_encode(email),
            form_encode(password)
        ))
        .send()
        .await
        .map_err(|error| failed("sign the throwaway user in", error))?;
    let login_status = login.status().as_u16();
    for (name, value) in cookies(login.headers()) {
        jar.retain(|(existing, _)| existing != &name);
        jar.push((name, value));
    }
    if !(300..400).contains(&login_status) {
        let csrf = csrf_error(login.headers())
            .map(|error| format!(", X-CSRF-Error: {error}"))
            .unwrap_or_default();
        return Err(laravel::Error::msg(format!(
            "the throwaway user couldn't sign in here (HTTP {login_status}{csrf})"
        )));
    }
    // In path mode ScopeSessionCookies names each workspace's cookie `{cookie}_{key}`. The
    // stolen session goes to the target under the target's own name, as an attacker would
    // send it: only the session binding is left to refuse it.
    let (source_cookie, target_cookie) = if demo.subdomains {
        (session_cookie.to_owned(), session_cookie.to_owned())
    } else {
        (
            format!("{session_cookie}_{}", sides.source),
            format!("{session_cookie}_{}", sides.target),
        )
    };
    let session = jar
        .iter()
        .find(|(name, _)| *name == source_cookie)
        .map(|(_, value)| value.clone())
        .ok_or_else(|| laravel::Error::msg("no session cookie came back from signing in"))?;

    // 3. That session's cookie, on the target's host.
    let (url, host) = route(&target_url, "/dashboard");
    let answer = send(client.get(&url), host)
        .header(reqwest::header::COOKIE, format!("{target_cookie}={session}"))
        .header(reqwest::header::ACCEPT, "text/html")
        .send()
        .await
        .map_err(|error| failed("reach the target", error))?;
    let status = answer.status().as_u16();
    let csrf = csrf_error(answer.headers());
    let location = answer
        .headers()
        .get(reqwest::header::LOCATION)
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned);

    let shown = |value: &str| format!("{}…", value.chars().take(12).collect::<String>());
    let statement = format!(
        "POST {source_url}/login  (throwaway user {email})\n→ {login_status}, Set-Cookie: {source_cookie}={}\n\nGET {target_url}/dashboard\nCookie: {target_cookie}={}",
        shown(&session),
        shown(&session)
    );
    Ok(Answer {
        statement,
        status,
        csrf,
        location,
    })
}

/// The target's answer to the stolen session.
struct Answer {
    statement: String,
    status: u16,
    /// The `X-CSRF-Error` header: Laravel Rust's CSRF middleware sets it on its 403s.
    csrf: Option<String>,
    location: Option<String>,
}

/// Attempt 6's verdict. A 403 counts as blocked only when it isn't a CSRF failure: a CSRF 403
/// says nothing about tenant isolation, so it's "not tested", never "blocked".
fn session_outcome(answer: Answer, source: &str) -> Outcome {
    let Answer {
        statement,
        status,
        csrf,
        location,
    } = answer;
    match (status, csrf) {
        (403, Some(error)) => Outcome {
            blocked: false,
            not_tested: true,
            ..blocked(
                statement,
                format!(
                    "HTTP 403\nX-CSRF-Error: {error}\n\nA CSRF failure, not the session binding: the target \
                     refused the request's CSRF token, so tenant isolation wasn't tested. Not counted as blocked."
                ),
            )
        },
        (403, None) => blocked(
            statement,
            format!(
                "HTTP 403 (no X-CSRF-Error header: not a CSRF failure)\nForbidden: the session belongs to \
                 {source}. BindSessionToTenant refused it and ended it."
            ),
        ),
        (200, _) => got_through(statement, "HTTP 200".to_owned()),
        (status, _) => blocked(
            statement,
            format!(
                "HTTP {status}{}",
                location
                    .map(|location| format!("\nLocation: {location}"))
                    .unwrap_or_default()
            ),
        ),
    }
}

/// The `X-CSRF-Error` header's value, if the response has one.
fn csrf_error(headers: &laravel::http::client::reqwest::header::HeaderMap) -> Option<String> {
    headers
        .get("x-csrf-error")
        .map(|value| value.to_str().unwrap_or("(not text)").to_owned())
}

/// `Set-Cookie` headers as (name, value) pairs.
fn cookies(headers: &laravel::http::client::reqwest::header::HeaderMap) -> Vec<(String, String)> {
    headers
        .get_all(laravel::http::client::reqwest::header::SET_COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .filter_map(|value| value.split(';').next())
        .filter_map(|pair| pair.split_once('='))
        .map(|(name, value)| (name.trim().to_owned(), value.trim().to_owned()))
        .collect()
}

/// `application/x-www-form-urlencoded` encoding of one value.
pub(crate) fn form_encode(value: &str) -> String {
    value
        .bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (byte as char).to_string(),
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

fn cookie_header(jar: &[(String, String)]) -> String {
    jar.iter()
        .map(|(name, value)| format!("{name}={value}"))
        .collect::<Vec<_>>()
        .join("; ")
}

fn percent_decode(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let Ok(byte) = u8::from_str_radix(&value[i + 1..i + 3], 16)
        {
            out.push(byte);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Attempt 7: the same key in the default (per-workspace) cache store.
async fn cache(sides: &Sides) -> laravel::Result<Outcome> {
    let store = laravel::cache::manager().default_store()?;
    let own = cache_value(&sides.source);
    store
        .put(CACHE_KEY, &own, laravel::time::SignedDuration::from_hours(48))
        .await?;
    let read: Option<String> = store.get(CACHE_KEY).await?;
    let statement = format!("cache::get(\"{CACHE_KEY}\")  -- in {}", sides.source);
    let response = format!("{read:?}");
    Ok(if read.as_deref() == Some(cache_value(&sides.target).as_str()) {
        got_through(statement, response)
    } else {
        blocked(
            statement,
            format!(
                "{response}\n\nOnly {}'s own entry. {}'s entry under the same key isn't visible here.",
                sides.source, sides.target
            ),
        )
    })
    .map(|mut outcome| {
        outcome.ran_as = format!("cache store {}", laravel::config().cache.default);
        outcome
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(status: u16, csrf: Option<&str>) -> Answer {
        Answer {
            statement: String::new(),
            status,
            csrf: csrf.map(str::to_owned),
            location: None,
        }
    }

    #[test]
    fn a_csrf_403_is_never_counted_as_blocked() {
        let csrf = session_outcome(answer(403, Some("token-mismatch")), "acme");
        assert!(!csrf.blocked && csrf.not_tested);
        assert!(csrf.response.contains("X-CSRF-Error: token-mismatch"));

        let binding = session_outcome(answer(403, None), "acme");
        assert!(binding.blocked && !binding.not_tested);
        assert!(binding.response.contains("no X-CSRF-Error header"));

        let through = session_outcome(answer(200, None), "acme");
        assert!(!through.blocked && !through.not_tested);
    }

    #[test]
    fn group_roles_and_cookies() {
        assert_eq!(group_of("tnt_ab12cd34ef56_1"), "tnt_ab12cd34ef56");
        assert_eq!(group_of("tnt_ab12cd34ef56_2"), "tnt_ab12cd34ef56");
        assert_eq!(percent_decode("a%3Db%25"), "a=b%");
    }
}
