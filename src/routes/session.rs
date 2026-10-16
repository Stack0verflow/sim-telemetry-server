use axum::{
    Json, Router,
    extract::{Path, State, rejection::JsonRejection},
    http::HeaderMap,
    routing::{get, patch, post},
};
use uuid::Uuid;

use crate::{
    auth::{AuthService, AuthServiceError},
    error::ApiError,
    models::session::{
        SessionDeleteResponse, SessionManifest, SessionSyncResponse, SessionUpsertRequest,
        SessionVisibilityRequest, SessionVisibilityResponse, SessionWithLaps,
    },
    services::session::SessionServiceError,
    state::AppState,
};

use super::auth::{service_error as auth_service_error, session_token};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/sessions", get(get_all_sessions))
        .route("/sessions/public", get(get_all_public_sessions))
        .route("/sessions/user/{user_id}", get(get_all_sessions_by_user))
        .route(
            "/sessions/me",
            get(get_own_sessions).delete(delete_own_sessions),
        )
        .route("/sessions/me/manifest", get(get_own_session_manifests))
        .route("/sessions/sync", post(sync_own_sessions))
        .route("/sessions/upsert", post(upsert_session))
        .route(
            "/sessions/{session_id}/visibility",
            patch(update_session_visibility),
        )
        .route(
            "/sessions/{session_id}",
            get(get_session_by_id).delete(delete_single_session),
        )
}

/**
 * Retrieves all sessions and their associated laps.
 *
 * # Arguments
 * * `state` - The application state containing the session service.
 * * `headers` - The HTTP headers containing the optional session cookie.
 *
 * # Returns
 * A JSON vector of all sessions with their associated laps, or an `ApiError` if an error occurs.
 */
