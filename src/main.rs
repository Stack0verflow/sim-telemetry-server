mod config;
mod routes;
mod state;
mod structs;

use anyhow::Result;
use sqlx::postgres::PgPoolOptions;
use state::AppState;
use structs::Config;

#[tokio::main]
async fn main() -> Result<()> {
    dotenvy::dotenv().ok();

    let config = Config::from_env();

    let db = PgPoolOptions::new()
        .max_connections(5)
        .connect(&config.database_url)
        .await
        .expect("Failed to connect to the database");

    let state = AppState { db };

    let app = routes::router()
        .with_state(state);

    let address = format!("{}:{}", config.server_host, config.server_port);

    let listener = tokio::net::TcpListener::bind(&address)
        .await
        .unwrap();

    println!("Server running on http://{address}");

    axum::serve(listener, app)
        .await
        .unwrap();

    Ok(())
}
