pub mod auth;
pub mod common_data;
pub mod health;
pub mod leaderboard;
pub mod session;
pub mod setup;

use axum::Router;

use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .nest("/api/auth", auth::router())
        .nest(
        "/api",
        health::router()
            .merge(common_data::router())
            .merge(leaderboard::router())
            .merge(session::router())
            .merge(setup::router()),
        )
}

#[cfg(test)]
mod tests {
    use axum::{
        Router,
        body::Body,
        http::{Request, StatusCode},
    };
    use sqlx::PgPool;
    use tower::ServiceExt;

    use super::router;
    use crate::{
        auth::AuthService,
        services::{
            common_data::CommonDataService, leaderboard::LeaderboardService,
            session::SessionService, setup::SetupService,
        },
        state::AppState,
        structs::AuthCookieSameSite,
    };

    #[sqlx::test]
    async fn top_level_router_exposes_every_api_group_under_the_expected_prefix(
        pool: PgPool,
    ) -> sqlx::Result<()> {
        let app = test_app(pool);

        for uri in [
            "/api/health",
            "/api/games",
            "/api/leaderboards/options",
            "/api/sessions/public",
            "/api/setups/public",
        ] {
            let response = get(&app, uri).await;
            assert_eq!(response.status(), StatusCode::OK, "uri: {uri}");
        }

        let auth_response = get(&app, "/api/auth/me").await;
        assert_eq!(auth_response.status(), StatusCode::UNAUTHORIZED);

        assert_eq!(get(&app, "/health").await.status(), StatusCode::NOT_FOUND);
        assert_eq!(
            get(&app, "/api/auth/health").await.status(),
            StatusCode::NOT_FOUND
        );

        Ok(())
    }

    /**
     * Returns a test application router with the given database pool.
     *
     * # Arguments
     * * `pool` - The database connection pool to be used by the application.
     *
     * # Returns
     * The constructed application router.
     */
    fn test_app(pool: PgPool) -> Router {
        let state = AppState {
            db: pool.clone(),
            auth: AuthService::new(pool.clone(), "unused-test-password-hash".to_string()),
            common_data: CommonDataService::new(pool.clone()),
            leaderboard: LeaderboardService::new(pool.clone()),
            session: SessionService::new(pool.clone()),
            setup: SetupService::new(pool),
            frontend_origins: Vec::new(),
            auth_cookie_secure: false,
            auth_cookie_same_site: AuthCookieSameSite::Lax,
        };

        router().with_state(state)
    }

    /**
     * Sends a GET request to the specified URI using the provided application router.
     *
     * # Arguments
     * * `app` - The application router to handle the request.
     * * `uri` - The URI for the GET request.
     *
     * # Returns
     * The HTTP response from the router.
     */
    async fn get(app: &Router, uri: &str) -> axum::response::Response {
        app.clone()
            .oneshot(
                Request::builder()
                    .uri(uri)
                    .body(Body::empty())
                    .expect("test request should be valid"),
            )
            .await
            .expect("router request should complete")
    }
}
