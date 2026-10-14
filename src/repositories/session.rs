use std::collections::{HashMap, HashSet};

use sqlx::{FromRow, PgPool, Postgres, Transaction, types::Json};
use uuid::Uuid;

use crate::models::{
    session::{
        LapRow, LapUpsertRequest, LapWithoutSessionId, SessionManifest, SessionRowWithUsername,
        SessionSyncResult, SessionUpsertRequest, SessionVisibilityResponse, SessionWithLaps,
        SessionWithUsername,
    },
    sync::SyncStatus,
};

/**
 * Errors that can occur while saving one or more sessions.
 *
 * # Variants
 * * `SessionNotOwned` - The session is not owned by the current user.
 * * `LapAssignedToAnotherSession` - A lap is assigned to another session.
 * * `InvalidGameReference` - The referenced game does not exist.
 * * `InvalidLayoutReference` - The referenced layout does not exist.
 * * `InvalidCarReference` - The referenced car does not exist.
 * * `InvalidSupportingLapId` - The provided supporting lap ID is invalid.
 * * `SupportingLapNotOwned` - The supporting lap is not owned by the current user.
 * * `IncompatibleSupportingLap` - The supporting lap is incompatible with the session.
 * * `Internal` - An internal error occurred.
 * * `Database` - A database error occurred.
 */
#[derive(Debug)]
pub enum SaveSessionError {
    SessionNotOwned,
    LapAssignedToAnotherSession,
    InvalidGameReference,
    InvalidLayoutReference,
    InvalidCarReference,
    InvalidSupportingLapId,
    SupportingLapNotOwned,
    IncompatibleSupportingLap,
    Internal,
    Database(sqlx::Error),
}

impl From<sqlx::Error> for SaveSessionError {
    /**
     * Converts a `sqlx::Error` into a `SaveSessionError::Database` variant.
     */
    fn from(error: sqlx::Error) -> Self {
        Self::Database(error)
    }
}

#[derive(FromRow)]
struct ExistingSession {
    id: Uuid,
    user_id: Uuid,
    metadata_hash: String,
    reference_lap_id: Option<Uuid>,
    is_public: bool,
}

#[derive(FromRow)]
struct LapAssignment {
    id: Uuid,
    session_id: Uuid,
}

#[derive(FromRow)]
struct ExistingLapLink {
    id: Uuid,
    session_id: Uuid,
    setup_id: Option<Uuid>,
}

#[derive(FromRow)]
struct SupportingLap {
    id: Uuid,
    session_id: Uuid,
    user_id: Uuid,
    game_id: Uuid,
    layout_id: Uuid,
    car_id: String,
}

/**
 * Retrieves all sessions along with their associated laps from the database.
 *
 * # Arguments
 * * `pool` - The database connection pool to use for the query.
 *
 * # Returns
 * All sessions with their associated laps, or the database error that occurred.
 */
pub async fn get_all_sessions(pool: &PgPool) -> Result<Vec<SessionWithLaps>, sqlx::Error> {
    let sessions = fetch_sessions(
        pool,
        r#"
        SELECT
            sessions.id,
            sessions.user_id,
            sessions.game_id,
            sessions.layout_id,
            sessions.car_id,
            sessions.status,
            sessions.length,
            sessions.session_type,
            sessions.is_online,
            sessions.started_at,
            sessions.ended_at,
            sessions.conditions,
            sessions.average_temperature,
            sessions.analysis_status,
            sessions.analysis_generated_at,
            sessions.reference_lap_id,
            sessions.analysis_metrics,
            sessions.analysis_feedback,
            sessions.metadata_hash,
            sessions.is_public,
            users.username
        FROM sessions
        INNER JOIN users ON users.id = sessions.user_id
        ORDER BY sessions.started_at DESC, sessions.id
        "#,
    )
        .await?;

    attach_laps(pool, sessions)
        .await
}

/**
 * Retrieves all public sessions along with their associated laps from the database.
 *
 * # Arguments
 * * `pool` - The database connection pool to use for the query.
 *
 * # Returns
 * All public sessions with their associated laps, or the database error that occurred.
 */
pub async fn get_all_public_sessions(pool: &PgPool) -> Result<Vec<SessionWithLaps>, sqlx::Error> {
    let sessions = fetch_sessions(
        pool,
        r#"
        SELECT
            sessions.id,
            sessions.user_id,
            sessions.game_id,
            sessions.layout_id,
            sessions.car_id,
            sessions.status,
            sessions.length,
            sessions.session_type,
            sessions.is_online,
            sessions.started_at,
            sessions.ended_at,
            sessions.conditions,
            sessions.average_temperature,
            sessions.analysis_status,
            sessions.analysis_generated_at,
            sessions.reference_lap_id,
            sessions.analysis_metrics,
            sessions.analysis_feedback,
            sessions.metadata_hash,
            sessions.is_public,
            users.username
        FROM sessions
        INNER JOIN users ON users.id = sessions.user_id
        WHERE sessions.is_public = TRUE
        ORDER BY sessions.started_at DESC, sessions.id
        "#,
    )
        .await?;

    attach_laps(pool, sessions)
        .await
}

