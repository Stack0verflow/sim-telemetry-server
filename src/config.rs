use std::env;

use crate::structs::{AuthCookieSameSite, Config};

impl Config {
    pub fn from_env() -> Self {
        let frontend_origins = env::var("FRONTEND_ORIGINS")
            .or_else(|_| env::var("FRONTEND_ORIGIN"))
            .unwrap_or_else(|_| "http://localhost:4200".to_string());
        let frontend_origins = parse_frontend_origins(&frontend_origins);

        let auth_cookie_secure = env::var("AUTH_COOKIE_SECURE")
            .unwrap_or_else(|_| "false".to_string())
            .parse()
            .expect("AUTH_COOKIE_SECURE must be true or false");
        let auth_cookie_same_site = env::var("AUTH_COOKIE_SAME_SITE")
            .unwrap_or_else(|_| "Lax".to_string())
            .parse()
            .expect("AUTH_COOKIE_SAME_SITE must be Strict, Lax, or None");

        assert!(
            auth_cookie_same_site != AuthCookieSameSite::None || auth_cookie_secure,
            "AUTH_COOKIE_SECURE must be true when AUTH_COOKIE_SAME_SITE is None"
        );

        Self {
            server_host: env::var("SERVER_HOST")
                .unwrap_or_else(|_| "0.0.0.0".to_string()),
            server_port: env::var("SERVER_PORT")
                .unwrap_or_else(|_| "3000".to_string())
                .parse()
                .expect("SERVER_PORT must be a number"),
            frontend_origins,
            database_url: env::var("DATABASE_URL")
                .expect("DATABASE_URL must be set"),
            auth_cookie_secure,
            auth_cookie_same_site,
        }
    }
}

/**
 * Parses a comma-separated list of frontend origins, normalizes them by trimming
 * whitespace and trailing slashes, and removes duplicates.
 *
 * # Arguments
 * * `value` - A comma-separated list of frontend origins.
 * 
 * # Returns
 * A vector of normalized and deduplicated frontend origins.
 * 
 * # Panics
 * Panics if the resulting list of origins is empty.
 */
fn parse_frontend_origins(value: &str) -> Vec<String> {
    let mut origins = Vec::new();

    for origin in value.split(',') {
        let origin = origin.trim().trim_end_matches('/');
        if !origin.is_empty() && !origins.iter().any(|existing| existing == origin) {
            origins.push(origin.to_string());
        }
    }

    assert!(
        !origins.is_empty(),
        "FRONTEND_ORIGINS must contain at least one origin"
    );

    origins
}

#[cfg(test)]
mod tests {
    use super::parse_frontend_origins;

    #[test]
    fn parses_normalizes_and_deduplicates_frontend_origins() {
        assert_eq!(
            parse_frontend_origins(
                " http://localhost:4200/, http://tauri.localhost, http://localhost:4200 "
            ),
            vec![
                "http://localhost:4200".to_string(),
                "http://tauri.localhost".to_string(),
            ]
        );
    }

    #[test]
    #[should_panic(expected = "FRONTEND_ORIGINS must contain at least one origin")]
    fn rejects_an_empty_frontend_origin_list() {
        parse_frontend_origins(" , ");
    }
}
