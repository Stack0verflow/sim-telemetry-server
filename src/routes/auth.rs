use axum::{
    Json, Router,
    extract::{State, rejection::JsonRejection},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, patch, post},
};

use crate::{
    auth::{
        AuthService, AuthServiceError, models::{
            AuthResponse, ChangePasswordRequest, ChangeProfileRequest, LoginRequest, PublicUser,
            SignupRequest,
        },
    }, error::ApiError, state::AppState, structs::AuthCookieSameSite,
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
    AuthService::validate_origin(&state, &headers)?;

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
        state.auth_cookie_same_site,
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
    AuthService::validate_origin(&state, &headers)?;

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
        state.auth_cookie_same_site,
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
    AuthService::validate_origin(&state, &headers)?;

    let session_token = session_token(&headers);
    state.auth.logout(session_token.as_deref())
        .await
        .map_err(service_error)?;

    let cookie = clear_session_cookie(state.auth_cookie_secure, state.auth_cookie_same_site);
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
    AuthService::validate_origin(&state, &headers)?;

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
    AuthService::validate_origin(&state, &headers)?;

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
 * * `same_site` - The SameSite policy to apply to the cookie.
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
    same_site: AuthCookieSameSite,
) -> Result<Response, ApiError> {
    let cookie = session_cookie(session_token, secure, same_site);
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
 * * `same_site` - The SameSite policy to apply to the cookie.
 * 
 * # Returns
 * A `String` representing the value of the session cookie.
 */
fn session_cookie(token: &str, secure: bool, same_site: AuthCookieSameSite) -> String {
    // Sets the session cookie with the specified token and attributes:
    // - HttpOnly: The cookie is inaccessible to JavaScript.
    // - SameSite: The configured cross-site policy.
    // - Path=/ : The cookie is valid for the entire site.
    // - Max-Age: The cookie's lifetime in seconds.
    format!(
        "{SESSION_COOKIE_NAME}={token}; HttpOnly; SameSite={}; Path=/; Max-Age={SESSION_MAX_AGE_SECONDS}{}",
        same_site.as_str(),
        secure_attribute(secure)
    )
}

/**
 * Constructs the value for clearing the session cookie.
 * 
 * # Arguments
 * * `secure` - A boolean indicating whether the cookie should be marked as secure.
 * * `same_site` - The SameSite policy used when the cookie was created.
 * 
 * # Returns
 * A `String` representing the value of the session cookie for clearing the session.
 */
fn clear_session_cookie(secure: bool, same_site: AuthCookieSameSite) -> String {
    // Sets the session cookie for clearing the session with the specified attributes:
    // - HttpOnly: The cookie is inaccessible to JavaScript.
    // - SameSite: The same configured policy used when setting the cookie.
    // - Path=/ : The cookie is valid for the entire site.
    // - Max-Age=0: The cookie is immediately expired, effectively clearing it.
    format!(
        "{SESSION_COOKIE_NAME}=; HttpOnly; SameSite={}; Path=/; Max-Age=0{}",
        same_site.as_str(),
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

#[cfg(test)]
mod tests {
    use super::{clear_session_cookie, session_cookie};
    use crate::structs::AuthCookieSameSite;

    #[test]
    fn creates_a_lax_cookie_for_local_development() {
        assert_eq!(
            session_cookie("token", false, AuthCookieSameSite::Lax),
            "sim_session=token; HttpOnly; SameSite=Lax; Path=/; Max-Age=2592000"
        );
    }

    #[test]
    fn creates_a_secure_cross_site_cookie_for_the_desktop_app() {
        assert_eq!(
            session_cookie("token", true, AuthCookieSameSite::None),
            "sim_session=token; HttpOnly; SameSite=None; Path=/; Max-Age=2592000; Secure"
        );
    }

    #[test]
    fn clears_a_cookie_with_the_configured_attributes() {
        assert_eq!(
            clear_session_cookie(true, AuthCookieSameSite::None),
            "sim_session=; HttpOnly; SameSite=None; Path=/; Max-Age=0; Secure"
        );
    }
}
