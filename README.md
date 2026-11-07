# Sim Telemetry Server

## Development Tips

### Start the app

Copy `.env.example` to `.env`, then set `DATABASE_URL` to the credentials used
by the local PostgreSQL container.

Start PostgreSQL:

```sh
docker compose up -d postgres
```

Then start the server from the project root:

```sh
cargo run
```

The server listens on `http://localhost:3000` with the example configuration.
Pending database migrations are applied automatically during startup.

### Build the app

Create a development build:

```sh
cargo build
```

Create an optimized production build:

```sh
cargo build --release
```

Build artifacts are written to `target/debug/` and `target/release/`,
respectively.

### Run unit tests

Run all unit tests:

```sh
cargo test
```

Run all unit tests with a coverage summary:

```sh
cargo install cargo-llvm-cov
cargo llvm-cov
```

The installation command is only required once. To generate an HTML coverage
report instead, run `cargo llvm-cov --html`; the report is written to
`target/llvm-cov/html/index.html`.

Run a single test by specifying its module path or name:

```sh
cargo test models::session::tests::analysis_metrics_round_trip_with_snake_case_fields
```

Run all tests declared in a source file by filtering on the file's module path.
For example, to run the tests in `src/routes/session/tests.rs`:

```sh
cargo test routes::session::tests
```

Cargo treats these values as substring filters. Add `-- --exact` after a full
test path when only an exact match should run.

### Create new migration

This project uses [SQLx](https://github.com/launchbadge/sqlx) for database migrations.

Install the SQLx CLI if it is not already available:

```sh
cargo install sqlx-cli --no-default-features --features rustls,postgres
```

Set the connection URL in a `.env` file based on the example, then start the
database container:

```powershell
docker compose up -d postgres
```

Create a migration, replacing `<migration_name>` with a descriptive name such as
`add_lap_times`:

```sh
sqlx migrate add <migration_name>
```

SQLx creates a timestamped `.sql` file in `migrations/`. Add the required SQL to
that file, then apply all pending migrations:

```sh
sqlx migrate run
```

You can verify the migration state with:

```sh
sqlx migrate info
```

Pending migrations are also applied automatically when the server starts.

## Playwright E2E backend

The backend has a separate, guarded PostgreSQL environment for the Angular
Playwright suite. It uses port `3000` for the API, port `4200` as the only
frontend origin, and a database whose name must end in `_e2e`.

See [docs/E2E_BACKEND.md](docs/E2E_BACKEND.md) for setup, fixture IDs,
troubleshooting, and the CI sequence. The short local workflow is:

```sh
cp .env.e2e.example .env.e2e
# Replace the local-only database and account password placeholders.
cargo e2e-db-start
cargo e2e-prepare
cargo start-e2e
```

In another terminal, verify readiness with `cargo e2e-health` or the complete
HTTP contract with `cargo e2e-smoke`. The frontend repository can then run
`pnpm e2e --project=chromium`; Playwright starts Angular itself.

> `cargo e2e-prepare` destroys and recreates only the explicitly configured
> `*_e2e` database. It refuses to run unless both `APP_ENV=e2e` and
> `ALLOW_E2E_DB_RESET=true` are present.