/**
 * Retrieves all sessions belonging to the given user and their associated laps from the database.
 *
 * # Arguments
 * * `pool` - The database connection pool to use for the query.
 * * `user_id` - The ID of the user whose sessions should be retrieved.
 *
 * # Returns
 * The user's sessions with their associated laps if the user exists, `None` if the user does not exist,
 * or the database error that occurred.
 */
pub async fn get_all_sessions_by_user(
    pool: &PgPool,
    user_id: Uuid,
) -> Result<Option<Vec<SessionWithLaps>>, sqlx::Error> {
    if !is_user_exists(pool, user_id).await? {
        return Ok(None);
    }

    let sessions = sqlx::query_as::<_, SessionRowWithUsername>(
        r#"
        SELECT
            sessions.id,
            sessions.user_id,
            sessions.game_id,
            sessions.layout_id,
            sessions.car_id,
            sessions.status,
            sessions.length,
            sessions.session_type,
            sessions.is_online,
            sessions.started_at,
            sessions.ended_at,
            sessions.conditions,
            sessions.average_temperature,
            sessions.analysis_status,
            sessions.analysis_generated_at,
            sessions.reference_lap_id,
            sessions.analysis_metrics,
            sessions.analysis_feedback,
            sessions.metadata_hash,
            sessions.is_public,
            users.username
        FROM sessions
        INNER JOIN users ON users.id = sessions.user_id
        WHERE sessions.user_id = $1
        ORDER BY sessions.started_at DESC, sessions.id
        "#,
    )
        .bind(user_id)
        .fetch_all(pool)
        .await?;

    attach_laps(pool, sessions)
        .await
        .map(Some)
}

/**
 * Retrieves all public sessions belonging to the given user and their associated laps from the database.
 *
 * # Arguments
 * * `pool` - The database connection pool to use for the query.
 * * `user_id` - The ID of the user whose public sessions should be retrieved.
 *
 * # Returns
 * The user's public sessions with their associated laps if the user exists, `None` if the user does not exist,
 * or the database error that occurred.
 */
pub async fn get_all_public_sessions_by_user(
    pool: &PgPool,
    user_id: Uuid,
) -> Result<Option<Vec<SessionWithLaps>>, sqlx::Error> {
    if !is_user_exists(pool, user_id).await? {
        return Ok(None);
    }

    let sessions = sqlx::query_as::<_, SessionRowWithUsername>(
        r#"
        SELECT
            sessions.id,
            sessions.user_id,
            sessions.game_id,
            sessions.layout_id,
            sessions.car_id,
            sessions.status,
            sessions.length,
            sessions.session_type,
            sessions.is_online,
            sessions.started_at,
            sessions.ended_at,
            sessions.conditions,
            sessions.average_temperature,
            sessions.analysis_status,
            sessions.analysis_generated_at,
            sessions.reference_lap_id,
            sessions.analysis_metrics,
            sessions.analysis_feedback,
            sessions.metadata_hash,
            sessions.is_public,
            users.username
        FROM sessions
        INNER JOIN users ON users.id = sessions.user_id
        WHERE sessions.user_id = $1 AND sessions.is_public = TRUE
        ORDER BY sessions.started_at DESC, sessions.id
        "#,
    )
        .bind(user_id)
        .fetch_all(pool)
        .await?;

    attach_laps(pool, sessions)
        .await
        .map(Some)
}

/**
 * Retrieves a session and its associated laps by its ID from the database.
 *
 * # Arguments
 * * `pool` - The database connection pool to use for the query.
 * * `session_id` - The ID of the session to retrieve.
 *
 * # Returns
 * The session with its associated laps if it exists, `None` if the session does not exist,
 * or the database error that occurred.
 */
pub async fn get_session_by_id(
    pool: &PgPool,
    session_id: Uuid,
) -> Result<Option<SessionWithLaps>, sqlx::Error> {
    let session = sqlx::query_as::<_, SessionRowWithUsername>(
        r#"
        SELECT
            sessions.id,
            sessions.user_id,
            sessions.game_id,
            sessions.layout_id,
            sessions.car_id,
            sessions.status,
            sessions.length,
            sessions.session_type,
            sessions.is_online,
            sessions.started_at,
            sessions.ended_at,
            sessions.conditions,
            sessions.average_temperature,
            sessions.analysis_status,
            sessions.analysis_generated_at,
            sessions.reference_lap_id,
            sessions.analysis_metrics,
            sessions.analysis_feedback,
            sessions.metadata_hash,
            sessions.is_public,
            users.username
        FROM sessions
        INNER JOIN users ON users.id = sessions.user_id
        WHERE sessions.id = $1
        "#,
    )
        .bind(session_id)
        .fetch_optional(pool)
        .await?;

    let Some(session) = session else {
        return Ok(None);
    };

    Ok(
        attach_laps(pool, vec![session])
            .await?
            .pop()
    )
}

