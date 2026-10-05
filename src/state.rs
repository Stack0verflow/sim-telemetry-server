use sqlx::PgPool;

use crate::{auth::AuthService, services::{common_data::CommonDataService, setup::SetupService}};

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub auth: AuthService,
    pub common_data: CommonDataService,
    pub setup: SetupService,
    pub frontend_origin: String,
    pub auth_cookie_secure: bool,
}
