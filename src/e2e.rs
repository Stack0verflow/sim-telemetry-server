use std::{env, process::Command, str::FromStr, time::Duration as StdDuration};

use anyhow::{Context, Result, bail, ensure};
use chrono::{Duration, Utc};
use serde_json::{Value, json};
use sqlx::{
    AssertSqlSafe, PgPool,
    postgres::{PgConnectOptions, PgPoolOptions},
    types::Json,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
    time::{Instant, sleep},
};
use uuid::Uuid;

use crate::security;

// E2E test constants for user IDs, game IDs, session IDs and setup IDs
pub const USER_ID: &str = "00000000-0000-4e2e-8000-000000000001";
pub const COMPETITOR_USER_ID: &str = "00000000-0000-4e2e-8000-000000000002";

pub const GAME_ID: &str = "00000000-0000-4e2e-8000-000000000010";
pub const TRACK_ID: &str = "00000000-0000-4e2e-8000-000000000020";
pub const LAYOUT_ID: &str = "00000000-0000-4e2e-8000-000000000021";
pub const CAR_ID: &str = "e2e_test_gt3";

pub const SESSION_READ_ONLY_ID: &str = "00000000-0000-4e2e-8000-000000000201";
pub const SESSION_VISIBILITY_ID: &str = "00000000-0000-4e2e-8000-000000000202";
pub const SESSION_DELETE_ID: &str = "00000000-0000-4e2e-8000-000000000203";
pub const SESSION_PUBLIC_ID: &str = "00000000-0000-4e2e-8000-000000000204";
pub const SESSION_COMPETITOR_ID: &str = "00000000-0000-4e2e-8000-000000000205";

pub const SETUP_DETAIL_ID: &str = "00000000-0000-4e2e-8000-000000000101";
pub const SETUP_FAVORITE_TOGGLE_ID: &str = "00000000-0000-4e2e-8000-000000000102";
pub const SETUP_VISIBILITY_ID: &str = "00000000-0000-4e2e-8000-000000000103";
pub const SETUP_DELETE_ID: &str = "00000000-0000-4e2e-8000-000000000104";
pub const SETUP_COMPARE_A_ID: &str = "00000000-0000-4e2e-8000-000000000105";
pub const SETUP_COMPARE_B_ID: &str = "00000000-0000-4e2e-8000-000000000106";
pub const SETUP_COMPARE_C_ID: &str = "00000000-0000-4e2e-8000-000000000107";
pub const SETUP_SEEDED_FAVORITE_ID: &str = "00000000-0000-4e2e-8000-000000000108";

/** Loads the E2E test environment from the .env.e2e file. Ensures the file exists and contains the necessary local-only credentials. */
pub fn load_environment() -> Result<()> {
    let path = std::path::Path::new(".env.e2e");
    ensure!(
        path.is_file(),
        ".env.e2e is required: copy .env.e2e.example and set local-only credentials"
    );
    dotenvy::from_path_override(path).context("Could not load .env.e2e")?;
    Ok(())
}

/**
 * Validates the E2E test configuration by checking environment variables and database settings.
 * Returns the validated database name if all checks pass.
 */
pub fn validate_configuration(require_reset_permission: bool) -> Result<String> {
    let app_env = env::var("APP_ENV").unwrap_or_default();
    let reset_permission = env::var("ALLOW_E2E_DB_RESET").unwrap_or_default();
    let database_url = required("DATABASE_URL")?;
    let compose_database_name = env::var("E2E_DB_NAME").ok();
    validate_configuration_values(
        &app_env,
        &reset_permission,
        &database_url,
        compose_database_name.as_deref(),
        require_reset_permission,
    )
}

/**
 * Validates the E2E test configuration values, ensuring the environment is correctly set up for safe E2E testing.
 * Returns the validated database name if all checks pass.
 */
fn validate_configuration_values(
    app_env: &str,
    reset_permission: &str,
    database_url: &str,
    compose_database_name: Option<&str>,
    require_reset_permission: bool,
) -> Result<String> {
    ensure!(
        app_env == "e2e",
        "Safety check failed: APP_ENV must be exactly e2e"
    );
    if require_reset_permission {
        ensure!(
            reset_permission == "true",
            "Safety check failed: ALLOW_E2E_DB_RESET must be exactly true"
        );
    }

    let options = PgConnectOptions::from_str(database_url)
        .context("Safety check failed: DATABASE_URL is not a valid PostgreSQL URL")?;
    let database_name = options.get_database().unwrap_or_default().to_string();
    ensure!(
        is_e2e_database_name(&database_name),
        "Safety check failed: database name '{database_name}' must contain only lowercase letters, digits and underscores, and must end in _e2e"
    );
    if let Some(compose_database_name) = compose_database_name {
        ensure!(
            compose_database_name == database_name,
            "Safety check failed: E2E_DB_NAME '{compose_database_name}' does not match DATABASE_URL database '{database_name}'"
        );
    }

    Ok(database_name)
}