/**
 * Retrieves the synchronization manifests belonging to the given user.
 *
 * # Arguments
 * * `pool` - The database connection pool to use for the query.
 * * `user_id` - The ID of the user whose session manifests should be retrieved.
 *
 * # Returns
 * The user's session manifests, or the database error that occurred.
 */
pub async fn get_session_manifests_by_user(
    pool: &PgPool,
    user_id: Uuid,
) -> Result<Vec<SessionManifest>, sqlx::Error> {
    sqlx::query_as::<_, SessionManifest>(
        r#"
        SELECT
            id,
            game_id,
            layout_id,
            car_id,
            status,
            session_type,
            started_at,
            ended_at,
            metadata_hash,
            is_public
        FROM sessions
        WHERE user_id = $1
        ORDER BY started_at DESC, id
        "#,
    )
        .bind(user_id)
        .fetch_all(pool)
        .await
}

/**
 * Synchronizes the given sessions for the specified user.
 *
 * # Arguments
 * * `pool` - The database connection pool to use for the query.
 * * `requests` - The list of session upsert requests to synchronize.
 * * `user_id` - The ID of the user whose sessions are being synchronized.
 *
 * # Returns
 * The results of the synchronization, or an error if the operation failed.
 */
pub async fn sync_sessions(
    pool: &PgPool,
    requests: Vec<SessionUpsertRequest>,
    user_id: Uuid,
) -> Result<Vec<SessionSyncResult>, SaveSessionError> {
    let mut transaction = pool.begin()
        .await?;
    let results = sync_sessions_in_transaction(&mut transaction, &requests, user_id)
        .await?;

    transaction.commit()
        .await?;

    Ok(results)
}

/**
 * Upserts a session along with its associated laps for the specified user.
 *
 * # Arguments
 * * `pool` - The database connection pool to use for the query.
 * * `request` - The session upsert request containing the session and laps data.
 * * `user_id` - The ID of the user whose session is being upserted.
 *
 * # Returns
 * The result of the synchronization, or an error if the operation failed.
 */
pub async fn upsert_session_with_laps(
    pool: &PgPool,
    request: SessionUpsertRequest,
    user_id: Uuid,
) -> Result<SessionSyncResult, SaveSessionError> {
    let mut transaction = pool.begin()
        .await?;
    let mut results = sync_sessions_in_transaction(&mut transaction, &[request], user_id)
        .await?;

    let result = results.pop().ok_or(SaveSessionError::Internal)?;

    transaction.commit()
        .await?;

    Ok(result)
}

/**
 * Updates the visibility of a session for the specified user.
 *
 * # Arguments
 * * `pool` - The database connection pool to use for the query.
 * * `session_id` - The ID of the session whose visibility is being updated.
 * * `user_id` - The ID of the user who owns the session.
 * * `is_public` - The new visibility status of the session.
 *
 * # Returns
 * The updated session visibility, `None` if the session does not exist or is not owned by the user,
 * or an error if the operation failed.
 */
pub async fn update_session_visibility(
    pool: &PgPool,
    session_id: Uuid,
    user_id: Uuid,
    is_public: bool,
) -> Result<Option<SessionVisibilityResponse>, sqlx::Error> {
    sqlx::query_as::<_, SessionVisibilityResponse>(
        r#"
        UPDATE sessions
        SET is_public = $3
        WHERE id = $1 AND user_id = $2
        RETURNING id, is_public
        "#,
    )
        .bind(session_id)
        .bind(user_id)
        .bind(is_public)
        .fetch_optional(pool)
        .await
}

/**
 * Deletes all sessions for the specified user.
 *
 * # Arguments
 * * `pool` - The database connection pool to use for the query.
 * * `user_id` - The ID of the user whose sessions are being deleted.
 *
 * # Returns
 * A list of IDs of the deleted sessions, or an error if the operation failed.
 */
pub async fn delete_sessions_by_user(
    pool: &PgPool,
    user_id: Uuid,
) -> Result<Vec<Uuid>, sqlx::Error> {
    let mut session_ids = sqlx::query_scalar::<_, Uuid>(
        r#"
        DELETE FROM sessions
        WHERE user_id = $1
        RETURNING id
        "#,
    )
        .bind(user_id)
        .fetch_all(pool)
        .await?;

    session_ids.sort_unstable();

    Ok(session_ids)
}

/**
 * Deletes a specific session by its ID for the specified user.
 *
 * # Arguments
 * * `pool` - The database connection pool to use for the query.
 * * `session_id` - The ID of the session to be deleted.
 * * `user_id` - The ID of the user who owns the session.
 *
 * # Returns
 * The ID of the deleted session if it existed and was owned by the user,
 * `None` if the session does not exist or is not owned by the user, or an error if the operation failed.
 */
