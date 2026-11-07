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

    use super::{clear_session_cookie, router, session_cookie};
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

    const FRONTEND_ORIGIN: &str = "http://frontend.test";
    const OLD_PASSWORD: &str = "OldPassword1!";
    const NEW_PASSWORD: &str = "NewPassword2@";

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

    #[sqlx::test]
    async fn authentication_workflow_updates_credentials_and_revokes_sessions(
        pool: PgPool,
    ) -> sqlx::Result<()> {
        let app = test_app(pool.clone());

        let signup_response = app
            .clone()
            .oneshot(json_request(
                Method::POST,
                "/signup",
                json!({
                    "username": "driver-one",
                    "email": "Driver@One.Example",
                    "password": OLD_PASSWORD,
                    "passwordConfirmation": OLD_PASSWORD,
                }),
                None,
                Some(FRONTEND_ORIGIN),
            ))
            .await
            .expect("signup request should complete");
        assert_eq!(signup_response.status(), StatusCode::CREATED);

        let signup_cookie = response_cookie(&signup_response);
        let signup_body = response_json(signup_response).await;
        assert_eq!(signup_body["user"]["username"], "driver-one");
        assert_eq!(signup_body["user"]["email"], "driver@one.example");

        let me_response = app
            .clone()
            .oneshot(request(Method::GET, "/me", Some(&signup_cookie), None))
            .await
            .expect("current-user request should complete");
        assert_eq!(me_response.status(), StatusCode::OK);
        assert_eq!(
            response_json(me_response).await["user"]["username"],
            "driver-one"
        );

        let profile_response = app
            .clone()
            .oneshot(json_request(
                Method::PATCH,
                "/change/profile",
                json!({
                    "username": "renamed-driver",
                    "email": "renamed@example.test",
                }),
                Some(&signup_cookie),
                Some(FRONTEND_ORIGIN),
            ))
            .await
            .expect("profile update request should complete");
        assert_eq!(profile_response.status(), StatusCode::OK);

        let profile_body = response_json(profile_response).await;
        assert_eq!(profile_body["user"]["username"], "renamed-driver");
        assert_eq!(profile_body["user"]["email"], "renamed@example.test");

        let second_login_response = app
            .clone()
            .oneshot(json_request(
                Method::POST,
                "/login",
                json!({
                    "username": "renamed-driver",
                    "password": OLD_PASSWORD,
                }),
                None,
                Some(FRONTEND_ORIGIN),
            ))
            .await
            .expect("login request should complete");
        assert_eq!(second_login_response.status(), StatusCode::OK);

        let second_cookie = response_cookie(&second_login_response);

        let password_response = app
            .clone()
            .oneshot(json_request(
                Method::PATCH,
                "/change/password",
                json!({
                    "currentPassword": OLD_PASSWORD,
                    "newPassword": NEW_PASSWORD,
                    "passwordConfirmation": NEW_PASSWORD,
                }),
                Some(&signup_cookie),
                Some(FRONTEND_ORIGIN),
            ))
            .await
            .expect("password update request should complete");
        assert_eq!(password_response.status(), StatusCode::NO_CONTENT);

        let revoked_session_response = app
            .clone()
            .oneshot(request(Method::GET, "/me", Some(&second_cookie), None))
            .await
            .expect("revoked-session request should complete");
        assert_error(
            revoked_session_response,
            StatusCode::UNAUTHORIZED,
            "UNAUTHENTICATED",
        )
        .await;

        let old_password_response = app
            .clone()
            .oneshot(json_request(
                Method::POST,
                "/login",
                json!({
                    "username": "renamed-driver",
                    "password": OLD_PASSWORD,
                }),
                None,
                Some(FRONTEND_ORIGIN),
            ))
            .await
            .expect("old-password login request should complete");
        assert_error(
            old_password_response,
            StatusCode::UNAUTHORIZED,
            "INVALID_CREDENTIALS",
        )
        .await;

        let new_password_response = app
            .clone()
            .oneshot(json_request(
                Method::POST,
                "/login",
                json!({
                    "username": "renamed-driver",
                    "password": NEW_PASSWORD,
                }),
                None,
                Some(FRONTEND_ORIGIN),
            ))
            .await
            .expect("new-password login request should complete");
        assert_eq!(new_password_response.status(), StatusCode::OK);

        let new_password_cookie = response_cookie(&new_password_response);

        let logout_response = app
            .clone()
            .oneshot(request(
                Method::POST,
                "/logout",
                Some(&new_password_cookie),
                Some(FRONTEND_ORIGIN),
            ))
            .await
            .expect("logout request should complete");
        assert_eq!(logout_response.status(), StatusCode::NO_CONTENT);
        assert!(
            logout_response
                .headers()
                .get(header::SET_COOKIE)
                .and_then(|value| value.to_str().ok())
                .is_some_and(|cookie| cookie.starts_with("sim_session=;"))
        );

        let logged_out_response = app
            .oneshot(request(
                Method::GET,
                "/me",
                Some(&new_password_cookie),
                None,
            ))
            .await
            .expect("logged-out session request should complete");
        assert_error(
            logged_out_response,
            StatusCode::UNAUTHORIZED,
            "UNAUTHENTICATED",
        )
        .await;

        Ok(())
    }

    #[sqlx::test]
    async fn authentication_endpoints_reject_invalid_and_conflicting_requests(
        pool: PgPool,
    ) -> sqlx::Result<()> {
        let app = test_app(pool);

        let bad_origin_response = app
            .clone()
            .oneshot(json_request(
                Method::POST,
                "/signup",
                signup_body("first-driver", "first@example.test"),
                None,
                Some("http://untrusted.test"),
            ))
            .await
            .expect("bad-origin request should complete");
        assert_error(
            bad_origin_response,
            StatusCode::FORBIDDEN,
            "ORIGIN_NOT_ALLOWED",
        )
        .await;

        let malformed_response = app
            .clone()
            .oneshot(raw_json_request(Method::POST, "/signup", "{", None))
            .await
            .expect("malformed request should complete");
        assert_error(
            malformed_response,
            StatusCode::BAD_REQUEST,
            "INVALID_REQUEST",
        )
        .await;

        let invalid_signup_response = app
            .clone()
            .oneshot(json_request(
                Method::POST,
                "/signup",
                signup_body("tiny", "first@example.test"),
                None,
                Some(FRONTEND_ORIGIN),
            ))
            .await
            .expect("invalid signup request should complete");
        assert_error_field(
            invalid_signup_response,
            StatusCode::BAD_REQUEST,
            "VALIDATION_ERROR",
            "username",
        )
        .await;

        let first_signup_response = app
            .clone()
            .oneshot(json_request(
                Method::POST,
                "/signup",
                signup_body("first-driver", "first@example.test"),
                None,
                Some(FRONTEND_ORIGIN),
            ))
            .await
            .expect("first signup request should complete");
        assert_eq!(first_signup_response.status(), StatusCode::CREATED);

        let first_cookie = response_cookie(&first_signup_response);

        let duplicate_username_response = app
            .clone()
            .oneshot(json_request(
                Method::POST,
                "/signup",
                signup_body("FIRST-DRIVER", "different@example.test"),
                None,
                Some(FRONTEND_ORIGIN),
            ))
            .await
            .expect("duplicate-username request should complete");
        assert_error(
            duplicate_username_response,
            StatusCode::CONFLICT,
            "USERNAME_TAKEN",
        )
        .await;

        let duplicate_email_response = app
            .clone()
            .oneshot(json_request(
                Method::POST,
                "/signup",
                signup_body("second-driver", "FIRST@EXAMPLE.TEST"),
                None,
                Some(FRONTEND_ORIGIN),
            ))
            .await
            .expect("duplicate-email request should complete");
        assert_error(
            duplicate_email_response,
            StatusCode::CONFLICT,
            "EMAIL_TAKEN",
        )
        .await;

        let wrong_login_response = app
            .clone()
            .oneshot(json_request(
                Method::POST,
                "/login",
                json!({ "username": "missing-driver", "password": OLD_PASSWORD }),
                None,
                Some(FRONTEND_ORIGIN),
            ))
            .await
            .expect("wrong-login request should complete");
        assert_error(
            wrong_login_response,
            StatusCode::UNAUTHORIZED,
            "INVALID_CREDENTIALS",
        )
        .await;

        let empty_profile_response = app
            .clone()
            .oneshot(json_request(
                Method::PATCH,
                "/change/profile",
                json!({}),
                Some(&first_cookie),
                Some(FRONTEND_ORIGIN),
            ))
            .await
            .expect("empty-profile request should complete");
        assert_error_field(
            empty_profile_response,
            StatusCode::BAD_REQUEST,
            "VALIDATION_ERROR",
            "profile",
        )
        .await;

        let wrong_password_response = app
            .clone()
            .oneshot(json_request(
                Method::PATCH,
                "/change/password",
                json!({
                    "currentPassword": "WrongPassword3#",
                    "newPassword": NEW_PASSWORD,
                    "passwordConfirmation": NEW_PASSWORD,
                }),
                Some(&first_cookie),
                Some(FRONTEND_ORIGIN),
            ))
            .await
            .expect("wrong-current-password request should complete");
        assert_error_field(
            wrong_password_response,
            StatusCode::UNAUTHORIZED,
            "INVALID_CURRENT_PASSWORD",
            "currentPassword",
        )
        .await;

        let missing_session_response = app
            .oneshot(request(Method::GET, "/me", None, None))
            .await
            .expect("missing-session request should complete");
        assert_error(
            missing_session_response,
            StatusCode::UNAUTHORIZED,
            "UNAUTHENTICATED",
        )
        .await;

        Ok(())
    }

    #[sqlx::test]
    async fn authentication_validates_credentials_and_profile_conflicts(
        pool: PgPool,
    ) -> sqlx::Result<()> {
        let app = test_app(pool.clone());
        let long_username = "x".repeat(65);
        let invalid_signups = [
            (
                json!({
                    "username": "valid-driver",
                    "email": "valid@example.test",
                    "password": OLD_PASSWORD,
                    "passwordConfirmation": "DifferentPassword2@",
                }),
                "passwordConfirmation",
            ),
            (
                json!({
                    "username": long_username,
                    "email": "valid@example.test",
                    "password": OLD_PASSWORD,
                    "passwordConfirmation": OLD_PASSWORD,
                }),
                "username",
            ),
            (
                json!({
                    "username": "valid-driver",
                    "email": "not-an-email",
                    "password": OLD_PASSWORD,
                    "passwordConfirmation": OLD_PASSWORD,
                }),
                "email",
            ),
            (
                json!({
                    "username": "valid-driver",
                    "email": "valid@example.test",
                    "password": "Short1!",
                    "passwordConfirmation": "Short1!",
                }),
                "password",
            ),
            (
                json!({
                    "username": "valid-driver",
                    "email": "valid@example.test",
                    "password": "alllowercase",
                    "passwordConfirmation": "alllowercase",
                }),
                "password",
            ),
        ];

        for (body, field) in invalid_signups {
            let response = app
                .clone()
                .oneshot(json_request(
                    Method::POST,
                    "/signup",
                    body,
                    None,
                    Some(FRONTEND_ORIGIN),
                ))
                .await
                .expect("invalid signup request should complete");
            assert_error_field(
                response,
                StatusCode::BAD_REQUEST,
                "VALIDATION_ERROR",
                field,
            )
            .await;
        }

        let signup_response = app
            .clone()
            .oneshot(json_request(
                Method::POST,
                "/signup",
                signup_body("profile-owner", "owner@example.test"),
                None,
                Some(FRONTEND_ORIGIN),
            ))
            .await
            .expect("owner signup request should complete");
        assert_eq!(signup_response.status(), StatusCode::CREATED);
        let owner_cookie = response_cookie(&signup_response);

        sqlx::query(
            r#"
            INSERT INTO users (id, username, email, password_hash)
            VALUES ($1, 'existing-driver', 'existing@example.test', 'unused-test-password-hash')
            "#,
        )
        .bind(Uuid::new_v4())
        .execute(&pool)
        .await?;

        for (body, code, field) in [
            (
                json!({ "username": "EXISTING-DRIVER" }),
                "USERNAME_TAKEN",
                "username",
            ),
            (
                json!({ "email": "EXISTING@EXAMPLE.TEST" }),
                "EMAIL_TAKEN",
                "email",
            ),
        ] {
            let response = app
                .clone()
                .oneshot(json_request(
                    Method::PATCH,
                    "/change/profile",
                    body,
                    Some(&owner_cookie),
                    Some(FRONTEND_ORIGIN),
                ))
                .await
                .expect("conflicting profile request should complete");
            assert_error_field(response, StatusCode::CONFLICT, code, field).await;
        }

        for (body, field) in [
            (
                json!({
                    "currentPassword": OLD_PASSWORD,
                    "newPassword": NEW_PASSWORD,
                    "passwordConfirmation": "DifferentPassword3#",
                }),
                "passwordConfirmation",
            ),
            (
                json!({
                    "currentPassword": OLD_PASSWORD,
                    "newPassword": OLD_PASSWORD,
                    "passwordConfirmation": OLD_PASSWORD,
                }),
                "newPassword",
            ),
            (
                json!({
                    "currentPassword": OLD_PASSWORD,
                    "newPassword": "weakpassword",
                    "passwordConfirmation": "weakpassword",
                }),
                "newPassword",
            ),
        ] {
            let response = app
                .clone()
                .oneshot(json_request(
                    Method::PATCH,
                    "/change/password",
                    body,
                    Some(&owner_cookie),
                    Some(FRONTEND_ORIGIN),
                ))
                .await
                .expect("invalid password-change request should complete");
            assert_error_field(
                response,
                StatusCode::BAD_REQUEST,
                "VALIDATION_ERROR",
                field,
            )
            .await;
        }

        Ok(())
    }

    /**
     * Returns a test application router with the given database pool.
     *
     * # Arguments
     * * `pool` - The database connection pool to be used by the application.
     *
     * # Returns
     * The constructed application router.
     */
    fn test_app(pool: PgPool) -> Router {
        let dummy_password_hash =
            security::hash_password_sync("DummyPassword1!").expect("dummy password should hash");
        let state = AppState {
            db: pool.clone(),
            auth: AuthService::new(pool.clone(), dummy_password_hash),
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
     * Returns the JSON body for a signup request with the given username and email.
     *
     * # Arguments
     * * `username` - The username for the signup request.
     * * `email` - The email for the signup request.
     *
     * # Returns
     * The JSON value representing the signup request body.
     */
    fn signup_body(username: &str, email: &str) -> Value {
        json!({
            "username": username,
            "email": email,
            "password": OLD_PASSWORD,
            "passwordConfirmation": OLD_PASSWORD,
        })
    }

    /**
     * Returns the JSON body for a request with the given method, URI, cookie and origin.
     *
     * # Arguments
     * * `method` - The HTTP method for the request.
     * * `uri` - The URI for the request.
     * * `cookie` - An optional cookie to include in the request headers.
     * * `origin` - An optional origin to include in the request headers.
     *
     * # Returns
     * The constructed HTTP request with an empty body.
     */
    fn request(
        method: Method,
        uri: &str,
        cookie: Option<&str>,
        origin: Option<&str>,
    ) -> Request<Body> {
        request_builder(method, uri, cookie, origin)
            .body(Body::empty())
            .expect("test request should be valid")
    }

    /**
     * Returns a JSON request with the given method, URI, body, cookie and origin.
     *
     * # Arguments
     * * `method` - The HTTP method for the request.
     * * `uri` - The URI for the request.
     * * `body` - The JSON body as a `Value`.
     * * `cookie` - An optional cookie to include in the request headers.
     * * `origin` - An optional origin to include in the request headers.
     *
     * # Returns
     * The constructed HTTP request with the JSON body.
     */
    fn json_request(
        method: Method,
        uri: &str,
        body: Value,
        cookie: Option<&str>,
        origin: Option<&str>,
    ) -> Request<Body> {
        request_builder(method, uri, cookie, origin)
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(body.to_string()))
            .expect("test request should be valid")
    }

    /**
     * Returns a raw JSON request with the given method, URI, body and cookie.
     *
     * # Arguments
     * * `method` - The HTTP method for the request.
     * * `uri` - The URI for the request.
     * * `body` - The raw JSON body as a string.
     * * `cookie` - An optional cookie to include in the request headers.
     *
     * # Returns
     * The constructed HTTP request with the JSON body.
     */
    fn raw_json_request(
        method: Method,
        uri: &str,
        body: &str,
        cookie: Option<&str>,
    ) -> Request<Body> {
        request_builder(method, uri, cookie, Some(FRONTEND_ORIGIN))
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(body.to_string()))
            .expect("test request should be valid")
    }

    /**
     * Returns a request builder with the given method, URI, cookie and origin.
     *
     * # Arguments
     * * `method` - The HTTP method for the request.
     * * `uri` - The URI for the request.
     * * `cookie` - An optional cookie to include in the request headers.
     * * `origin` - An optional origin to include in the request headers.
     *
     * # Returns
     * The constructed request builder.
     */
    fn request_builder(
        method: Method,
        uri: &str,
        cookie: Option<&str>,
        origin: Option<&str>,
    ) -> axum::http::request::Builder {
        let mut builder = Request::builder().method(method).uri(uri);
        if let Some(cookie) = cookie {
            builder = builder.header(header::COOKIE, cookie);
        }
        if let Some(origin) = origin {
            builder = builder.header(header::ORIGIN, origin);
        }
        builder
    }

    /**
     * Returns the session cookie from the response headers.
     *
     * # Arguments
     * * `response` - The HTTP response from which the session cookie will be extracted.
     *
     * # Returns
     * The session cookie as a string.
     */
    fn response_cookie(response: &Response) -> String {
        response
            .headers()
            .get(header::SET_COOKIE)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.split(';').next())
            .expect("response should set a session cookie")
            .to_string()
    }

    /**
     * Returns the JSON body from the response.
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
     * Asserts that the response has the given status and error code.
     *
     * # Arguments
     * * `response` - The HTTP response to check.
     * * `status` - The expected HTTP status code.
     * * `code` - The expected error code in the response body.
     */
    async fn assert_error(response: Response, status: StatusCode, code: &str) {
        assert_eq!(response.status(), status);
        assert_eq!(response_json(response).await["error"]["code"], code);
    }

    /**
     * Asserts that the response has the given status, error code and field.
     *
     * # Arguments
     * * `response` - The HTTP response to check.
     * * `status` - The expected HTTP status code.
     * * `code` - The expected error code in the response body.
     * * `field` - The expected field in the response body.
     */
    async fn assert_error_field(response: Response, status: StatusCode, code: &str, field: &str) {
        assert_eq!(response.status(), status);
        let body = response_json(response).await;
        assert_eq!(body["error"]["code"], code);
        assert_eq!(body["error"]["field"], field);
    }
}
