use sqlx::PgPool;

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub frontend_origin: String,
    pub auth_cookie_secure: bool,
    pub dummy_password_hash: String,
}