pub async fn delete_session_by_id(
    pool: &PgPool,
    session_id: Uuid,
    user_id: Uuid,
) -> Result<Option<Uuid>, sqlx::Error> {
    sqlx::query_scalar::<_, Uuid>(
        r#"
        DELETE FROM sessions
        WHERE id = $1 AND user_id = $2
        RETURNING id
        "#,
    )
        .bind(session_id)
        .bind(user_id)
        .fetch_optional(pool)
        .await
}

/**
 * Synchronizes the given sessions for a given user within a database transaction.
 *
 * # Arguments
 * * `transaction` - The database transaction to use for the query.
 * * `requests` - The list of session upsert requests to synchronize.
 * * `user_id` - The ID of the user who owns the sessions.
 *
 * # Returns
 * A list of sync results for each synchronized session, or an error if the operation failed.
 */
async fn sync_sessions_in_transaction(
    transaction: &mut Transaction<'_, Postgres>,
    requests: &[SessionUpsertRequest],
    user_id: Uuid,
) -> Result<Vec<SessionSyncResult>, SaveSessionError> {
    if requests.is_empty() {
        return Ok(Vec::new());
    }

    let mut session_ids: Vec<Uuid> = requests
        .iter()
        .map(|request| request.id)
        .collect();
    session_ids.sort_unstable();

    let existing_sessions = sqlx::query_as::<_, ExistingSession>(
        r#"
        SELECT id, user_id, metadata_hash, reference_lap_id, is_public
        FROM sessions
        WHERE id = ANY($1)
        ORDER BY id
        FOR UPDATE
        "#,
    )
        .bind(&session_ids)
        .fetch_all(&mut **transaction)
        .await?;

    // ensure that all requested sessions belong to the given user
    if existing_sessions
        .iter()
        .any(|session| session.user_id != user_id)
    {
        return Err(SaveSessionError::SessionNotOwned);
    }

    let existing_sessions: HashMap<Uuid, ExistingSession> = existing_sessions
        .into_iter()
        .map(|session| (session.id, session))
        .collect();

    // map each submitted lap to its corresponding session
    let submitted_laps: HashMap<Uuid, Uuid> = requests
        .iter()
        .flat_map(|request| request.laps.iter().map(move |lap| (lap.id, request.id)))
        .collect();

    // validate lap assignments and common session data
    validate_lap_assignments(transaction, &submitted_laps)
        .await?;
    validate_common_data(transaction, requests)
        .await?;

    // resolve available setups for the submitted sessions
    let available_setups = resolve_available_setups(transaction, requests)
        .await?;

    // validate supporting laps for the submitted sessions
    validate_supporting_laps(transaction, requests, &submitted_laps, user_id)
        .await?;

    let existing_links = load_existing_lap_links(transaction, &session_ids)
        .await?;

    let mut results = Vec::with_capacity(requests.len());
    for request in requests {
        // resolve the links for the current request based on the available setups, then get the existing links for the session
        let resolved_links = resolved_setup_links(request, &available_setups);
        let existing_session = existing_sessions.get(&request.id);
        let existing_session_links = existing_links.get(&request.id).cloned().unwrap_or_default();

        let status = if existing_session.is_some_and(|session| {
            session.metadata_hash == request.metadata_hash
                && session.is_public == request.is_public
                && session.reference_lap_id == request.reference_lap_id
                && existing_session_links == resolved_links
        }) {
            SyncStatus::Unchanged
        } else {
            save_session(transaction, request, user_id, existing_session.is_some())
                .await?;
            replace_laps(transaction, request, &available_setups)
                .await?;
            set_reference_lap(transaction, request.id, request.reference_lap_id)
                .await?;

            if existing_session.is_some() {
                SyncStatus::Updated
            } else {
                SyncStatus::Created
            }
        };

        results.push(SessionSyncResult {
            id: request.id,
            status,
            metadata_hash: request.metadata_hash.clone(),
            is_public: request.is_public,
        });
    }

    Ok(results)
}

/**
 * Validates that each submitted lap is assigned to the correct session.
 *
 * # Arguments
 * * `transaction` - The database transaction to use for the query.
 * * `submitted_laps` - A map of lap IDs to their corresponding session IDs.
 *
 * # Returns
 * Ok(()) if all laps are correctly assigned, or an error if any lap is assigned to a different session than expected.
 */
async fn validate_lap_assignments(
    transaction: &mut Transaction<'_, Postgres>,
    submitted_laps: &HashMap<Uuid, Uuid>,
) -> Result<(), SaveSessionError> {
    if submitted_laps.is_empty() {
        return Ok(());
    }

    let lap_ids: Vec<Uuid> = submitted_laps.keys()
        .copied()
        .collect();
    let assignments = sqlx::query_as::<_, LapAssignment>(
        r#"
        SELECT id, session_id
        FROM laps
        WHERE id = ANY($1)
        "#,
    )
        .bind(&lap_ids)
        .fetch_all(&mut **transaction)
        .await?;

    // ensure that each submitted lap is assigned to the correct session
    if assignments
        .iter()
        .any(|assignment| submitted_laps.get(&assignment.id) != Some(&assignment.session_id))
    {
        return Err(SaveSessionError::LapAssignedToAnotherSession);
    }

    Ok(())
}

