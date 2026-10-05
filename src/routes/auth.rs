use axum::{
    Json, Router,
    extract::{State, rejection::JsonRejection},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, patch, post},
};

use crate::{
    auth::{
        AuthServiceError,
        models::{
            AuthResponse, ChangePasswordRequest, ChangeProfileRequest, LoginRequest, PublicUser,
            SignupRequest,
        },
    },
    error::ApiError,
    state::AppState,
};

const SESSION_COOKIE_NAME: &str = "sim_session";
const SESSION_MAX_AGE_SECONDS: i64 = 30 * 24 * 60 * 60;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/signup", post(signup))
        .route("/login", post(login))
        .route("/me", get(me))
        .route("/logout", post(logout))
        .route("/change/profile", patch(change_profile))
        .route("/change/password", patch(change_password))
}

/**
 * Handles user signup by validating the request origin, parsing the signup payload and creating a new user session.
 * 
 * # Arguments
 * * `state` - The application state containing the authentication service and configuration.
 * * `headers` - The HTTP headers of the incoming request.
 * * `payload` - The JSON payload containing the signup request data.
 * 
 * # Returns
 * A `Response` representing the result of the signup operation, or an `ApiError` if the operation fails.
 */
async fn signup(
    State(state): State<AppState>,
    headers: HeaderMap,
    payload: Result<Json<SignupRequest>, JsonRejection>,
) -> Result<Response, ApiError> {
    // validate the origin of the request
    validate_origin(&state, &headers)?;

    let Json(request) = payload
        .map_err(invalid_json)?;
    let authenticated = state.auth.signup(request)
        .await
        .map_err(service_error)?;

    auth_response(
        StatusCode::CREATED,
        authenticated.user,
        &authenticated.session_token,
        state.auth_cookie_secure,
    )
}

/**
 * Handles user login by validating the request origin, parsing the login payload and creating a new user session.
 * 
 * # Arguments
 * * `state` - The application state containing the authentication service and configuration.
 * * `headers` - The HTTP headers of the incoming request.
 * * `payload` - The JSON payload containing the login request data.
 * 
 * # Returns
 * A `Response` representing the result of the login operation, or an `ApiError` if the operation fails.
 */
async fn login(
    State(state): State<AppState>,
    headers: HeaderMap,
    payload: Result<Json<LoginRequest>, JsonRejection>,
) -> Result<Response, ApiError> {
    // validate the origin of the request
    validate_origin(&state, &headers)?;

    let Json(request) = payload
        .map_err(invalid_json)?;
    let authenticated = state.auth.login(request)
        .await
        .map_err(service_error)?;

    auth_response(
        StatusCode::OK,
        authenticated.user,
        &authenticated.session_token,
        state.auth_cookie_secure,
    )
}

/**
 * Handles the retrieval of the currently authenticated user's information.
 * 
 * # Arguments
 * * `state` - The application state containing the authentication service and configuration.
 * * `headers` - The HTTP headers of the incoming request.
 * 
 * # Returns
 * A `Json<AuthResponse>` containing the currently authenticated user's information,
 * or an `ApiError` if the user is not authenticated.
 */
async fn me(State(state): State<AppState>, headers: HeaderMap) -> Result<Json<AuthResponse>, ApiError> {
    let session_token = session_token(&headers)
        .ok_or_else(ApiError::unauthenticated)?;
    let user = state.auth.current_user(&session_token)
        .await
        .map_err(service_error)?;

    Ok(Json(AuthResponse { user }))
}

/**
 * Handles user logout by clearing the session cookie and invalidating the user session.
 * 
 * # Arguments
 * * `state` - The application state containing the authentication service and configuration.
 * * `headers` - The HTTP headers of the incoming request.
 * 
 * # Returns
 * A `Response` representing the result of the logout operation, or an `ApiError` if the operation fails.
 */
