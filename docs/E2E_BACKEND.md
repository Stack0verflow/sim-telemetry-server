# E2E backend environment

This environment is dedicated to the Angular Playwright suite. It does not use
the development Compose service or its `telemetry` database.

## Prerequisites

- Rust and Cargo compatible with the repository toolchain
- Docker with Compose v2
- Ports `3000`, `4200`, and `5433` available locally

The backend uses Axum, SQLx, PostgreSQL 18, SQL migrations in `migrations/`, and
Argon2 password hashing through the production `security` module.

## Local setup

Create the untracked configuration file:

```sh
cp .env.e2e.example .env.e2e
```

PowerShell equivalent:

```powershell
Copy-Item .env.e2e.example .env.e2e
```

Replace both database-password placeholders with the same local-only value and
replace `E2E_PASSWORD` with a valid test password. Do not commit `.env.e2e`.
The supported E2E variables are:

- `APP_ENV=e2e`
- `ALLOW_E2E_DB_RESET=true`
- `SERVER_HOST=127.0.0.1`
- `SERVER_PORT=3000`
- `FRONTEND_ORIGINS=http://localhost:4200`
- `AUTH_COOKIE_SECURE=false`
- `AUTH_COOKIE_SAME_SITE=Lax`
- `DATABASE_URL`
- `E2E_DB_USER`, `E2E_DB_PASSWORD`, `E2E_DB_NAME`, `E2E_DB_PORT`
- `E2E_USERNAME`, `E2E_EMAIL`, `E2E_PASSWORD`
- optional `E2E_HEALTH_TIMEOUT_SECONDS` (default `30`)

Run the lifecycle commands from this repository:

```sh
cargo e2e-db-start
cargo e2e-check-safety
cargo e2e-db-reset
cargo e2e-db-migrate
cargo e2e-db-seed
```

The reset, migrate, and seed sequence is also available as one command:

```sh
cargo e2e-prepare
```

Start the backend in a long-running terminal:

```sh
cargo start-e2e
```

From another terminal:

```sh
cargo e2e-health
cargo e2e-smoke
```

The readiness URL is `http://localhost:3000/api/health/database`. It confirms
both process and database readiness without exposing configuration. The smoke
command verifies login, the cookie, `/api/auth/me`, reference data, sessions and
analysis, setups and favorites, and leaderboard options/ranking through HTTP.

After testing, remove only the E2E container and E2E volume:

```sh
cargo e2e-cleanup
```

## Safety guarantees

`db-reset` and `prepare` abort unless all of these conditions hold:

1. `.env.e2e` exists and overrides inherited shell variables.
2. `APP_ENV` is exactly `e2e`.
3. `ALLOW_E2E_DB_RESET` is exactly `true`.
4. The database name contains only lowercase letters, digits, and underscores
   and ends in `_e2e`.
5. `E2E_DB_NAME`, when set, exactly matches the database in `DATABASE_URL`.

Migration, seed, server, database startup, and cleanup commands also require the
E2E mode and database-name checks. There is no database-reset HTTP endpoint.

## Cookie and CORS behavior

For local HTTP, the cookie is host-only, `HttpOnly`, `SameSite=Lax`, and does
not have `Secure`. Cookies are not scoped by port, so this works between
`localhost:4200` and `localhost:3000`. CORS echoes the exact configured origin
and sends `Access-Control-Allow-Credentials: true`.

If authentication fails in the browser:

- use `localhost` consistently in frontend API URLs; do not mix it with
  `127.0.0.1`;
- confirm frontend requests set `withCredentials: true`;
- confirm `FRONTEND_ORIGINS` has exactly `http://localhost:4200` without a
  path;
- inspect the login response for `Set-Cookie` and credentialed CORS headers;
- run `cargo e2e-smoke` to separate backend failures from browser behavior.

Production cookie and origin behavior remains controlled by its existing
environment settings and is not changed by the E2E commands.

## Deterministic fixtures

