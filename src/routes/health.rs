use axum::{Json, Router, extract::State, http::StatusCode, routing::get};

use crate::{state::{self, AppState}, structs::HealthResponse};

async fn health() -> Json<HealthResponse> {
    Json(HealthResponse { status: "ok" })
}

async fn database_health(State(state): State<AppState>) -> Result<Json<HealthResponse>, StatusCode> {
    sqlx::query_scalar::<_, i32>("SELECT 1")
        .fetch_one(&state.db)
        .await
        .map(|_| Json(HealthResponse { status: "ok" }))
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/health", get(health))
        .route("/health/database", get(database_health))
}