async fn logout(State(state): State<AppState>, headers: HeaderMap) -> Result<Response, ApiError> {
    // validate the origin of the request
    validate_origin(&state, &headers)?;

    let session_token = session_token(&headers);
    state.auth.logout(session_token.as_deref())
        .await
        .map_err(service_error)?;

    let cookie = clear_session_cookie(state.auth_cookie_secure);
    let cookie = HeaderValue::from_str(&cookie)
        .map_err(|e| {
            tracing::error!(?e, "Failed to construct the session clearing cookie");
            ApiError::internal()
        }
    )?;

    Ok((
        StatusCode::NO_CONTENT,
        [(header::SET_COOKIE, cookie)]
    )
        .into_response())
}

/**
 * Handles the update of the authenticated user's username and/or email address.
 * 
 * # Arguments
 * * `state` - The application state containing the authentication service and configuration.
 * * `headers` - The HTTP headers of the incoming request.
 * * `payload` - The JSON payload containing the new username and/or email address.
 *
 * # Returns
 * A `Json<AuthResponse>` containing the updated user's information, or an `ApiError` if the operation fails.
 */
async fn change_profile(
    State(state): State<AppState>,
    headers: HeaderMap,
    payload: Result<Json<ChangeProfileRequest>, JsonRejection>,
) -> Result<Json<AuthResponse>, ApiError> {
    // validate the origin of the request
    validate_origin(&state, &headers)?;

    let session_token = session_token(&headers)
        .ok_or_else(ApiError::unauthenticated)?;
    let Json(request) = payload
        .map_err(invalid_json)?;
    let user = state.auth.change_profile(&session_token, request)
        .await
        .map_err(service_error)?;

    Ok(Json(AuthResponse { user }))
}

/**
 * Handles the update of the authenticated user's password and revokes all other sessions except the current one.
 * 
 * # Arguments
 * * `state` - The application state containing the authentication service and configuration.
 * * `headers` - The HTTP headers of the incoming request.
 * * `payload` - The JSON payload containing the current and new password.
 *
 * # Returns
 * A `204 No Content` status code indicating the result of the operation, or an `ApiError` if the operation fails.
 */
async fn change_password(
    State(state): State<AppState>,
    headers: HeaderMap,
    payload: Result<Json<ChangePasswordRequest>, JsonRejection>,
) -> Result<StatusCode, ApiError> {
    // validate the origin of the request
    validate_origin(&state, &headers)?;

    let session_token = session_token(&headers)
        .ok_or_else(ApiError::unauthenticated)?;
    let Json(request) = payload
        .map_err(invalid_json)?;
    state.auth.change_password(&session_token, request)
        .await
        .map_err(service_error)?;

    Ok(StatusCode::NO_CONTENT)
}

/**
 * Validates the origin of the request against the allowed frontend origin.
 *
 * # Arguments
 * * `state` - The application state containing the allowed frontend origin.
 * * `headers` - The HTTP headers of the incoming request.
 *
 * # Returns
 * `Ok(())` if the origin is allowed, or an `ApiError` if the origin is not allowed.
 */
fn validate_origin(state: &AppState, headers: &HeaderMap) -> Result<(), ApiError> {
    let origin = headers
        .get(header::ORIGIN)
        .and_then(|value| value.to_str().ok());

    if origin == Some(state.frontend_origin.as_str()) {
        Ok(())
    } else {
        Err(ApiError::origin_not_allowed())
    }
}
/**
 * Extracts the session token from the HTTP headers.
 *
 * # Arguments
 * * `headers` - The HTTP headers of the incoming request.
 *
 * # Returns
 * An `Option<String>` containing the session token if present.
 */
pub(super) fn session_token(headers: &HeaderMap) -> Option<String> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|cookies| cookies.split(';'))
        .filter_map(|cookie| cookie.trim().split_once('='))
        .find_map(|(name, value)| {
            (name == SESSION_COOKIE_NAME && !value.is_empty()).then(|| value.to_string())
        })
}

