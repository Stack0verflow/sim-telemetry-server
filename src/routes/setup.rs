use axum::{
    Json, Router,
    extract::{Path, State},
    http::HeaderMap,
    routing::get,
};
use uuid::Uuid;

use crate::{
    auth::AuthServiceError, error::ApiError, models::setup::SetupWithValues,
    services::setup::SetupServiceError, state::AppState,
};

use super::auth::{service_error as auth_service_error, session_token};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/setups", get(get_all_setups))
        .route("/setups/public", get(get_all_public_setups))
        .route("/setups/user/{user_id}", get(get_all_setups_by_user))
        .route("/setups/{setup_id}", get(get_setup_by_id))
}

/**
 * Retrieves all setups and their values.
 *
 * # Arguments
 * * `state` - The application state containing the setup service.
 *
 * # Returns
 * A JSON response containing all setups with their associated values, or an `ApiError` if the query fails.
 */
async fn get_all_setups(
    State(state): State<AppState>,
) -> Result<Json<Vec<SetupWithValues>>, ApiError> {
    state.setup.get_all_setups()
        .await
        .map(Json)
        .map_err(service_error)
}

/**
 * Retrieves all public setups and their values.
 *
 * # Arguments
 * * `state` - The application state containing the setup service.
 *
 * # Returns
 * A JSON response containing all public setups with their associated values, or an `ApiError` if the query fails.
 */
async fn get_all_public_setups(
    State(state): State<AppState>,
) -> Result<Json<Vec<SetupWithValues>>, ApiError> {
    state.setup.get_all_public_setups()
        .await
        .map(Json)
        .map_err(service_error)
}

/**
 * Retrieves all setups belonging to a user and their values.
 *
 * # Arguments
 * * `state` - The application state containing the setup service.
 * * `headers` - The HTTP headers containing the optional session cookie.
 * * `user_id` - The ID of the user whose setups should be retrieved.
 *
 * # Returns
 * A JSON response containing the user's setups with their associated values, or an `ApiError` if the query fails.
 */
async fn get_all_setups_by_user(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(user_id): Path<String>,
) -> Result<Json<Vec<SetupWithValues>>, ApiError> {
    let user_id = Uuid::parse_str(&user_id)
        .map_err(|_| ApiError::validation("User ID must be a valid UUID", "userId"))?;

    let current_user_id = match session_token(&headers) {
        Some(session_token) => match state.auth.current_user(&session_token).await {
            Ok(user) => Some(user.id),
            Err(AuthServiceError::Unauthenticated) => None,
            Err(error) => return Err(auth_service_error(error)),
        },
        None => None,
    };

    state.setup.get_all_setups_by_user(user_id, current_user_id)
        .await
        .map(Json)
        .map_err(service_error)
}

/**
 * Retrieves a setup and its values by ID.
 *
 * # Arguments
 * * `state` - The application state containing the setup service.
 * * `headers` - The HTTP headers containing the optional session cookie.
 * * `setup_id` - The ID of the setup to retrieve.
 *
 * # Returns
 * A JSON response containing the setup and its associated values if found, or an `ApiError` if the query fails.
 */
async fn get_setup_by_id(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(setup_id): Path<String>,
) -> Result<Json<SetupWithValues>, ApiError> {
    let setup_id = Uuid::parse_str(&setup_id)
        .map_err(|_| ApiError::validation("Setup ID must be a valid UUID", "setupId"))?;

    let current_user_id = match session_token(&headers) {
        Some(session_token) => match state.auth.current_user(&session_token).await {
            Ok(user) => Some(user.id),
            Err(AuthServiceError::Unauthenticated) => None,
            Err(error) => return Err(auth_service_error(error)),
        },
        None => None,
    };

    state.setup.get_setup_by_id(setup_id, current_user_id)
        .await
        .map(Json)
        .map_err(service_error)
}

/**
 * Converts a `SetupServiceError` into an `ApiError`.
 *
 * # Arguments
 * * `error` - The `SetupServiceError` instance to be converted.
 *
 * # Returns
 * The corresponding `ApiError`.
 */
fn service_error(error: SetupServiceError) -> ApiError {
    match error {
        SetupServiceError::SetupNotFound => ApiError::setup_not_found(),
        SetupServiceError::UserNotFound => ApiError::user_not_found(),
        SetupServiceError::Internal => ApiError::internal(),
    }
}
