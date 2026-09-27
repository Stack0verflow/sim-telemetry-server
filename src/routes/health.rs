use axum::{Json, routing::get, Router};

use crate::structs::HealthResponse;

pub async fn health() -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "ok",
    })
}

pub fn router() -> Router {
    Router::new()
        .route("/health", get(health))
}