/**
 * Checks if the given database name is valid for E2E testing.
 * A valid E2E database name must contain only lowercase letters, digits, and underscores, and must end with _e2e.
 */
fn is_e2e_database_name(value: &str) -> bool {
    value.ends_with("_e2e")
        && value.len() > 4
        && value
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_')
}

/** Starts the E2E PostgreSQL database using Docker Compose.*/
pub fn database_start() -> Result<()> {
    validate_configuration(false)?;
    run_compose(&["up", "-d", "--wait"])?;
    println!("E2E PostgreSQL is ready");
    Ok(())
}

/** Cleans up the E2E environment by stopping Docker Compose services and removing volumes and orphan containers. */
pub fn cleanup() -> Result<()> {
    validate_configuration(false)?;
    run_compose(&["down", "--volumes", "--remove-orphans"])?;
    println!("E2E containers and the E2E-only volume were removed");
    Ok(())
}

/** Runs a Docker Compose command with the specified action arguments. */
fn run_compose(actions: &[&str]) -> Result<()> {
    let status = Command::new("docker")
        .args([
            "compose",
            "--env-file",
            ".env.e2e",
            "-f",
            "compose.e2e.yaml",
        ])
        .args(actions)
        .status()
        .context("Could not run Docker Compose")?;
    ensure!(
        status.success(),
        "Docker Compose failed with status {status}"
    );
    Ok(())
}

/**
 * Resets the E2E database by terminating active connections, dropping the existing database and recreating it.
 */
pub async fn database_reset() -> Result<()> {
    let database_name = validate_configuration(true)?;
    let database_url = required("DATABASE_URL")?;
    let target_options = PgConnectOptions::from_str(&database_url)
        .context("DATABASE_URL is not a valid PostgreSQL URL")?;
    let admin_options = target_options.clone().database("postgres");
    let admin = PgPoolOptions::new()
        .max_connections(1)
        .connect_with(admin_options)
        .await
        .context("Could not connect to PostgreSQL's admin database for E2E reset")?;

    sqlx::query(
        "SELECT pg_terminate_backend(pid) FROM pg_stat_activity WHERE datname = $1 AND pid <> pg_backend_pid()",
    )
        .bind(&database_name)
        .execute(&admin)
        .await
        .context("Could not terminate E2E database connections")?;

    let quoted = format!("\"{database_name}\"");
    // The identifier is safe because validate_configuration restricts it to
    // lowercase ASCII letters, digits, underscores and the `_e2e` suffix.
    sqlx::query(AssertSqlSafe(format!("DROP DATABASE IF EXISTS {quoted}")))
        .execute(&admin)
        .await
        .context("Could not drop the E2E database")?;
    sqlx::query(AssertSqlSafe(format!("CREATE DATABASE {quoted}")))
        .execute(&admin)
        .await
        .context("Could not recreate the E2E database")?;
    admin.close().await;

    println!("Reset E2E-only database {database_name}");
    Ok(())
}

/** Applies the E2E database migrations. */
pub async fn database_migrate() -> Result<()> {
    validate_configuration(false)?;
    let pool = connect_target().await?;
    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .context("Could not apply E2E database migrations")?;
    pool.close().await;
    println!("Applied E2E database migrations");
    Ok(())
}

/** Seeds the E2E database with a deterministic dataset. */
pub async fn database_seed() -> Result<()> {
    validate_configuration(false)?;
    let password = required("E2E_PASSWORD")?;
    validate_test_password(&password)?;
    let username = required("E2E_USERNAME")?;
    let email = required("E2E_EMAIL")?;
    let password_hash = security::hash_password(password)
        .await
        .map_err(|_| anyhow::anyhow!("Could not hash E2E user password"))?;
    let pool = connect_target().await?;
    seed(&pool, &username, &email, &password_hash).await?;
    pool.close().await;
    println!("Seeded deterministic E2E dataset for {username}");
    Ok(())
}

/** Prepares the E2E backend database by resetting it, applying migrations and seeding it with a deterministic dataset. */
pub async fn prepare() -> Result<()> {
    validate_configuration(true)?;
    database_reset().await?;
    database_migrate().await?;
    database_seed().await?;
    println!("E2E backend database is prepared");
    Ok(())
}

/** Connects to the target E2E database using the DATABASE_URL environment variable. */
async fn connect_target() -> Result<PgPool> {
    let database_url = required("DATABASE_URL")?;
    PgPoolOptions::new()
        .max_connections(5)
        .connect(&database_url)
        .await
        .context("Could not connect to the E2E database")
}

