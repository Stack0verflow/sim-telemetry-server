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

#[cfg(test)]
mod tests {
    use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};

    use super::{
        generate_session_token, hash_password, hash_password_sync, hash_session_token,
        verify_password,
    };

    #[tokio::test]
    async fn password_hashes_verify_only_the_original_password() {
        let password = "CorrectHorseBatteryStaple1!";
        let synchronous_hash = hash_password_sync(password).expect("password should hash");
        let asynchronous_hash = hash_password(password.to_string())
            .await
            .expect("password should hash asynchronously");

        assert!(synchronous_hash.starts_with("$argon2"));
        assert!(asynchronous_hash.starts_with("$argon2"));
        assert_ne!(synchronous_hash, asynchronous_hash, "hashes should use unique salts");
        assert!(
            verify_password(password.to_string(), synchronous_hash)
                .await
                .expect("valid hash should be verifiable")
        );
        assert!(
            !verify_password("WrongPassword2@".to_string(), asynchronous_hash)
                .await
                .expect("valid hash should be verifiable")
        );
    }

    #[tokio::test]
    async fn malformed_password_hash_is_rejected() {
        assert!(
            verify_password("password".to_string(), "not-a-password-hash".to_string())
                .await
                .is_err()
        );
    }

    #[test]
    fn session_tokens_are_unique_url_safe_32_byte_values() {
        let first = generate_session_token();
        let second = generate_session_token();

        assert_ne!(first, second);
        assert_eq!(first.len(), 43);
        assert_eq!(second.len(), 43);
        assert!(!first.contains('='));
        assert_eq!(
            URL_SAFE_NO_PAD
                .decode(first)
                .expect("session token should be URL-safe base64")
                .len(),
            32
        );
        assert_eq!(
            URL_SAFE_NO_PAD
                .decode(second)
                .expect("session token should be URL-safe base64")
                .len(),
            32
        );
    }

    #[test]
    fn session_token_hashing_is_deterministic_sha256() {
        let expected = vec![
            0xc1, 0x01, 0xe9, 0x11, 0x46, 0x9c, 0x96, 0x91, 0x71, 0x04, 0x0b, 0x50, 0xd7,
            0x05, 0x43, 0x31, 0x3c, 0xf9, 0x68, 0xfd, 0xef, 0x5b, 0xac, 0xc7, 0x80, 0x77,
            0x6f, 0x8f, 0xb3, 0x99, 0xab, 0x36,
        ];

        assert_eq!(hash_session_token("session-token"), expected);
        assert_eq!(
            hash_session_token("session-token"),
            hash_session_token("session-token")
        );
        assert_ne!(
            hash_session_token("session-token"),
            hash_session_token("different-token")
        );
    }
}