/**
 * Constructs an HTTP response containing the authentication cookie and the authenticated user.
 * 
 * # Arguments
 * * `status` - The HTTP status code for the response.
 * * `user` - The authenticated user's public information.
 * * `session_token` - The session token for the authenticated session.
 * * `secure` - A boolean indicating whether the cookie should be marked as secure.
 * 
 * # Returns
 * A `Response` containing the authentication cookie and the authenticated user,
 * or an `ApiError` if constructing the response fails.
 */
fn auth_response(
    status: StatusCode,
    user: PublicUser,
    session_token: &str,
    secure: bool,
) -> Result<Response, ApiError> {
    let cookie = session_cookie(session_token, secure);
    let cookie = HeaderValue::from_str(&cookie).map_err(|e| {
        tracing::error!(?e, "Failed to construct the session cookie");
        ApiError::internal()
    })?;

    Ok((
        status,
        [(header::SET_COOKIE, cookie)],
        Json(AuthResponse { user }),
    )
        .into_response())
}

/**
 * Constructs the value for the session cookie.
 * 
 * # Arguments
 * * `token` - The session token to include in the cookie.
 * * `secure` - A boolean indicating whether the cookie should be marked as secure.
 * 
 * # Returns
 * A `String` representing the value of the session cookie.
 */
fn session_cookie(token: &str, secure: bool) -> String {
    // Sets the session cookie with the specified token and attributes:
    // - HttpOnly: The cookie is inaccessible to JavaScript.
    // - SameSite=Lax: The cookie is restricted to same-site requests.
    // - Path=/ : The cookie is valid for the entire site.
    // - Max-Age: The cookie's lifetime in seconds.
    format!(
        "{SESSION_COOKIE_NAME}={token}; HttpOnly; SameSite=Lax; Path=/; Max-Age={SESSION_MAX_AGE_SECONDS}{}",
        secure_attribute(secure)
    )
}

/**
 * Constructs the value for clearing the session cookie.
 * 
 * # Arguments
 * * `secure` - A boolean indicating whether the cookie should be marked as secure.
 * 
 * # Returns
 * A `String` representing the value of the session cookie for clearing the session.
 */
fn clear_session_cookie(secure: bool) -> String {
    // Sets the session cookie for clearing the session with the specified attributes:
    // - HttpOnly: The cookie is inaccessible to JavaScript.
    // - SameSite=Lax: The cookie is restricted to same-site requests.
    // - Path=/ : The cookie is valid for the entire site.
    // - Max-Age=0: The cookie is immediately expired, effectively clearing it.
    format!(
        "{SESSION_COOKIE_NAME}=; HttpOnly; SameSite=Lax; Path=/; Max-Age=0{}",
        secure_attribute(secure)
    )
}

/**
 * Constructs the value for the secure attribute of the session cookie.
 * 
 * # Arguments
 * * `secure` - A boolean indicating whether the cookie should be marked as secure.
 * 
 * # Returns
 * A static string slice representing the secure attribute for the session cookie.
 */
fn secure_attribute(secure: bool) -> &'static str {
    if secure { "; Secure" } else { "" }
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
 * Converts an `AuthServiceError` into an `ApiError`.
 * 
 * # Arguments
 * * `error` - The `AuthServiceError` instance to be converted into an `ApiError`.
 * 
 * # Returns
 * An `ApiError` representing the corresponding service error.
 */
pub(super) fn service_error(error: AuthServiceError) -> ApiError {
    match error {
        AuthServiceError::Validation { message, field } => ApiError::validation(message, field),
        AuthServiceError::UsernameTaken => ApiError::username_taken(),
        AuthServiceError::EmailTaken => ApiError::email_taken(),
        AuthServiceError::InvalidCredentials => ApiError::invalid_credentials(),
        AuthServiceError::InvalidCurrentPassword => ApiError::invalid_current_password(),
        AuthServiceError::Unauthenticated => ApiError::unauthenticated(),
        AuthServiceError::Internal => ApiError::internal(),
    }
}
