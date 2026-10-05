use std::collections::HashMap;

use sqlx::PgPool;

use crate::{
    models::common_data::{Car, Game, Track, TrackLayout, TrackLayoutNameAndCountry},
    repositories::common_data,
};

#[derive(Clone)]
pub struct CommonDataService {
    db: PgPool,
}

/**
 * Errors that can occur within the `CommonDataService`.
 *
 * # Variants:
 * * `Internal`: An internal error occurred within the service.
*/
pub enum CommonDataServiceError {
    Internal,
}

impl CommonDataService {
    /**
     * Creates a new instance of the `CommonDataService`.
     *
     * # Arguments
     * * `db` - The database connection pool to use for queries.
     *
     * # Returns
     * A new instance of the `CommonDataService`.
     */
    pub fn new(db: PgPool) -> Self {
        Self { db }
    }

    /**
     * Retrieves all games from the database.
     *
     * # Returns
     * A vector of `Game` objects, or a `CommonDataServiceError` if the query fails.
     */
    pub async fn get_all_games(&self) -> Result<Vec<Game>, CommonDataServiceError> {
        common_data::get_all_games(&self.db)
            .await
            .map_err(database_error)
    }

    /**
     * Retrieves all tracks from the database.
     *
     * # Returns
     * A vector of `Track` objects, or a `CommonDataServiceError` if the query fails.
     */
    pub async fn get_all_tracks(&self) -> Result<Vec<Track>, CommonDataServiceError> {
        common_data::get_all_tracks(&self.db)
            .await
            .map_err(database_error)
    }

    /**
     * Retrieves all track layouts from the database.
     *
     * # Returns
     * A vector of `TrackLayout` objects, or a `CommonDataServiceError` if the query fails.
     */
    pub async fn get_all_track_layouts(&self) -> Result<Vec<TrackLayout>, CommonDataServiceError> {
        common_data::get_all_track_layouts(&self.db)
            .await
            .map_err(database_error)
    }

    /**
     * Retrieves all track layouts with their display name and country.
     *
     * A GP layout uses the track abbreviation as its display name. Other layouts append the
     * layout name in parentheses.
     *
     * # Returns
     * A vector of `TrackLayoutNameAndCountry` objects, or a `CommonDataServiceError` if either
     * query fails or the data is inconsistent.
     */
    pub async fn get_all_track_layout_cards(
        &self,
    ) -> Result<Vec<TrackLayoutNameAndCountry>, CommonDataServiceError> {
        // fetch all tracks and track layouts concurrently
        // `try_join!` is used to fetch all tracks and track layouts concurrently, so that both queries are
        // executed in parallel for efficiency.
        let (tracks, track_layouts) = tokio::try_join!(
            common_data::get_all_tracks(&self.db),
            common_data::get_all_track_layouts(&self.db),
        )
            .map_err(database_error)?;

        // create a hashmap of tracks by their ID for quick lookup
        let tracks_by_id = tracks
            .into_iter()
            .map(|track| (track.id, (track.abbreviation, track.country)))
            .collect::<HashMap<_, _>>();

        // create a vector of `TrackLayoutNameAndCountry` objects
        track_layouts
            .into_iter()
            .map(|track_layout| {
                // get the track name and country for the current track layout if it exists
                let (track_name, country) =
                    tracks_by_id.get(&track_layout.track_id).ok_or_else(|| {
                        tracing::error!(
                            track_layout_id = %track_layout.id,
                            track_id = %track_layout.track_id,
                            "Track layout references an unknown track"
                        );
                        CommonDataServiceError::Internal
                    })?;

                let name = track_layout_card_name(track_name, &track_layout.name);

                Ok(TrackLayoutNameAndCountry {
                    name,
                    country: country.clone(),
                })
            })
            .collect()
    }

    /**
     * Retrieves all cars from the database.
     *
     * # Returns
     * A vector of `Car` objects, or a `CommonDataServiceError` if the query fails.
     */
    pub async fn get_all_cars(&self) -> Result<Vec<Car>, CommonDataServiceError> {
        common_data::get_all_cars(&self.db)
            .await
            .map_err(database_error)
    }
}

/**
 * Creates the display name for a track layout card based on the track name and layout name.
 * If the track layout name is "GP", only the track name is used as the display name.
 * Else the display name is a combination of the track name and the track layout name in the
 * format "Track Name (Layout Name)".
 * 
 * # Arguments
 * * `track_name` - The name of the track.
 * * `track_layout_name` - The name of the track layout.
 *
 * # Returns
 * The display name for the track layout card.
 */
fn track_layout_card_name(track_name: &str, track_layout_name: &str) -> String {
    if track_layout_name == "GP" {
        track_name.to_owned()
    } else {
        format!("{track_name} ({track_layout_name})")
    }
}

/**
 * Converts a `sqlx::Error` into a `CommonDataServiceError`.
 *
 * # Arguments
 * * `error` - The `sqlx::Error` to convert.
 *
 * # Returns
 * The corresponding `CommonDataServiceError`.
 */
fn database_error(error: sqlx::Error) -> CommonDataServiceError {
    tracing::error!(?error, "Common data database operation failed");
    CommonDataServiceError::Internal
}

#[cfg(test)]
mod tests {
    use super::track_layout_card_name;

    #[test]
    fn formats_track_layout_card_names() {
        assert_eq!(track_layout_card_name("Monza", "GP"), "Monza");
        assert_eq!(track_layout_card_name("Nürburgring", "GP"), "Nürburgring");
        assert_eq!(
            track_layout_card_name("Nürburgring", "24H"),
            "Nürburgring (24H)"
        );
        assert_eq!(
            track_layout_card_name("Paul Ricard", "Without Mistral"),
            "Paul Ricard (Without Mistral)"
        );
        assert_eq!(
            track_layout_card_name("Red Bull Ring", "GP"),
            "Red Bull Ring"
        );
    }
}