/**
 * Validates that all the common data (games, track layouts and cars) referenced in the session upsert requests exist in the database.
 *
 * # Arguments
 * * `transaction` - The database transaction to use for the queries.
 * * `requests` - A slice of session upsert requests to validate.
 *
 * # Returns
 * Ok(()) if all referenced common data exists, or an error if any referenced data is missing.
 */
async fn validate_common_data(
    transaction: &mut Transaction<'_, Postgres>,
    requests: &[SessionUpsertRequest],
) -> Result<(), SaveSessionError> {
    let game_ids: Vec<Uuid> = requests
        .iter()
        .map(|request| request.game_id)
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    let layout_ids: Vec<Uuid> = requests
        .iter()
        .map(|request| request.layout_id)
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    let car_ids: Vec<String> = requests
        .iter()
        .map(|request| request.car_id.clone())
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();

    let existing_games: HashSet<Uuid> =
        sqlx::query_scalar::<_, Uuid>("SELECT id FROM games WHERE id = ANY($1)")
            .bind(&game_ids)
            .fetch_all(&mut **transaction)
            .await?
            .into_iter()
            .collect();

    // if any of the game IDs in the requests do not exist in the database, return an error
    if game_ids.iter().any(|id| !existing_games.contains(id)) {
        return Err(SaveSessionError::InvalidGameReference);
    }

    let existing_layouts: HashSet<Uuid> =
        sqlx::query_scalar::<_, Uuid>("SELECT id FROM track_layouts WHERE id = ANY($1)")
            .bind(&layout_ids)
            .fetch_all(&mut **transaction)
            .await?
            .into_iter()
            .collect();

    // if any of the track layout IDs in the requests do not exist in the database, return an error
    if layout_ids.iter().any(|id| !existing_layouts.contains(id)) {
        return Err(SaveSessionError::InvalidLayoutReference);
    }

    let existing_cars: HashSet<String> =
        sqlx::query_scalar::<_, String>("SELECT id FROM cars WHERE id = ANY($1)")
            .bind(&car_ids)
            .fetch_all(&mut **transaction)
            .await?
            .into_iter()
            .collect();

    // if any of the car IDs in the requests do not exist in the database, return an error
    if car_ids.iter().any(|id| !existing_cars.contains(id)) {
        return Err(SaveSessionError::InvalidCarReference);
    }

    Ok(())
}

/**
 * Resolves the set of available setup IDs referenced in the session upsert requests.
 * Returns a set of setup IDs that exist in the database, filtering out any IDs that do not exist.
 *
 * # Arguments
 * * `transaction` - The database transaction to use for the query.
 * * `requests` - A slice of session upsert requests to extract setup IDs from.
 *
 * # Returns
 * A set of setup IDs that exist in the database.
 */
async fn resolve_available_setups(
    transaction: &mut Transaction<'_, Postgres>,
    requests: &[SessionUpsertRequest],
) -> Result<HashSet<Uuid>, SaveSessionError> {
    // gather the unique setup IDs from the requests
    let setup_ids: Vec<Uuid> = requests
        .iter()
        .flat_map(|request| request.laps.iter().filter_map(|lap| lap.setup_id))
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();

    if setup_ids.is_empty() {
        return Ok(HashSet::new());
    }

    Ok(
        sqlx::query_scalar::<_, Uuid>("SELECT id FROM setups WHERE id = ANY($1)")
            .bind(&setup_ids)
            .fetch_all(&mut **transaction)
            .await?
            .into_iter()
            .collect(),
    )
}

/**
 * Validates the supporting laps referenced in the session upsert requests.
 * Ensures that the supporting laps are either part of the submitted laps
 * or exist in the database and are compatible with the request.
 *
 * # Arguments
 * * `transaction` - The database transaction to use for the query.
 * * `requests` - A slice of session upsert requests to validate supporting laps for.
 * * `submitted_laps` - A map of submitted lap IDs to their corresponding session IDs.
 * * `user_id` - The ID of the user performing the operation.
 *
 * # Returns
 * `Ok(())` if all supporting laps are valid, or a `SaveSessionError` if any of the laps is invalid.
 */
