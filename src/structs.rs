use serde::Serialize;

#[derive(Serialize)]
pub struct HealthResponse {
    pub status: &'static str,
}

#[derive(Clone)]
pub struct Config {
    pub server_host: String,
    pub server_port: u16,
    pub frontend_origin: String,
    pub database_url: String,
    pub auth_cookie_secure: bool,
}
