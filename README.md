# Sim Telemetry Server

## Development Tips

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
