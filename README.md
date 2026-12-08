# laravel-rust-tenancy demo

An unofficial public demo of [laravel-rust-tenancy](https://github.com/jonobuilds/laravel-rust-tenancy):
a database and a login role per tenant on PostgreSQL, for Laravel for Rust. Not affiliated
with Laravel.

Visitors get their own workspace on its own subdomain, then try to break into someone else's
with the isolation lab: seven fixed attempts that each show the server's real answer.

Live at <https://laravel-rust-tenancy-demo.jonobuilds.dev>.

## What it shows

| Stop | Where | Package feature |
|---|---|---|
| Your own subdomain | "Create a workspace" on the landing page | Pending pool (`provision_from_pending`), `SubdomainResolver`, per-tenant roles |
| Sign-in scoping | Open the other showcase in another tab | `BindSessionToTenant`, host-only session cookies |
| Isolation lab | Workspace → Isolation lab | Database per tenant, login role per tenant, closed central database |
| Invoice #42 | Workspace → Invoice workflow | `workflows::as_tenant`, tenant-scoped unique keys and resume URLs |
| Jobs and cache | Workspace → Jobs and cache | `TenantAware` jobs, the tenant cache store |
| Rolling migration | Under the hood | `tenants:migrate --rolling`, `--status --json`, `tenants:migrate:status` |

Every workspace page has a dark "How this request was resolved" panel, filled from the live
request: tenant, how it was identified, `current_database()`, `current_user`, the session
cookie's scope, the cache store, the queue tag and the trace span.

**The isolation lab.** Each attempt runs on its own connection as the workspace's runtime
login role, with a 3-second statement timeout. Ten runs a minute per workspace. The target is
the other showcase (globex, or acme when you are in globex). A refusal shows the server's own
message and SQLSTATE, as `FATAL` for a refused login and `ERROR` for a refused statement.
Laravel Rust 0.3's driver keeps the message and code, not PostgreSQL's DETAIL or HINT lines.

1. Connect to the target's database.
2. Connect to the demo's central database.
3. `CREATE DATABASE`.
4. `CREATE ROLE`, then `GRANT` the target's group role to yourself.
5. `pg_terminate_backend` on a live session of the target's role.
6. The session cookie. The lab signs a throwaway user in on this workspace and sends *that*
   session's cookie to the target. It never touches the visitor's own cookie. The target
   answers 403, and the throwaway user is deleted.
   - A 403 counts as blocked only without an `X-CSRF-Error` header: that is the session
     binding's refusal.
   - Laravel Rust's CSRF check also answers 403, with `X-CSRF-Error: token-mismatch`. A CSRF
     failure never reached the session check, so it is shown as **Not tested**, never as
     blocked, and the response says which 403 it was.
7. `cache::get` of a key every workspace writes.

Any attempt that gets through is shown in red and logged at `ERROR` with target
`isolation_lab`. Nothing is emailed.

**The `postgres` database.** On Laravel Cloud every role can still connect to the cluster's
`postgres` database. Neon owns it (as `cloud_admin`), so it can't be closed. It holds no tenant
data. Attempt 2 targets the demo's own central database, which is closed.

## How it's built

- Laravel for Rust `=0.3.0`, from the `laravel-rust-flux-react` starter kit: Inertia, React,
  Flux UI and Tailwind.
- laravel-rust-tenancy `=0.3.0-beta.1`, installed with `tenancy:install --users`.
  - Each workspace has its own database and its own login role: `tenant_database_users = true`.
  - Role passwords are set as plain text, which Neon requires:
    `tenant_user_passwords = Plaintext`.
  - Three pending databases are kept ready, so creating a workspace is a rename.
- The central database is the cluster's `production` database, Laravel Cloud's default. Nothing
  argued for a separate one. Tenant databases are `tenant_<key>`.
- Visitor workspaces are deleted 24 hours after they were made, with
  `deletion::schedule`. The two showcases, acme and globex, are kept and reset every night.
- There is no standing queue worker, because polling the jobs table would keep a serverless
  database awake. A request that queues work starts a short-lived
  `queue:work --stop-when-empty` in the background. The scheduler drains the queue hourly.

### Schedule

Nothing runs more often than hourly, so nothing wakes the app or the database more often than
that.

| When | Command | What |
|---|---|---|
| Hourly | `tenants:delete-due` | Delete visitor workspaces past their 24 hours |
| Hourly | `tenants:pending-create --fill` | Keep the pending pool at 3 |
| Hourly | `queue:work --stop-when-empty --max-time=600` | Drain anything delayed jobs or workflows left |
| 00:00 UTC | `demo:nightly` | Reset the showcases, their users, projects, settings and Invoice #42 runs. Prune the events feed. Start the rolling migration |

**The nightly migration.** Each night registers one harmless tenant migration, named
`YYYY_MM_DD_235900_nightly_add_probe` or `…_drop_probe`. It adds or drops the nullable column
`projects.nightly_probe`, on alternate nights from 2026-12-08. `demo:nightly` rolls it out with
`tenants:migrate --rolling --canary-tenant=acme --batch=5`. The tenant migration list is bound
in the container and built on every use, so the new night's migration appears without a
restart.

### Path tenants

`DEMO_SUBDOMAINS=false` serves every workspace at `/t/<key>` on the base domain. This is a
fallback for hosts without wildcard DNS.

- The session and XSRF cookies are renamed per workspace with `ScopeSessionCookies`, since
  every workspace then shares one host.
- Lab attempt 6 sends the stolen session under the target's cookie name, so only
  `BindSessionToTenant` is left to refuse it.

With subdomains on and `DEMO_PATH_TENANTS=true`, `/t/<key>/…` on the base domain redirects to
the workspace's subdomain (`RedirectToPrimaryDomain`).

## Deploying to Laravel Cloud

### Build commands

```shell
cargo build --release
npm ci && npm run build
```

### Deploy commands

Cloud puts the binary at `/var/www/bin/laravel-rust-tenancy-demo`. The live environment's deploy
command is only:

```shell
/var/www/bin/laravel-rust-tenancy-demo migrate --force
```

After the first deploy, seed the showcases and the pending pool once, as a one-off command
(`cloud command:run`):

```shell
/var/www/bin/laravel-rust-tenancy-demo demo:setup
/var/www/bin/laravel-rust-tenancy-demo tenants:pending-create --fill
```

- `demo:setup` makes acme and globex if they don't exist yet and resets them. The nightly job
  resets them after that.
- When a deploy adds a tenant migration, run
  `/var/www/bin/laravel-rust-tenancy-demo tenants:migrate` too, or add it to the deploy command.

Enable the **Scheduler** toggle on the environment's App cluster. Don't add a queue worker
cluster: the app starts its own short-lived worker when it queues work.

### Environment variables

Cloud sets `APP_KEY` itself. Set these:

| Variable | Value | What it's for |
|---|---|---|
| `APP_NAME` | `Tenancy demo` | Page titles |
| `APP_ENV` | `production` | |
| `APP_DEBUG` | `false` | No error details on public pages |
| `APP_URL` | `https://laravel-rust-tenancy-demo.jonobuilds.dev` | Scheme and port for the URLs the demo builds |
| `DB_CONNECTION` | `postgres` | |
| `DATABASE_URL` | `postgres://<user>:<password>@<endpoint>.<region>.aws.neon.tech/production?sslmode=verify-full&sslrootcert=/etc/ssl/certs/ca-certificates.crt` | The central database. Use the endpoint's direct host under its Neon name, `ep-….eu-west-2.aws.neon.tech`, not the `-pooler` one and not Cloud's `ep-….aws-eu-west-2.pg.laravel.cloud` alias (see below). The user needs `CREATEDB` and `CREATEROLE`. Keep `sslmode=verify-full` and `sslrootcert` (see below) |
| `SERVER_IDLE_TIMEOUT` | `0` | Keep idle keep-alive connections open and let Cloud's proxy close them (see below) |
| `SESSION_DRIVER` | `database` | |
| `SESSION_CONNECTION` | `postgres` | |
| `CACHE_STORE` | `database` | Shared by every instance, as `on_one_runner` and the rate limits need |
| `DB_CACHE_CONNECTION` | `postgres` | |
| `QUEUE_CONNECTION` | `database` | |
| `DB_QUEUE_CONNECTION` | `postgres` | |
| `DB_QUEUE_FAILED_CONNECTION` | `postgres` | |
| `DB_FEATURE_CONNECTION` | `postgres` | |
| `DB_WORKFLOW_CONNECTION` | `postgres` | Where the Invoice #42 and rolling-migration runs are stored |
| `MAIL_MAILER` | `log` | The demo never sends email |
| `LOG_CHANNEL` | `stderr` | Cloud's Logs page |
| `TRUSTED_PROXIES` | `*` | Trust Cloud's edge for `X-Forwarded-*`: real client IPs for the rate limits, and `https` URLs |
| `DEMO_BASE_DOMAIN` | `laravel-rust-tenancy-demo.jonobuilds.dev` | The central site. Workspaces are `<key>.<base>` |
| `DEMO_SUBDOMAINS` | `true` | Workspaces on subdomains. `false` serves them at `/t/<key>` instead |
| `DEMO_PATH_TENANTS` | `true` | Accept `/t/<key>` links and redirect them to the subdomain |
| `DEMO_MAX_WORKSPACES` | `50` | At most this many live visitor workspaces |
| `DEMO_WORKSPACE_HOURS` | `24` | A visitor workspace's lifetime |
| `DEMO_LAB_ORIGIN` | *(empty)* | Where lab attempt 6 sends its requests. Empty means the public URLs |
| `DEMO_STANDING_WORKER` | `false` | `true` only if a standing queue worker runs, so the app doesn't start its own |
| `DEMO_REPOSITORY_URL` | `https://github.com/jonobuilds/laravel-rust-tenancy-demo` | The footer's link |
| `TENANCY_PENDING_POOL_SIZE` | `3` | Pending databases kept ready |
| `INERTIA_SSR` | `false` | |

Leave `SESSION_DOMAIN` unset. Session cookies must stay host-only, so each workspace's
subdomain has its own.

**About `verify-full` and the system bundle.** In Laravel for Rust 0.3, `sslrootcert`
*replaces* the roots database TLS trusts. So `sslrootcert=/etc/ssl/certs/ca-certificates.crt`
makes `verify-full` trust the system's CA bundle and nothing else.

- That path is the bundle on Laravel Cloud's image (Ubuntu 24.04). On macOS it's
  `/etc/ssl/cert.pem`.
- Without `sslrootcert`, 0.3 trusts the copy of Mozilla's roots compiled into the app plus the
  operating system's store.
- No Cargo feature or `SSL_CERT_FILE` is involved. The 0.2 version of this app needed both.
  Remove `SSL_CERT_FILE` from the environment.
- The package's plaintext role passwords need this verified transport. It judges the same URL.

**About `SERVER_IDLE_TIMEOUT`.** From 0.3 the server closes a keep-alive connection after 75
idle seconds by default. A proxy in front of it must not reuse a connection the server is
closing, so the server's timeout must be longer than the proxy's. Laravel Cloud doesn't publish
its proxy's upstream idle timeout, so the demo sets `0`: the server never closes an idle
connection, and the proxy decides. Active requests and event streams are unaffected either
way.

**Why the Neon hostname.** Inside Cloud, the `*.pg.laravel.cloud` alias that Cloud shows for
the database reaches the same endpoint, but it presents Neon's certificate, which is for
`*.<region>.aws.neon.tech`. `verify-full` then fails with "certificate not valid for name".
The endpoint's own Neon name, `<endpoint>.<region>.aws.neon.tech`, matches the certificate.

**The Cloud domain.** In production the framework answers only `APP_URL`'s host and its
subdomains, so the free `*.laravel.cloud` domain gives `400 Bad Request` on every page but
`/up` until the custom domain is live.

### Cloudflare DNS

Add the custom domain in Cloud with wildcard subdomains on (`cloud domain:create --name=…
--wildcard-enabled=true --cloudflare-strategy=dns`), then create the records Cloud lists in
the `jonobuilds.dev` zone. For this environment they are:

| Type | Name | Value | Proxy status | What it's for |
|---|---|---|---|---|
| `TXT` | `_cf-custom-hostname.laravel-rust-tenancy-demo` | the token Cloud gives | DNS only | Proves you own the hostname, before traffic moves |
| `CNAME` | `_acme-challenge.laravel-rust-tenancy-demo` | `laravel-rust-tenancy-demo.jonobuilds.dev.<id>.dcv.cloudflare.com` | **DNS only** (grey cloud) | Permanent certificate validation (DCV delegation) for both the base and the wildcard certificate. Keep it: renewals use it |
| `CNAME` | `laravel-rust-tenancy-demo` | `to.laravel.cloud` | **DNS only** (grey cloud) | The central site |
| `CNAME` | `*.laravel-rust-tenancy-demo` | `to.laravel.cloud` | **DNS only** (grey cloud) | Every workspace subdomain |

All of them must be DNS only. Cloudflare's free certificate covers `jonobuilds.dev` and
`*.jonobuilds.dev`, but not a second-level wildcard such as
`*.laravel-rust-tenancy-demo.jonobuilds.dev`. A proxied record would break HTTPS for every
workspace. DNS only lets Cloud issue the certificates itself. Then run `cloud domain:verify`.

## Running it locally

You'll need Rust, Node.js and PostgreSQL. The app's database account needs `CREATEDB` and
`CREATEROLE`; it needn't be a superuser.

```shell
cp .env.example .env              # then set DATABASE_URL
cargo run -- key:generate
npm install && npm run build
cargo run -- migrate
cargo run -- demo:setup
cargo run -- tenants:pending-create --fill
cargo run -- serve
```

Open <http://localhost:8000>. Browsers resolve `*.localhost` to 127.0.0.1, so
<http://acme.localhost:8000> works without editing `/etc/hosts`.

## Tests

```shell
cargo test
```

`cargo test` runs the unit tests and the central site's tests. The isolation lab's tests need a
real server with per-tenant roles, so they have a script:

```shell
./scripts/test-isolation-lab.sh
```

The script:

1. Starts a throwaway PostgreSQL from Herd's binaries (or `PG_BIN`) on 127.0.0.1, with its data
   in a new temporary folder.
2. Migrates the demo and makes the showcases.
3. Starts the demo, for the session-cookie attempt.
4. Runs all seven attempts from both showcases, checking each is blocked with the server's own
   refusal.
5. Removes everything.

CI runs the same script with the runner's PostgreSQL.

## Known limits

- Locally, with subdomains on, `/t/<key>` redirects to the subdomain without the `:8000` port,
  because a primary domain has no port. On the deployed site there is no port, so the
  redirect works.

## License

MIT, as the starter kit it's built from. See [LICENSE.md](LICENSE.md).
