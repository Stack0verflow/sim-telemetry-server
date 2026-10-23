use axum::{
    Json, Router,
    extract::{Query, State, rejection::QueryRejection},
    routing::get,
};

use crate::{
    error::ApiError,
    models::leaderboard::{LeaderboardOptionsResponse, LeaderboardRequest, LeaderboardResponse},
    services::leaderboard::LeaderboardServiceError,
    state::AppState,
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/leaderboards/options", get(get_options))
        .route("/leaderboards", get(get_leaderboard))
}

/**
 * Retrieves the available leaderboard category options.
 *
 * # Arguments
 * * `state` - The application state containing the leaderboard service.
 *
 * # Returns
 * A JSON response containing the available leaderboard categories.
 */
async fn get_options(
    State(state): State<AppState>,
) -> Result<Json<LeaderboardOptionsResponse>, ApiError> {
    state.leaderboard.get_options()
        .await
        .map(Json)
        .map_err(service_error)
}

/**
 * Retrieves the leaderboard based on the provided query.
 *
 * # Arguments
 * * `state` - The application state containing the leaderboard service.
 * * `query` - The leaderboard request containing filter criteria.
 *
 * # Returns
 * A JSON response containing the leaderboard entries.
 */
async fn get_leaderboard(
    State(state): State<AppState>,
    query: Result<Query<LeaderboardRequest>, QueryRejection>,
) -> Result<Json<LeaderboardResponse>, ApiError> {
    let Query(query) = query.map_err(|rejection| {
        ApiError::validation(
            format!("Invalid leaderboard query: {}", rejection.body_text()),
            "query",
        )
    })?;

    state.leaderboard.get_leaderboard(query)
        .await
        .map(Json)
        .map_err(service_error)
}

/**
 * Converts a `LeaderboardServiceError` into an `ApiError`.
 *
 * # Arguments
 * * `error` - The `LeaderboardServiceError` instance to be converted.
 *
 * # Returns
 * The corresponding `ApiError`.
 */
fn service_error(error: LeaderboardServiceError) -> ApiError {
    match error {
        LeaderboardServiceError::Validation { message, field } => {
            ApiError::validation(message, field)
        }
        LeaderboardServiceError::Internal => ApiError::internal(),
    }
}

#[cfg(test)]
mod tests;
