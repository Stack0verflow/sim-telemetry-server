use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    models::leaderboard::{
        LeaderboardFilter, LeaderboardOptionsResponse, LeaderboardRequest, LeaderboardResponse,
    },
    repositories::leaderboard,
};

#[derive(Clone)]
pub struct LeaderboardService {
    db: PgPool,
}

/**
 * Errors that can occur within the `LeaderboardService`.
 *
 * # Variants
 * - `Validation`: Indicates a validation error occurred, such as missing or invalid input.
 * - `Internal`: An internal error occurred within the service.
 */
#[derive(Debug)]
pub enum LeaderboardServiceError {
    Validation {
        message: &'static str,
        field: &'static str,
    },
    Internal,
}

impl LeaderboardService {
    /**
     * Creates a new instance of the `LeaderboardService`.
     *
     * # Arguments
     * * `db` - The database connection pool to use for queries.
     *
     * # Returns
     * A new instance of the `LeaderboardService`.
     */
    pub fn new(db: PgPool) -> Self {
        Self { db }
    }

    /**
     * Retrieves the available leaderboard category options.
     *
     * # Returns
     * A `LeaderboardOptionsResponse` containing the available categories.
     */
    pub async fn get_options(&self) -> Result<LeaderboardOptionsResponse, LeaderboardServiceError> {
        leaderboard::get_options(&self.db)
            .await
            .map(|categories| LeaderboardOptionsResponse { categories })
            .map_err(database_error)
    }

    /**
     * Retrieves the leaderboard based on the provided filters.
     *
     * # Arguments
     * * `query` - The leaderboard request containing filter criteria.
     *
     * # Returns
     * A `LeaderboardResponse` containing the leaderboard entries.
     */
    pub async fn get_leaderboard(
        &self,
        query: LeaderboardRequest,
    ) -> Result<LeaderboardResponse, LeaderboardServiceError> {
        let query = ValidatedLeaderboardQuery::try_from(query)?;

        let (Ok(game_id), Ok(layout_id)) = (
            Uuid::parse_str(&query.game_id),
            Uuid::parse_str(&query.layout_id),
        ) else {
            return Ok(empty_leaderboard());
        };

        leaderboard::get_leaderboard(
            &self.db,
            &LeaderboardFilter {
                game_id,
                layout_id,
                car_class: query.car_class,
                conditions: query.conditions,
                offset: query.offset,
                limit: query.limit,
            },
        )
            .await
            .map_err(database_error)
    }
}

struct ValidatedLeaderboardQuery {
    game_id: String,
    layout_id: String,
    car_class: String,
    conditions: String,
    offset: i64,
    limit: i64,
}

impl TryFrom<LeaderboardRequest> for ValidatedLeaderboardQuery {
    type Error = LeaderboardServiceError;

    /**
     * Tries to convert a `LeaderboardRequest` into a `ValidatedLeaderboardQuery`.
     *
     * # Arguments
     * * `query` - The leaderboard request to validate and convert.
     *
     * # Returns
     * A `ValidatedLeaderboardQuery` object if the input is valid,
     * or a `LeaderboardServiceError` if validation fails.
     */
    fn try_from(query: LeaderboardRequest) -> Result<Self, Self::Error> {
        let game_id = required_string(query.game_id, "gameId", "Game ID")?;
        let layout_id = required_string(query.layout_id, "layoutId", "Layout ID")?;
        let car_class = required_string(query.car_class, "carClass", "Car class")?;
        let conditions = required_string(query.conditions, "conditions", "Conditions")?;
        let offset = required_integer(query.offset, "offset", "Offset")?;
        let limit = required_integer(query.limit, "limit", "Limit")?;

        if offset < 0 {
            return Err(validation_error("Offset must be zero or greater", "offset"));
        }
        if !(1..=100).contains(&limit) {
            return Err(validation_error("Limit must be between 1 and 100", "limit"));
        }

        Ok(Self {
            game_id,
            layout_id,
            car_class,
            conditions,
            offset,
            limit,
        })
    }
}

/**
 * Checks that a required string field is present and non-empty.
 *
 * # Arguments
 * * `value` - The optional string value to validate.
 * * `field` - The name of the field being validated.
 * * `label` - The human-readable label for the field.
 *
 * # Returns
 * The original string value if it's valid,
 * or a `LeaderboardServiceError` if the validation fails.
 */
