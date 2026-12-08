#!/usr/bin/env bash
# Run the isolation lab's tests against a throwaway PostgreSQL.
#
# It starts a PostgreSQL server from Herd's binaries (or PG_BIN) on 127.0.0.1, with its data in
# a fresh temporary folder, migrates the demo into it, makes the two showcases, starts the demo
# server for the session-cookie attempt, runs `cargo test --test isolation_lab`, then stops
# everything and deletes the folder. Nothing else is touched.
#
# The server's bootstrap superuser only creates the app's role. The app connects as
# `demo_admin`, which has CREATEDB and CREATEROLE but isn't a superuser, as on Neon. Passwords
# are random and never appear on a command line.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
PG_BIN="${PG_BIN:-$(ls -d /Users/Shared/Herd/services/postgresql/*/bin 2>/dev/null | sort -V | tail -1)}"
if [ ! -x "$PG_BIN/initdb" ]; then
    echo "No PostgreSQL binaries found. Set PG_BIN to a folder with initdb, pg_ctl and psql." >&2
    exit 1
fi

SCRATCH="$(mktemp -d "${TMPDIR:-/tmp}/lrt-lab-test.XXXXXX")"
PG_PORT=$((55000 + RANDOM % 1000))
APP_PORT=$((58000 + RANDOM % 1000))
SERVER_PID=""

cleanup() {
    [ -n "$SERVER_PID" ] && kill "$SERVER_PID" 2>/dev/null && wait "$SERVER_PID" 2>/dev/null || true
    [ -d "$SCRATCH/data" ] && "$PG_BIN/pg_ctl" -D "$SCRATCH/data" -m fast -w stop >/dev/null 2>&1 || true
    rm -rf "$SCRATCH"
}
trap cleanup EXIT

umask 077
SUPER_PW="$(openssl rand -hex 16)"
ADMIN_PW="$(openssl rand -hex 16)"
printf '%s\n' "$SUPER_PW" > "$SCRATCH/pw"
"$PG_BIN/initdb" -D "$SCRATCH/data" -U lab_super --pwfile="$SCRATCH/pw" -A scram-sha-256 >/dev/null
rm -f "$SCRATCH/pw"
"$PG_BIN/pg_ctl" -D "$SCRATCH/data" -l "$SCRATCH/pg.log" \
    -o "-c listen_addresses=127.0.0.1 -p $PG_PORT -k $SCRATCH" -w start >/dev/null
PGPASSWORD="$SUPER_PW" "$PG_BIN/psql" -h 127.0.0.1 -p "$PG_PORT" -U lab_super -d postgres \
    -v ON_ERROR_STOP=1 -q <<SQL
CREATE ROLE demo_admin LOGIN PASSWORD '$ADMIN_PW' CREATEDB CREATEROLE NOSUPERUSER NOREPLICATION NOBYPASSRLS;
CREATE DATABASE demo_central OWNER demo_admin;
SQL
unset SUPER_PW

# Everything the app reads, as environment variables: they take precedence over .env.
export DATABASE_URL="postgres://demo_admin:$ADMIN_PW@127.0.0.1:$PG_PORT/demo_central"
export APP_KEY="base64:$(openssl rand -base64 32)"
export APP_ENV=local APP_URL="http://localhost:$APP_PORT" LOG_LEVEL=warn OTEL_SDK_DISABLED=true
export DB_CONNECTION=postgres SESSION_DRIVER=database SESSION_CONNECTION=postgres
export CACHE_STORE=database DB_CACHE_CONNECTION=postgres QUEUE_CONNECTION=database
export DB_QUEUE_CONNECTION=postgres DB_QUEUE_FAILED_CONNECTION=postgres
export DB_FEATURE_CONNECTION=postgres DB_WORKFLOW_CONNECTION=postgres
export MAIL_MAILER=log BROADCAST_CONNECTION=log INERTIA_SSR=false
export DEMO_BASE_DOMAIN=localhost DEMO_LAB_ORIGIN="http://127.0.0.1:$APP_PORT"
export TENANCY_PENDING_POOL_SIZE=0 DEMO_STANDING_WORKER=true
unset ADMIN_PW

cd "$ROOT"
cargo build --quiet
BIN="$(cargo metadata --format-version 1 --no-deps | python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])')/debug/laravel-rust-tenancy-demo"
"$BIN" migrate --force --quiet
"$BIN" demo:setup --quiet
"$BIN" serve --host 127.0.0.1 --port "$APP_PORT" > "$SCRATCH/server.log" 2>&1 &
SERVER_PID=$!
for _ in $(seq 1 30); do
    curl -fs -o /dev/null "http://127.0.0.1:$APP_PORT/up" && break
    sleep 1
done

LAB_TEST=1 cargo test --quiet --test isolation_lab -- --nocapture
