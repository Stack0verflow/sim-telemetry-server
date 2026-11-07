use axum::{Json, Router, extract::State, routing::get};

use crate::{
    error::ApiError,
    models::common_data::{Car, Game, Track, TrackLayout, TrackLayoutNameAndCountry},
    services::common_data::CommonDataServiceError,
    state::AppState,
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/games", get(get_all_games))
        .route("/tracks", get(get_all_tracks))
        .route("/track-layouts", get(get_all_track_layouts))
        .route("/cars", get(get_all_cars))
        .route("/track-layout-cards", get(get_all_track_layout_cards))
}

/**
 * Retrieves all games from the database.
 * 
 * # Arguments
 * * `state` - The application state containing the common data service.
 * 
 * # Returns
 * A JSON response containing a vector of `Game` objects, or an `ApiError` if the query fails.
 */
async fn get_all_games(State(state): State<AppState>) -> Result<Json<Vec<Game>>, ApiError> {
    state.common_data.get_all_games()
        .await
        .map(Json)
        .map_err(service_error)
}

/**
 * Retrieves all tracks from the database.
 * 
 * # Arguments
 * * `state` - The application state containing the common data service.
 * 
 * # Returns
 * A JSON response containing a vector of `Track` objects, or an `ApiError` if the query fails.
 */
async fn get_all_tracks(State(state): State<AppState>) -> Result<Json<Vec<Track>>, ApiError> {
    state.common_data.get_all_tracks()
        .await
        .map(Json)
        .map_err(service_error)
}

/**
 * Retrieves all track layouts from the database.
 * 
 * # Arguments
 * * `state` - The application state containing the common data service.
 * 
 * # Returns
 * A JSON response containing a vector of `TrackLayout` objects, or an `ApiError` if the query fails.
 */
async fn get_all_track_layouts(State(state): State<AppState>) -> Result<Json<Vec<TrackLayout>>, ApiError> {
    state.common_data.get_all_track_layouts()
        .await
        .map(Json)
        .map_err(service_error)
}

/**
 * Retrieves all track layout cards from the database. This is only needed for displaying track layout information with their corresponding country.
 * 
 * # Arguments
 * * `state` - The application state containing the common data service.
 * 
 * # Returns
 * A JSON response containing a vector of `TrackLayoutNameAndCountry` objects, or an `ApiError` if the query fails.
 */
async fn get_all_track_layout_cards(State(state): State<AppState>) -> Result<Json<Vec<TrackLayoutNameAndCountry>>, ApiError> {
    state.common_data.get_all_track_layout_cards()
        .await
        .map(Json)
        .map_err(service_error)
}

/**
 * Retrieves all cars from the database.
 * 
 * # Arguments
 * * `state` - The application state containing the common data service.
 * 
 * # Returns
 * A JSON response containing a vector of `Car` objects, or an `ApiError` if the query fails.
 */
async fn get_all_cars(State(state): State<AppState>) -> Result<Json<Vec<Car>>, ApiError> {
    state.common_data.get_all_cars()
        .await
        .map(Json)
        .map_err(service_error)
}

/**
 * Converts a `CommonDataServiceError` into an `ApiError`.
 * 
 * # Arguments
 * * `error` - The `CommonDataServiceError` instance to be converted.
 * 
 * # Returns
 * The corresponding `ApiError`.
 */
