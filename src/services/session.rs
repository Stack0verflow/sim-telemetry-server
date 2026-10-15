use std::collections::HashSet;

use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    models::{
        session::{
            SessionDeleteResponse, SessionDeleteResult, SessionManifest, SessionSyncResponse,
            SessionUpsertRequest, SessionVisibilityResponse, SessionWithLaps,
        },
        sync::SyncStatus,
    },
    repositories::session,
};

#[derive(Clone)]
pub struct SessionService {
    db: PgPool,
}

/**
 * Errors that can occur within the `SessionService`.
 * 
 * # Variants
 * - `UserNotFound`: The specified user does not exist.
 * - `SessionNotFound`: The specified session does not exist.
 * - `DuplicateSessionId`: A session with the same ID appears multiple times in the request.
 * - `DuplicateLapId`: A lap with the same ID appears multiple times in the request.
 * - `LapAssignedToAnotherSession`: The lap is assigned to a different session.
 * - `InvalidReferenceLap`: The reference lap is invalid.
 * - `InvalidSupportingLapId`: The supporting lap ID is invalid.
 * - `SupportingLapNotOwned`: The supporting lap is not owned by the user.
 * - `IncompatibleSupportingLap`: The supporting lap is incompatible with the session.
 * - `InvalidGameReference`: The game reference is invalid.
 * - `InvalidLayoutReference`: The track layout reference is invalid.
 * - `InvalidCarReference`: The car reference is invalid.
 * - `Internal`: An internal error occurred within the service.
 */
#[derive(Debug)]
pub enum SessionServiceError {
    UserNotFound,
    SessionNotFound,
    DuplicateSessionId,
    DuplicateLapId,
    LapAssignedToAnotherSession,
    InvalidReferenceLap,
    InvalidSupportingLapId,
    SupportingLapNotOwned,
    IncompatibleSupportingLap,
    InvalidGameReference,
    InvalidLayoutReference,
    InvalidCarReference,
    Internal,
}

impl SessionService {
    /**
     * Creates a new instance of the `SessionService`.
     *
     * # Arguments
     * * `db` - The database connection pool to use for queries.
     *
     * # Returns
     * A new instance of the `SessionService`.
     */
    pub fn new(db: PgPool) -> Self {
        Self { db }
    }

    /**
     * Retrieves all sessions with their associated laps.
     *
     * # Returns
     * A vector of `SessionWithLaps` instances representing all sessions with their laps,
     * or a `SessionServiceError` if an error occurs.
     */
    pub async fn get_all_sessions(&self) -> Result<Vec<SessionWithLaps>, SessionServiceError> {
        session::get_all_sessions(&self.db)
            .await
            .map_err(database_error)
    }

    /**
     * Retrieves all public sessions with their associated laps.
     *
     * # Returns
     * A vector of `SessionWithLaps` instances representing all public sessions with their laps,
     * or a `SessionServiceError` if an error occurs.
     */
    pub async fn get_all_public_sessions(&self) -> Result<Vec<SessionWithLaps>, SessionServiceError> {
        session::get_all_public_sessions(&self.db)
            .await
            .map_err(database_error)
    }

    /**
     * Retrieves all sessions with their associated laps belonging to the given user.
     *
     * # Arguments
     * * `user_id` - The ID of the user whose sessions should be retrieved.
     * * `current_user_id` - The ID of the currently authenticated user, if exists.
     *
     * # Returns
     * A vector of `SessionWithLaps` instances representing all sessions with their laps
     * belonging to the given user, or a `SessionServiceError` if an error occurs.
     */
    pub async fn get_all_sessions_by_user(
        &self,
        user_id: Uuid,
        current_user_id: Option<Uuid>,
    ) -> Result<Vec<SessionWithLaps>, SessionServiceError> {
        let result = if current_user_id == Some(user_id) {
            session::get_all_sessions_by_user(&self.db, user_id).await
        } else {
            session::get_all_public_sessions_by_user(&self.db, user_id).await
        };

        match result {
            Ok(Some(sessions)) => Ok(sessions),
            Ok(None) => Err(SessionServiceError::UserNotFound),
            Err(error) => Err(database_error(error)),
        }
    }