async fn get_all_sessions(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<SessionWithLaps>>, ApiError> {
    require_admin(&state, &headers)?;

    state.session.get_all_sessions()
        .await
        .map(Json)
        .map_err(service_error)
}

/**
 * Retrieves all public sessions and their associated laps.
 *
 * # Arguments
 * * `state` - The application state containing the session service.
 *
 * # Returns
 * A JSON vector of all public sessions with their associated laps, or an `ApiError` if an error occurs.
 */
async fn get_all_public_sessions(
    State(state): State<AppState>,
) -> Result<Json<Vec<SessionWithLaps>>, ApiError> {
    state.session.get_all_public_sessions()
        .await
        .map(Json)
        .map_err(service_error)
}

/**
 * Retrieves all sessions and their associated laps belonging to a given user.
 *
 * # Arguments
 * * `state` - The application state containing the session service.
 * * `headers` - The HTTP headers containing the optional session cookie.
 * * `user_id` - The ID of the user whose sessions should be retrieved.
 *
 * # Returns
 * A JSON vector of the user's sessions with their associated laps, or an `ApiError` if an error occurs.
 */
async fn get_all_sessions_by_user(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(user_id): Path<String>,
) -> Result<Json<Vec<SessionWithLaps>>, ApiError> {
    let user_id = Uuid::parse_str(&user_id)
        .map_err(|_| ApiError::validation("User ID must be a valid UUID", "userId"))?;

    let current_user_id = optional_current_user_id(&state, &headers)
        .await?;

    state
        .session
        .get_all_sessions_by_user(user_id, current_user_id)
        .await
        .map(Json)
        .map_err(service_error)
}

/**
 * Retrieves all sessions belonging to the authenticated user.
 *
 * # Arguments
 * * `state` - The application state containing the session service.
 * * `headers` - The HTTP headers containing the session cookie.
 *
 * # Returns
 * A JSON vector of the authenticated user's sessions with their associated laps,
 * or an `ApiError` if an error occurs.
 */
async fn get_own_sessions(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<SessionWithLaps>>, ApiError> {
    let user_id = authenticated_user_id(&state, &headers)
        .await?;

    state.session.get_all_sessions_by_user(user_id, Some(user_id))
        .await
        .map(Json)
        .map_err(service_error)
}

/**
 * Retrieves all session manifests belonging to the currently authenticated user.
 * This is used for synchronizing the user's sessions with the client.
 *
 * # Arguments
 * * `state` - The application state containing the session service.
 * * `headers` - The HTTP headers containing the session cookie.
 *
 * # Returns
 * A JSON vector of the authenticated user's session manifests, or an `ApiError` if an error occurs.
 */
async fn get_own_session_manifests(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<SessionManifest>>, ApiError> {
    let user_id = authenticated_user_id(&state, &headers)
        .await?;

    state.session.get_session_manifests_by_user(user_id)
        .await
        .map(Json)
        .map_err(service_error)
}

/**
 * Retrieves a session and its associated laps by ID.
 *
 * # Arguments
 * * `state` - The application state containing the session service.
 * * `headers` - The HTTP headers containing the session cookie.
 * * `session_id` - The ID of the session to retrieve.
 *
 * # Returns
 * A JSON object containing the session and its associated laps if found,
 * or an `ApiError` if an error occurs.
 */
async fn get_session_by_id(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(session_id): Path<String>,
) -> Result<Json<SessionWithLaps>, ApiError> {
    let session_id = parse_session_id(&session_id)?;
    let current_user_id = optional_current_user_id(&state, &headers)
        .await?;

    state.session.get_session_by_id(session_id, current_user_id)
        .await
        .map(Json)
        .map_err(service_error)
}

/**
 * Synchronizes the user's sessions with the server. This supports a bulk update of sessions and their associated laps.
 *
 * # Arguments
 * * `state` - The application state containing the session service.
 * * `headers` - The HTTP headers containing the optional session cookie.
 * * `payload` - A JSON payload containing the sessions and their associated laps to be synchronized.
 *
 * # Returns
 * A JSON response containing the synchronization results, or an `ApiError` if an error occurs.
 */
async fn sync_own_sessions(
    State(state): State<AppState>,
    headers: HeaderMap,
    payload: Result<Json<Vec<SessionUpsertRequest>>, JsonRejection>,
) -> Result<Json<SessionSyncResponse>, ApiError> {
    // validate the origin of the request
    AuthService::validate_origin(&state, &headers)?;

    let Json(requests) = payload.map_err(invalid_json)?;
    let user_id = authenticated_user_id(&state, &headers)
        .await?;

    state.session.sync_sessions(requests, user_id)
        .await
        .map(Json)
        .map_err(service_error)
}

/**
 * Upserts a session along with its associated laps for the authenticated user.
 *
 * # Arguments
 * * `state` - The application state containing the session service.
 * * `headers` - The HTTP headers containing the optional session cookie.
 * * `payload` - A JSON payload containing the session and its associated laps to be inserted.
 *
 * # Returns
 * A JSON response containing the newly upserted session and its associated laps,
 * or an `ApiError` if an error occurs.
 */
async fn upsert_session(
    State(state): State<AppState>,
    headers: HeaderMap,
    payload: Result<Json<SessionUpsertRequest>, JsonRejection>,
) -> Result<Json<SessionSyncResponse>, ApiError> {
    // validate the origin of the request
    AuthService::validate_origin(&state, &headers)?;

    let Json(request) = payload.map_err(invalid_json)?;
    let user_id = authenticated_user_id(&state, &headers)
        .await?;

    state.session.upsert_session(request, user_id)
        .await
        .map(Json)
        .map_err(service_error)
}

/**
 * Updates the visibility of a session owned by the currently authenticated user.
 *
 * # Arguments
 * * `state` - The application state containing the session and authentication services.
 * * `headers` - The HTTP headers containing the session cookie.
 * * `session_id` - The ID of the session whose visibility should be toggled.
 *
 * # Returns
 * A JSON response containing the resulting visibility, or an `ApiError` if an error occurs.
 */
async fn update_session_visibility(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(session_id): Path<String>,
    payload: Result<Json<SessionVisibilityRequest>, JsonRejection>,
) -> Result<Json<SessionVisibilityResponse>, ApiError> {
    // validate the origin of the request
    AuthService::validate_origin(&state, &headers)?;

    let session_id = parse_session_id(&session_id)?;
    let Json(request) = payload.map_err(invalid_json)?;
    let user_id = authenticated_user_id(&state, &headers)
        .await?;

    state.session.update_session_visibility(session_id, user_id, request.is_public)
        .await
        .map(Json)
        .map_err(service_error)
}

/**
 * Deletes all sessions owned by the currently authenticated user.
 *
 * # Arguments
 * * `state` - The application state containing the session and authentication services.
 * * `headers` - The HTTP headers containing the session cookie.
 *
 * # Returns
 * A JSON response containing the results of the deletion, or an `ApiError` if an error occurs.
 */
async fn delete_own_sessions(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<SessionDeleteResponse>, ApiError> {
    // validate the origin of the request
    AuthService::validate_origin(&state, &headers)?;

    let user_id = authenticated_user_id(&state, &headers)
        .await?;

    state.session.delete_own_sessions(user_id)
        .await
        .map(Json)
        .map_err(service_error)
}

/**
 * Deletes a single session owned by the currently authenticated user.
 *
 * # Arguments
 * * `state` - The application state containing the session and authentication services.
 * * `headers` - The HTTP headers containing the session cookie.
 * * `session_id` - The ID of the session to delete.
 *
 * # Returns
 * A JSON response containing the result of the deletion, or an `ApiError` if an error occurs.
 */
async fn delete_single_session(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(session_id): Path<String>,
) -> Result<Json<SessionDeleteResponse>, ApiError> {
    // validate the origin of the request
    AuthService::validate_origin(&state, &headers)?;

    let session_id = parse_session_id(&session_id)?;
    let user_id = authenticated_user_id(&state, &headers)
        .await?;

    state.session.delete_single_session(session_id, user_id)
        .await
        .map(Json)
        .map_err(service_error)
}

/**
 * Returns the authenticated user's ID, or `None` when the cookie is missing or invalid.
 *
 * # Arguments
 * * `state` - The application state containing the session service.
 * * `headers` - The HTTP headers containing the optional session cookie.
 *
 * # Returns
 * The authenticated user's ID, or `None` if the session cookie is missing or invalid,
 * or an `ApiError` if an error occurs.
 */
async fn optional_current_user_id(
    state: &AppState,
    headers: &HeaderMap,
) -> Result<Option<Uuid>, ApiError> {
    let Some(session_token) = session_token(headers) else {
        return Ok(None);
    };

    match state.auth.current_user(&session_token).await {
        Ok(user) => Ok(Some(user.id)),
        Err(AuthServiceError::Unauthenticated) => Ok(None),
        Err(error) => Err(auth_service_error(error)),
    }
}

/**
 * Returns the authenticated user's ID, if exist.
 *
 * # Arguments
 * * `state` - The application state containing the session service.
 * * `headers` - The HTTP headers containing the optional session cookie.
 *
 * # Returns
 * The authenticated user's ID, or an `ApiError` if the user is unauthenticated.
 */
async fn authenticated_user_id(state: &AppState, headers: &HeaderMap) -> Result<Uuid, ApiError> {
    optional_current_user_id(state, headers)
        .await?
        .ok_or_else(ApiError::unauthenticated)
}

/**
 * Parses a session ID from a request path.
 *
 * # Arguments
 * * `session_id` - The session ID string extracted from the request path.
 *
 * # Returns
 * The parsed session ID as a `Uuid`, or an `ApiError` if the ID is invalid.
 */
fn parse_session_id(session_id: &str) -> Result<Uuid, ApiError> {
    Uuid::parse_str(session_id)
        .map_err(|_| ApiError::validation("Session ID must be a valid UUID", "sessionId"))
}

/**
 * Checks if the current user has administrative privileges.
 * 
 * # NOTE
 * This function currently always returns an `ApiError::unauthenticated()`
 * and does not perform actual administrative checks,
 * it is only preserved for later use.
 * 
 * # Arguments
 * * `_state` - The application state containing the authentication service.
 * * `_headers` - The HTTP headers containing the optional session cookie.
 *
 * # Returns
 * A `Result` indicating whether the current user is an administrator,
 * or an `ApiError` if the user is not authenticated or lacks administrative privileges.
 */
fn require_admin(_state: &AppState, _headers: &HeaderMap) -> Result<(), ApiError> {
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
 * Converts a `SessionServiceError` into an `ApiError`.
 *
 * # Arguments
 * * `error` - The `SessionServiceError` instance to be converted.
 *
 * # Returns
 * The corresponding `ApiError`.
 */
fn service_error(error: SessionServiceError) -> ApiError {
    match error {
        SessionServiceError::UserNotFound => ApiError::user_not_found(),
        SessionServiceError::SessionNotFound => ApiError::session_not_found(),
        SessionServiceError::DuplicateSessionId => {
            ApiError::validation("Session IDs must be unique within the request", "id")
        }
        SessionServiceError::DuplicateLapId => {
            ApiError::validation("Lap IDs must be unique within the request", "laps")
        }
        SessionServiceError::LapAssignedToAnotherSession => {
            ApiError::validation("Lap ID is already assigned to another session", "laps")
        }
        SessionServiceError::InvalidReferenceLap => ApiError::validation(
            "Reference lap must be included in the session's submitted laps",
            "referenceLapId",
        ),
        SessionServiceError::InvalidSupportingLapId => ApiError::validation(
            "Supporting lap IDs must be valid UUIDs",
            "supporting_lap_ids",
        ),
        SessionServiceError::SupportingLapNotOwned => ApiError::validation(
            "Supporting laps must belong to the authenticated user",
            "supporting_lap_ids",
        ),
        SessionServiceError::IncompatibleSupportingLap => ApiError::validation(
            "Supporting laps must match the session's game, layout and car",
            "supporting_lap_ids",
        ),
        SessionServiceError::InvalidGameReference => {
            ApiError::validation("Referenced game does not exist", "gameId")
        }
        SessionServiceError::InvalidLayoutReference => {
            ApiError::validation("Referenced track layout does not exist", "layoutId")
        }
        SessionServiceError::InvalidCarReference => {
            ApiError::validation("Referenced car does not exist", "carId")
        }
        SessionServiceError::Internal => ApiError::internal(),
    }
}

#[cfg(test)]
mod tests;