/** Retrieves the value of the specified environment variable, ensuring it is set and not empty. */
fn required(name: &str) -> Result<String> {
    let value = env::var(name).with_context(|| format!("{name} must be set in .env.e2e"))?;
    ensure!(!value.trim().is_empty(), "{name} must not be empty");
    Ok(value)
}

/** Validates that the provided password meets the E2E test password policy. */
fn validate_test_password(password: &str) -> Result<()> {
    let valid = (8..=128).contains(&password.chars().count())
        && password
            .chars()
            .any(|character| character.is_ascii_lowercase())
        && password
            .chars()
            .any(|character| character.is_ascii_uppercase())
        && password.chars().any(|character| character.is_ascii_digit())
        && password
            .chars()
            .any(|character| !character.is_ascii_alphanumeric());
    ensure!(
        valid,
        "E2E_PASSWORD must satisfy the server password policy (8-128 characters with lowercase, uppercase, number, and special character)"
    );
    Ok(())
}

/** Seeds the E2E database with the specified user and related entities. */
async fn seed(pool: &PgPool, username: &str, email: &str, password_hash: &str) -> Result<()> {
    let mut transaction = pool.begin().await.context("Could not begin E2E seed")?;
    let now = Utc::now();
    let user_id = uuid(USER_ID);
    let competitor_user_id = uuid(COMPETITOR_USER_ID);

    // insert or update the two test users
    for (id, seeded_username, seeded_email) in [
        (user_id, username, email),
        (competitor_user_id, "e2e-rival", "e2e-rival@example.test"),
    ] {
        sqlx::query(
            r#"
            INSERT INTO users (id, username, email, password_hash, created_at, updated_at)
            VALUES ($1, $2, $3, $4, $5, $5)
            ON CONFLICT (id) DO UPDATE SET
                username = EXCLUDED.username,
                email = EXCLUDED.email,
                password_hash = EXCLUDED.password_hash,
                updated_at = EXCLUDED.updated_at
            "#,
        )
        .bind(id)
        .bind(seeded_username)
        .bind(seeded_email)
        .bind(password_hash)
        .bind(now)
        .execute(&mut *transaction)
        .await
        .context("Could not seed E2E users")?;
    }

    // insert or update the test game
    sqlx::query(
        r#"
        INSERT INTO games (id, name, abbreviation)
        VALUES ($1, 'E2E Racing', 'E2E')
        ON CONFLICT (id) DO UPDATE SET name = EXCLUDED.name, abbreviation = EXCLUDED.abbreviation
        "#,
    )
    .bind(uuid(GAME_ID))
    .execute(&mut *transaction)
    .await?;

    // insert or update the test track
    sqlx::query(
        r#"
        INSERT INTO tracks (id, name, abbreviation, country, is_clockwise)
        VALUES ($1, 'Test Ring', 'Test Ring', 'Testland', TRUE)
        ON CONFLICT (id) DO UPDATE SET
            name = EXCLUDED.name,
            abbreviation = EXCLUDED.abbreviation,
            country = EXCLUDED.country,
            is_clockwise = EXCLUDED.is_clockwise
        "#,
    )
    .bind(uuid(TRACK_ID))
    .execute(&mut *transaction)
    .await?;

    // insert or update the test track layout
    sqlx::query(
        r#"
        INSERT INTO track_layouts (id, track_id, name, length, turns)
        VALUES ($1, $2, 'Grand Prix', 4200, 12)
        ON CONFLICT (id) DO UPDATE SET
            track_id = EXCLUDED.track_id,
            name = EXCLUDED.name,
            length = EXCLUDED.length,
            turns = EXCLUDED.turns
        "#,
    )
    .bind(uuid(LAYOUT_ID))
    .bind(uuid(TRACK_ID))
    .execute(&mut *transaction)
    .await?;

    // insert or update the test car
    sqlx::query(
        r#"
        INSERT INTO cars (id, name, class)
        VALUES ($1, 'Test GT3', 'GT3')
        ON CONFLICT (id) DO UPDATE SET name = EXCLUDED.name, class = EXCLUDED.class
        "#,
    )
    .bind(CAR_ID)
    .execute(&mut *transaction)
    .await?;

    let setups = [
        (SETUP_DETAIL_ID, "E2E Detail Setup", false, 10_i64),
        (
            SETUP_FAVORITE_TOGGLE_ID,
            "E2E Favorite Toggle Setup",
            true,
            11,
        ),
        (SETUP_VISIBILITY_ID, "E2E Visibility Setup", false, 12),
        (SETUP_DELETE_ID, "E2E Deletion Setup", false, 13),
        (SETUP_COMPARE_A_ID, "E2E Compare A", true, 14),
        (SETUP_COMPARE_B_ID, "E2E Compare B", false, 15),
        (SETUP_COMPARE_C_ID, "E2E Compare C", true, 16),
        (SETUP_SEEDED_FAVORITE_ID, "E2E Seeded Favorite", true, 17),
    ];

    // insert or update the test setups
    for (id, name, is_public, minutes_ago) in setups {
        let timestamp = now - Duration::minutes(minutes_ago);
        let values_hash = format!("{:064x}", minutes_ago);
        sqlx::query(
            r#"
            INSERT INTO setups (
                id, name, user_id, game_id, track_id, car_id, conditions,
                source_path, values_hash, created_at, last_updated_at, is_public
            )
            VALUES ($1, $2, $3, $4, $5, $6, 'Dry', $7, $8, $9, $9, $10)
            ON CONFLICT (id) DO UPDATE SET
                name = EXCLUDED.name,
                user_id = EXCLUDED.user_id,
                game_id = EXCLUDED.game_id,
                track_id = EXCLUDED.track_id,
                car_id = EXCLUDED.car_id,
                conditions = EXCLUDED.conditions,
                source_path = EXCLUDED.source_path,
                values_hash = EXCLUDED.values_hash,
                created_at = EXCLUDED.created_at,
                last_updated_at = EXCLUDED.last_updated_at,
                is_public = EXCLUDED.is_public
            "#,
        )
        .bind(uuid(id))
        .bind(name)
        .bind(user_id)
        .bind(uuid(GAME_ID))
        .bind(uuid(TRACK_ID))
        .bind(CAR_ID)
        .bind(format!("e2e/{id}.json"))
        .bind(values_hash)
        .bind(timestamp)
        .bind(is_public)
        .execute(&mut *transaction)
        .await
        .with_context(|| format!("Could not seed setup {name}"))?;

        // delete existing setup values for this setup and insert new ones
        sqlx::query("DELETE FROM setup_values WHERE setup_id = $1")
            .bind(uuid(id))
            .execute(&mut *transaction)
            .await?;
        for (category, key, value, additional_value, unit) in [
            (
                "Tyres",
                "Front pressure",
                27.3 + minutes_ago as f64 / 100.0,
                None,
                Some("psi"),
            ),
            (
                "Alignment",
                "Front camber",
                -3.2,
                Some("symmetric"),
                Some("deg"),
            ),
            ("Aero", "Rear wing", (minutes_ago % 8) as f64, None, None),
        ] {
            sqlx::query(
                r#"
                INSERT INTO setup_values (setup_id, category, key, value, additional_value, unit)
                VALUES ($1, $2, $3, $4, $5, $6)
                "#,
            )
            .bind(uuid(id))
            .bind(category)
            .bind(key)
            .bind(value)
            .bind(additional_value)
            .bind(unit)
            .execute(&mut *transaction)
            .await?;
        }
    }

    // insert or update the favorite setup for the user
    sqlx::query(
        r#"
        INSERT INTO setup_favorites (user_id, setup_id, created_at)
        VALUES ($1, $2, $3)
        ON CONFLICT (user_id, setup_id) DO UPDATE SET created_at = EXCLUDED.created_at
        "#,
    )
    .bind(user_id)
    .bind(uuid(SETUP_SEEDED_FAVORITE_ID))
    .bind(now - Duration::minutes(5))
    .execute(&mut *transaction)
    .await?;

    let read_only_reference_lap = uuid("00000000-0000-4e2e-8000-000000000301");
    let sessions = [
        (
            SESSION_READ_ONLY_ID,
            user_id,
            "E2E Read Only Session",
            60_i64,
            true,
            Some(read_only_reference_lap),
            true,
        ),
        (
            SESSION_VISIBILITY_ID,
            user_id,
            "E2E Visibility Session",
            50,
            false,
            None,
            false,
        ),
        (
            SESSION_DELETE_ID,
            user_id,
            "E2E Deletion Session",
            40,
            false,
            None,
            false,
        ),
        (
            SESSION_PUBLIC_ID,
            user_id,
            "E2E Public Sprint",
            30,
            true,
            None,
            false,
        ),
        (
            SESSION_COMPETITOR_ID,
            competitor_user_id,
            "E2E Rival Sprint",
            20,
            true,
            None,
            false,
        ),
    ];

    // insert or update the sessions for the users, including metrics and feedback
    for (id, owner_id, session_type, minutes_ago, is_public, reference_lap_id, analyzed) in sessions
    {
        let ended_at = now - Duration::minutes(minutes_ago);
        let started_at = ended_at - Duration::minutes(20);
        let analysis_metrics = if analyzed {
            json!([{
                "metrics_type": "pace_consistency",
                "value": 92,
                "raw_value": 0.92,
                "unit": "score",
                "confidence": 0.98,
                "sample_count": 3
            }])
        } else {
            json!([])
        };
        let analysis_feedback = if analyzed {
            json!([{
                "feedback_type": "braking",
                "message": "Brake release is consistent in the final sector.",
                "corner": 10,
                "severity": "info",
                "confidence": 0.95,
                "estimated_time_loss": 120,
                "evidence": "Stable brake trace",
                "supporting_lap_ids": [read_only_reference_lap.to_string()],
                "track_position_start": 0.72,
                "track_position_end": 0.78
            }])
        } else {
            json!([])
        };
        sqlx::query(
            r#"
            INSERT INTO sessions (
                id, user_id, game_id, layout_id, car_id, status, length,
                session_type, is_online, started_at, ended_at, conditions,
                average_temperature, analysis_status, analysis_generated_at,
                reference_lap_id, analysis_metrics, analysis_feedback,
                metadata_hash, is_public
            )
            VALUES (
                $1, $2, $3, $4, $5, 'completed', 1200000,
                $6, FALSE, $7, $8, 'Dry', 24.5,
                $9, $10, $11, $12, $13, $14, $15
            )
            ON CONFLICT (id) DO UPDATE SET
                user_id = EXCLUDED.user_id,
                game_id = EXCLUDED.game_id,
                layout_id = EXCLUDED.layout_id,
                car_id = EXCLUDED.car_id,
                status = EXCLUDED.status,
                length = EXCLUDED.length,
                session_type = EXCLUDED.session_type,
                is_online = EXCLUDED.is_online,
                started_at = EXCLUDED.started_at,
                ended_at = EXCLUDED.ended_at,
                conditions = EXCLUDED.conditions,
                average_temperature = EXCLUDED.average_temperature,
                analysis_status = EXCLUDED.analysis_status,
                analysis_generated_at = EXCLUDED.analysis_generated_at,
                reference_lap_id = EXCLUDED.reference_lap_id,
                analysis_metrics = EXCLUDED.analysis_metrics,
                analysis_feedback = EXCLUDED.analysis_feedback,
                metadata_hash = EXCLUDED.metadata_hash,
                is_public = EXCLUDED.is_public
            "#,
        )
        .bind(uuid(id))
        .bind(owner_id)
        .bind(uuid(GAME_ID))
        .bind(uuid(LAYOUT_ID))
        .bind(CAR_ID)
        .bind(session_type)
        .bind(started_at)
        .bind(ended_at)
        .bind(if analyzed { "complete" } else { "pending" })
        .bind(analyzed.then_some(ended_at + Duration::minutes(1)))
        .bind(reference_lap_id)
        .bind(Json(analysis_metrics))
        .bind(Json(analysis_feedback))
        .bind(format!("{:064x}", minutes_ago + 100))
        .bind(is_public)
        .execute(&mut *transaction)
        .await
        .with_context(|| format!("Could not seed session {session_type}"))?;
    }

    let laps = [
        (
            "00000000-0000-4e2e-8000-000000000301",
            SESSION_READ_ONLY_ID,
            1,
            91500_i64,
            true,
            Some(SETUP_DETAIL_ID),
        ),
        (
            "00000000-0000-4e2e-8000-000000000302",
            SESSION_READ_ONLY_ID,
            2,
            91200,
            true,
            Some(SETUP_DETAIL_ID),
        ),
        (
            "00000000-0000-4e2e-8000-000000000303",
            SESSION_READ_ONLY_ID,
            3,
            94000,
            false,
            Some(SETUP_DETAIL_ID),
        ),
        (
            "00000000-0000-4e2e-8000-000000000304",
            SESSION_VISIBILITY_ID,
            1,
            92300,
            true,
            None,
        ),
        (
            "00000000-0000-4e2e-8000-000000000305",
            SESSION_DELETE_ID,
            1,
            93100,
            true,
            None,
        ),
        (
            "00000000-0000-4e2e-8000-000000000306",
            SESSION_PUBLIC_ID,
            1,
            90800,
            true,
            Some(SETUP_COMPARE_A_ID),
        ),
        (
            "00000000-0000-4e2e-8000-000000000307",
            SESSION_COMPETITOR_ID,
            1,
            90250,
            true,
            None,
        ),
    ];

    // insert or update laps for each session
    for (id, session_id, lap_number, lap_time, is_valid, setup_id) in laps {
        sqlx::query(
            r#"
            INSERT INTO laps (
                id, session_id, lap_number, lap_time, sector1_time, sector2_time,
                sector3_time, is_valid, setup_id, track_conditions, weather,
                air_temperature, track_temperature, grip_level, rubber_level,
                wind_speed, wind_direction
            )
            VALUES (
                $1, $2, $3, $4, $5, $6, $7, $8, $9, 'Dry', 'Clear',
                22.0, 31.0, 'Optimum', 0.9, 2.5, 'NE'
            )
            ON CONFLICT (session_id, id) DO UPDATE SET
                lap_number = EXCLUDED.lap_number,
                lap_time = EXCLUDED.lap_time,
                sector1_time = EXCLUDED.sector1_time,
                sector2_time = EXCLUDED.sector2_time,
                sector3_time = EXCLUDED.sector3_time,
                is_valid = EXCLUDED.is_valid,
                setup_id = EXCLUDED.setup_id,
                track_conditions = EXCLUDED.track_conditions,
                weather = EXCLUDED.weather,
                air_temperature = EXCLUDED.air_temperature,
                track_temperature = EXCLUDED.track_temperature,
                grip_level = EXCLUDED.grip_level,
                rubber_level = EXCLUDED.rubber_level,
                wind_speed = EXCLUDED.wind_speed,
                wind_direction = EXCLUDED.wind_direction
            "#,
        )
        .bind(uuid(id))
        .bind(uuid(session_id))
        .bind(lap_number)
        .bind(lap_time)
        .bind(lap_time / 3)
        .bind(lap_time / 3)
        .bind(lap_time - 2 * (lap_time / 3))
        .bind(is_valid)
        .bind(setup_id.map(uuid))
        .execute(&mut *transaction)
        .await
        .with_context(|| format!("Could not seed lap {id}"))?;
    }

    transaction
        .commit()
        .await
        .context("Could not commit E2E seed")?;
    Ok(())
}