    /**
     * Retrieves a session with its associated laps by ID, if it's accessible to the current user.
     * The user has access to the session if it is public or if they are the owner of the session.
     *
     * # Arguments
     * * `session_id` - The ID of the session to retrieve.
     * * `current_user_id` - The ID of the currently authenticated user, if exists.
     *
     * # Returns
     * A `SessionWithLaps` instance representing the session with its laps if accessible,
     * or a `SessionServiceError` if the session is not found or an error occurs.
     */
    pub async fn get_session_by_id(
        &self,
        session_id: Uuid,
        current_user_id: Option<Uuid>,
    ) -> Result<SessionWithLaps, SessionServiceError> {
        match session::get_session_by_id(&self.db, session_id).await {
            Ok(Some(session))
                if session.session.session.is_public
                    || current_user_id == Some(session.session.session.user_id) =>
            {
                Ok(session)
            }
            Ok(Some(_)) | Ok(None) => Err(SessionServiceError::SessionNotFound),
            Err(error) => Err(database_error(error)),
        }
    }

    /**
     * Retrieves synchronization manifests for every session belonging to the given user.
     *
     * # Arguments
     * * `user_id` - The ID of the user whose session manifests should be retrieved.
     *
     * # Returns
     * The user's session manifests, or a `SessionServiceError` if an error occurs.
     */
    pub async fn get_session_manifests_by_user(
        &self,
        user_id: Uuid,
    ) -> Result<Vec<SessionManifest>, SessionServiceError> {
        session::get_session_manifests_by_user(&self.db, user_id)
            .await
            .map_err(database_error)
    }

    /**
     * Upserts multiple sessions and their associated laps for the given user.
     *
     * # Arguments
     * * `requests` - The sessions and their laps to synchronize.
     * * `user_id` - The ID of the user who owns the sessions.
     *
     * # Returns
     * The synchronization response for each session, or a `SessionServiceError` if an error occurs.
     */
    pub async fn sync_sessions(
        &self,
        requests: Vec<SessionUpsertRequest>,
        user_id: Uuid,
    ) -> Result<SessionSyncResponse, SessionServiceError> {
        // validate the requests before performing any sync operation
        validate_requests(&requests)?;

        session::sync_sessions(&self.db, requests, user_id)
            .await
            .map(|results| SessionSyncResponse { results })
            .map_err(save_session_error)
    }

    /**
     * Upserts one session and its associated laps for the given user.
     *
     * # Arguments
     * * `request` - The session and its laps to synchronize.
     * * `user_id` - The ID of the user who owns the session.
     *
     * # Returns
     * The synchronization response for the session, or a `SessionServiceError` if an error occurs.
     */
    pub async fn upsert_session(
        &self,
        request: SessionUpsertRequest,
        user_id: Uuid,
    ) -> Result<SessionSyncResponse, SessionServiceError> {
        // validate the request before performing the upsert operation
        validate_requests(std::slice::from_ref(&request))?;

        session::upsert_session_with_laps(&self.db, request, user_id)
            .await
            .map(|result| SessionSyncResponse { results: vec![result] })
            .map_err(save_session_error)
    }

    /**
     * Updates the visibility of a session owned by the given user.
     *
     * # Arguments
     * * `session_id` - The ID of the session to update.
     * * `user_id` - The ID of the user who owns the session.
     * * `is_public` - The new visibility status to set for the session.
     *
     * # Returns
     * The updated visibility information, or a `SessionServiceError` if an error occurs.
     */
    pub async fn update_session_visibility(
        &self,
        session_id: Uuid,
        user_id: Uuid,
        is_public: bool,
    ) -> Result<SessionVisibilityResponse, SessionServiceError> {
        match session::update_session_visibility(&self.db, session_id, user_id, is_public).await {
            Ok(Some(response)) => Ok(response),
            Ok(None) => Err(SessionServiceError::SessionNotFound),
            Err(error) => Err(database_error(error)),
        }
    }

    /**
     * Deletes every session belonging to the given user.
     *
     * # Arguments
     * * `user_id` - The ID of the user whose sessions should be deleted.
     *
     * # Returns
     * The deletion result for every session, or a `SessionServiceError` if an error occurs.
     */
    pub async fn delete_own_sessions(
        &self,
        user_id: Uuid,
    ) -> Result<SessionDeleteResponse, SessionServiceError> {
        session::delete_sessions_by_user(&self.db, user_id)
            .await
            .map(|session_ids| SessionDeleteResponse {
                results: session_ids
                    .into_iter()
                    .map(|id| SessionDeleteResult {
                        id,
                        status: SyncStatus::Deleted,
                    })
                    .collect(),
            })
            .map_err(database_error)
    }

