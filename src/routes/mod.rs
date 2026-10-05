pub mod auth;
pub mod common_data;
pub mod health;
pub mod setup;

use axum::Router;

use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .nest("/api/auth", auth::router())
        .nest(
        "/api",
        health::router()
            .merge(common_data::router())
            .merge(setup::router()),
        )
}