/** Returns a UUID converted from a string value. */
fn uuid(value: &str) -> Uuid {
    Uuid::parse_str(value).expect("hard-coded E2E UUID should be valid")
}

/**
 * Waits for the E2E backend and database to become healthy.
 * Returns an error if the backend does not become ready within the configured timeout.
 */
pub async fn wait_for_health() -> Result<()> {
    validate_configuration(false)?;
    let timeout = env::var("E2E_HEALTH_TIMEOUT_SECONDS")
        .ok()
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(30);
    let deadline = Instant::now() + StdDuration::from_secs(timeout);
    let mut last_error = String::new();

    while Instant::now() < deadline {
        match http_request("GET", "/api/health/database", None, None).await {
            Ok(response) if response.status == 200 => {
                println!(
                    "E2E backend and database are ready at http://localhost:{}/api/health/database",
                    server_port()
                );
                return Ok(());
            }
            Ok(response) => last_error = format!("HTTP {}: {}", response.status, response.body),
            Err(error) => last_error = error.to_string(),
        }
        sleep(StdDuration::from_millis(500)).await;
    }

    bail!("E2E backend did not become ready within {timeout}s. Last error: {last_error}")
}

/**
 * Performs a smoke test to verify that the E2E backend is functioning correctly.
 * This includes verifying login, authentication, and the presence of essential resources like
 * games, tracks, track layouts and cars.
 */
