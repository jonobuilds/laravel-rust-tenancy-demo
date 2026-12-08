//! The demo itself: its settings, workspaces, the isolation lab, the invoice workflow, the
//! nightly reset and the lifecycle events feed.

pub mod events;
pub mod invoice;
pub mod jobs;
pub mod lab;
pub mod names;
pub mod nightly;
pub mod resolvers;
pub mod showcase;
pub mod workspaces;

use laravel::config::{Config, Env};

/// The demo's settings, from the environment (see README.md).
#[derive(Debug, Clone)]
pub struct DemoConfig {
    /// `DEMO_BASE_DOMAIN`: the central host. Workspaces are `{key}.{base}`.
    pub base_domain: String,
    /// `DEMO_SUBDOMAINS`: workspaces on their own subdomains (the default).
    pub subdomains: bool,
    /// `DEMO_PATH_TENANTS`: also serve workspaces at `/t/{key}` on the base domain. With
    /// subdomains on, those requests are redirected to the subdomain.
    pub path_tenants: bool,
    /// `http` or `https`, from `APP_URL`.
    pub scheme: String,
    /// `:8000` when `APP_URL` has a port, otherwise empty.
    pub port: String,
    /// `DEMO_MAX_WORKSPACES`: live visitor workspaces at most.
    pub max_workspaces: i64,
    /// `DEMO_WORKSPACE_HOURS`: a visitor workspace is deleted this long after it's made.
    pub workspace_hours: u64,
    /// `DEMO_REPOSITORY_URL`: the demo's source, linked in the footer.
    pub repository_url: String,
    /// `DEMO_LAB_ORIGIN`: where the lab sends its HTTP attempt (6) when the public URL can't be
    /// reached from inside the app, such as `http://127.0.0.1:8080`. The Host header still names
    /// the workspace. Empty: the public URL.
    pub lab_origin: Option<String>,
}

impl Default for DemoConfig {
    fn default() -> Self {
        Self {
            base_domain: "localhost".into(),
            subdomains: true,
            path_tenants: true,
            scheme: "http".into(),
            port: ":8000".into(),
            max_workspaces: 50,
            workspace_hours: 24,
            repository_url: "https://github.com/jonobuilds/laravel-rust-tenancy-demo".into(),
            lab_origin: None,
        }
    }
}

impl DemoConfig {
    /// Read the settings, with `APP_URL` for the scheme and port.
    #[must_use]
    pub fn from_env(env: &Env, config: &Config) -> Self {
        let defaults = Self::default();
        let app_url = config.app.url.to_string();
        let (scheme, rest) = app_url.split_once("://").unwrap_or(("http", app_url.as_str()));
        let authority = rest.split('/').next().unwrap_or_default();
        let port = authority
            .rsplit_once(':')
            .map(|(_, port)| format!(":{port}"))
            .unwrap_or_default();
        Self {
            base_domain: env
                .get::<String>("DEMO_BASE_DOMAIN")
                .filter(|value| !value.is_empty())
                .unwrap_or(defaults.base_domain),
            subdomains: env.get("DEMO_SUBDOMAINS").unwrap_or(true),
            path_tenants: env.get("DEMO_PATH_TENANTS").unwrap_or(true),
            scheme: scheme.to_owned(),
            port,
            max_workspaces: env.get("DEMO_MAX_WORKSPACES").unwrap_or(defaults.max_workspaces),
            workspace_hours: env.get("DEMO_WORKSPACE_HOURS").unwrap_or(defaults.workspace_hours),
            repository_url: env
                .get::<String>("DEMO_REPOSITORY_URL")
                .filter(|value| !value.is_empty())
                .unwrap_or(defaults.repository_url),
            lab_origin: env.get::<String>("DEMO_LAB_ORIGIN").filter(|value| !value.is_empty()),
        }
    }

    /// The demo's settings, as the application was configured.
    #[must_use]
    pub fn current() -> Self {
        laravel::config().get::<Self>().cloned().unwrap_or_default()
    }

