use sqlx::PgPool;

use crate::models::common_data::{Car, Game, Track, TrackLayout};

/**
 * Retrieves all games from the database.
 *
 * # Arguments
 * `pool` - The database connection pool to use for the query.
 *
 * # Returns
 * A vector of `Game` objects, or a `sqlx::Error` if the query fails.
 */
pub async fn get_all_games(pool: &PgPool) -> Result<Vec<Game>, sqlx::Error> {
    sqlx::query_as::<_, Game>(
        r#"
        SELECT id, name, abbreviation
        FROM games
        ORDER BY name, id
        "#,
    )
    .fetch_all(pool)
    .await
}

/**
 * Retrieves all tracks from the database.
 *
 * # Arguments
 * `pool` - The database connection pool to use for the query.
 *
 * # Returns
 * A vector of `Track` objects, or a `sqlx::Error` if the query fails.
 */
pub async fn get_all_tracks(pool: &PgPool) -> Result<Vec<Track>, sqlx::Error> {
    sqlx::query_as::<_, Track>(
        r#"
        SELECT id, name, abbreviation, country, is_clockwise
        FROM tracks
        ORDER BY name, id
        "#,
    )
    .fetch_all(pool)
    .await
}

/**
 * Retrieves all track layouts from the database.
 *
 * # Arguments
 * `pool` - The database connection pool to use for the query.
 *
 * # Returns
 * A vector of `TrackLayout` objects, or a `sqlx::Error` if the query fails.
 */
pub async fn get_all_track_layouts(pool: &PgPool) -> Result<Vec<TrackLayout>, sqlx::Error> {
    sqlx::query_as::<_, TrackLayout>(
        r#"
        SELECT
            track_layouts.id,
            track_layouts.track_id,
            track_layouts.name,
            track_layouts.length,
            track_layouts.turns
        FROM track_layouts
        INNER JOIN tracks ON tracks.id = track_layouts.track_id
        ORDER BY tracks.name, track_layouts.name, track_layouts.id
        "#,
    )
    .fetch_all(pool)
    .await
}

/**
 * Retrieves all cars from the database.
 *
 * # Arguments
 * `pool` - The database connection pool to use for the query.
 *
 * # Returns
 * A vector of `Car` objects, or a `sqlx::Error` if the query fails.
 */
pub async fn get_all_cars(pool: &PgPool) -> Result<Vec<Car>, sqlx::Error> {
    sqlx::query_as::<_, Car>(
        r#"
        SELECT id, name, class
        FROM cars
        ORDER BY name, id
        "#,
    )
    .fetch_all(pool)
    .await
}
