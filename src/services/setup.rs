use sqlx::PgPool;
use uuid::Uuid;

use crate::{models::setup::SetupWithValues, repositories::setup};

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
 * * `Internal`: An internal error occurred within the service.
 */
pub enum SetupServiceError {
    UserNotFound,
    SetupNotFound,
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
                if setup.setup.is_public || current_user_id == Some(setup.setup.user_id) =>
            {
                Ok(setup)
            }
            Ok(Some(_)) => Err(SetupServiceError::SetupNotFound),
            Ok(None) => Err(SetupServiceError::SetupNotFound),
            Err(error) => Err(database_error(error)),
        }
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
