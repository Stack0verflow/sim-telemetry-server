use sqlx::PgPool;

use crate::auth::AuthService;

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub auth: AuthService,
    pub frontend_origin: String,
    pub auth_cookie_secure: bool,
}
