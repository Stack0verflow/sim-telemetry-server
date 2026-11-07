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
    use serde_json::{Value, json};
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
        assert_eq!(
            response_json(viewer_list_response).await,
            serde_json::json!([])
        );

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

    #[sqlx::test]
    async fn setup_queries_enforce_visibility_and_return_manifests(
        pool: PgPool,
    ) -> sqlx::Result<()> {
        let owner_id = create_user(&pool, "query-owner").await?;
        let viewer_id = create_user(&pool, "query-viewer").await?;
        let owner_token = create_session(&pool, owner_id, "query-owner-session").await?;
        let viewer_token = create_session(&pool, viewer_id, "query-viewer-session").await?;
        let public_setup_id = create_setup(&pool, owner_id, true).await?;
        let private_setup_id = create_setup(&pool, owner_id, false).await?;
        create_setup_value(&pool, public_setup_id).await?;
        create_setup_value(&pool, private_setup_id).await?;
        let app = test_app(pool);

        let public_response = app
            .clone()
            .oneshot(request(Method::GET, "/setups/public", None, false))
            .await
            .expect("public setup list request should complete");
        assert_eq!(public_response.status(), StatusCode::OK);

        let public_body = response_json(public_response).await;
        let public_setups = public_body
            .as_array()
            .expect("public setup response should be an array");
        assert_eq!(public_setups.len(), 1);
        assert_eq!(public_setups[0]["id"], public_setup_id.to_string());

        let anonymous_user_response = app
            .clone()
            .oneshot(request(
                Method::GET,
                &format!("/setups/user/{owner_id}"),
                None,
                false,
            ))
            .await
            .expect("anonymous user setup request should complete");
        assert_eq!(anonymous_user_response.status(), StatusCode::OK);
        assert_eq!(
            response_json(anonymous_user_response)
                .await
                .as_array()
                .expect("user setup response should be an array")
                .len(),
            1
        );

        let owner_user_response = app
            .clone()
            .oneshot(request(
                Method::GET,
                &format!("/setups/user/{owner_id}"),
                Some(&owner_token),
                false,
            ))
            .await
            .expect("owner user setup request should complete");
        assert_eq!(owner_user_response.status(), StatusCode::OK);
        assert_eq!(
            response_json(owner_user_response)
                .await
                .as_array()
                .expect("owner setup response should be an array")
                .len(),
            2
        );

        let own_response = app
            .clone()
            .oneshot(request(
                Method::GET,
                "/setups/me",
                Some(&owner_token),
                false,
            ))
            .await
            .expect("own setup request should complete");
        assert_eq!(own_response.status(), StatusCode::OK);
        assert_eq!(
            response_json(own_response)
                .await
                .as_array()
                .expect("own setup response should be an array")
                .len(),
            2
        );

        let manifest_response = app
            .clone()
            .oneshot(request(
                Method::GET,
                "/setups/me/manifest",
                Some(&owner_token),
                false,
            ))
            .await
            .expect("manifest request should complete");
        assert_eq!(manifest_response.status(), StatusCode::OK);

        let manifests = response_json(manifest_response).await;
        assert_eq!(
            manifests
                .as_array()
                .expect("manifest response should be an array")
                .len(),
            2
        );

        let hidden_response = app
            .clone()
            .oneshot(request(
                Method::GET,
                &format!("/setups/{private_setup_id}"),
                None,
                false,
            ))
            .await
            .expect("hidden setup request should complete");
        assert_api_error(hidden_response, StatusCode::NOT_FOUND, "SETUP_NOT_FOUND").await;

        let owner_detail_response = app
            .clone()
            .oneshot(request(
                Method::GET,
                &format!("/setups/{private_setup_id}"),
                Some(&owner_token),
                false,
            ))
            .await
            .expect("owner detail request should complete");
        assert_eq!(owner_detail_response.status(), StatusCode::OK);
        assert_eq!(
            response_json(owner_detail_response).await["values"][0]["key"],
            "Pressure"
        );

        let visibility_response = app
            .clone()
            .oneshot(json_request(
                Method::PATCH,
                &format!("/setups/{private_setup_id}/visibility"),
                Some(&owner_token),
                json!({ "isPublic": true }),
            ))
            .await
            .expect("visibility update request should complete");
        assert_eq!(visibility_response.status(), StatusCode::OK);
        assert_eq!(response_json(visibility_response).await["isPublic"], true);

        let foreign_visibility_response = app
            .clone()
            .oneshot(json_request(
                Method::PATCH,
                &format!("/setups/{private_setup_id}/visibility"),
                Some(&viewer_token),
                json!({ "isPublic": false }),
            ))
            .await
            .expect("foreign visibility request should complete");
        assert_api_error(
            foreign_visibility_response,
            StatusCode::NOT_FOUND,
            "SETUP_NOT_FOUND",
        )
        .await;

        let newly_public_response = app
            .clone()
            .oneshot(request(
                Method::GET,
                &format!("/setups/{private_setup_id}"),
                None,
                false,
            ))
            .await
            .expect("newly public setup request should complete");
        assert_eq!(newly_public_response.status(), StatusCode::OK);

        let missing_user_response = app
            .clone()
            .oneshot(request(
                Method::GET,
                &format!("/setups/user/{}", Uuid::new_v4()),
                None,
                false,
            ))
            .await
            .expect("missing user request should complete");
        assert_api_error(
            missing_user_response,
            StatusCode::NOT_FOUND,
            "USER_NOT_FOUND",
        )
        .await;

        let admin_response = app
            .oneshot(request(Method::GET, "/setups", Some(&owner_token), false))
            .await
            .expect("admin setup request should complete");
        assert_api_error(admin_response, StatusCode::UNAUTHORIZED, "UNAUTHENTICATED").await;

        Ok(())
    }

    #[sqlx::test]
    async fn setup_sync_upsert_and_delete_workflow(pool: PgPool) -> sqlx::Result<()> {
        let owner_id = create_user(&pool, "sync-owner").await?;
        let other_id = create_user(&pool, "sync-other").await?;
        let owner_token = create_session(&pool, owner_id, "sync-owner-session").await?;
        let other_token = create_session(&pool, other_id, "sync-other-session").await?;
        let app = test_app(pool.clone());
        let setup_id = Uuid::new_v4();

        let created_response = app
            .clone()
            .oneshot(json_request(
                Method::POST,
                "/setups/upsert",
                Some(&owner_token),
                setup_payload(
                    setup_id,
                    "Created setup",
                    "created-hash",
                    "2026-01-01T01:00:00Z",
                    false,
                    26.5,
                ),
            ))
            .await
            .expect("create setup request should complete");
        assert_eq!(created_response.status(), StatusCode::OK);

        let created_body = response_json(created_response).await;
        assert_eq!(created_body["results"][0]["id"], setup_id.to_string());
        assert_eq!(created_body["results"][0]["status"], "created");

        let unchanged_response = app
            .clone()
            .oneshot(json_request(
                Method::POST,
                "/setups/upsert",
                Some(&owner_token),
                setup_payload(
                    setup_id,
                    "Created setup",
                    "created-hash",
                    "2026-01-01T01:00:00Z",
                    false,
                    26.5,
                ),
            ))
            .await
            .expect("unchanged setup request should complete");
        assert_eq!(unchanged_response.status(), StatusCode::OK);
        assert_eq!(
            response_json(unchanged_response).await["results"][0]["status"],
            "unchanged"
        );

        let updated_payload = setup_payload(
            setup_id,
            "Updated setup",
            "updated-hash",
            "2026-01-02T01:00:00Z",
            true,
            27.8,
        );
        let updated_response = app
            .clone()
            .oneshot(json_request(
                Method::POST,
                "/setups/upsert",
                Some(&owner_token),
                updated_payload.clone(),
            ))
            .await
            .expect("updated setup request should complete");
        assert_eq!(updated_response.status(), StatusCode::OK);
        assert_eq!(
            response_json(updated_response).await["results"][0]["status"],
            "updated"
        );

        let updated_detail_response = app
            .clone()
            .oneshot(request(
                Method::GET,
                &format!("/setups/{setup_id}"),
                None,
                false,
            ))
            .await
            .expect("updated setup detail request should complete");
        assert_eq!(updated_detail_response.status(), StatusCode::OK);

        let updated_detail = response_json(updated_detail_response).await;
        assert_eq!(updated_detail["name"], "Updated setup");
        assert_eq!(updated_detail["values"][0]["value"], 27.8);

        let second_setup_id = Uuid::new_v4();
        let sync_response = app
            .clone()
            .oneshot(json_request(
                Method::POST,
                "/setups/sync",
                Some(&owner_token),
                json!([
                    updated_payload,
                    setup_payload(
                        second_setup_id,
                        "Synced setup",
                        "synced-hash",
                        "2026-01-03T01:00:00Z",
                        false,
                        25.1,
                    )
                ]),
            ))
            .await
            .expect("setup sync request should complete");
        assert_eq!(sync_response.status(), StatusCode::OK);

        let sync_body = response_json(sync_response).await;
        assert_eq!(sync_body["results"][0]["status"], "unchanged");
        assert_eq!(sync_body["results"][1]["status"], "created");

        let foreign_upsert_response = app
            .clone()
            .oneshot(json_request(
                Method::POST,
                "/setups/upsert",
                Some(&other_token),
                setup_payload(
                    setup_id,
                    "Stolen setup",
                    "foreign-hash",
                    "2026-01-04T01:00:00Z",
                    true,
                    30.0,
                ),
            ))
            .await
            .expect("foreign setup request should complete");
        assert_api_error(
            foreign_upsert_response,
            StatusCode::NOT_FOUND,
            "SETUP_NOT_FOUND",
        )
        .await;

        let invalid_json_response = app
            .clone()
            .oneshot(raw_json_request(
                Method::POST,
                "/setups/upsert",
                Some(&owner_token),
                "{",
            ))
            .await
            .expect("invalid JSON request should complete");
        assert_api_error(
            invalid_json_response,
            StatusCode::BAD_REQUEST,
            "INVALID_REQUEST",
        )
        .await;

        let delete_one_response = app
            .clone()
            .oneshot(request(
                Method::DELETE,
                &format!("/setups/{second_setup_id}"),
                Some(&owner_token),
                true,
            ))
            .await
            .expect("single setup delete request should complete");
        assert_eq!(delete_one_response.status(), StatusCode::OK);

        let delete_one_body = response_json(delete_one_response).await;
        assert_eq!(
            delete_one_body["results"][0]["id"],
            second_setup_id.to_string()
        );
        assert_eq!(delete_one_body["results"][0]["status"], "deleted");

        let repeated_delete_response = app
            .clone()
            .oneshot(request(
                Method::DELETE,
                &format!("/setups/{second_setup_id}"),
                Some(&owner_token),
                true,
            ))
            .await
            .expect("repeated setup delete request should complete");
        assert_api_error(
            repeated_delete_response,
            StatusCode::NOT_FOUND,
            "SETUP_NOT_FOUND",
        )
        .await;

        let extra_setup_id = create_setup(&pool, owner_id, false).await?;
        let delete_all_response = app
            .oneshot(request(
                Method::DELETE,
                "/setups/me",
                Some(&owner_token),
                true,
            ))
            .await
            .expect("bulk setup delete request should complete");
        assert_eq!(delete_all_response.status(), StatusCode::OK);

        let delete_all_body = response_json(delete_all_response).await;
        let deleted_ids: Vec<String> = delete_all_body["results"]
            .as_array()
            .expect("bulk delete response should contain results")
            .iter()
            .map(|result| {
                result["id"]
                    .as_str()
                    .expect("deleted setup ID should be a string")
                    .to_string()
            })
            .collect();
        assert!(deleted_ids.contains(&setup_id.to_string()));
        assert!(deleted_ids.contains(&extra_setup_id.to_string()));

        let remaining_setup_count: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM setups WHERE user_id = $1")
                .bind(owner_id)
                .fetch_one(&pool)
                .await?;
        assert_eq!(remaining_setup_count, 0);

        Ok(())
    }

    #[sqlx::test]
    async fn setup_routes_reject_missing_sessions_invalid_ids_and_malformed_json(
        pool: PgPool,
    ) -> sqlx::Result<()> {
        let user_id = create_user(&pool, "guard-owner").await?;
        let expired_token = create_session(&pool, user_id, "expired-setup-session").await?;
        sqlx::query("UPDATE auth_sessions SET expires_at = NOW() - INTERVAL '1 minute'")
            .execute(&pool)
            .await?;
        let app = test_app(pool);
        let setup_id = Uuid::new_v4();
        let payload = setup_payload(
            setup_id,
            "Guarded setup",
            "guarded-hash",
            "2026-01-01T01:00:00Z",
            false,
            27.0,
        );

        let unauthenticated_requests = vec![
            request(Method::GET, "/setups/me", None, false),
            request(Method::GET, "/setups/me/favorites", None, false),
            request(Method::GET, "/setups/me/manifest", None, false),
            json_request(Method::POST, "/setups/sync", None, json!([])),
            json_request(Method::POST, "/setups/upsert", None, payload),
            json_request(
                Method::PATCH,
                &format!("/setups/{setup_id}/visibility"),
                None,
                json!({ "isPublic": true }),
            ),
            request(
                Method::PUT,
                &format!("/setups/{setup_id}/favorite"),
                None,
                true,
            ),
            request(
                Method::DELETE,
                &format!("/setups/{setup_id}/favorite"),
                None,
                true,
            ),
            request(Method::DELETE, "/setups/me", None, true),
            request(
                Method::DELETE,
                &format!("/setups/{setup_id}"),
                None,
                true,
            ),
        ];

        for request in unauthenticated_requests {
            let response = app
                .clone()
                .oneshot(request)
                .await
                .expect("unauthenticated setup request should complete");
            assert_api_error(response, StatusCode::UNAUTHORIZED, "UNAUTHENTICATED").await;
        }

        let expired_response = app
            .clone()
            .oneshot(request(
                Method::GET,
                "/setups/me",
                Some(&expired_token),
                false,
            ))
            .await
            .expect("expired-session request should complete");
        assert_api_error(
            expired_response,
            StatusCode::UNAUTHORIZED,
            "UNAUTHENTICATED",
        )
        .await;

        for request in [
            raw_json_request(Method::POST, "/setups/sync", Some(&expired_token), "{"),
            raw_json_request(
                Method::PATCH,
                &format!("/setups/{setup_id}/visibility"),
                Some(&expired_token),
                "{",
            ),
        ] {
            let response = app
                .clone()
                .oneshot(request)
                .await
                .expect("malformed setup request should complete");
            assert_api_error(response, StatusCode::BAD_REQUEST, "INVALID_REQUEST").await;
        }

        let invalid_id_requests = [
            (
                request(Method::GET, "/setups/user/not-a-uuid", None, false),
                "userId",
            ),
            (
                request(Method::GET, "/setups/not-a-uuid", None, false),
                "setupId",
            ),
            (
                json_request(
                    Method::PATCH,
                    "/setups/not-a-uuid/visibility",
                    None,
                    json!({ "isPublic": true }),
                ),
                "setupId",
            ),
            (
                request(
                    Method::PUT,
                    "/setups/not-a-uuid/favorite",
                    None,
                    true,
                ),
                "setupId",
            ),
            (
                request(
                    Method::DELETE,
                    "/setups/not-a-uuid/favorite",
                    None,
                    true,
                ),
                "setupId",
            ),
            (
                request(Method::DELETE, "/setups/not-a-uuid", None, true),
                "setupId",
            ),
        ];

        for (request, field) in invalid_id_requests {
            let response = app
                .clone()
                .oneshot(request)
                .await
                .expect("invalid-ID setup request should complete");
            assert_api_error_field(
                response,
                StatusCode::BAD_REQUEST,
                "VALIDATION_ERROR",
                field,
            )
            .await;
        }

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
     *
     * # Arguments
     * * `pool` - The PostgreSQL connection pool to be used by the application.
     * * `setup_id` - The ID of the setup for which the value is being created.
     *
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
     *
     * # Arguments
     * * `method` - The HTTP method to be used for the request.
     * * `uri` - The URI for the request.
     * * `session_token` - An optional session token to be included as a cookie.
     * * `include_origin` - A boolean indicating whether the `Origin` header should be included.
     *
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
     * Creates a JSON HTTP request.
     *
     * # Arguments
     * * `method` - The HTTP method to be used for the request.
     * * `uri` - The URI for the request.
     * * `session_token` - An optional session token to be included as a cookie.
     * * `body` - The JSON body to be included in the request.
     *
     * # Returns
     * The constructed HTTP request.
     */
    fn json_request(
        method: Method,
        uri: &str,
        session_token: Option<&str>,
        body: Value,
    ) -> Request<Body> {
        let mut builder = Request::builder()
            .method(method)
            .uri(uri)
            .header(header::ORIGIN, FRONTEND_ORIGIN)
            .header(header::CONTENT_TYPE, "application/json");

        if let Some(session_token) = session_token {
            builder = builder.header(header::COOKIE, format!("sim_session={session_token}"));
        }

        builder
            .body(Body::from(body.to_string()))
            .expect("test request should be valid")
    }

    /**
     * Creates a raw JSON HTTP request.
     *
     * # Arguments
     * * `method` - The HTTP method to be used for the request.
     * * `uri` - The URI for the request.
     * * `session_token` - An optional session token to be included as a cookie.
     * * `body` - The raw JSON body to be included in the request.
     *
     * # Returns
     * The constructed HTTP request.
     */
    fn raw_json_request(
        method: Method,
        uri: &str,
        session_token: Option<&str>,
        body: &str,
    ) -> Request<Body> {
        let mut builder = Request::builder()
            .method(method)
            .uri(uri)
            .header(header::ORIGIN, FRONTEND_ORIGIN)
            .header(header::CONTENT_TYPE, "application/json");

        if let Some(session_token) = session_token {
            builder = builder.header(header::COOKIE, format!("sim_session={session_token}"));
        }

        builder
            .body(Body::from(body.to_string()))
            .expect("test request should be valid")
    }

    /**
     * Creates a setup payload as a JSON value.
     *
     * # Arguments
     * * `id` - The unique identifier for the setup.
     * * `name` - The name of the setup.
     * * `values_hash` - The hash of the setup values.
     * * `last_updated_at` - The timestamp of the last update.
     * * `is_public` - A boolean indicating whether the setup is public.
     * * `pressure` - The tyre pressure value.
     *
     * # Returns
     * The constructed JSON value representing the setup.
     */
    fn setup_payload(
        id: Uuid,
        name: &str,
        values_hash: &str,
        last_updated_at: &str,
        is_public: bool,
        pressure: f64,
    ) -> Value {
        json!({
            "id": id,
            "name": name,
            "gameId": GAME_ID,
            "trackId": TRACK_ID,
            "carId": null,
            "conditions": "Dry",
            "valuesHash": values_hash,
            "createdAt": "2026-01-01T00:00:00Z",
            "lastUpdatedAt": last_updated_at,
            "isPublic": is_public,
            "values": [{
                "category": "Tyres",
                "key": "Pressure",
                "value": pressure,
                "additionalValue": null,
                "unit": "psi"
            }]
        })
    }

    /**
     * Parses the JSON body from an HTTP response.
     *
     * # Arguments
     * * `response` - The HTTP response from which the JSON body will be extracted.
     *
     * # Returns
     * The parsed JSON value contained in the response body.
     */
    async fn response_json(response: Response) -> Value {
        let body = to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("response body should be readable");

        serde_json::from_slice(&body).expect("response body should contain valid JSON")
    }

    /**
     * Asserts that an API response contains the expected error.
     *
     * # Arguments
     * * `response` - The HTTP response to be checked.
     * * `status` - The expected HTTP status code.
     * * `code` - The expected error code in the response body.
     */
    async fn assert_api_error(response: Response, status: StatusCode, code: &str) {
        assert_eq!(response.status(), status);
        assert_eq!(response_json(response).await["error"]["code"], code);
    }

    /**
     * Asserts that an API response contains the expected error for a specific field.
     *
     * # Arguments
     * * `response` - The HTTP response to be checked.
     * * `status` - The expected HTTP status code.
     * * `code` - The expected error code in the response body.
     * * `field` - The expected field associated with the error.
     */
    async fn assert_api_error_field(
        response: Response,
        status: StatusCode,
        code: &str,
        field: &str,
    ) {
        assert_eq!(response.status(), status);
        let body = response_json(response).await;
        assert_eq!(body["error"]["code"], code);
        assert_eq!(body["error"]["field"], field);
    }
}
