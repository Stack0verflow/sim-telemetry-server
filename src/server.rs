use anyhow::{Context, Result};
use axum::{
    Router,
    http::{HeaderValue, Method, header},
};
use sqlx::{PgPool, postgres::PgPoolOptions};
use tower_http::{cors::CorsLayer, trace::TraceLayer};

use crate::{
    auth::AuthService,
    routes, security,
    services::{
        common_data::CommonDataService, leaderboard::LeaderboardService, session::SessionService,
        setup::SetupService,
    },
    state::AppState,
    structs::Config,
};

/** Runs the server by connecting to the database, running migrations and starting the Axum application. */
pub async fn run() -> Result<()> {
    let config = Config::from_env();

    tracing::info!("Connecting to database...");
    let db = PgPoolOptions::new()
        .max_connections(5)
        .connect(&config.database_url)
        .await
        .context("Failed to connect to the database")?;
    tracing::info!("Database connection established");

    tracing::info!("Running database migrations...");
    sqlx::migrate!("./migrations")
        .run(&db)
        .await
        .context("Failed to run database migrations")?;
    tracing::info!("Database migrations completed successfully");

    tracing::info!("Preparing application...");
    let app = build_app(db, &config)?;
    let address = format!("{}:{}", config.server_host, config.server_port);
    let listener = tokio::net::TcpListener::bind(&address)
        .await
        .with_context(|| format!("Failed to bind server to {address}"))?;
    tracing::info!("Server running on http://{address}");

    axum::serve(listener, app)
        .await
        .context("Server stopped unexpectedly")
}

/** Builds and returns the Axum application router with the provided database pool and configuration. */
pub fn build_app(db: PgPool, config: &Config) -> Result<Router> {
    let dummy_password_hash = security::hash_password_sync("DummyPassword1!")
        .map_err(|e| anyhow::anyhow!("Failed to initialize password hashing: {e}"))?;

    let state = AppState {
        db: db.clone(),
        auth: AuthService::new(db.clone(), dummy_password_hash),
        common_data: CommonDataService::new(db.clone()),
        leaderboard: LeaderboardService::new(db.clone()),
        session: SessionService::new(db.clone()),
        setup: SetupService::new(db),
        frontend_origins: config.frontend_origins.clone(),
        auth_cookie_secure: config.auth_cookie_secure,
        auth_cookie_same_site: config.auth_cookie_same_site,
    };

    let allowed_origins = config
        .frontend_origins
        .iter()
        .map(|origin| {
            origin
                .parse::<HeaderValue>()
                .with_context(|| format!("Invalid origin in FRONTEND_ORIGINS: {origin}"))
        })
        .collect::<Result<Vec<_>>>()?;

    let cors = CorsLayer::new()
        .allow_origin(allowed_origins)
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::PATCH,
            Method::DELETE,
        ])
        .allow_headers([header::CONTENT_TYPE, header::ACCEPT])
        .allow_credentials(true);

    Ok(routes::router()
        .with_state(state)
        .layer(TraceLayer::new_for_http())
        .layer(cors))
}

#[cfg(test)]
mod tests {
    use axum::{
        body::Body,
        http::{Method, Request, StatusCode, header},
    };
    use sqlx::PgPool;
    use tower::ServiceExt;

    use super::build_app;
    use crate::structs::{AuthCookieSameSite, Config};

    #[sqlx::test]
    async fn e2e_origin_preflight_allows_credentials(pool: PgPool) -> sqlx::Result<()> {
        let config = Config {
            server_host: "127.0.0.1".to_string(),
            server_port: 3000,
            frontend_origins: vec!["http://localhost:4200".to_string()],
            database_url: "unused".to_string(),
            auth_cookie_secure: false,
            auth_cookie_same_site: AuthCookieSameSite::Lax,
        };
        let app = build_app(pool, &config).expect("test app should build");

        let response = app
            .oneshot(
                Request::builder()
                    .method(Method::OPTIONS)
                    .uri("/api/auth/login")
                    .header(header::ORIGIN, "http://localhost:4200")
                    .header(header::ACCESS_CONTROL_REQUEST_METHOD, "POST")
                    .header(header::ACCESS_CONTROL_REQUEST_HEADERS, "content-type")
                    .body(Body::empty())
                    .expect("preflight request should build"),
            )
            .await
            .expect("preflight request should complete");

        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response.headers().get(header::ACCESS_CONTROL_ALLOW_ORIGIN),
            Some(&"http://localhost:4200".parse().unwrap())
        );
        assert_eq!(
            response
                .headers()
                .get(header::ACCESS_CONTROL_ALLOW_CREDENTIALS),
            Some(&"true".parse().unwrap())
        );

        Ok(())
    }
}
