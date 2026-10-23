use axum::{
    Json, Router,
    extract::{Path, State, rejection::JsonRejection},
    http::HeaderMap,
    routing::{get, patch, post, put},
};
use uuid::Uuid;

use crate::{
    auth::{AuthService, AuthServiceError},
    error::ApiError,
    models::setup::{SetupDeleteResponse, SetupFavoriteResponse, SetupManifest, SetupSyncResponse, SetupUpsertRequest, SetupVisibilityRequest, SetupVisibilityResponse, SetupWithValues},
    services::setup::SetupServiceError, state::AppState,
};

use super::auth::{service_error as auth_service_error, session_token};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/setups", get(get_all_setups))
        .route("/setups/public", get(get_all_public_setups))
        .route("/setups/user/{user_id}", get(get_all_setups_by_user))
        .route("/setups/me", get(get_own_setups).delete(delete_own_setups))
        .route("/setups/me/favorites", get(get_own_favorite_setups))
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
        .route(
            "/setups/{setup_id}/favorite",
            put(favorite_setup).delete(unfavorite_setup),
        )
}

/**
 * Retrieves all setups and their values.
 *
 * # Arguments
 * * `state` - The application state containing the setup service.
 * * `headers` - The HTTP headers containing the optional session cookie.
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
 * Retrieves the setups favorited by the currently authenticated user.
 *
 * # Arguments
 * * `state` - The application state containing the setup service.
 * * `headers` - The HTTP headers containing the optional session cookie.
 *
 * # Returns
 * A JSON response containing the user's favorited setups with their associated values, or an `ApiError`
 * if the query fails or the user is unauthenticated.
 */
async fn get_own_favorite_setups(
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
        Some(user_id) => state.setup.get_all_favorite_setups_by_user(user_id)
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
 * Makes the given setup a favorite for the currently authenticated user.
 *
 * # Arguments
 * * `state` - The application state containing the setup and authentication services.
 * * `headers` - The HTTP headers containing the session cookie.
 * * `setup_id` - The ID of the setup to be favorited.
 *
 * # Returns
 * A JSON response containing the favorite status and update timestamp, or an `ApiError` if
 * the user is unauthenticated, the setup is invalid or unavailable, or the query fails.
 */
async fn favorite_setup(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(setup_id): Path<String>,
) -> Result<Json<SetupFavoriteResponse>, ApiError> {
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
        Some(user_id) => state.setup.favorite_setup(setup_id, user_id)
            .await
            .map(Json)
            .map_err(service_error),
        None => Err(ApiError::unauthenticated()),
    }
}

/**
 * Removes a setup from the currently authenticated user's favorites.
 *
 * # Arguments
 * * `state` - The application state containing the setup and authentication services.
 * * `headers` - The HTTP headers containing the session cookie.
 * * `setup_id` - The ID of the setup to be unfavorited.
 *
 * # Returns
 * A JSON response containing the favorite status and update timestamp, or an `ApiError` if
 * the user is unauthenticated, the setup is invalid or unavailable, or the query fails.
 */
async fn unfavorite_setup(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(setup_id): Path<String>,
) -> Result<Json<SetupFavoriteResponse>, ApiError> {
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
        Some(user_id) => state.setup.unfavorite_setup(setup_id, user_id)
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
        SetupServiceError::SetupFavoriteNotFound => ApiError::setup_favorite_not_found(),
        SetupServiceError::UserNotFound => ApiError::user_not_found(),
        SetupServiceError::Internal => ApiError::internal(),
    }
}

#[cfg(test)]
mod tests {
    use axum::{
        Router,
        body::{Body, to_bytes},
        http::{Method, Request, StatusCode, header},
        response::Response,
    };
    use serde_json::Value;
    use sqlx::PgPool;
    use tower::ServiceExt;
    use uuid::Uuid;

    use crate::{
        auth::AuthService,
        security,
        services::{
            common_data::CommonDataService, leaderboard::LeaderboardService,
            session::SessionService, setup::SetupService,
        },
        state::AppState,
        structs::AuthCookieSameSite,
    };

    use super::router;

    const FRONTEND_ORIGIN: &str = "http://frontend.test";
    const GAME_ID: &str = "333a5bc5-6cd8-409d-bff3-2e6dc696bddf";
    const TRACK_ID: &str = "ae1a0c44-2df2-4335-8cba-541fa1873ddc";

