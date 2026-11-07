use std::env;

use crate::structs::{AuthCookieSameSite, Config};

impl Config {
    pub fn from_env() -> Self {
        Self::from_lookup(|key| env::var(key).ok())
    }

    /**
     * Constructs a `Config` instance by looking up environment variables using the provided closure.
     *
     * # Arguments
     * * `lookup` - A closure that takes an environment variable key and returns an optional value.
     *
     * # Returns
     * The constructed `Config` instance.
     */
    fn from_lookup(mut lookup: impl FnMut(&str) -> Option<String>) -> Self {
        let frontend_origins = lookup("FRONTEND_ORIGINS")
            .or_else(|| lookup("FRONTEND_ORIGIN"))
            .unwrap_or_else(|| "http://localhost:4200".to_string());
        let frontend_origins = parse_frontend_origins(&frontend_origins);

        let auth_cookie_secure = lookup("AUTH_COOKIE_SECURE")
            .unwrap_or_else(|| "false".to_string())
            .parse()
            .expect("AUTH_COOKIE_SECURE must be true or false");
        let auth_cookie_same_site = lookup("AUTH_COOKIE_SAME_SITE")
            .unwrap_or_else(|| "Lax".to_string())
            .parse()
            .expect("AUTH_COOKIE_SAME_SITE must be Strict, Lax, or None");

        assert!(
            auth_cookie_same_site != AuthCookieSameSite::None || auth_cookie_secure,
            "AUTH_COOKIE_SECURE must be true when AUTH_COOKIE_SAME_SITE is None"
        );

        Self {
            server_host: lookup("SERVER_HOST")
                .unwrap_or_else(|| "0.0.0.0".to_string()),
            server_port: lookup("SERVER_PORT")
                .unwrap_or_else(|| "3000".to_string())
                .parse()
                .expect("SERVER_PORT must be a number"),
            frontend_origins,
            database_url: lookup("DATABASE_URL")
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
    use crate::structs::{AuthCookieSameSite, Config};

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

    #[test]
    fn loads_defaults_when_only_database_url_is_configured() {
        let config = config_from(&[("DATABASE_URL", "postgres://database.test/app")]);

        assert_eq!(config.server_host, "0.0.0.0");
        assert_eq!(config.server_port, 3000);
        assert_eq!(config.frontend_origins, vec!["http://localhost:4200"]);
        assert_eq!(config.database_url, "postgres://database.test/app");
        assert!(!config.auth_cookie_secure);
        assert_eq!(config.auth_cookie_same_site, AuthCookieSameSite::Lax);
    }

    #[test]
    fn loads_explicit_server_origin_and_cookie_settings() {
        let config = config_from(&[
            ("SERVER_HOST", "127.0.0.1"),
            ("SERVER_PORT", "4242"),
            (
                "FRONTEND_ORIGINS",
                "https://app.example.test/, tauri://localhost",
            ),
            ("FRONTEND_ORIGIN", "https://legacy.example.test"),
            ("DATABASE_URL", "postgres://database.test/app"),
            ("AUTH_COOKIE_SECURE", "true"),
            ("AUTH_COOKIE_SAME_SITE", "None"),
        ]);

        assert_eq!(config.server_host, "127.0.0.1");
        assert_eq!(config.server_port, 4242);
        assert_eq!(
            config.frontend_origins,
            vec!["https://app.example.test", "tauri://localhost"]
        );
        assert_eq!(config.database_url, "postgres://database.test/app");
        assert!(config.auth_cookie_secure);
        assert_eq!(config.auth_cookie_same_site, AuthCookieSameSite::None);
    }

    #[test]
    fn supports_the_legacy_single_frontend_origin() {
        let config = config_from(&[
            ("FRONTEND_ORIGIN", "https://legacy.example.test/"),
            ("DATABASE_URL", "postgres://database.test/app"),
        ]);

        assert_eq!(config.frontend_origins, vec!["https://legacy.example.test"]);
    }

    #[test]
    #[should_panic(expected = "SERVER_PORT must be a number")]
    fn rejects_a_non_numeric_server_port() {
        config_from(&[
            ("SERVER_PORT", "not-a-port"),
            ("DATABASE_URL", "postgres://database.test/app"),
        ]);
    }

    #[test]
    #[should_panic(expected = "AUTH_COOKIE_SECURE must be true or false")]
    fn rejects_an_invalid_secure_cookie_setting() {
        config_from(&[
            ("DATABASE_URL", "postgres://database.test/app"),
            ("AUTH_COOKIE_SECURE", "sometimes"),
        ]);
    }

    #[test]
    #[should_panic(expected = "AUTH_COOKIE_SAME_SITE must be Strict, Lax, or None")]
    fn rejects_an_invalid_same_site_setting() {
        config_from(&[
            ("DATABASE_URL", "postgres://database.test/app"),
            ("AUTH_COOKIE_SAME_SITE", "invalid"),
        ]);
    }

    #[test]
    #[should_panic(expected = "AUTH_COOKIE_SECURE must be true when AUTH_COOKIE_SAME_SITE is None")]
    fn rejects_an_insecure_cross_site_cookie() {
        config_from(&[
            ("DATABASE_URL", "postgres://database.test/app"),
            ("AUTH_COOKIE_SAME_SITE", "None"),
        ]);
    }

    #[test]
    #[should_panic(expected = "DATABASE_URL must be set")]
    fn requires_a_database_url() {
        config_from(&[]);
    }

    /**
     * Constructs a `Config` instance from the given key-value pairs.
     *
     * # Arguments
     * * `values` - A slice of key-value pairs representing environment variables.
     *
     * # Returns
     * The constructed `Config` instance.
     */
    fn config_from(values: &[(&str, &str)]) -> Config {
        Config::from_lookup(|key| {
            values
                .iter()
                .find(|(name, _)| *name == key)
                .map(|(_, value)| (*value).to_string())
        })
    }
}
