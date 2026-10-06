use axum::{
    Json, Router,
    extract::{Path, State, rejection::JsonRejection},
    http::HeaderMap,
    routing::{get, patch, post},
};
use uuid::Uuid;

use crate::{
    auth::{AuthService, AuthServiceError}, error::ApiError, models::setup::{SetupDeleteResponse, SetupManifest, SetupSyncResponse, SetupUpsertRequest, SetupVisibilityRequest, SetupVisibilityResponse, SetupWithValues}, services::setup::SetupServiceError, state::AppState,
};

use super::auth::{service_error as auth_service_error, session_token};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/setups", get(get_all_setups))
        .route("/setups/public", get(get_all_public_setups))
        .route("/setups/user/{user_id}", get(get_all_setups_by_user))
        .route("/setups/me", get(get_own_setups).delete(delete_own_setups))
        .route("/setups/me/manifest", get(get_own_setup_manifests))
        .route(
            "/setups/{setup_id}",
            get(get_setup_by_id).delete(delete_single_setup),
        )
        .route("/setups/sync", post(sync_own_setups))
        .route("/setups/upsert", post(upsert_setup))
        .route(
            "/setups/{setup_id}/visibility",
            patch(update_setup_visibility),
        )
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
    headers: HeaderMap,
) -> Result<Json<Vec<SetupWithValues>>, ApiError> {
    require_admin(&state, &headers)?;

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
 * Retrieves all setups and their values belonging to a given user.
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
 * Retrieves all setups and their values belonging to the currently authenticated user.
 *
 * # Arguments
 * * `state` - The application state containing the setup service.
 * * `headers` - The HTTP headers containing the optional session cookie.
 *
 * # Returns
 * A JSON response containing the user's setups with their associated values, or an `ApiError`
 * if the query fails or the user is unauthenticated.
 */
async fn get_own_setups(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<SetupWithValues>>, ApiError> {
    let current_user_id = match session_token(&headers) {
        Some(session_token) => match state.auth.current_user(&session_token).await {
            Ok(user) => Some(user.id),
            Err(AuthServiceError::Unauthenticated) => None,
            Err(error) => return Err(auth_service_error(error)),
        },
        None => None,
    };

    match current_user_id {
        Some(user_id) => state.setup.get_all_setups_by_user(user_id, Some(user_id))
            .await
            .map(Json)
            .map_err(service_error),
        None => Err(ApiError::unauthenticated()),
    }
}

/**
 * Retrieves all setup manifests belonging to the currently authenticated user. This is used for synchronizing the user's setups
 * with the client.
 *
 * # Arguments
 * * `state` - The application state containing the setup service.
 * * `headers` - The HTTP headers containing the optional session cookie.
 *
 * # Returns
 * A JSON response containing the user's setup manifests, or an `ApiError` if the query fails or the user is unauthenticated.
 */
async fn get_own_setup_manifests(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<SetupManifest>>, ApiError> {
    let current_user_id = match session_token(&headers) {
        Some(session_token) => match state.auth.current_user(&session_token).await {
            Ok(user) => Some(user.id),
            Err(AuthServiceError::Unauthenticated) => None,
            Err(error) => return Err(auth_service_error(error)),
        },
        None => None,
    };

    match current_user_id {
        Some(user_id) => state.setup.get_setup_manifests_by_user(user_id)
            .await
            .map(Json)
            .map_err(service_error),
        None => Err(ApiError::unauthenticated()),
    }
}

/**
 * Synchronizes the user's setups with the server. This supports a bulk update of setups and their associated values.
 *
 * # Arguments
 * * `state` - The application state containing the setup service.
 * * `headers` - The HTTP headers containing the optional session cookie.
 * * `payload` - A JSON payload containing the setups and values to be synchronized.
 *
 * # Returns
 * A JSON response containing the synchronization results, or an `ApiError` if the query fails or the user is unauthenticated.
 */
async fn sync_own_setups(
    State(state): State<AppState>,
    headers: HeaderMap,
    payload: Result<Json<Vec<SetupUpsertRequest>>, JsonRejection>,
) -> Result<Json<SetupSyncResponse>, ApiError> {
    // validate the origin of the request
    AuthService::validate_origin(&state, &headers)?;

    let Json(request) = payload.map_err(invalid_json)?;

    let current_user_id = match session_token(&headers) {
        Some(session_token) => match state.auth.current_user(&session_token).await {
            Ok(user) => Some(user.id),
            Err(AuthServiceError::Unauthenticated) => None,
            Err(error) => return Err(auth_service_error(error)),
        },
        None => None,
    };

    match current_user_id {
        Some(user_id) => state.setup.sync_setups(request, user_id)
            .await
            .map(Json)
            .map_err(service_error),
        None => Err(ApiError::unauthenticated()),
    }
}

/**
 * Upserts a setup along with its associated values for the authenticated user.
 *
 * # Arguments
 * * `state` - The application state containing the setup service.
 * * `headers` - The HTTP headers containing the optional session cookie.
 * * `payload` - A JSON payload containing the setup and its values to be inserted.
 *
 * # Returns
 * A JSON response containing the newly upserted setup and its associated values, or an `ApiError` if
 * the upsert fails or the user is unauthenticated.
 */
async fn upsert_setup(
    State(state): State<AppState>,
    headers: HeaderMap,
    payload: Result<Json<SetupUpsertRequest>, JsonRejection>,
) -> Result<Json<SetupSyncResponse>, ApiError> {
    // validate the origin of the request
    AuthService::validate_origin(&state, &headers)?;

    let Json(request) = payload.map_err(invalid_json)?;

    let current_user_id = match session_token(&headers) {
        Some(session_token) => match state.auth.current_user(&session_token).await {
            Ok(user) => Some(user.id),
            Err(AuthServiceError::Unauthenticated) => None,
            Err(error) => return Err(auth_service_error(error)),
        },
        None => None,
    };

    match current_user_id {
        Some(user_id) => state.setup.upsert_setup(request, user_id)
            .await
            .map(Json)
            .map_err(service_error),
        None => Err(ApiError::unauthenticated()),
    }
}

/**
 * Toggles the visibility of a setup owned by the currently authenticated user.
 *
 * # Arguments
 * * `state` - The application state containing the setup and authentication services.
 * * `headers` - The HTTP headers containing the session cookie.
 * * `setup_id` - The ID of the setup whose visibility should be toggled.
 *
 * # Returns
 * A JSON response containing the resulting visibility and update timestamp, or an `ApiError` if
 * the user is unauthenticated, the setup is invalid or unavailable, or the query fails.
 */
async fn update_setup_visibility(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(setup_id): Path<String>,
    payload: Result<Json<SetupVisibilityRequest>, JsonRejection>,
) -> Result<Json<SetupVisibilityResponse>, ApiError> {
    // validate the origin of the request
    AuthService::validate_origin(&state, &headers)?;

    let setup_id = Uuid::parse_str(&setup_id)
        .map_err(|_| ApiError::validation("Setup ID must be a valid UUID", "setupId"))?;

    let Json(request) = payload.map_err(invalid_json)?;

    let current_user_id = match session_token(&headers) {
        Some(session_token) => match state.auth.current_user(&session_token).await {
            Ok(user) => Some(user.id),
            Err(AuthServiceError::Unauthenticated) => None,
            Err(error) => return Err(auth_service_error(error)),
        },
        None => None,
    };

    match current_user_id {
        Some(user_id) => state.setup.toggle_setup_visibility(setup_id, user_id, request.is_public)
            .await
            .map(Json)
            .map_err(service_error),
        None => Err(ApiError::unauthenticated()),
    }
}

/**
 * Deletes all setups owned by the currently authenticated user.
 *
 * # Arguments
 * * `state` - The application state containing the setup and authentication services.
 * * `headers` - The HTTP headers containing the session cookie.
 *
 * # Returns
 * A JSON response containing the results of the deletion, or an `ApiError` if the user is unauthenticated or the query fails.
 */
async fn delete_own_setups(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<SetupDeleteResponse>, ApiError> {
    // validate the origin of the request
    AuthService::validate_origin(&state, &headers)?;

    let current_user_id = match session_token(&headers) {
        Some(session_token) => match state.auth.current_user(&session_token).await {
            Ok(user) => Some(user.id),
            Err(AuthServiceError::Unauthenticated) => None,
            Err(error) => return Err(auth_service_error(error)),
        },
        None => None,
    };

    match current_user_id {
        Some(user_id) => state.setup.delete_own_setups(user_id)
            .await
            .map(Json)
            .map_err(service_error),
        None => Err(ApiError::unauthenticated()),
    }
}

/**
 * Deletes a single setup owned by the currently authenticated user.
 *
 * # Arguments
 * * `state` - The application state containing the setup and authentication services.
 * * `headers` - The HTTP headers containing the session cookie.
 * * `setup_id` - The ID of the setup to delete.
 *
 * # Returns
 * A JSON response containing the result of the deletion, or an `ApiError` if the user is unauthenticated or the query fails.
 */
async fn delete_single_setup(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(setup_id): Path<String>,
) -> Result<Json<SetupDeleteResponse>, ApiError> {
    // validate the origin of the request
    AuthService::validate_origin(&state, &headers)?;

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

    match current_user_id {
        Some(user_id) => state.setup.delete_single_setup(setup_id, user_id)
            .await
            .map(Json)
            .map_err(service_error),
        None => Err(ApiError::unauthenticated()),
    }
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
 * Checks if the current user has administrative privileges.
 * 
 * # NOTE
 * This function currently always returns an `ApiError::unauthenticated()` and does not perform actual administrative checks,
 * it is only preserved for later use.
 *
 * # Arguments
 * * `state` - The application state containing the authentication service and configuration.
 * * `headers` - The HTTP headers of the incoming request.
 *
 * # Returns
 * A `Result` indicating whether the current user is an administrator, or an `ApiError` if the user is not authenticated
 * or lacks administrative privileges.
 */
fn require_admin(
    _state: &AppState,
    _headers: &HeaderMap,
) -> Result<(), ApiError> {
    Err(ApiError::unauthenticated())
}

/**
 * Converts a `JsonRejection` into an `ApiError`.
 *
 * # Arguments
 * * `rejection` - The `JsonRejection` instance to be converted into an `ApiError`.
 *
 * # Returns
 * An `ApiError` representing the invalid JSON error.
 */
fn invalid_json(rejection: JsonRejection) -> ApiError {
    ApiError::invalid_json(rejection.body_text())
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