    #[sqlx::test]
    async fn favorite_workflow_is_idempotent_and_returns_setup_values(
        pool: PgPool,
    ) -> sqlx::Result<()> {
        let owner_id = create_user(&pool, "owner").await?;
        let viewer_id = create_user(&pool, "viewer").await?;
        let viewer_token = create_session(&pool, viewer_id, "viewer-session").await?;
        let setup_id = create_setup(&pool, owner_id, true).await?;
        create_setup_value(&pool, setup_id).await?;
        let app = test_app(pool.clone());

        let first_response = app
            .clone()
            .oneshot(request(
                Method::PUT,
                &format!("/setups/{setup_id}/favorite"),
                Some(&viewer_token),
                true,
            ))
            .await
            .expect("favorite request should complete");
        assert_eq!(first_response.status(), StatusCode::OK);

        let first_body = response_json(first_response).await;
        assert_eq!(first_body["id"], setup_id.to_string());
        assert_eq!(first_body["isFavorite"], true);
        assert!(first_body["createdAt"].is_string());
        let created_at = first_body["createdAt"].clone();

        let repeated_response = app
            .clone()
            .oneshot(request(
                Method::PUT,
                &format!("/setups/{setup_id}/favorite"),
                Some(&viewer_token),
                true,
            ))
            .await
            .expect("repeated favorite request should complete");
        assert_eq!(repeated_response.status(), StatusCode::OK);

        let repeated_body = response_json(repeated_response).await;
        assert_eq!(repeated_body["id"], setup_id.to_string());
        assert_eq!(repeated_body["isFavorite"], true);
        assert_eq!(repeated_body["createdAt"], created_at);

        let favorite_count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM setup_favorites WHERE user_id = $1 AND setup_id = $2",
        )
            .bind(viewer_id)
            .bind(setup_id)
            .fetch_one(&pool)
            .await?;
        assert_eq!(favorite_count, 1);

        let list_response = app
            .clone()
            .oneshot(request(
                Method::GET,
                "/setups/me/favorites",
                Some(&viewer_token),
                false,
            ))
            .await
            .expect("favorite list request should complete");
        assert_eq!(list_response.status(), StatusCode::OK);

        let list_body = response_json(list_response).await;
        let favorites = list_body
            .as_array()
            .expect("favorite list response should be an array");
        assert_eq!(favorites.len(), 1);
        assert_eq!(favorites[0]["id"], setup_id.to_string());
        assert_eq!(favorites[0]["username"], "owner");
        assert_eq!(favorites[0]["values"][0]["category"], "Tyres");
        assert_eq!(favorites[0]["values"][0]["key"], "Pressure");
        assert_eq!(favorites[0]["values"][0]["value"], 27.5);

        let delete_response = app
            .clone()
            .oneshot(request(
                Method::DELETE,
                &format!("/setups/{setup_id}/favorite"),
                Some(&viewer_token),
                true,
            ))
            .await
            .expect("unfavorite request should complete");
        assert_eq!(delete_response.status(), StatusCode::OK);

        let delete_body = response_json(delete_response).await;
        assert_eq!(delete_body["id"], setup_id.to_string());
        assert_eq!(delete_body["isFavorite"], false);
        assert_eq!(delete_body["createdAt"], created_at);

        let repeated_delete_response = app
            .oneshot(request(
                Method::DELETE,
                &format!("/setups/{setup_id}/favorite"),
                Some(&viewer_token),
                true,
            ))
            .await
            .expect("repeated unfavorite request should complete");
        assert_eq!(repeated_delete_response.status(), StatusCode::NOT_FOUND);

        let repeated_delete_body = response_json(repeated_delete_response).await;
        assert_eq!(
            repeated_delete_body["error"]["code"],
            "SETUP_FAVORITE_NOT_FOUND"
        );

