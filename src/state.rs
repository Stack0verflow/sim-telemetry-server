use sqlx::PgPool;

use crate::{
    auth::AuthService,
    services::{
        common_data::CommonDataService, leaderboard::LeaderboardService, session::SessionService,
        setup::SetupService,
    },
    structs::AuthCookieSameSite,
};

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub auth: AuthService,
    pub common_data: CommonDataService,
    pub leaderboard: LeaderboardService,
    pub session: SessionService,
    pub setup: SetupService,
    pub frontend_origins: Vec<String>,
    pub auth_cookie_secure: bool,
    pub auth_cookie_same_site: AuthCookieSameSite,
}
