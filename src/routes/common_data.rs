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
