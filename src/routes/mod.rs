pub mod health;

use axum::Router;

pub fn router() -> Router {
    Router::new()
        .nest("/api", health::router())
}