pub async fn smoke_verify() -> Result<()> {
    validate_configuration(false)?;
    wait_for_health().await?;
    let username = required("E2E_USERNAME")?;
    let password = required("E2E_PASSWORD")?;
    let login_body = json!({ "username": username, "password": password }).to_string();
    let login = http_request("POST", "/api/auth/login", Some(&login_body), None).await?;
    ensure!(
        login.status == 200,
        "Login failed: HTTP {} {}",
        login.status,
        login.body
    );
    let cookie = login
        .headers
        .iter()
        .find(|(name, _)| name == "set-cookie")
        .map(|(_, value)| value.split(';').next().unwrap_or(value).to_string())
        .context("Login response did not return an authentication cookie")?;
    ensure!(
        cookie.starts_with("sim_session="),
        "Login returned an unexpected cookie"
    );
    ensure!(
        login.headers.iter().any(|(name, value)| {
            name == "access-control-allow-origin" && value == "http://localhost:4200"
        }),
        "Login response did not allow the E2E frontend origin"
    );
    ensure!(
        login.headers.iter().any(|(name, value)| {
            name == "access-control-allow-credentials" && value.eq_ignore_ascii_case("true")
        }),
        "Login response did not allow credentials"
    );

    let me = get_json("/api/auth/me", Some(&cookie)).await?;
    ensure!(
        me["user"]["username"] == username,
        "/api/auth/me returned the wrong user"
    );

    assert_array_contains("/api/games", None, "name", "E2E Racing").await?;
    assert_array_contains("/api/tracks", None, "name", "Test Ring").await?;
    assert_array_contains("/api/track-layouts", None, "name", "Grand Prix").await?;
    assert_array_contains("/api/cars", None, "name", "Test GT3").await?;

    let sessions = get_json("/api/sessions/me", Some(&cookie)).await?;
    ensure!(
        array_has_id(&sessions, SESSION_READ_ONLY_ID),
        "Own sessions omitted read-only fixture"
    );
    ensure!(
        array_has_id(&sessions, SESSION_VISIBILITY_ID),
        "Own sessions omitted visibility fixture"
    );
    ensure!(
        array_has_id(&sessions, SESSION_DELETE_ID),
        "Own sessions omitted deletion fixture"
    );
    let detail = get_json(
        &format!("/api/sessions/{SESSION_READ_ONLY_ID}"),
        Some(&cookie),
    )
    .await?;
    ensure!(
        detail["laps"]
            .as_array()
            .is_some_and(|laps| laps.len() >= 3),
        "Session detail omitted laps"
    );
    ensure!(
        detail["analysisMetrics"]
            .as_array()
            .is_some_and(|metrics| !metrics.is_empty()),
        "Session detail omitted analysis metrics"
    );
    ensure!(
        detail["analysisFeedback"]
            .as_array()
            .is_some_and(|feedback| !feedback.is_empty()),
        "Session detail omitted analysis feedback"
    );

    let setups = get_json("/api/setups/me", Some(&cookie)).await?;
    ensure!(
        array_has_id(&setups, SETUP_DETAIL_ID),
        "Own setups omitted detail fixture"
    );
    ensure!(
        array_has_id(&setups, SETUP_DELETE_ID),
        "Own setups omitted deletion fixture"
    );
    for comparison_id in [SETUP_COMPARE_A_ID, SETUP_COMPARE_B_ID, SETUP_COMPARE_C_ID] {
        ensure!(
            array_has_id(&setups, comparison_id),
            "Own setups omitted comparison fixture {comparison_id}"
        );
    }
    let favorites = get_json("/api/setups/me/favorites", Some(&cookie)).await?;
    ensure!(
        array_has_id(&favorites, SETUP_SEEDED_FAVORITE_ID),
        "Favorites omitted seeded favorite"
    );

    let options = get_json("/api/leaderboards/options", None).await?;
    ensure!(
        options["categories"]
            .as_array()
            .is_some_and(|items| items.iter().any(|item| {
                item["gameId"] == GAME_ID
                    && item["layoutId"] == LAYOUT_ID
                    && item["carClass"] == "GT3"
                    && item["conditions"] == "Dry"
            })),
        "Leaderboard options omitted the E2E category"
    );
    let leaderboard_path = format!(
        "/api/leaderboards?gameId={GAME_ID}&layoutId={LAYOUT_ID}&carClass=GT3&conditions=Dry&offset=0&limit=10"
    );
    let leaderboard = get_json(&leaderboard_path, None).await?;
    ensure!(
        leaderboard["total"]
            .as_i64()
            .is_some_and(|total| total >= 2),
        "Leaderboard did not contain two ranked users"
    );
    let entries = leaderboard["entries"]
        .as_array()
        .context("Leaderboard entries were not an array")?;
    ensure!(
        entries
            .first()
            .is_some_and(|entry| entry["username"] == "e2e-rival"
                && entry["sessionId"] == SESSION_COMPETITOR_ID),
        "Leaderboard ordering was not deterministic"
    );
    ensure!(
        entries.iter().any(|entry| entry["username"] == username),
        "Leaderboard omitted the E2E driver"
    );

    println!("E2E HTTP smoke verification passed");
    Ok(())
}

