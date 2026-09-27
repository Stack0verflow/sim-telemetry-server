mod config;
mod routes;
mod state;
mod structs;

use anyhow::Result;
use axum::{
    http::{HeaderValue, Method},
};
use sqlx::postgres::PgPoolOptions;
use tower_http::{
    cors::{Any, CorsLayer},
    trace::TraceLayer
};
use tracing_subscriber::EnvFilter;

use state::AppState;
use structs::Config;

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

    let state = AppState { db };

    // Configure CORS for the application
    let cors = CorsLayer::new()
        .allow_origin(
            config.frontend_origin
                .parse::<HeaderValue>()
                .unwrap()
        )
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::PATCH,
            Method::DELETE
        ])
        .allow_headers(Any);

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
