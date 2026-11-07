use axum::{Json, Router, extract::State, http::StatusCode, routing::get};

use crate::{state::AppState, structs::HealthResponse};

async fn health() -> Json<HealthResponse> {
    Json(HealthResponse { status: "ok" })
}

async fn database_health(State(state): State<AppState>) -> Result<Json<HealthResponse>, StatusCode> {
    sqlx::query_scalar::<_, i32>("SELECT 1")
        .fetch_one(&state.db)
        .await
        .map(|_| Json(HealthResponse { status: "ok" }))
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/health", get(health))
        .route("/health/database", get(database_health))
}

#[cfg(test)]
mod tests {
    use axum::{
        Router,
        body::{Body, to_bytes},
        http::{Request, StatusCode},
        response::Response,
    };
    use serde_json::Value;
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
    async fn health_endpoints_report_process_and_database_status(
        pool: PgPool,
    ) -> sqlx::Result<()> {
        let app = test_app(pool.clone());

        let process_response = get(&app, "/health").await;
        assert_eq!(process_response.status(), StatusCode::OK);
        assert_eq!(response_json(process_response).await["status"], "ok");

        let database_response = get(&app, "/health/database").await;
        assert_eq!(database_response.status(), StatusCode::OK);
        assert_eq!(response_json(database_response).await["status"], "ok");

        pool.close().await;

        let process_after_close = get(&app, "/health").await;
        assert_eq!(process_after_close.status(), StatusCode::OK);
        assert_eq!(response_json(process_after_close).await["status"], "ok");

        let database_after_close = get(&app, "/health/database").await;
        assert_eq!(database_after_close.status(), StatusCode::SERVICE_UNAVAILABLE);

        Ok(())
    }

    /**
     * Creates a test application router with the given database pool.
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
     * Sends a GET request to the specified URI and returns the HTTP response.
     *
     * # Arguments
     * * `app` - The application router to send the request to.
     * * `uri` - The URI to send the GET request to.
     *
     * # Returns
     * The HTTP response received from the request.
     */
    async fn get(app: &Router, uri: &str) -> Response {
        app.clone()
            .oneshot(
                Request::builder()
                    .uri(uri)
                    .body(Body::empty())
                    .expect("test request should be valid"),
            )
            .await
            .expect("health request should complete")
    }

    /**
     * Parses the JSON body from an HTTP response.
     *
     * # Arguments
     * * `response` - The HTTP response from which the JSON body will be extracted.
     *
     * # Returns
     * The parsed JSON value contained in the response body.
     */
    async fn response_json(response: Response) -> Value {
        let body = to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("response body should be readable");
        serde_json::from_slice(&body).expect("response body should contain valid JSON")
    }
}
