use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    models::setup::{
        SetupDeleteResponse, SetupDeleteResult, SetupFavoriteResponse, SetupManifest, SetupSyncResponse, SetupUpsertRequest, SetupVisibilityResponse, SetupWithValues, SyncStatus,
    }, repositories::setup,
};

#[derive(Clone)]
pub struct SetupService {
    db: PgPool,
}

/**
 * Errors that can occur within the `SetupService`.
 *
 * # Variants:
 * * `UserNotFound`: The requested user does not exist.
 * * `SetupNotFound`: The requested setup does not exist.
 * * `SetupFavoriteNotFound`: The requested favorite setup does not exist.
 * * `Internal`: An internal error occurred within the service.
 */
pub enum SetupServiceError {
    UserNotFound,
    SetupNotFound,
    SetupFavoriteNotFound,
    Internal,
}

impl SetupService {
    /**
     * Creates a new instance of the `SetupService`.
     *
     * # Arguments
     * * `db` - The database connection pool to use for queries.
     *
     * # Returns
     * A new instance of the `SetupService`.
     */
    pub fn new(db: PgPool) -> Self {
        Self { db }
    }

    /**
     * Retrieves all setups and their values.
     *
     * # Returns
     * All setups with their associated values, or a `SetupServiceError` if the query fails.
     */
    pub async fn get_all_setups(&self) -> Result<Vec<SetupWithValues>, SetupServiceError> {
        setup::get_all_setups(&self.db)
            .await
            .map_err(database_error)
    }

    /**
     * Retrieves all public setups and their values.
     *
     * # Returns
     * All public setups with their associated values, or a `SetupServiceError` if the query fails.
     */
    pub async fn get_all_public_setups(&self) -> Result<Vec<SetupWithValues>, SetupServiceError> {
        setup::get_all_public_setups(&self.db)
            .await
            .map_err(database_error)
    }

    /**
     * Retrieves all setups belonging to the given user and their values.
     *
     * # Arguments
     * * `user_id` - The ID of the user whose setups should be retrieved.
     * * `current_user_id` - The ID of the currently authenticated user, if one exists.
     *
     * # Returns
     * The user's setups with their associated values, or a `SetupServiceError` if the user does not
     * exist or the query fails.
     */
    pub async fn get_all_setups_by_user(
        &self,
        user_id: Uuid,
        current_user_id: Option<Uuid>,
    ) -> Result<Vec<SetupWithValues>, SetupServiceError> {
        let result = if current_user_id == Some(user_id) {
            setup::get_all_setups_by_user(&self.db, user_id).await
        } else {
            setup::get_all_public_setups_by_user(&self.db, user_id).await
        };

        match result {
            Ok(Some(setups)) => Ok(setups),
            Ok(None) => Err(SetupServiceError::UserNotFound),
            Err(error) => Err(database_error(error)),
        }
    }

    /**
     * Retrieves all favorite setups belonging to the given user.
     *
     * # Arguments
     * * `user_id` - The ID of the user whose favorite setups should be retrieved.
     *
     * # Returns
     * The user's favorite setups with their associated values, or a `SetupServiceError` if the query fails.
     */
    pub async fn get_all_favorite_setups_by_user(
        &self,
        user_id: Uuid,
    ) -> Result<Vec<SetupWithValues>, SetupServiceError> {
        setup::get_all_favorite_setups_by_user(&self.db, user_id)
            .await
            .map_err(database_error)
    }

    /**
     * Retrieves a setup and its values by ID.
     *
     * # Arguments
     * * `setup_id` - The ID of the setup to retrieve.
     * * `current_user_id` - The ID of the currently authenticated user, if one exists.
     *
     * # Returns
     * The setup with its associated values, or a `SetupServiceError` if it does not exist or the
     * query fails.
     */
    pub async fn get_setup_by_id(
        &self,
        setup_id: Uuid,
        current_user_id: Option<Uuid>,
    ) -> Result<SetupWithValues, SetupServiceError> {
        match setup::get_setup_by_id(&self.db, setup_id).await {
            Ok(Some(setup))
                if setup.setup.setup.is_public
                    || current_user_id == Some(setup.setup.setup.user_id) =>
            {
                Ok(setup)
            }
            Ok(Some(_)) => Err(SetupServiceError::SetupNotFound),
            Ok(None) => Err(SetupServiceError::SetupNotFound),
            Err(error) => Err(database_error(error)),
        }
    }

    /**
     * Retrieves synchronization manifests for every setup belonging to the given user.
     *
     * # Arguments
     * * `user_id` - The ID of the user whose setup manifests should be retrieved.
     *
     * # Returns
     * The user's setup manifests, or a `SetupServiceError` if the query fails.
     */
    pub async fn get_setup_manifests_by_user(
        &self,
        user_id: Uuid,
    ) -> Result<Vec<SetupManifest>, SetupServiceError> {
        setup::get_setup_manifests_by_user(&self.db, user_id)
            .await
            .map_err(database_error)
    }

    /**
     * Upserts multiple setups and their values for the given user.
     *
     * # Arguments
     * * `requests` - The setups and values to synchronize.
     * * `user_id` - The ID of the user who owns the setups.
     *
     * # Returns
     * The synchronization result for each setup, or a `SetupServiceError` if the operation fails.
     */
    pub async fn sync_setups(
        &self,
        requests: Vec<SetupUpsertRequest>,
        user_id: Uuid,
    ) -> Result<SetupSyncResponse, SetupServiceError> {
        setup::sync_setups(&self.db, requests, user_id)
            .await
            .map(|results| SetupSyncResponse { results })
            .map_err(save_setup_error)
    }