fn required_string(
    value: Option<String>,
    field: &'static str,
    label: &'static str,
) -> Result<String, LeaderboardServiceError> {
    let value = value.ok_or_else(|| validation_error(required_message(label), field))?;

    if value.trim().is_empty() {
        return Err(validation_error(non_empty_message(label), field));
    }

    Ok(value)
}

/**
 * Checks that a required integer field is present and valid.
 *
 * # Arguments
 * * `value` - The optional string value to validate.
 * * `field` - The name of the field being validated.
 * * `label` - The human-readable label for the field.
 *
 * # Returns
 * The parsed integer value if it's valid,
 * or a `LeaderboardServiceError` if the validation fails.
 */
fn required_integer(
    value: Option<String>,
    field: &'static str,
    label: &'static str,
) -> Result<i64, LeaderboardServiceError> {
    let value = value.ok_or_else(|| validation_error(required_message(label), field))?;

    value.parse::<i64>()
        .map_err(|_| validation_error(integer_message(label), field))
}

fn required_message(label: &str) -> &'static str {
    match label {
        "Game ID" => "Game ID is required",
        "Layout ID" => "Layout ID is required",
        "Car class" => "Car class is required",
        "Conditions" => "Conditions are required",
        "Offset" => "Offset is required",
        "Limit" => "Limit is required",
        _ => "Value is required",
    }
}

fn non_empty_message(label: &str) -> &'static str {
    match label {
        "Game ID" => "Game ID must not be empty",
        "Layout ID" => "Layout ID must not be empty",
        "Car class" => "Car class must not be empty",
        "Conditions" => "Conditions must not be empty",
        _ => "Value must not be empty",
    }
}

fn integer_message(label: &str) -> &'static str {
    match label {
        "Offset" => "Offset must be an integer",
        "Limit" => "Limit must be an integer",
        _ => "Value must be an integer",
    }
}

/**
 * Creates a validation error for a given message and field.
 */
fn validation_error(message: &'static str, field: &'static str) -> LeaderboardServiceError {
    LeaderboardServiceError::Validation { message, field }
}

/**
 * Creates an empty `LeaderboardResponse`.
 */
fn empty_leaderboard() -> LeaderboardResponse {
    LeaderboardResponse {
        entries: Vec::new(),
        total: 0,
    }
}

/**
 * Creates a database error for a given SQLx error.
 */
fn database_error(error: sqlx::Error) -> LeaderboardServiceError {
    tracing::error!(?error, "Leaderboard database operation failed");
    LeaderboardServiceError::Internal
}

#[cfg(test)]
mod tests {
    use super::{LeaderboardServiceError, ValidatedLeaderboardQuery};
    use crate::models::leaderboard::LeaderboardRequest;

    /**
     * Creates a valid `LeaderboardRequest` object.
     */
    fn valid_query() -> LeaderboardRequest {
        LeaderboardRequest {
            game_id: Some("game".into()),
            layout_id: Some("layout".into()),
            car_class: Some("GT3".into()),
            conditions: Some("dry".into()),
            offset: Some("0".into()),
            limit: Some("50".into()),
        }
    }

    #[test]
    fn validates_pagination_ranges() {
        for (offset, limit, field) in [
            ("-1", "50", "offset"),
            ("0", "0", "limit"),
            ("0", "101", "limit"),
            ("zero", "50", "offset"),
            ("0", "many", "limit"),
        ] {
            let mut query = valid_query();
            query.offset = Some(offset.into());
            query.limit = Some(limit.into());

            assert!(matches!(
                ValidatedLeaderboardQuery::try_from(query),
                Err(LeaderboardServiceError::Validation {
                    field: actual_field,
                    ..
                }) if actual_field == field
            ));
        }
    }

    #[test]
    fn rejects_missing_or_blank_category_fields() {
        let mut missing_game = valid_query();
        missing_game.game_id = None;
        assert!(matches!(
            ValidatedLeaderboardQuery::try_from(missing_game),
            Err(LeaderboardServiceError::Validation {
                field: "gameId",
                ..
            })
        ));

        let mut blank_conditions = valid_query();
        blank_conditions.conditions = Some("   ".into());
        assert!(matches!(
            ValidatedLeaderboardQuery::try_from(blank_conditions),
            Err(LeaderboardServiceError::Validation {
                field: "conditions",
                ..
            })
        ));
    }
}