/** Asserts that the JSON array at the given path contains an item with the specified key and the expected value. */
async fn assert_array_contains(
    path: &str,
    cookie: Option<&str>,
    key: &str,
    expected: &str,
) -> Result<()> {
    let value = get_json(path, cookie).await?;
    ensure!(
        value
            .as_array()
            .is_some_and(|items| items.iter().any(|item| item[key] == expected)),
        "{path} omitted {key}={expected}"
    );
    Ok(())
}

/** Checks if the JSON array contains an item with the specified ID. */
fn array_has_id(value: &Value, expected_id: &str) -> bool {
    value
        .as_array()
        .is_some_and(|items| items.iter().any(|item| item["id"] == expected_id))
}

/** Sends an HTTP GET request to the specified path and returns the parsed JSON response. */
async fn get_json(path: &str, cookie: Option<&str>) -> Result<Value> {
    let response = http_request("GET", path, None, cookie).await?;
    ensure!(
        response.status == 200,
        "GET {path} failed: HTTP {} {}",
        response.status,
        response.body
    );
    serde_json::from_str(&response.body)
        .with_context(|| format!("GET {path} returned invalid JSON"))
}

struct HttpResponse {
    status: u16,
    headers: Vec<(String, String)>,
    body: String,
}

/** Sends an HTTP request with the specified method, path, body and optional cookie, and returns the response. */
async fn http_request(
    method: &str,
    path: &str,
    body: Option<&str>,
    cookie: Option<&str>,
) -> Result<HttpResponse> {
    let port = server_port();
    let mut stream = TcpStream::connect(("127.0.0.1", port))
        .await
        .with_context(|| format!("Could not connect to E2E backend on port {port}"))?;
    let body = body.unwrap_or("");
    let mut request = format!(
        "{method} {path} HTTP/1.1\r\nHost: localhost:{port}\r\nOrigin: http://localhost:4200\r\nAccept: application/json\r\nConnection: close\r\n"
    );

    if !body.is_empty() {
        request.push_str("Content-Type: application/json\r\n");
        request.push_str(&format!("Content-Length: {}\r\n", body.len()));
    }
    if let Some(cookie) = cookie {
        request.push_str(&format!("Cookie: {cookie}\r\n"));
    }
    request.push_str("\r\n");
    request.push_str(body);
    stream.write_all(request.as_bytes()).await?;

    let mut bytes = Vec::new();
    stream.read_to_end(&mut bytes).await?;
    let raw = String::from_utf8(bytes).context("Backend response was not UTF-8")?;
    let (head, raw_body) = raw
        .split_once("\r\n\r\n")
        .context("Backend returned an invalid HTTP response")?;
    let mut lines = head.lines();
    let status = lines
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .and_then(|status| status.parse::<u16>().ok())
        .context("Backend returned an invalid HTTP status")?;
    let headers = lines
        .filter_map(|line| line.split_once(':'))
        .map(|(name, value)| (name.to_ascii_lowercase(), value.trim().to_string()))
        .collect::<Vec<_>>();
    let body = if headers
        .iter()
        .any(|(name, value)| name == "transfer-encoding" && value.eq_ignore_ascii_case("chunked"))
    {
        decode_chunked(raw_body)?
    } else {
        raw_body.to_string()
    };

    Ok(HttpResponse {
        status,
        headers,
        body,
    })
}