        Ok(())
    }

    #[sqlx::test]
    async fn favorite_workflow_enforces_visibility_and_allows_hidden_favorite_removal(
        pool: PgPool,
    ) -> sqlx::Result<()> {
        let owner_id = create_user(&pool, "private-owner").await?;
        let viewer_id = create_user(&pool, "private-viewer").await?;
        let owner_token = create_session(&pool, owner_id, "private-owner-session").await?;
        let viewer_token = create_session(&pool, viewer_id, "private-viewer-session").await?;
        let setup_id = create_setup(&pool, owner_id, false).await?;
        let app = test_app(pool.clone());

        let owner_response = app
            .clone()
            .oneshot(request(
                Method::PUT,
                &format!("/setups/{setup_id}/favorite"),
                Some(&owner_token),
                true,
            ))
            .await
            .expect("owner favorite request should complete");
        assert_eq!(owner_response.status(), StatusCode::OK);

        let private_response = app
            .clone()
            .oneshot(request(
                Method::PUT,
                &format!("/setups/{setup_id}/favorite"),
                Some(&viewer_token),
                true,
            ))
            .await
            .expect("private favorite request should complete");
        assert_eq!(private_response.status(), StatusCode::NOT_FOUND);

        let private_body = response_json(private_response).await;
        assert_eq!(private_body["error"]["code"], "SETUP_NOT_FOUND");

        sqlx::query("UPDATE setups SET is_public = TRUE WHERE id = $1")
            .bind(setup_id)
            .execute(&pool)
            .await?;

        let public_response = app
            .clone()
            .oneshot(request(
                Method::PUT,
                &format!("/setups/{setup_id}/favorite"),
                Some(&viewer_token),
                true,
            ))
            .await
            .expect("public favorite request should complete");
        assert_eq!(public_response.status(), StatusCode::OK);

        sqlx::query("UPDATE setups SET is_public = FALSE WHERE id = $1")
            .bind(setup_id)
            .execute(&pool)
            .await?;

        let viewer_list_response = app
            .clone()
            .oneshot(request(
                Method::GET,
                "/setups/me/favorites",
                Some(&viewer_token),
                false,
            ))
            .await
            .expect("viewer favorite list request should complete");
        assert_eq!(viewer_list_response.status(), StatusCode::OK);
        assert_eq!(response_json(viewer_list_response).await, serde_json::json!([]));

        let owner_list_response = app
            .clone()
            .oneshot(request(
                Method::GET,
                "/setups/me/favorites",
                Some(&owner_token),
                false,
            ))
            .await
            .expect("owner favorite list request should complete");
        assert_eq!(owner_list_response.status(), StatusCode::OK);
        assert_eq!(
            response_json(owner_list_response)
                .await
                .as_array()
                .expect("owner favorite list response should be an array")
                .len(),
            1
        );

        let stored_viewer_favorite: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM setup_favorites WHERE user_id = $1 AND setup_id = $2)",
        )
            .bind(viewer_id)
            .bind(setup_id)
            .fetch_one(&pool)
            .await?;
        assert!(stored_viewer_favorite);

        let delete_response = app
            .oneshot(request(
                Method::DELETE,
                &format!("/setups/{setup_id}/favorite"),
                Some(&viewer_token),
                true,
            ))
            .await
            .expect("hidden favorite removal request should complete");
        assert_eq!(delete_response.status(), StatusCode::OK);

        let delete_body = response_json(delete_response).await;
        assert_eq!(delete_body["id"], setup_id.to_string());
        assert_eq!(delete_body["isFavorite"], false);

        Ok(())
    }

    /* Helper functions for setting up test data */

    /**
     * Creates a test application router with the given database pool.
     *
     * # Arguments
     * * `pool` - The PostgreSQL connection pool to be used by the application.
     *
     * # Returns
     * A `Router` instance configured with the test application state.
     */
    fn test_app(pool: PgPool) -> Router {
        let state = AppState {
            db: pool.clone(),
            auth: AuthService::new(pool.clone(), "unused-test-password-hash".to_string()),
            common_data: CommonDataService::new(pool.clone()),
            leaderboard: LeaderboardService::new(pool.clone()),
            session: SessionService::new(pool.clone()),
            setup: SetupService::new(pool),
            frontend_origins: vec![FRONTEND_ORIGIN.to_string()],
            auth_cookie_secure: false,
            auth_cookie_same_site: AuthCookieSameSite::Lax,
        };

        router().with_state(state)
    }

    /**
     * Creates a test user in the database with the given username.
     *
     * # Arguments
     * * `pool` - The PostgreSQL connection pool to be used by the application.
     * * `username` - The username for the new test user.
     *
     * # Returns
     * The UUID of the newly created test user.
     */
    async fn create_user(pool: &PgPool, username: &str) -> sqlx::Result<Uuid> {
        let user_id = Uuid::new_v4();
        sqlx::query(
            r#"
            INSERT INTO users (id, username, email, password_hash)
            VALUES ($1, $2, $3, 'unused-test-password-hash')
            "#,
        )
            .bind(user_id)
            .bind(username)
            .bind(format!("{username}@example.test"))
            .execute(pool)
            .await?;

        Ok(user_id)
    }

    /**
     * Creates a test authentication session for the given user.
     *
     * # Arguments
     * * `pool` - The PostgreSQL connection pool to be used by the application.
     * * `user_id` - The ID of the user for whom the session is being created.
     * * `session_token` - The session token to be associated with the new session.
     *
     * # Returns
     * The session token as a `String`.
     */
    async fn create_session(
        pool: &PgPool,
        user_id: Uuid,
        session_token: &str,
    ) -> sqlx::Result<String> {
        let token_hash = security::hash_session_token(session_token);
        sqlx::query(
            r#"
            INSERT INTO auth_sessions (token_hash, user_id, expires_at)
            VALUES ($1, $2, NOW() + INTERVAL '1 hour')
            "#,
        )
            .bind(token_hash)
            .bind(user_id)
            .execute(pool)
            .await?;

        Ok(session_token.to_string())
    }

    /**
     * Creates a test setup in the database for the given user.
     *
     * # Arguments
     * * `pool` - The PostgreSQL connection pool to be used by the application.
     * * `user_id` - The ID of the user for whom the setup is being created.
     * * `is_public` - A boolean indicating whether the setup should be public.
     *
     * # Returns
     * The UUID of the newly created setup.
     */
    async fn create_setup(pool: &PgPool, user_id: Uuid, is_public: bool) -> sqlx::Result<Uuid> {
        let setup_id = Uuid::new_v4();
        sqlx::query(
            r#"
            INSERT INTO setups (
                id,
                name,
                user_id,
                game_id,
                track_id,
                conditions,
                values_hash,
                created_at,
                last_updated_at,
                is_public
            )
            VALUES ($1, 'Test setup', $2, $3, $4, 'Dry', 'test-hash', NOW(), NOW(), $5)
            "#,
        )
            .bind(setup_id)
            .bind(user_id)
            .bind(Uuid::parse_str(GAME_ID).expect("test game UUID should be valid"))
            .bind(Uuid::parse_str(TRACK_ID).expect("test track UUID should be valid"))
            .bind(is_public)
            .execute(pool)
            .await?;

        Ok(setup_id)
    }

    /**
     * Creates a test setup value in the database for the given setup.

     * # Arguments
     * * `pool` - The PostgreSQL connection pool to be used by the application.
     * * `setup_id` - The ID of the setup for which the value is being created.

     * # Returns
     * An empty result indicating success or failure.
     */
    async fn create_setup_value(pool: &PgPool, setup_id: Uuid) -> sqlx::Result<()> {
        sqlx::query(
            r#"
            INSERT INTO setup_values (setup_id, category, key, value, unit)
            VALUES ($1, 'Tyres', 'Pressure', 27.5, 'psi')
            "#,
        )
            .bind(setup_id)
            .execute(pool)
            .await?;

        Ok(())
    }

    /**
     * Creates an HTTP request.

     * # Arguments
     * * `method` - The HTTP method to be used for the request.
     * * `uri` - The URI for the request.
     * * `session_token` - An optional session token to be included as a cookie.
     * * `include_origin` - A boolean indicating whether the `Origin` header should be included.

     * # Returns
     * The constructed HTTP request.
     */
    fn request(
        method: Method,
        uri: &str,
        session_token: Option<&str>,
        include_origin: bool,
    ) -> Request<Body> {
        let mut builder = Request::builder().method(method).uri(uri);

        if let Some(session_token) = session_token {
            builder = builder.header(header::COOKIE, format!("sim_session={session_token}"));
        }

        if include_origin {
            builder = builder.header(header::ORIGIN, FRONTEND_ORIGIN);
        }

        builder
            .body(Body::empty())
            .expect("test request should be valid")
    }

    /**
     * Parses the JSON body from an HTTP response.

     * # Arguments
     * * `response` - The HTTP response from which the JSON body will be extracted.

     * # Returns
     * The parsed JSON value contained in the response body.
     */
    async fn response_json(response: Response) -> Value {
        let body = to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("response body should be readable");

        serde_json::from_slice(&body).expect("response body should contain valid JSON")
    }
}