async fn validate_supporting_laps(
    transaction: &mut Transaction<'_, Postgres>,
    requests: &[SessionUpsertRequest],
    submitted_laps: &HashMap<Uuid, Uuid>,
    user_id: Uuid,
) -> Result<(), SaveSessionError> {
    let requests_by_id: HashMap<Uuid, &SessionUpsertRequest> = requests
        .iter()
        .map(|request| (request.id, request))
        .collect();

    let mut supporting_ids = HashSet::new();
    for request in requests {
        for feedback in &request.analysis_feedback {
            for supporting_id in &feedback.supporting_lap_ids {
                let supporting_id = Uuid::parse_str(supporting_id)
                    .map_err(|_| SaveSessionError::InvalidSupportingLapId)?;

                // if the supporting lap is part of the submitted laps, validate its compatibility with the request
                if let Some(target_session_id) = submitted_laps.get(&supporting_id) {
                    let target = requests_by_id[target_session_id];
                    validate_session_compatibility(request, target)?;
                }
                // else if it is not part of the submitted laps, add it to the set of supporting IDs
                else {
                    supporting_ids.insert(supporting_id);
                }
            }
        }
    }

    // if no further supporting lap IDs need to be validated, return
    if supporting_ids.is_empty() {
        return Ok(());
    }

    let supporting_ids: Vec<Uuid> = supporting_ids.into_iter()
        .collect();
    let known_laps = sqlx::query_as::<_, SupportingLap>(
        r#"
        SELECT
            laps.id,
            laps.session_id,
            sessions.user_id,
            sessions.game_id,
            sessions.layout_id,
            sessions.car_id
        FROM laps
        INNER JOIN sessions ON sessions.id = laps.session_id
        WHERE laps.id = ANY($1)
        "#,
    )
        .bind(&supporting_ids)
        .fetch_all(&mut **transaction)
        .await?;

    let known_laps: HashMap<Uuid, SupportingLap> = known_laps.into_iter()
        .map(|lap| (lap.id, lap))
        .collect();

    for request in requests {
        for feedback in &request.analysis_feedback {
            for supporting_id in &feedback.supporting_lap_ids {
                let supporting_id = Uuid::parse_str(supporting_id)
                    .map_err(|_| SaveSessionError::InvalidSupportingLapId)?;

                // if the lap is part of the submitted laps, it's valid
                if submitted_laps.contains_key(&supporting_id) {
                    continue;
                }

                let Some(known_lap) = known_laps.get(&supporting_id) else {
                    continue;
                };

                // if the lap is not owned by the user, it's invalid
                if known_lap.user_id != user_id {
                    return Err(SaveSessionError::SupportingLapNotOwned);
                }

                // if the lap belongs to the same session as the request, it's valid
                if known_lap.session_id == request.id {
                    continue;
                }

                // if the lap belongs to a different session, validate compatibility with the target session
                if let Some(target) = requests_by_id.get(&known_lap.session_id) {
                    validate_session_compatibility(request, target)?;
                }
                // if the lap does not match the target session's game, layout, or car, it's incompatible
                else if request.game_id != known_lap.game_id
                    || request.layout_id != known_lap.layout_id
                    || request.car_id != known_lap.car_id
                {
                    return Err(SaveSessionError::IncompatibleSupportingLap);
                }
            }
        }
    }

    Ok(())
}

/**
 * Validates the compatibility of two session upsert requests.
 *
 * # Arguments
 * * `source` - The source session upsert request.
 * * `target` - The target session upsert request to compare against.
 *
 * # Returns
 * `Ok(())` if the sessions are compatible, or a `SaveSessionError` if they are incompatible.
 */
fn validate_session_compatibility(
    source: &SessionUpsertRequest,
    target: &SessionUpsertRequest,
) -> Result<(), SaveSessionError> {
    if source.id != target.id
        && (source.game_id != target.game_id
            || source.layout_id != target.layout_id
            || source.car_id != target.car_id)
    {
        return Err(SaveSessionError::IncompatibleSupportingLap);
    }

    Ok(())
}

/**
 * Loads the existing lap-to-setup links for the given session IDs from the database.
 *
 * # Arguments
 * * `transaction` - The database transaction to use for the query.
 * * `session_ids` - A slice of session IDs to load lap links for.
 *
 * # Returns
 * A `HashMap` where the keys are the session IDs and the values are `HashMap`s
 * mapping lap IDs to their corresponding setup IDs,
 * or a `SaveSessionError` if there is an error querying the database.
 */
async fn load_existing_lap_links(
    transaction: &mut Transaction<'_, Postgres>,
    session_ids: &[Uuid],
) -> Result<HashMap<Uuid, HashMap<Uuid, Option<Uuid>>>, SaveSessionError> {
    let links = sqlx::query_as::<_, ExistingLapLink>(
        r#"
        SELECT id, session_id, setup_id
        FROM laps
        WHERE session_id = ANY($1)
        "#,
    )
        .bind(session_ids)
        .fetch_all(&mut **transaction)
        .await?;

    let mut links_by_session: HashMap<Uuid, HashMap<Uuid, Option<Uuid>>> = HashMap::new();
    for link in links {
        links_by_session.entry(link.session_id)
            .or_default()
            .insert(link.id, link.setup_id);
    }

    Ok(links_by_session)
}

/**
 * Resolves the setup-to-lap links for the laps in the given session upsert request,
 * considering only the available setups.
 *
 * # Arguments
 * * `request` - The session upsert request containing the laps to resolve.
 * * `available_setups` - A set of available setup IDs for resolving the links.
 *
 * # Returns
 * A `HashMap` where the keys are the lap IDs and the values are the corresponding
 * setup IDs if available, or `None` if not linked or not available.
 */
