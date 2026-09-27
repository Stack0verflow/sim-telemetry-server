use argon2::{
    Argon2, PasswordHash, PasswordHasher, PasswordVerifier,
    password_hash::{Error, SaltString},
};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use rand_core::{OsRng, RngCore};
use sha2::{Digest, Sha256};

#[derive(Debug)]
pub struct SecurityError;

/**
 * Hashes a password using the Argon2 algorithm and returns the resulting hash as a string.
 *
 * # Arguments
 * * `password` - The plain text password to be hashed.
 *
 * # Returns
 * The hashed password as a `String` if successful, or an `Error` if hashing fails.
 */
pub fn hash_password_sync(password: &str) -> Result<String, Error> {
    let salt = SaltString::generate(&mut OsRng);

    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|hash| hash.to_string())
}

/**
 * Provides an asynchronous wrapper around the synchronous password hashing function.
 *
 * Sends the synchronous hashing operation to a separate blocking task to avoid blocking the async runtime.
 * This safely exposes the operation to the asynchronous request handlers without blocking it.
 *
 * # Arguments
 * * `password` - The plain text password to be hashed.
 *
 * # Returns
 * The hashed password as a `String` if successful, or a `SecurityError` if hashing fails.
 */
pub async fn hash_password(password: String) -> Result<String, SecurityError> {
    tokio::task::spawn_blocking(move || hash_password_sync(&password))
        .await
        .map_err(|e| {
            tracing::error!(?e, "Password hashing task failed");
            SecurityError
        })?
        .map_err(|e| {
            tracing::error!(?e, "Password hashing failed");
            SecurityError
        })
}

/**
 * Verifies a password against a previously hashed password.
 *
 * # Arguments
 * * `password` - The plain text password to be verified.
 * * `encoded_hash` - The previously hashed password to verify against.
 *
 * # Returns
 * `true` if the password matches the hash, `false` otherwise, or a `SecurityError` if verification fails.
 */
pub async fn verify_password(
    password: String,
    encoded_hash: String,
) -> Result<bool, SecurityError> {
    tokio::task::spawn_blocking(move || {
        let parsed_hash = PasswordHash::new(&encoded_hash)?;

        Ok::<_, Error>(
            Argon2::default()
                .verify_password(password.as_bytes(), &parsed_hash)
                .is_ok(),
        )
    })
    .await
    .map_err(|e| {
        tracing::error!(?e, "Password verification task failed");
        SecurityError
    })?
    .map_err(|e| {
        tracing::error!(?e, "Stored password hash is invalid");
        SecurityError
    })
}

/**
 * Generates a new session token.
 *
 * # Returns
 * A newly generated session token.
 */
pub fn generate_session_token() -> String {
    // Generate a random 32-byte session token
    let mut token = [0_u8; 32];

    // Fill the token with random bytes
    OsRng.fill_bytes(&mut token);

    // Encode the token using URL-safe base64 without padding
    URL_SAFE_NO_PAD.encode(token)
}

/**
 * Hashes a session token using SHA-256.
 *
 * # Arguments
 * * `token` - The session token to be hashed.
 *
 * # Returns
 * The hashed session token as a vector of bytes.
 */
pub fn hash_session_token(token: &str) -> Vec<u8> {
    Sha256::digest(token.as_bytes()).to_vec()
}
