use chrono::{Duration, Utc};
use email_address::EmailAddress;
use sqlx::PgPool;
use uuid::Uuid;

use crate::security;

use super::{
    models::{AuthenticatedUser, LoginRequest, NewSession, NewUser, PublicUser, SignupRequest},
    repository::{self, InsertUserError},
};

/// The lifetime of a session (from login time to expiration) in days.
const SESSION_LIFETIME_DAYS: i64 = 30;

#[derive(Clone)]
pub struct AuthService {
    db: PgPool,
    dummy_password_hash: String,
}

/**
 * Errors that can occur within the `AuthService`.
 *
 * # Variants
 * * `Validation` - Indicates a validation error with a specific message and field.
 * * `UsernameTaken` - Indicates that the username is already taken.
 * * `EmailTaken` - Indicates that the email is already taken.
 * * `InvalidCredentials` - Indicates that the provided credentials are invalid.
 * * `Unauthenticated` - Indicates that the user is not authenticated.
 * * `Internal` - Indicates an internal server error.
 */
pub enum AuthServiceError {
    Validation {
        message: &'static str,
        field: &'static str,
    },
    UsernameTaken,
    EmailTaken,
    InvalidCredentials,
    Unauthenticated,
    Internal,
}

impl AuthService {
    /**
     * Creates a new instance of the `AuthService`.
     *
     * # Arguments
     * * `db` - The database connection pool to use for queries.
     * * `dummy_password_hash` - A dummy password hash used for timing attack prevention.
     *
     * # Returns
     * A new instance of the `AuthService`.
     */
    pub fn new(db: PgPool, dummy_password_hash: String) -> Self {
        Self {
            db,
            dummy_password_hash,
        }
    }

    /**
     * Signs up a new user with the provided signup request.
     *
     * # Arguments
     * * `request` - The signup request containing user details.
     *
     * # Returns
     * A result containing the authenticated user if successful, or an `AuthServiceError` otherwise.
     */
    pub async fn signup(&self, request: SignupRequest) -> Result<AuthenticatedUser, AuthServiceError> {
        let validated = validate_signup(request)?;
        let password_hash = security::hash_password(validated.password)
            .await
            .map_err(|_| AuthServiceError::Internal)?;
        let session_token = security::generate_session_token();
        let token_hash = security::hash_session_token(&session_token);
        let user_id = Uuid::new_v4();

        let mut transaction = self.db.begin()
            .await
            .map_err(database_error)?;

        let user = repository::insert_user(
            &mut *transaction,
            NewUser {
                id: user_id,
                username: &validated.username,
                email: &validated.email,
                password_hash: &password_hash,
            },
        )
            .await
            .map_err(insert_user_error)?;

        repository::insert_session(
            &mut *transaction,
            NewSession {
                token_hash: &token_hash,
                user_id: user.id,
                expires_at: session_expiry(),
            },
        )
            .await
            .map_err(database_error)?;

        transaction.commit()
            .await
            .map_err(database_error)?;

        self.cleanup_expired_sessions()
            .await;

        Ok(AuthenticatedUser {
            user: PublicUser::from(user),
            session_token,
        })
    }

    /**
     * Logs in a user with the provided login request.
     *
     * # Arguments
     * * `request` - The login request containing user credentials.
     *
     * # Returns
     * A result containing the authenticated user if successful, or an `AuthServiceError` otherwise.
     */
    pub async fn login(&self, request: LoginRequest) -> Result<AuthenticatedUser, AuthServiceError> {
        let user = repository::find_user_by_username(&self.db, request.username.trim())
            .await
            .map_err(database_error)?;
        let hash_to_verify = user
            .as_ref()
            .map(|user| user.password_hash.clone())
            .unwrap_or_else(|| self.dummy_password_hash.clone());

        let password_valid = security::verify_password(request.password, hash_to_verify)
            .await
            .map_err(|_| AuthServiceError::Internal)?;
        let user = match (user, password_valid) {
            (Some(user), true) => user,
            _ => return Err(AuthServiceError::InvalidCredentials),
        };

        let session_token = security::generate_session_token();
        let token_hash = security::hash_session_token(&session_token);
        repository::insert_session(
            &self.db,
            NewSession {
                token_hash: &token_hash,
                user_id: user.id,
                expires_at: session_expiry(),
            },
        )
            .await
            .map_err(database_error)?;

        self.cleanup_expired_sessions()
            .await;

        Ok(AuthenticatedUser {
            user: PublicUser::from(user),
            session_token,
        })
    }

    /**
     * Retrieves the currently authenticated user based on the provided session token.
     *
     * # Arguments
     * * `session_token` - The session token of the currently authenticated user.
     *
     * # Returns
     * A result containing the public user information if the session is valid, or an `AuthServiceError` otherwise.
     */
    pub async fn current_user(&self, session_token: &str) -> Result<PublicUser, AuthServiceError> {
        let token_hash = security::hash_session_token(session_token);
        let user = repository::find_user_by_session(&self.db, &token_hash)
            .await
            .map_err(database_error)?
            .ok_or(AuthServiceError::Unauthenticated)?;

        Ok(PublicUser::from(user))
    }