fn resolved_setup_links(
    request: &SessionUpsertRequest,
    available_setups: &HashSet<Uuid>,
) -> HashMap<Uuid, Option<Uuid>> {
    request.laps
        .iter()
        .map(|lap| {
            let setup_id = lap.setup_id.filter(|id| available_setups.contains(id));
            (lap.id, setup_id)
        })
        .collect()
}

/**
 * Saves the given session to the database, either by updating an existing session or inserting a new one.
 *
 * # Arguments
 * * `transaction` - The database transaction to use for the query.
 * * `request` - The session upsert request containing the session data to save.
 * * `user_id` - The ID of the user performing the operation.
 * * `exists` - A boolean indicating whether the session already exists in the database or not.
 *
 * # Returns
 * Ok(()) on a successful save, or a `SaveSessionError` if the operation fails.
 */
async fn save_session(
    transaction: &mut Transaction<'_, Postgres>,
    request: &SessionUpsertRequest,
    user_id: Uuid,
    exists: bool,
) -> Result<(), SaveSessionError> {
    if exists {
        sqlx::query(
            r#"
            UPDATE sessions
            SET game_id = $2,
                layout_id = $3,
                car_id = $4,
                status = $5,
                length = $6,
                session_type = $7,
                is_online = $8,
                started_at = $9,
                ended_at = $10,
                conditions = $11,
                average_temperature = $12,
                analysis_status = $13,
                analysis_generated_at = $14,
                reference_lap_id = NULL,
                analysis_metrics = $15,
                analysis_feedback = $16,
                metadata_hash = $17,
                is_public = $18
            WHERE id = $1 AND user_id = $19
            "#,
        )
            .bind(request.id)
            .bind(request.game_id)
            .bind(request.layout_id)
            .bind(&request.car_id)
            .bind(&request.status)
            .bind(request.length)
            .bind(&request.session_type)
            .bind(request.is_online)
            .bind(request.started_at)
            .bind(request.ended_at)
            .bind(&request.conditions)
            .bind(request.average_temperature)
            .bind(&request.analysis_status)
            .bind(request.analysis_generated_at)
            .bind(Json(&request.analysis_metrics))
            .bind(Json(&request.analysis_feedback))
            .bind(&request.metadata_hash)
            .bind(request.is_public)
            .bind(user_id)
            .execute(&mut **transaction)
            .await?;
    } else {
        sqlx::query(
            r#"
            INSERT INTO sessions (
                id,
                user_id,
                game_id,
                layout_id,
                car_id,
                status,
                length,
                session_type,
                is_online,
                started_at,
                ended_at,
                conditions,
                average_temperature,
                analysis_status,
                analysis_generated_at,
                reference_lap_id,
                analysis_metrics,
                analysis_feedback,
                metadata_hash,
                is_public
            )
            VALUES (
                $1, $2, $3, $4, $5, $6, $7, $8, $9, $10,
                $11, $12, $13, $14, $15, NULL, $16, $17, $18, $19
            )
            "#,
        )
            .bind(request.id)
            .bind(user_id)
            .bind(request.game_id)
            .bind(request.layout_id)
            .bind(&request.car_id)
            .bind(&request.status)
            .bind(request.length)
            .bind(&request.session_type)
            .bind(request.is_online)
            .bind(request.started_at)
            .bind(request.ended_at)
            .bind(&request.conditions)
            .bind(request.average_temperature)
            .bind(&request.analysis_status)
            .bind(request.analysis_generated_at)
            .bind(Json(&request.analysis_metrics))
            .bind(Json(&request.analysis_feedback))
            .bind(&request.metadata_hash)
            .bind(request.is_public)
            .execute(&mut **transaction)
            .await?;
    }

    Ok(())
}

/**
 * Replaces all laps belonging to a session inside the current transaction. If it's a new session,
 * this will delete no existing laps and just insert the new laps.
 *
 * # Arguments
 * * `transaction` - The current database transaction.
 * * `request` - The session upsert request containing the session and laps details.
 * * `available_setups` - A set of available setup IDs to validate the laps' setups.
 *
 * # Returns
 * `Ok(())` if the operation succeeds, or a `SaveSessionError` if it fails.
 */
async fn replace_laps(
    transaction: &mut Transaction<'_, Postgres>,
    request: &SessionUpsertRequest,
    available_setups: &HashSet<Uuid>,
) -> Result<(), SaveSessionError> {
    sqlx::query("DELETE FROM laps WHERE session_id = $1")
        .bind(request.id)
        .execute(&mut **transaction)
        .await?;

    for lap in &request.laps {
        insert_lap(transaction, request.id, lap, available_setups)
            .await?;
    }

    Ok(())
}

/**
 * Inserts a new lap into the database within the current transaction.
 *
 * # Arguments
 * * `transaction` - The current database transaction.
 * * `session_id` - The ID of the session to which the lap belongs.
 * * `lap` - The lap upsert request containing the lap details.
 * * `available_setups` - A set of available setup IDs to validate the lap's setup.
 *
 * # Returns
 * `Ok(())` if the operation succeeds, or a `SaveSessionError` if it fails.
 */