    /// `https://laravel-rust-tenancy-demo.jonobuilds.dev`.
    #[must_use]
    pub fn central_url(&self) -> String {
        format!("{}://{}{}", self.scheme, self.base_domain, self.port)
    }

    /// The host a workspace is served on.
    #[must_use]
    pub fn workspace_host(&self, key: &str) -> String {
        if self.subdomains {
            format!("{key}.{}", self.base_domain)
        } else {
            self.base_domain.clone()
        }
    }

    /// Where a workspace is, as shown on the page: `acme.example.com`, or `example.com/t/acme`.
    #[must_use]
    pub fn workspace_address(&self, key: &str) -> String {
        format!("{}{}", self.workspace_host(key), self.workspace_base(key))
    }

    /// The path in front of a workspace's pages: empty on its subdomain, `/t/{key}` otherwise.
    #[must_use]
    pub fn workspace_base(&self, key: &str) -> String {
        if self.subdomains {
            String::new()
        } else {
            format!("/t/{key}")
        }
    }

    /// A workspace's home: `https://quiet-otter.laravel-rust-tenancy-demo.jonobuilds.dev`.
    #[must_use]
    pub fn workspace_url(&self, key: &str) -> String {
        format!(
            "{}://{}{}{}",
            self.scheme,
            self.workspace_host(key),
            self.port,
            self.workspace_base(key)
        )
    }

    /// The two showcases' keys, and the one the isolation lab aims at from `key`.
    #[must_use]
    pub fn lab_target(key: &str) -> &'static str {
        if key == "globex" { "acme" } else { "globex" }
    }
}

/// The two showcase workspaces: key and name.
pub const SHOWCASES: [(&str, &str); 2] = [("acme", "Acme Studio"), ("globex", "Globex Ltd")];

/// The showcase with this key, if it is one.
#[must_use]
pub fn showcase_name(key: &str) -> Option<&'static str> {
    SHOWCASES
        .iter()
        .find(|(showcase, _)| *showcase == key)
        .map(|(_, name)| *name)
}

/// The central connection, from anywhere: inside a workspace the default connection is the
/// workspace's own.
pub fn central() -> laravel::Result<laravel::db::AnyConnection> {
    let name = laravel::config()
        .section::<laravel_rust_tenancy::TenancyConfig>()
        .central_connection
        .clone()
        .unwrap_or_else(|| "postgres".into());
    Ok(laravel::db::connection(&name)?.outside_transaction())
}

static WORKER_RUNNING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Run one of the application's own commands in a child process, in the background.
pub fn background(args: &[&str]) {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let args: Vec<String> = args.iter().map(|arg| (*arg).to_owned()).collect();
    laravel::task::spawn(async move {
        let status = tokio::process::Command::new(exe)
            .args(&args)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::inherit())
            .status()
            .await;
        match status {
            Ok(status) if status.success() => {}
            Ok(status) => tracing::warn!(?args, %status, "a background command failed"),
            Err(error) => tracing::warn!(?args, %error, "a background command couldn't start"),
        }
    });
}

/// Make sure a queue worker is draining the queue. The demo keeps no standing worker: one that
/// polls the `jobs` table every few seconds would keep the serverless database awake all day.
/// Instead each process starts a worker that exits once the queue is empty (or after 10
/// minutes), whenever it queues work; the hourly sweep catches anything delayed.
pub fn kick_worker() {
    use std::sync::atomic::Ordering;
    if std::env::var("DEMO_STANDING_WORKER").is_ok_and(|value| value == "true") {
        return;
    }
    if WORKER_RUNNING.swap(true, Ordering::AcqRel) {
        return;
    }
    let Ok(exe) = std::env::current_exe() else {
        WORKER_RUNNING.store(false, Ordering::Release);
        return;
    };
    laravel::task::spawn(async move {
        let status = tokio::process::Command::new(exe)
            .args(["queue:work", "--stop-when-empty", "--max-time=600", "--sleep=2"])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::inherit())
            .status()
            .await;
        WORKER_RUNNING.store(false, Ordering::Release);
        if let Err(error) = status {
            tracing::warn!(%error, "the on-demand queue worker couldn't start");
        }
    });
}