fn service_error(error: CommonDataServiceError) -> ApiError {
    match error {
        CommonDataServiceError::Internal => ApiError::internal(),
    }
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
    async fn endpoints_return_seeded_common_data(
        pool: PgPool,
    ) -> sqlx::Result<()> {
        let app = test_app(pool.clone());

        let games = get_json(&app, "/games").await;
        assert_eq!(games.as_array().map(Vec::len), Some(row_count(&pool, "games").await?));
        let acc = find_by_field(&games, "abbreviation", "ACC");
        assert_eq!(acc["name"], "Assetto Corsa Competizione");
        assert_eq!(acc["id"], "333a5bc5-6cd8-409d-bff3-2e6dc696bddf");

        let tracks = get_json(&app, "/tracks").await;
        assert_eq!(tracks.as_array().map(Vec::len), Some(row_count(&pool, "tracks").await?));
        let cota = find_by_field(&tracks, "abbreviation", "COTA");
        assert_eq!(cota["country"], "United States");
        assert_eq!(cota["isClockwise"], false);

        let layouts = get_json(&app, "/track-layouts").await;
        assert_eq!(
            layouts.as_array().map(Vec::len),
            Some(row_count(&pool, "track_layouts").await?)
        );
        let barcelona = find_by_field(&layouts, "id", "6dc49cc9-df54-4c36-a524-9bbd028fb821");
        assert_eq!(barcelona["trackId"], "ae1a0c44-2df2-4335-8cba-541fa1873ddc");
        assert_eq!(barcelona["name"], "GP");
        assert_eq!(barcelona["length"], 4655);
        assert_eq!(barcelona["turns"], 16);

        let cars = get_json(&app, "/cars").await;
        assert_eq!(cars.as_array().map(Vec::len), Some(row_count(&pool, "cars").await?));
        let bmw = find_by_field(&cars, "id", "bmw_m4_gt3");
        assert_eq!(bmw["name"], "BMW M4 GT3");
        assert_eq!(bmw["class"], "GT3");

        let cards = get_json(&app, "/track-layout-cards").await;
        assert_eq!(cards.as_array().map(Vec::len), layouts.as_array().map(Vec::len));
        let barcelona_card = find_by_field(&cards, "name", "Barcelona");
        assert_eq!(barcelona_card["country"], "Spain");
        let paul_ricard_card = find_by_field(&cards, "name", "Paul Ricard (Without Mistral)");
        assert_eq!(paul_ricard_card["country"], "France");

        Ok(())
    }

    #[sqlx::test]
    async fn database_failures_return_an_internal_error(pool: PgPool) -> sqlx::Result<()> {
        let app = test_app(pool.clone());
        pool.close().await;

        let response = app
            .oneshot(
                Request::builder()
                    .uri("/games")
                    .body(Body::empty())
                    .expect("test request should be valid"),
            )
            .await
            .expect("common-data request should complete");
        assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(response_json(response).await["error"]["code"], "INTERNAL_ERROR");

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
     * Sends a GET request to the specified URI and returns the JSON response.
     *
     * # Arguments
     * * `app` - The application router to send the request to.
     * * `uri` - The URI to send the GET request to.
     *
     * # Returns
     * The parsed JSON value from the response.
     */
    async fn get_json(app: &Router, uri: &str) -> Value {
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri(uri)
                    .body(Body::empty())
                    .expect("test request should be valid"),
            )
            .await
            .expect("common-data request should complete");
        assert_eq!(response.status(), StatusCode::OK);
        response_json(response).await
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

    /**
     * Retrieves the row count for a specified table in the database.
     *
     * # Arguments
     * * `pool` - The database connection pool to execute the query.
     * * `table` - The name of the table to count rows from.
     *
     * # Returns
     * The number of rows in the specified table.
     */
    async fn row_count(pool: &PgPool, table: &str) -> sqlx::Result<usize> {
        let query = match table {
            "games" => "SELECT COUNT(*) FROM games",
            "tracks" => "SELECT COUNT(*) FROM tracks",
            "track_layouts" => "SELECT COUNT(*) FROM track_layouts",
            "cars" => "SELECT COUNT(*) FROM cars",
            _ => unreachable!("test only requests audited table names"),
        };
        let count: i64 = sqlx::query_scalar(query).fetch_one(pool).await?;
        Ok(count as usize)
    }

    /**
     * Finds an item in a JSON array by a specific field value.
     *
     * # Arguments
     * * `items` - The JSON array to search within.
     * * `field` - The field name to match against.
     * * `expected` - The expected value of the field.
     *
     * # Returns
     * A reference to the JSON value that matches the specified field and value.
     */
    fn find_by_field<'a>(items: &'a Value, field: &str, expected: &str) -> &'a Value {
        items
            .as_array()
            .expect("response should be an array")
            .iter()
            .find(|item| item[field] == expected)
            .expect("expected seeded record should be present")
    }
}
