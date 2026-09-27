use std::env;

use crate::structs::Config;

impl Config {
    pub fn from_env() -> Self {
        Self {
            server_host: env::var("SERVER_HOST")
                .unwrap_or_else(|_| "0.0.0.0".to_string()),
            server_port: env::var("SERVER_PORT")
                .unwrap_or_else(|_| "3000".to_string())
                .parse()
                .expect("SERVER_PORT must be a number"),
            frontend_origin: env::var("FRONTEND_ORIGIN")
                .unwrap_or_else(|_| "http://localhost:4200".to_string())
                .trim_end_matches('/')
                .to_string(),
            database_url: env::var("DATABASE_URL")
                .expect("DATABASE_URL must be set"),
            auth_cookie_secure: env::var("AUTH_COOKIE_SECURE")
                .unwrap_or_else(|_| "false".to_string())
                .parse()
                .expect("AUTH_COOKIE_SECURE must be true or false"),
        }
    }
}