    /**
     * Upserts one setup and its values for the given user.
     *
     * # Arguments
     * * `request` - The setup and values to save.
     * * `user_id` - The ID of the user who owns the setup.
     *
     * # Returns
     * The saved setup and its values, or a `SetupServiceError` if the operation fails.
     */
    pub async fn upsert_setup(
        &self,
        request: SetupUpsertRequest,
        user_id: Uuid,
    ) -> Result<SetupSyncResponse, SetupServiceError> {
        setup::upsert_setup_with_values(&self.db, request, user_id)
            .await
            .map(|result| SetupSyncResponse { results: vec![result] })
            .map_err(save_setup_error)
    }

    /**
     * Toggles the visibility of a setup owned by the given user.
     *
     * # Arguments
     * * `setup_id` - The ID of the setup whose visibility should be toggled.
     * * `user_id` - The ID of the user who owns the setup.
     * * `is_public` - The new visibility status to set for the setup.
     *
     * # Returns
     * The updated visibility information, or a `SetupServiceError` if the setup does not exist,
     * is not owned by the user, or the query fails.
     */
    pub async fn toggle_setup_visibility(
        &self,
        setup_id: Uuid,
        user_id: Uuid,
        is_public: bool,
    ) -> Result<SetupVisibilityResponse, SetupServiceError> {
        match setup::toggle_setup_visibility(&self.db, setup_id, user_id, is_public).await {
            Ok(Some(response)) => Ok(response),
            Ok(None) => Err(SetupServiceError::SetupNotFound),
            Err(error) => Err(database_error(error)),
        }
    }

    /**
     * Marks a setup as a favorite for the given user.
     *
     * # Arguments
     * * `setup_id` - The ID of the setup to be favorited.
     * * `user_id` - The ID of the user who owns the setup.
     *
     * # Returns
     * The favorite status and update timestamp, or a `SetupServiceError` if the setup does not exist
     * or the query fails.
     */
    pub async fn favorite_setup(
        &self,
        setup_id: Uuid,
        user_id: Uuid,
    ) -> Result<SetupFavoriteResponse, SetupServiceError> {
        match setup::favorite_setup(&self.db, setup_id, user_id).await {
            Ok(Some(response)) => Ok(response),
            Ok(None) => Err(SetupServiceError::SetupNotFound),
            Err(error) => Err(database_error(error)),
        }
    }

    /**
     * Removes a setup from the favorites of the given user.
     *
     * # Arguments
     * * `setup_id` - The ID of the setup to be unfavorited.
     * * `user_id` - The ID of the user who owns the setup.
     *
     * # Returns
     * The favorite status and update timestamp, or a `SetupServiceError` if the setup does not exist
     * or the query fails.
     */
    pub async fn unfavorite_setup(
        &self,
        setup_id: Uuid,
        user_id: Uuid,
    ) -> Result<SetupFavoriteResponse, SetupServiceError> {
        match setup::unfavorite_setup(&self.db, setup_id, user_id).await {
            Ok(Some(response)) => Ok(response),
            Ok(None) => Err(SetupServiceError::SetupFavoriteNotFound),
            Err(error) => Err(database_error(error)),
        }
    }

    /**
     * Deletes every setup belonging to the given user.
     *
     * # Arguments
     * * `user_id` - The ID of the user whose setups should be deleted.
     *
     * # Returns
     * The deletion result for every removed setup, or a `SetupServiceError` if the query fails.
     */
    pub async fn delete_own_setups(
        &self,
        user_id: Uuid,
    ) -> Result<SetupDeleteResponse, SetupServiceError> {
        setup::delete_setups_by_user(&self.db, user_id)
            .await
            .map(|setup_ids| SetupDeleteResponse {
                results: setup_ids
                    .into_iter()
                    .map(|id| SetupDeleteResult {
                        id,
                        status: SyncStatus::Deleted,
                    })
                    .collect(),
            })
            .map_err(database_error)
    }

    /**
     * Deletes one setup if it belongs to the given user.
     *
     * # Arguments
     * * `setup_id` - The ID of the setup to delete.
     * * `user_id` - The ID of the user who owns the setup.
     *
     * # Returns
     * The deletion result, or a `SetupServiceError` if the setup is unavailable or the query fails.
     */
    pub async fn delete_single_setup(
        &self,
        setup_id: Uuid,
        user_id: Uuid,
    ) -> Result<SetupDeleteResponse, SetupServiceError> {
        match setup::delete_setup_by_id(&self.db, setup_id, user_id).await {
            Ok(Some(id)) => Ok(SetupDeleteResponse {
                results: vec![SetupDeleteResult {
                    id,
                    status: SyncStatus::Deleted,
                }],
            }),
            Ok(None) => Err(SetupServiceError::SetupNotFound),
            Err(error) => Err(database_error(error)),
        }
    }

}

/**
 * Converts a `SaveSetupError` into a `SetupServiceError`.
 * 
 * # Arguments
 * * `error` - The setup save error to convert.
 *
 * # Returns
 * The corresponding `SetupServiceError`.
 */
fn save_setup_error(error: setup::SaveSetupError) -> SetupServiceError {
    match error {
        setup::SaveSetupError::SetupNotOwned => SetupServiceError::SetupNotFound,
        setup::SaveSetupError::Database(error) => database_error(error),
    }
}

/**
 * Converts a `sqlx::Error` into a `SetupServiceError`.
 *
 * # Arguments
 * * `error` - The `sqlx::Error` to convert.
 *
 * # Returns
 * The corresponding `SetupServiceError`.
 */
fn database_error(error: sqlx::Error) -> SetupServiceError {
    tracing::error!(?error, "Setup database operation failed");
    SetupServiceError::Internal
}
