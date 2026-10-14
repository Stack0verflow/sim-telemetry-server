use sqlx::{PgPool, Postgres, Transaction};
use std::collections::HashMap;
use uuid::Uuid;

use crate::models::setup::{
    Setup, SetupFavoriteResponse, SetupManifest, SetupSyncResult, SetupUpsertRequest, SetupValue, SetupValueRequest, SetupValueWithoutId, SetupVisibilityResponse, SetupWithUsername, SetupWithValues, SyncStatus,
};

/**
 * Errors that can occur while saving one or more setups.
 * 
 * # Variants
 * * `SetupNotOwned` - The setup is not owned by the current user.
 * * `Database` - An error occurred while interacting with the database.
 */
pub enum SaveSetupError {
    SetupNotOwned,
    Database(sqlx::Error),
}

impl From<sqlx::Error> for SaveSetupError {
    /**
     * Converts a `sqlx::Error` into a `SaveSetupError::Database` variant.
     */
    fn from(error: sqlx::Error) -> Self {
        Self::Database(error)
    }
}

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
    let setups = sqlx::query_as::<_, SetupWithUsername>(
        r#"
        SELECT
            setups.id,
            setups.name,
            setups.user_id,
            setups.game_id,
            setups.track_id,
            setups.car_id,
            setups.conditions,
            setups.source_path,
            setups.values_hash,
            setups.created_at,
            setups.last_updated_at,
            setups.is_public,
            users.username
        FROM setups
        INNER JOIN users ON users.id = setups.user_id
        ORDER BY setups.last_updated_at DESC, setups.id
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
    let setups = sqlx::query_as::<_, SetupWithUsername>(
        r#"
        SELECT
            setups.id,
            setups.name,
            setups.user_id,
            setups.game_id,
            setups.track_id,
            setups.car_id,
            setups.conditions,
            setups.source_path,
            setups.values_hash,
            setups.created_at,
            setups.last_updated_at,
            setups.is_public,
            users.username
        FROM setups
        INNER JOIN users ON users.id = setups.user_id
        WHERE setups.is_public = TRUE
        ORDER BY setups.last_updated_at DESC, setups.id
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
 * The user's setups with their associated values if the user exists, `None` if the user does not exist,
 * or the database error that occurred.
 */
pub async fn get_all_setups_by_user(
    pool: &PgPool,
    user_id: Uuid,
) -> Result<Option<Vec<SetupWithValues>>, sqlx::Error> {
    if !is_user_exists(pool, user_id).await? {
        return Ok(None);
    }

    let setups = sqlx::query_as::<_, SetupWithUsername>(
        r#"
        SELECT
            setups.id,
            setups.name,
            setups.user_id,
            setups.game_id,
            setups.track_id,
            setups.car_id,
            setups.conditions,
            setups.source_path,
            setups.values_hash,
            setups.created_at,
            setups.last_updated_at,
            setups.is_public,
            users.username
        FROM setups
        INNER JOIN users ON users.id = setups.user_id
        WHERE setups.user_id = $1
        ORDER BY setups.last_updated_at DESC, setups.id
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
 * The user's public setups with their associated values if the user exists, `None` if the user does not exist,
 * or the database error that occurred.
 */
pub async fn get_all_public_setups_by_user(
    pool: &PgPool,
    user_id: Uuid,
) -> Result<Option<Vec<SetupWithValues>>, sqlx::Error> {
    if !is_user_exists(pool, user_id).await? {
        return Ok(None);
    }

    let setups = sqlx::query_as::<_, SetupWithUsername>(
        r#"
        SELECT
            setups.id,
            setups.name,
            setups.user_id,
            setups.game_id,
            setups.track_id,
            setups.car_id,
            setups.conditions,
            setups.source_path,
            setups.values_hash,
            setups.created_at,
            setups.last_updated_at,
            setups.is_public,
            users.username
        FROM setups
        INNER JOIN users ON users.id = setups.user_id
        WHERE setups.user_id = $1 AND setups.is_public = TRUE
        ORDER BY setups.last_updated_at DESC, setups.id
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
 * Retrieves the synchronization manifests belonging to the given user.
 *
 * # Arguments
 * * `pool` - The database connection pool to use for the query.
 * * `user_id` - The ID of the user whose setup manifests should be retrieved.
 *
 * # Returns
 * The user's setup manifests, or the database error that occurred.
 */
pub async fn get_setup_manifests_by_user(
    pool: &PgPool,
    user_id: Uuid,
) -> Result<Vec<SetupManifest>, sqlx::Error> {
    sqlx::query_as::<_, SetupManifest>(
        r#"
        SELECT
            id,
            name,
            game_id,
            track_id,
            car_id,
            conditions,
            values_hash,
            last_updated_at,
            is_public
        FROM setups
        WHERE user_id = $1
        ORDER BY last_updated_at DESC, id
        "#,
    )
        .bind(user_id)
        .fetch_all(pool)
        .await
}

/**
 * Retrieves all favorite setups and their values belonging to a given user.
 *
 * # Arguments
 * * `pool` - The database connection pool to use for the query.
 * * `user_id` - The ID of the user whose favorite setups should be retrieved.
 *
 * # Returns
 * The user's favorite setups with their associated values if the user exists,
 * or the database error that occurred.
 */
pub async fn get_all_favorite_setups_by_user(
    pool: &PgPool,
    user_id: Uuid,
) -> Result<Vec<SetupWithValues>, sqlx::Error> {
    let setups = sqlx::query_as::<_, SetupWithUsername>(
        r#"
        SELECT
            setups.id,
            setups.name,
            setups.user_id,
            setups.game_id,
            setups.track_id,
            setups.car_id,
            setups.conditions,
            setups.source_path,
            setups.values_hash,
            setups.created_at,
            setups.last_updated_at,
            setups.is_public,
            users.username
        FROM setups
        INNER JOIN users ON users.id = setups.user_id
        INNER JOIN setup_favorites ON setup_favorites.setup_id = setups.id
        WHERE setup_favorites.user_id = $1
        AND (
            setups.is_public = TRUE
            OR setups.user_id = $1
        )
        ORDER BY setup_favorites.created_at DESC, setups.last_updated_at DESC, setups.id
        "#,
    )
        .bind(user_id)
        .fetch_all(pool)
        .await?;

    attach_values(pool, setups)
        .await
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
    let setup = sqlx::query_as::<_, SetupWithUsername>(
        r#"
        SELECT
            setups.id,
            setups.name,
            setups.user_id,
            setups.game_id,
            setups.track_id,
            setups.car_id,
            setups.conditions,
            setups.source_path,
            setups.values_hash,
            setups.created_at,
            setups.last_updated_at,
            setups.is_public,
            users.username
        FROM setups
        INNER JOIN users ON users.id = setups.user_id
        WHERE setups.id = $1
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
 * Toggles the visibility of a setup owned by the given user.
 *
 * # Arguments
 * * `pool` - The database connection pool to use for the query.
 * * `setup_id` - The ID of the setup whose visibility should be toggled.
 * * `user_id` - The ID of the user who must own the setup.
 * * `is_public` - The new visibility status to set for the setup.
 *
 * # Returns
 * The updated visibility information if the setup exists and belongs to the user, or the
 * database error that occurred.
 */
pub async fn toggle_setup_visibility(
    pool: &PgPool,
    setup_id: Uuid,
    user_id: Uuid,
    is_public: bool,
) -> Result<Option<SetupVisibilityResponse>, sqlx::Error> {
    sqlx::query_as::<_, SetupVisibilityResponse>(
        r#"
        UPDATE setups
        SET is_public = $3,
            last_updated_at = CASE
                WHEN is_public IS DISTINCT FROM $3 THEN NOW()
                ELSE last_updated_at
            END
        WHERE id = $1 AND user_id = $2
        RETURNING id, is_public, last_updated_at
        "#,
    )
        .bind(setup_id)
        .bind(user_id)
        .bind(is_public)
        .fetch_optional(pool)
        .await
}

/**
 * Marks a setup as favorite for the given user.
 *
 * # Arguments
 * * `pool` - The database connection pool to use for the query.
 * * `setup_id` - The ID of the setup to be marked as favorite.
 * * `user_id` - The ID of the user who is marking the setup as favorite.
 *
 * # Returns
 * The favorite setup information if the operation was successful,
 * or the database error that occurred.
 */
pub async fn favorite_setup(
    pool: &PgPool,
    setup_id: Uuid,
    user_id: Uuid,
) -> Result<Option<SetupFavoriteResponse>, sqlx::Error> {
    sqlx::query_as::<_, SetupFavoriteResponse>(
        r#"
        INSERT INTO setup_favorites (setup_id, user_id, created_at)
        SELECT setups.id, $2, NOW()
        FROM setups
        WHERE setups.id = $1
        AND (
            setups.is_public = TRUE
            OR setups.user_id = $2
        )
        ON CONFLICT (setup_id, user_id) DO UPDATE
        SET created_at = setup_favorites.created_at
        RETURNING setup_id AS id, TRUE AS is_favorite, created_at
        "#,
    )
        .bind(setup_id)
        .bind(user_id)
        .fetch_optional(pool)
        .await
}

/**
 * Deletes a setup from the user's favorites.
 *
 * # Arguments
 * * `pool` - The database connection pool to use for the query.
 * * `setup_id` - The ID of the setup to be removed from favorites.
 * * `user_id` - The ID of the user who is removing the setup from favorites.
 *
 * # Returns
 * The favorite setup information if the operation was successful,
 * or the database error that occurred.
 */
pub async fn unfavorite_setup(
    pool: &PgPool,
    setup_id: Uuid,
    user_id: Uuid,
) -> Result<Option<SetupFavoriteResponse>, sqlx::Error> {
    sqlx::query_as::<_, SetupFavoriteResponse>(
        r#"
        DELETE FROM setup_favorites
        WHERE setup_id = $1 AND user_id = $2
        RETURNING setup_id AS id, FALSE AS is_favorite, created_at
        "#,
    )
        .bind(setup_id)
        .bind(user_id)
        .fetch_optional(pool)
        .await
}

/**
 * Upserts multiple setups and their values for the given user in a single transaction.
 *
 * A setup owned by another user is never overwritten.
 * Setup synchronization is currently atomic. If any setup fails to be upserted, none of the changes are committed.
 * 
 * # Arguments
 * * `pool` - The database connection pool to use for the transaction.
 * * `requests` - A vector of setup upsert requests to be processed.
 * * `user_id` - The ID of the user who must own the setups.
 *
 * # Returns
 * A vector of `SetupSyncResult` indicating the outcome for each setup, or a `SaveSetupError` if an error occurred.
 */
pub async fn sync_setups(
    pool: &PgPool,
    requests: Vec<SetupUpsertRequest>,
    user_id: Uuid,
) -> Result<Vec<SetupSyncResult>, SaveSetupError> {
    let mut transaction = pool.begin()
        .await?;
    let mut results = Vec::with_capacity(requests.len());

    for request in requests {
        let (setup, status) = upsert_setup_row(&mut transaction, &request, user_id)
            .await?;
        results.push(SetupSyncResult {
            id: setup.id,
            status,
            values_hash: setup.values_hash,
            last_updated_at: setup.last_updated_at,
        });
    }

    transaction.commit()
        .await?;

    Ok(results)
}

/**
 * Upserts one setup and its values for the given user in a single transaction.
 *
 * A setup owned by another user is never overwritten.
 * 
 * # Arguments
 * * `pool` - The database connection pool to use for the transaction.
 * * `request` - The setup upsert request to be processed.
 * * `user_id` - The ID of the user who must own the setup.
 *
 * # Returns
 * The upserted setup along with its values, or a `SaveSetupError` if an error occurred.
 */
pub async fn upsert_setup_with_values(
    pool: &PgPool,
    request: SetupUpsertRequest,
    user_id: Uuid,
) -> Result<SetupSyncResult, SaveSetupError> {
    let mut transaction = pool.begin()
        .await?;
    let (setup, status) = upsert_setup_row(&mut transaction, &request, user_id)
        .await?;

    transaction.commit()
        .await?;

    Ok(SetupSyncResult {
        id: setup.id,
        status,
        values_hash: setup.values_hash,
        last_updated_at: setup.last_updated_at,
    })
}

/**
 * Deletes every setup belonging to the given user. Associated setup values are deleted by the
 * database's cascading foreign key.
 * 
 * # Arguments
 * * `pool` - The database connection pool to use for the transaction.
 * * `user_id` - The ID of the user whose setups should be deleted.
 *
 * # Returns
 * A vector of UUIDs representing the IDs of the deleted setups, or a `sqlx::Error` if an error occurred.
 */
pub async fn delete_setups_by_user(
    pool: &PgPool,
    user_id: Uuid,
) -> Result<Vec<Uuid>, sqlx::Error> {
    let mut setup_ids = sqlx::query_scalar::<_, Uuid>(
        r#"
        DELETE FROM setups
        WHERE user_id = $1
        RETURNING id
        "#,
    )
        .bind(user_id)
        .fetch_all(pool)
        .await?;

    setup_ids.sort_unstable();

    Ok(setup_ids)
}

/**
 * Deletes one setup if it belongs to the given user. Associated setup values are deleted by the
 * database's cascading foreign key.
 *
 * # Arguments
 * * `pool` - The database connection pool to use for the transaction.
 * * `setup_id` - The ID of the setup to be deleted.
 * * `user_id` - The ID of the user who must own the setup.
 *
 * # Returns
 * The ID of the deleted setup if it existed and belonged to the user, `None` if no setup was deleted,
 * or a `sqlx::Error` if an error occurred.
 */
pub async fn delete_setup_by_id(
    pool: &PgPool,
    setup_id: Uuid,
    user_id: Uuid,
) -> Result<Option<Uuid>, sqlx::Error> {
    sqlx::query_scalar::<_, Uuid>(
        r#"
        DELETE FROM setups
        WHERE id = $1 AND user_id = $2
        RETURNING id
        "#,
    )
        .bind(setup_id)
        .bind(user_id)
        .fetch_optional(pool)
        .await
}

/**
 * Inserts or updates one setup row and replaces its values when its synchronized data changed.
 * 
 * # Arguments
 * * `transaction` - The database transaction to use for the operation.
 * * `request` - The setup upsert request containing the setup data and values.
 * * `user_id` - The ID of the user who owns the setup.
 *
 * # Returns
 * A tuple containing the setup and its synchronization status, or a `SaveSetupError` if an error occurred.
 */
async fn upsert_setup_row(
    transaction: &mut Transaction<'_, Postgres>,
    request: &SetupUpsertRequest,
    user_id: Uuid,
) -> Result<(Setup, SyncStatus), SaveSetupError> {
    let existing = sqlx::query_as::<_, Setup>(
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
        FOR UPDATE
        "#,
    )
        .bind(request.id)
        .fetch_optional(&mut **transaction)
        .await?;

    let (setup, status) = match existing {
        Some(setup) if setup.user_id != user_id => {
            return Err(SaveSetupError::SetupNotOwned);
        }
        Some(setup) if setup_matches_request(&setup, request) => {
            (setup, SyncStatus::Unchanged)
        }
        // it the setup exists but does not match the request, update it
        Some(_) => {
            let setup = sqlx::query_as::<_, Setup>(
                r#"
                UPDATE setups
                SET name = $2,
                    game_id = $3,
                    track_id = $4,
                    car_id = $5,
                    conditions = $6,
                    values_hash = $7,
                    created_at = $8,
                    last_updated_at = $9,
                    is_public = $10
                WHERE id = $1 AND user_id = $11
                RETURNING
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
                "#,
            )
                .bind(request.id)
                .bind(&request.name)
                .bind(request.game_id)
                .bind(request.track_id)
                .bind(request.car_id.as_deref())
                .bind(&request.conditions)
                .bind(&request.values_hash)
                .bind(request.created_at)
                .bind(request.last_updated_at)
                .bind(request.is_public)
                .bind(user_id)
                .fetch_one(&mut **transaction)
                .await?;

            // replace all existing setup values with the new ones from the request
            replace_setup_values(transaction, setup.id, &request.values)
                .await?;

            (setup, SyncStatus::Updated)
        }
        // if the setup does not exist yet, insert it
        None => {
            let setup = sqlx::query_as::<_, Setup>(
                r#"
                INSERT INTO setups (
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
                )
                VALUES ($1, $2, $3, $4, $5, $6, $7, NULL, $8, $9, $10, $11)
                RETURNING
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
                "#,
            )
                .bind(request.id)
                .bind(&request.name)
                .bind(user_id)
                .bind(request.game_id)
                .bind(request.track_id)
                .bind(request.car_id.as_deref())
                .bind(&request.conditions)
                .bind(&request.values_hash)
                .bind(request.created_at)
                .bind(request.last_updated_at)
                .bind(request.is_public)
                .fetch_one(&mut **transaction)
                .await?;

            // insert all setup values for the new setup
            replace_setup_values(transaction, setup.id, &request.values)
                .await?;

            (setup, SyncStatus::Created)
        }
    };

    Ok((setup, status))
}

/**
 * Checks whether the persisted synchronization fields match the request.
 * 
 * # Arguments
 * * `setup` - The existing setup to compare.
 * * `request` - The setup upsert request to compare against.
 *
 * # Returns
 * `true` if the setup matches the request, `false` otherwise.
 */
fn setup_matches_request(setup: &Setup, request: &SetupUpsertRequest) -> bool {
    setup.name == request.name
        && setup.game_id == request.game_id
        && setup.track_id == request.track_id
        && setup.car_id == request.car_id
        && setup.conditions == request.conditions
        && setup.values_hash == request.values_hash
        && setup.created_at == request.created_at
        && setup.last_updated_at == request.last_updated_at
        && setup.is_public == request.is_public
}

/**
 * Replaces all values belonging to a setup inside the current transaction. If it's a new setup,
 * this will skip the deletion step and just insert the new values.
 * 
 * # Arguments
 * * `transaction` - The current database transaction.
 * * `setup_id` - The ID of the setup whose values are being replaced.
 * * `values` - A slice of setup value requests to insert.
 *
 * # Returns
 * `Ok(())` if the operation succeeds, or a `sqlx::Error` if it fails.
 */
async fn replace_setup_values(
    transaction: &mut Transaction<'_, Postgres>,
    setup_id: Uuid,
    values: &[SetupValueRequest],
) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
        DELETE FROM setup_values
        WHERE setup_id = $1
        "#,
    )
        .bind(setup_id)
        .execute(&mut **transaction)
        .await?;

    for value in values {
        sqlx::query(
            r#"
            INSERT INTO setup_values (
                setup_id,
                category,
                key,
                value,
                additional_value,
                unit
            )
            VALUES ($1, $2, $3, $4, $5, $6)
            "#,
        )
            .bind(setup_id)
            .bind(&value.category)
            .bind(&value.key)
            .bind(value.value)
            .bind(value.additional_value.as_deref())
            .bind(value.unit.as_deref())
            .execute(&mut **transaction)
            .await?;
    }

    Ok(())
}

/**
 * Checks if a user exists in the database by their ID.
 *
 * # Arguments
 * * `pool` - The database connection pool to use for the query.
 * * `user_id` - The ID of the user to check for existence.
 *
 * # Returns
 * `true` if the user exists, `false` otherwise, or the database error that occurred.
 */
async fn is_user_exists(pool: &PgPool, user_id: Uuid) -> Result<bool, sqlx::Error> {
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
}

/**
 * Loads and attaches values for the supplied vector of `SetupWithUsername` instances.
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
    setups: Vec<SetupWithUsername>,
) -> Result<Vec<SetupWithValues>, sqlx::Error> {
    if setups.is_empty() {
        return Ok(Vec::new());
    }

    let setup_ids: Vec<Uuid> = setups.iter().map(|setup| setup.setup.id).collect();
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
            let values = values_by_setup.remove(&setup.setup.id).unwrap_or_default();
            SetupWithValues { setup, values }
        })
        .collect())
}