    /**
     * Logs out the currently authenticated user by deleting their session.
     *
     * # Arguments
     * * `session_token` - The session token of the currently authenticated user.
     *
     * # Returns
     * A result indicating success or an `AuthServiceError` if the operation fails.
     */
    pub async fn logout(&self, session_token: Option<&str>) -> Result<(), AuthServiceError> {
        if let Some(session_token) = session_token {
            let token_hash = security::hash_session_token(session_token);
            repository::delete_session(&self.db, &token_hash)
                .await
                .map_err(database_error)?;
        }

        Ok(())
    }

    /**
     * Cleans up expired authentication sessions from the database.
     * This function is called internally and does not return an error to the caller.
     */
    async fn cleanup_expired_sessions(&self) {
        if let Err(error) = repository::delete_expired_sessions(&self.db).await {
            tracing::warn!(?error, "Could not clean up expired authentication sessions");
        }
    }
}

/**
 * Represents a validated signup request with a username, email and password.
 */
struct ValidatedSignup {
    username: String,
    email: String,
    password: String,
}

/**
 * Validates a signup request.
 *
 * # Arguments
 * * `request` - The signup request to validate.
 *
 * # Returns
 * A `ValidatedSignup` if the request is valid, or an `AuthServiceError` if validation fails.
 */
fn validate_signup(request: SignupRequest) -> Result<ValidatedSignup, AuthServiceError> {
    let username = request.username.trim().to_string();
    let username_length = username.chars().count();

    if username_length < 5 {
        return Err(validation(
            "Username must be at least 5 characters long",
            "username",
        ));
    }
    if username_length > 64 {
        return Err(validation(
            "Username must be no more than 64 characters long",
            "username",
        ));
    }

    let email = request.email.trim().to_lowercase();

    if email.len() > 254 || !EmailAddress::is_valid(&email) {
        return Err(validation(
            "A valid email address is required",
            "email"
        ));
    }

    if request.password != request.password_confirmation {
        return Err(validation(
            "Password and confirmation password do not match",
            "passwordConfirmation",
        ));
    }

    validate_password(&request.password)?;

    Ok(ValidatedSignup {
        username,
        email,
        password: request.password,
    })
}

/**
 * Validates a password according to the defined security rules.
 *
 * # Arguments
 * * `password` - The password to validate.
 *
 * # Returns
 * `Ok(())` if the password is valid, or an `AuthServiceError` if validation fails.
 */
fn validate_password(password: &str) -> Result<(), AuthServiceError> {
    let length = password.chars().count();

    if !(8..=128).contains(&length) {
        return Err(validation(
            "Password must be between 8 and 128 characters long",
            "password",
        ));
    }

    let has_lowercase = password
        .chars()
        .any(|character| character.is_ascii_lowercase());
    let has_uppercase = password
        .chars()
        .any(|character| character.is_ascii_uppercase());
    let has_number = password
        .chars()
        .any(|character| character.is_ascii_digit());
    let has_special = password
        .chars()
        .any(|character| !character.is_ascii_alphanumeric());

    if !(has_lowercase && has_uppercase && has_number && has_special) {
        return Err(validation(
            "Password must contain a lowercase letter, uppercase letter, number and special character",
            "password",
        ));
    }

    Ok(())
}

/**
 * Creates a validation error for the authentication service.
 *
 * # Arguments
 * * `message` - The validation error message.
 * * `field` - The field associated with the validation error.
 *
 * # Returns
 * An `AuthServiceError` representing the validation error.
 */
fn validation(message: &'static str, field: &'static str) -> AuthServiceError {
    AuthServiceError::Validation { message, field }
}

/**
 * Calculates the session expiry date based on the current time and the defined session lifetime.
 *
 * # Returns
 * The calculated session expiry date.
 */
fn session_expiry() -> chrono::DateTime<Utc> {
    Utc::now() + Duration::days(SESSION_LIFETIME_DAYS)
}

/**
 * Converts an `InsertUserError` into an `AuthServiceError`.
 *
 * # Arguments
 * * `error` - The `InsertUserError` to convert.
 *
 * # Returns
 * The corresponding `AuthServiceError`.
 */
fn insert_user_error(error: InsertUserError) -> AuthServiceError {
    match error {
        InsertUserError::UsernameTaken => AuthServiceError::UsernameTaken,
        InsertUserError::EmailTaken => AuthServiceError::EmailTaken,
        InsertUserError::Database(error) => database_error(error),
    }
}

/**
 * Converts a `sqlx::Error` into an `AuthServiceError`.
 *
 * # Arguments
 * * `error` - The `sqlx::Error` to convert.
 *
 * # Returns
 * The corresponding `AuthServiceError`.
 */
fn database_error(error: sqlx::Error) -> AuthServiceError {
    tracing::error!(?error, "Authentication database operation failed");
    AuthServiceError::Internal
}
