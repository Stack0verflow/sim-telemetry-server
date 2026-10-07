use serde::Serialize;
use std::str::FromStr;

#[derive(Serialize)]
pub struct HealthResponse {
    pub status: &'static str,
}

#[derive(Clone)]
pub struct Config {
    pub server_host: String,
    pub server_port: u16,
    pub frontend_origins: Vec<String>,
    pub database_url: String,
    pub auth_cookie_secure: bool,
    pub auth_cookie_same_site: AuthCookieSameSite,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AuthCookieSameSite {
    Strict,
    Lax,
    None,
}

impl AuthCookieSameSite {
    /**
     * Returns the string representation of the `AuthCookieSameSite` variant.
     */
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Strict => "Strict",
            Self::Lax => "Lax",
            Self::None => "None",
        }
    }
}

impl FromStr for AuthCookieSameSite {
    type Err = &'static str;

    /**
     * Parses a string into an `AuthCookieSameSite` variant.
     *
     * # Arguments
     * * `value` - A string representation of the `AuthCookieSameSite` variant.
     *
     * # Returns
     * A result containing the corresponding `AuthCookieSameSite` variant or an error message.
     */
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        if value.eq_ignore_ascii_case("strict") {
            Ok(Self::Strict)
        } else if value.eq_ignore_ascii_case("lax") {
            Ok(Self::Lax)
        } else if value.eq_ignore_ascii_case("none") {
            Ok(Self::None)
        } else {
            Err("AUTH_COOKIE_SAME_SITE must be Strict, Lax, or None")
        }
    }
}