/** Decodes a chunked HTTP response body. */
/**
 * This function takes a chunked HTTP response body as input and returns the decoded body as a string.
 * It handles the chunked transfer encoding by parsing each chunk's size and content.
 * Returns an error if the input is not a valid chunked response.
 */
fn decode_chunked(mut value: &str) -> Result<String> {
    let mut decoded = String::new();
    loop {
        let (size, remaining) = value
            .split_once("\r\n")
            .context("Invalid chunked response")?;
        let size = usize::from_str_radix(size.split(';').next().unwrap_or(size), 16)
            .context("Invalid HTTP chunk size")?;
        if size == 0 {
            break;
        }

        ensure!(remaining.len() >= size + 2, "Truncated chunked response");
        decoded.push_str(&remaining[..size]);
        value = &remaining[size + 2..];
    }
    Ok(decoded)
}

/** Returns the server port from the environment variable or defaults to 3000. */
fn server_port() -> u16 {
    env::var("SERVER_PORT")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(3000)
}

#[cfg(test)]
mod tests {
    use super::{is_e2e_database_name, validate_configuration_values};

    #[test]
    fn reset_safety_accepts_only_explicit_e2e_database_names() {
        assert!(is_e2e_database_name("sim_telemetry_e2e"));
        assert!(is_e2e_database_name("ci42_e2e"));
        assert!(!is_e2e_database_name("telemetry"));
        assert!(!is_e2e_database_name("telemetry_test"));
        assert!(!is_e2e_database_name("production_e2e_backup"));
        assert!(!is_e2e_database_name("Telemetry_e2e"));
        assert!(!is_e2e_database_name("_e2e"));
    }

    #[test]
    fn reset_safety_rejects_non_e2e_configuration() {
        let production_database = validate_configuration_values(
            "e2e",
            "true",
            "postgres://localhost/telemetry",
            Some("telemetry"),
            true,
        )
        .expect_err("a normal database name must be rejected");
        assert!(production_database.to_string().contains("end in _e2e"));

        assert!(
            validate_configuration_values(
                "development",
                "true",
                "postgres://localhost/telemetry_e2e",
                Some("telemetry_e2e"),
                true,
            )
            .is_err()
        );
        assert!(
            validate_configuration_values(
                "e2e",
                "false",
                "postgres://localhost/telemetry_e2e",
                Some("telemetry_e2e"),
                true,
            )
            .is_err()
        );
        assert!(
            validate_configuration_values(
                "e2e",
                "true",
                "postgres://localhost/telemetry_e2e",
                Some("different_e2e"),
                true,
            )
            .is_err()
        );
    }
}
