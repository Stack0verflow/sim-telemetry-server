mod auth;
mod config;
mod error;
mod models;
mod repositories;
mod routes;
mod security;
mod services;
mod state;
mod structs;

use anyhow::{Context, Result};
use axum::http::{HeaderValue, Method, header};
use sqlx::postgres::PgPoolOptions;
use tower_http::{cors::CorsLayer, trace::TraceLayer};
use tracing_subscriber::EnvFilter;

use auth::AuthService;
use state::AppState;
use structs::Config;
use services::{
    common_data::CommonDataService, leaderboard::LeaderboardService, session::SessionService,
    setup::SetupService,
};

#[tokio::main]
async fn main() -> Result<()> {
    // Initialize environment variables from the `.env` file
    dotenvy::dotenv().ok();

    // Initialize logging
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env())
        .init();

    // Load configuration from environment variables
    let config = Config::from_env();

    tracing::info!("Connecting to database...");

    // Initialize the database connection
    let db = PgPoolOptions::new()
        .max_connections(5)
        .connect(&config.database_url)
        .await
        .expect("Failed to connect to the database");

    tracing::info!("Database connection established");

    // Run database migrations to ensure the schema is up-to-date
    tracing::info!("Running database migrations...");
    sqlx::migrate!("./migrations")
        .run(&db)
        .await
        .context("Failed to run database migrations")?;

    // Dummy password hash for authentication purposes
    let dummy_password_hash = security::hash_password_sync("DummyPassword1!")
        .expect("Failed to initialize password hashing");

    // Initialize the application state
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

    // Configure CORS for the application
    let allowed_origins = config.frontend_origins
        .iter()
        .map(|origin| {
            origin
                .parse::<HeaderValue>()
                .unwrap_or_else(|_| panic!("Invalid origin in FRONTEND_ORIGINS: {origin}"))
        })
        .collect::<Vec<_>>();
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

    // Build the application with routes and middleware
    let app = routes::router()
        .with_state(state)
        .layer(TraceLayer::new_for_http())
        .layer(cors);

    let address = format!("{}:{}", config.server_host, config.server_port);

    // Bind the TCP listener to the specified address
    let listener = tokio::net::TcpListener::bind(&address)
        .await
        .unwrap();

    tracing::info!("Server running on http://{address}");

    // Start the Axum server with the configured listener and application
    axum::serve(listener, app)
        .await
        .unwrap();

    Ok(())
}