The account is read from `E2E_USERNAME`, `E2E_EMAIL`, and `E2E_PASSWORD`. The
default lookup keys in the example are `e2e-driver` and
`e2e-driver@example.test`; the password is intentionally not stored in tracked
files. A second user, `e2e-rival`, supplies a stable second leaderboard rank.

Reference data:

| Fixture | Stable identifier |
| --- | --- |
| User | `00000000-0000-4e2e-8000-000000000001` |
| E2E Racing | `00000000-0000-4e2e-8000-000000000010` |
| Test Ring | `00000000-0000-4e2e-8000-000000000020` |
| Grand Prix | `00000000-0000-4e2e-8000-000000000021` |
| Test GT3 | `e2e_test_gt3` |

Sessions:

| Purpose | Stable identifier |
| --- | --- |
| Read-only detail, laps, analysis, public | `00000000-0000-4e2e-8000-000000000201` |
| Visibility toggle, private | `00000000-0000-4e2e-8000-000000000202` |
| Deletion, private | `00000000-0000-4e2e-8000-000000000203` |
| Public leaderboard session | `00000000-0000-4e2e-8000-000000000204` |
| Rival leaderboard session | `00000000-0000-4e2e-8000-000000000205` |

Setups:

| Purpose | Stable identifier |
| --- | --- |
| Detail/display | `00000000-0000-4e2e-8000-000000000101` |
| Favorite toggle | `00000000-0000-4e2e-8000-000000000102` |
| Visibility toggle | `00000000-0000-4e2e-8000-000000000103` |
| Deletion | `00000000-0000-4e2e-8000-000000000104` |
| Comparison A | `00000000-0000-4e2e-8000-000000000105` |
| Comparison B | `00000000-0000-4e2e-8000-000000000106` |
| Comparison C | `00000000-0000-4e2e-8000-000000000107` |
| Pre-seeded favorite | `00000000-0000-4e2e-8000-000000000108` |

Run `cargo e2e-prepare` before each Playwright run so destructive cases always
start from the same dataset. Timestamps are regenerated within the last hour,
with fixed relative ordering, to keep dashboard 30-day filters useful.

## Frontend workflow

Terminal 1 in this repository:

```sh
cargo e2e-db-start
cargo e2e-prepare
cargo start-e2e
```

Frontend repository:

```sh
pnpm e2e --project=chromium
```

The frontend must use `http://localhost:3000/api` and
`http://localhost:3000/api/auth`, pass credentials, and provide the same E2E
account values to Playwright. It should not start or reset the backend database.

## CI sequence

`.gitlab-ci.yml` defines a self-contained `e2e-backend` job. GitLab starts an
isolated `postgres:18` service named `postgres-e2e`; Docker-in-Docker and a
privileged runner are not required. Job-scoped passwords are derived from
GitLab job and pipeline IDs and are written only to the ignored `.env.e2e` file
inside the job workspace.

The job runs safety validation and preparation, executes the backend tests with
bounded database concurrency, starts the API, waits for readiness, and runs the
HTTP smoke verification. The backend log is retained for one week when the job
fails. GitLab automatically destroys the PostgreSQL service and its data after
the job.

After GitLab has started the PostgreSQL service and generated `.env.e2e`, the
effective command sequence is:

```sh
cargo e2e-check-safety
cargo e2e-prepare
set -a
source .env.e2e
set +a
cargo test -- --test-threads=4
cargo start-e2e > e2e-backend.log 2>&1 &
cargo e2e-health
cargo e2e-smoke
# Run the frontend Playwright command here in a combined job.
```

For a combined frontend job, use the same commands through `cargo e2e-health`,
then run `pnpm e2e --project=chromium` before cleanup. Keep the backend process
and generated `.env.e2e` in the same job or network namespace as Playwright.
No explicit database cleanup command is necessary in CI because GitLab service
containers are ephemeral. Local workflows should continue to use
`cargo e2e-db-start` and `cargo e2e-cleanup`.
