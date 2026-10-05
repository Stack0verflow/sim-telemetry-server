use sqlx::PgPool;
use std::collections::HashMap;
use uuid::Uuid;

use crate::models::setup::{Setup, SetupValue, SetupValueWithoutId, SetupWithValues};

/**
 * Retrieves all setups and their values from the database.
 *
 * # Arguments
 * * `pool` - The database connection pool to use for the queries.
 *
 * # Returns
 * All setups with their associated values, or the database error that occurred.
 */
pub async fn get_all_setups(pool: &PgPool) -> Result<Vec<SetupWithValues>, sqlx::Error> {
    let setups = sqlx::query_as::<_, Setup>(
        r#"
        SELECT
            id,
            name,
            user_id,
            game_id,
            track_id,
            car_id,
            conditions,
            source_path,
            values_hash,
            created_at,
            last_updated_at,
            is_public
        FROM setups
        ORDER BY last_updated_at DESC, id
        "#,
    )
        .fetch_all(pool)
        .await?;

    attach_values(pool, setups)
        .await
}

/**
 * Retrieves all public setups and their values from the database.
 *
 * # Arguments
 * * `pool` - The database connection pool to use for the queries.
 *
 * # Returns
 * All public setups with their associated values, or the database error that occurred.
 */
pub async fn get_all_public_setups(pool: &PgPool) -> Result<Vec<SetupWithValues>, sqlx::Error> {
    let setups = sqlx::query_as::<_, Setup>(
        r#"
        SELECT
            id,
            name,
            user_id,
            game_id,
            track_id,
            car_id,
            conditions,
            source_path,
            values_hash,
            created_at,
            last_updated_at,
            is_public
        FROM setups
        WHERE is_public = TRUE
        ORDER BY last_updated_at DESC, id
        "#,
    )
        .fetch_all(pool)
        .await?;

    attach_values(pool, setups)
        .await
}

/**
 * Retrieves all setups belonging to the given user and their values from the database.
 *
 * # Arguments
 * * `pool` - The database connection pool to use for the queries.
 * * `user_id` - The ID of the user whose setups should be retrieved.
 *
 * # Returns
 * The user's setups with their associated values if the user exists, or the database error that occurred.
 */
pub async fn get_all_setups_by_user(
    pool: &PgPool,
    user_id: Uuid,
) -> Result<Option<Vec<SetupWithValues>>, sqlx::Error> {
    if !is_user_exists(pool, user_id).await {
        return Ok(None);
    }

    let setups = sqlx::query_as::<_, Setup>(
        r#"
        SELECT
            id,
            name,
            user_id,
            game_id,
            track_id,
            car_id,
            conditions,
            source_path,
            values_hash,
            created_at,
            last_updated_at,
            is_public
        FROM setups
        WHERE user_id = $1
        ORDER BY last_updated_at DESC, id
        "#,
    )
        .bind(user_id)
        .fetch_all(pool)
        .await?;

    attach_values(pool, setups)
        .await
        .map(Some)
}

/**
 * Retrieves all public setups belonging to the given user and their values from the database.
 *
 * # Arguments
 * * `pool` - The database connection pool to use for the queries.
 * * `user_id` - The ID of the user whose public setups should be retrieved.
 *
 * # Returns
 * The user's public setups with their associated values if the user exists, or the database
 * error that occurred.
 */
pub async fn get_all_public_setups_by_user(
    pool: &PgPool,
    user_id: Uuid,
) -> Result<Option<Vec<SetupWithValues>>, sqlx::Error> {
    if !is_user_exists(pool, user_id).await {
        return Ok(None);
    }

    let setups = sqlx::query_as::<_, Setup>(
        r#"
        SELECT
            id,
            name,
            user_id,
            game_id,
            track_id,
            car_id,
            conditions,
            source_path,
            values_hash,
            created_at,
            last_updated_at,
            is_public
        FROM setups
        WHERE user_id = $1 AND is_public = TRUE
        ORDER BY last_updated_at DESC, id
        "#,
    )
        .bind(user_id)
        .fetch_all(pool)
        .await?;

    attach_values(pool, setups)
        .await
        .map(Some)
}

/**
 * Retrieves a setup and its values by ID.
 *
 * # Arguments
 * * `pool` - The database connection pool to use for the queries.
 * * `setup_id` - The ID of the setup to retrieve.
 *
 * # Returns
 * The setup with its associated values if found, or the database error that occurred.
 */
pub async fn get_setup_by_id(
    pool: &PgPool,
    setup_id: Uuid,
) -> Result<Option<SetupWithValues>, sqlx::Error> {
    let setup = sqlx::query_as::<_, Setup>(
        r#"
        SELECT
            id,
            name,
            user_id,
            game_id,
            track_id,
            car_id,
            conditions,
            source_path,
            values_hash,
            created_at,
            last_updated_at,
            is_public
        FROM setups
        WHERE id = $1
        "#,
    )
        .bind(setup_id)
        .fetch_optional(pool)
        .await?;

    let Some(setup) = setup else {
        return Ok(None);
    };

    let mut setups_with_values = attach_values(pool, vec![setup]).await?;

    Ok(setups_with_values.pop())
}

/**
 * Checks if a user exists in the database by their ID.
 *
 * # Arguments
 * * `pool` - The database connection pool to use for the query.
 * * `user_id` - The ID of the user to check for existence.
 *
 * # Returns
 * `true` if the user exists, `false` otherwise.
 */
async fn is_user_exists(pool: &PgPool, user_id: Uuid) -> bool {
    sqlx::query_scalar::<_, bool>(
        r#"
        SELECT EXISTS(
            SELECT 1
            FROM users
            WHERE id = $1
        )
        "#,
    )
        .bind(user_id)
        .fetch_one(pool)
        .await
        .unwrap_or(false)
}

/**
 * Loads and attaches values for the supplied vector of `Setup` instances.
 *
 * # Arguments
 * * `pool` - The database connection pool to use for the queries.
 * * `setups` - A vector of setups for which to load and attach values.
 *
 * # Returns
 * A vector of `SetupWithValues` with their associated values, or the database error that occurred.
 */
async fn attach_values(
    pool: &PgPool,
    setups: Vec<Setup>,
) -> Result<Vec<SetupWithValues>, sqlx::Error> {
    if setups.is_empty() {
        return Ok(Vec::new());
    }

    let setup_ids: Vec<Uuid> = setups.iter().map(|setup| setup.id).collect();
    let values = sqlx::query_as::<_, SetupValue>(
        r#"
        SELECT setup_id, category, key, value, additional_value, unit
        FROM setup_values
        WHERE setup_id = ANY($1)
        ORDER BY setup_id, category, key
        "#,
    )
        .bind(&setup_ids)
        .fetch_all(pool)
        .await?;

    let mut values_by_setup: HashMap<Uuid, Vec<SetupValueWithoutId>> = HashMap::new();
    for value in values {
        values_by_setup
            .entry(value.setup_id)
            .or_default()
            .push(SetupValueWithoutId {
                category: value.category,
                key: value.key,
                value: value.value,
                additional_value: value.additional_value,
                unit: value.unit,
            });
    }

    Ok(setups
        .into_iter()
        .map(|setup| {
            let values = values_by_setup.remove(&setup.id).unwrap_or_default();
            SetupWithValues { setup, values }
        })
        .collect())
}