    /**
     * Deletes one session owned by the given user.
     *
     * # Arguments
     * * `session_id` - The ID of the session to delete.
     * * `user_id` - The ID of the user who owns the session.
     *
     * # Returns
     * The deletion result for the session, or a `SessionServiceError` if an error occurs.
     */
    pub async fn delete_single_session(
        &self,
        session_id: Uuid,
        user_id: Uuid,
    ) -> Result<SessionDeleteResponse, SessionServiceError> {
        match session::delete_session_by_id(&self.db, session_id, user_id).await {
            Ok(Some(id)) => Ok(SessionDeleteResponse {
                results: vec![SessionDeleteResult {
                    id,
                    status: SyncStatus::Deleted,
                }],
            }),
            Ok(None) => Err(SessionServiceError::SessionNotFound),
            Err(error) => Err(database_error(error)),
        }
    }
}

/**
 * Validates a list of session upsert requests, ensuring there are no duplicate session or lap IDs,
 * the reference lap is part of the given session's laps, and all supporting lap IDs are valid UUIDs.
 *
 * # Arguments
 * * `requests` - The `SessionUpsertRequest` objects to validate.
 *
 * # Returns
 * `Ok(())` if all requests are valid, or a `SessionServiceError` if any validation fails.
 */
fn validate_requests(requests: &[SessionUpsertRequest]) -> Result<(), SessionServiceError> {
    let mut session_ids = HashSet::new();
    let mut lap_ids = HashSet::new();

    for request in requests {
        if !session_ids.insert(request.id) {
            return Err(SessionServiceError::DuplicateSessionId);
        }

        let request_lap_ids: HashSet<Uuid> = request.laps
            .iter()
            .map(|lap| lap.id)
            .collect();

        if request.laps.iter().any(|lap| !lap_ids.insert(lap.id)) {
            return Err(SessionServiceError::DuplicateLapId);
        }

        if request.reference_lap_id
            .is_some_and(|reference_lap_id| !request_lap_ids.contains(&reference_lap_id))
        {
            return Err(SessionServiceError::InvalidReferenceLap);
        }

        if request.analysis_feedback
            .iter()
            .flat_map(|feedback| &feedback.supporting_lap_ids)
            .any(|supporting_lap_id| Uuid::parse_str(supporting_lap_id).is_err())
        {
            return Err(SessionServiceError::InvalidSupportingLapId);
        }
    }

    Ok(())
}

/**
 * Converts a `SaveSessionError` into a `SessionServiceError`.
 *
 * # Arguments
 * * `error` - The `SaveSessionError` to convert.
 *
 * # Returns
 * The corresponding `SessionServiceError`.
 */
fn save_session_error(error: session::SaveSessionError) -> SessionServiceError {
    match error {
        session::SaveSessionError::SessionNotOwned => SessionServiceError::SessionNotFound,
        session::SaveSessionError::LapAssignedToAnotherSession => {
            SessionServiceError::LapAssignedToAnotherSession
        }
        session::SaveSessionError::InvalidGameReference => {
            SessionServiceError::InvalidGameReference
        }
        session::SaveSessionError::InvalidLayoutReference => {
            SessionServiceError::InvalidLayoutReference
        }
        session::SaveSessionError::InvalidCarReference => SessionServiceError::InvalidCarReference,
        session::SaveSessionError::InvalidSupportingLapId => {
            SessionServiceError::InvalidSupportingLapId
        }
        session::SaveSessionError::SupportingLapNotOwned => {
            SessionServiceError::SupportingLapNotOwned
        }
        session::SaveSessionError::IncompatibleSupportingLap => {
            SessionServiceError::IncompatibleSupportingLap
        }
        session::SaveSessionError::Internal => SessionServiceError::Internal,
        session::SaveSessionError::Database(error) => database_error(error),
    }
}

/**
 * Converts a `sqlx::Error` into a `SessionServiceError`.
 *
 * # Arguments
 * * `error` - The `sqlx::Error` to convert.
 *
 * # Returns
 * The corresponding `SessionServiceError`.
 */
fn database_error(error: sqlx::Error) -> SessionServiceError {
    tracing::error!(?error, "Session database operation failed");
    SessionServiceError::Internal
}