async fn insert_lap(
    transaction: &mut Transaction<'_, Postgres>,
    session_id: Uuid,
    lap: &LapUpsertRequest,
    available_setups: &HashSet<Uuid>,
) -> Result<(), SaveSessionError> {
    let setup_id = lap.setup_id
        .filter(|id| available_setups.contains(id));

    sqlx::query(
        r#"
        INSERT INTO laps (
            id,
            session_id,
            lap_number,
            lap_time,
            sector1_time,
            sector2_time,
            sector3_time,
            is_valid,
            setup_id,
            track_conditions,
            weather,
            air_temperature,
            track_temperature,
            grip_level,
            rubber_level,
            wind_speed,
            wind_direction
        )
        VALUES (
            $1, $2, $3, $4, $5, $6, $7, $8, $9,
            $10, $11, $12, $13, $14, $15, $16, $17
        )
        "#,
    )
        .bind(lap.id)
        .bind(session_id)
        .bind(lap.lap_number)
        .bind(lap.lap_time)
        .bind(lap.sector1_time)
        .bind(lap.sector2_time)
        .bind(lap.sector3_time)
        .bind(lap.is_valid)
        .bind(setup_id)
        .bind(&lap.track_conditions)
        .bind(&lap.weather)
        .bind(lap.air_temperature)
        .bind(lap.track_temperature)
        .bind(&lap.grip_level)
        .bind(lap.rubber_level)
        .bind(lap.wind_speed)
        .bind(&lap.wind_direction)
        .execute(&mut **transaction)
        .await?;

    Ok(())
}

/**
 * Sets the reference lap for a given session.
 *
 * # Arguments
 * * `transaction` - The current database transaction.
 * * `session_id` - The ID of the session to update.
 * * `reference_lap_id` - The ID of the reference lap to set, or `None` to clear it.
 *
 * # Returns
 * `Ok(())` if the operation succeeds, or a `SaveSessionError` if it fails.
 */
async fn set_reference_lap(
    transaction: &mut Transaction<'_, Postgres>,
    session_id: Uuid,
    reference_lap_id: Option<Uuid>,
) -> Result<(), SaveSessionError> {
    sqlx::query(
        r#"
        UPDATE sessions
        SET reference_lap_id = $2
        WHERE id = $1
        "#,
    )
        .bind(session_id)
        .bind(reference_lap_id)
        .execute(&mut **transaction)
        .await?;

    Ok(())
}

/**
 * Fetches sessions from the database based on the provided query.
 *
 * # Arguments
 * * `pool` - The database connection pool to use for the query.
 * * `query` - The SQL query string to execute.
 *
 * # Returns
 * A vector of `SessionRowWithUsername` objects, or the database error that occurred.
 */
async fn fetch_sessions(
    pool: &PgPool,
    query: &'static str,
) -> Result<Vec<SessionRowWithUsername>, sqlx::Error> {
    sqlx::query_as::<_, SessionRowWithUsername>(query)
        .fetch_all(pool)
        .await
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
 * Loads and attaches laps for the supplied vector of `SessionRowWithUsername` instances.
 *
 * # Arguments
 * * `pool` - The database connection pool to use for the query.
 * * `sessions` - A vector of sessions for which to load and attach laps.
 *
 * # Returns
 * A vector of `SessionWithLaps` with their associated laps, or the database error that occurred.
 */
async fn attach_laps(
    pool: &PgPool,
    sessions: Vec<SessionRowWithUsername>,
) -> Result<Vec<SessionWithLaps>, sqlx::Error> {
    if sessions.is_empty() {
        return Ok(Vec::new());
    }

    let session_ids: Vec<Uuid> = sessions
        .iter()
        .map(|session| session.session.id)
        .collect();
    let laps = sqlx::query_as::<_, LapRow>(
        r#"
        SELECT
            id,
            session_id,
            lap_number,
            lap_time,
            sector1_time,
            sector2_time,
            sector3_time,
            is_valid,
            setup_id,
            track_conditions,
            weather,
            air_temperature,
            track_temperature,
            grip_level,
            rubber_level,
            wind_speed,
            wind_direction
        FROM laps
        WHERE session_id = ANY($1)
        ORDER BY session_id, lap_number, id
        "#,
    )
        .bind(&session_ids)
        .fetch_all(pool)
        .await?;

    let mut laps_by_session: HashMap<Uuid, Vec<LapWithoutSessionId>> = HashMap::new();
    for lap in laps {
        laps_by_session
            .entry(lap.session_id)
            .or_default()
            .push(lap.into());
    }

    Ok(sessions
        .into_iter()
        .map(|session| {
            let session: SessionWithUsername = session.into();
            let laps = laps_by_session
                .remove(&session.session.id)
                .unwrap_or_default();
            SessionWithLaps { session, laps }
        })
        .collect())
}
