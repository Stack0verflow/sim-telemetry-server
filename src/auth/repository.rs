use sqlx::{Executor, PgPool, Postgres, Row, postgres::PgRow};

use super::models::{NewSession, NewUser, User};

/**
 * Errors that can occur when inserting a new user into the database.
 */
pub enum InsertUserError {
    UsernameTaken,
    EmailTaken,
    Database(sqlx::Error),
}

/**
 * Errors that can occur when updating a user's profile.
 */
pub enum UpdateProfileError {
    UsernameTaken,
    EmailTaken,
    Database(sqlx::Error),
}

/**
 * Inserts a new user into the database.
 *
 * # Arguments
 * * `executor` - The database executor to use for the query.
 * * `user` - The new user to insert.
 *
 * # Returns
 * The inserted user, or the error that occurred during insertion.
 */
pub async fn insert_user<'e, E>(executor: E, user: NewUser<'_>) -> Result<User, InsertUserError>
where
    E: Executor<'e, Database = Postgres>,
{
    let row = sqlx::query(
        r#"
        INSERT INTO users (id, username, email, password_hash)
        VALUES ($1, $2, $3, $4)
        RETURNING id, username, email, password_hash, created_at, updated_at
        "#,
    )
        .bind(user.id)
        .bind(user.username)
        .bind(user.email)
        .bind(user.password_hash)
        .fetch_one(executor)
        .await
        .map_err(map_insert_user_error)?;

    user_from_row(row).map_err(InsertUserError::Database)
}

/**
 * Finds a user by their username.
 *
 * # Arguments
 * * `pool` - The database connection pool to use for the query.
 * * `username` - The username of the user to find.
 *
 * # Returns
 * The user with the specified username, if found, or the error that occurred while querying the database.
 */
pub async fn find_user_by_username(pool: &PgPool, username: &str) -> Result<Option<User>, sqlx::Error> {
    let row = sqlx::query(
        r#"
        SELECT id, username, email, password_hash, created_at, updated_at
        FROM users
        WHERE LOWER(username) = LOWER($1)
        "#,
    )
        .bind(username)
        .fetch_optional(pool)
        .await?;

    row.map(user_from_row).transpose()
}

/**
 * Updates the supplied profile fields and returns the updated user.
 * 
 * # Arguments
 * * `pool` - The database connection pool to use for the query.
 * * `user_id` - The ID of the user whose profile is being updated.
 * * `username` - The new username for the user, if provided.
 * * `email` - The new email for the user, if provided.
 *
 * # Returns
 * The updated `User`, or the error that occurred during the update.
 */
pub async fn update_profile(
    pool: &PgPool,
    user_id: uuid::Uuid,
    username: Option<&str>,
    email: Option<&str>,
) -> Result<User, UpdateProfileError> {
    let row = sqlx::query(
        r#"
        UPDATE users
        SET username = COALESCE($2, username),
            email = COALESCE($3, email),
            updated_at = NOW()
        WHERE id = $1
        RETURNING id, username, email, password_hash, created_at, updated_at
        "#,
    )
        .bind(user_id)
        .bind(username)
        .bind(email)
        .fetch_one(pool)
        .await
        .map_err(map_update_profile_error)?;

    user_from_row(row).map_err(UpdateProfileError::Database)
}

/**
 * Inserts a new session into the database.
 * 
 * # Arguments
 * * `executor` - The database executor to use for the query.
 * * `session` - The new session to insert.
 *
 * # Returns
 * The inserted session, or the error that occurred during insertion.
 */
pub async fn insert_session<'e, E>(executor: E, session: NewSession<'_>) -> Result<(), sqlx::Error>
where
    E: Executor<'e, Database = Postgres>,
{
    sqlx::query(
        r#"
        INSERT INTO auth_sessions (token_hash, user_id, expires_at)
        VALUES ($1, $2, $3)
        "#,
    )
        .bind(session.token_hash)
        .bind(session.user_id)
        .bind(session.expires_at)
        .execute(executor)
        .await?;

    Ok(())
}

/**
 * Finds a user by their session token hash.
 * 
 * # Arguments
 * * `pool` - The database connection pool to use for the query.
 * * `token_hash` - The session token hash of the user to find.
 *
 * # Returns
 * The user associated with the specified session token hash, if found, or the error that occurred while querying the database.
 */
pub async fn find_user_by_session(pool: &PgPool, token_hash: &[u8]) -> Result<Option<User>, sqlx::Error> {
    let row = sqlx::query(
        r#"
        SELECT u.id, u.username, u.email, u.password_hash, u.created_at, u.updated_at
        FROM auth_sessions AS session
        INNER JOIN users AS u ON u.id = session.user_id
        WHERE session.token_hash = $1 AND session.expires_at > NOW()
        "#,
    )
        .bind(token_hash)
        .fetch_optional(pool)
        .await?;

    row.map(user_from_row).transpose()
}

/**
 * Deletes a session from the database by its token hash.
 *
 * # Arguments
 * * `pool` - The database connection pool to use for the query.
 * * `token_hash` - The session token hash of the session to delete.
 *
 * # Returns
 * `Ok(())` if the session was successfully deleted, or an error if the deletion failed.
 */
pub async fn delete_session(pool: &PgPool, token_hash: &[u8]) -> Result<(), sqlx::Error> {
    sqlx::query(
        "DELETE FROM auth_sessions WHERE token_hash = $1"
    )
        .bind(token_hash)
        .execute(pool)
        .await?;

    Ok(())
}

/**
 * Deletes all of a user's sessions except the currently active session.
 *
 * # Arguments
 * * `executor` - The database executor to use for the query.
 * * `user_id` - The ID of the user whose sessions are to be deleted.
 * * `current_token_hash` - The session token hash of the currently active session.
 *
 * # Returns
 * `Ok(())` if the other sessions were successfully deleted, or an error if the deletion failed.
 */
pub async fn delete_other_sessions<'e, E>(
    executor: E,
    user_id: uuid::Uuid,
    current_token_hash: &[u8],
) -> Result<(), sqlx::Error>
where
    E: Executor<'e, Database = Postgres>,
{
    sqlx::query(
        r#"
        DELETE FROM auth_sessions
        WHERE user_id = $1 AND token_hash <> $2
        "#,
    )
        .bind(user_id)
        .bind(current_token_hash)
        .execute(executor)
        .await?;

    Ok(())
}

/**
 * Updates a user's password hash.
 * 
 * # Arguments
 * * `executor` - The database executor to use for the query.
 * * `user_id` - The ID of the user whose password is to be updated.
 * * `password_hash` - The new password hash for the user.
 *
 * # Returns
 * `Ok(())` if the password was successfully updated, or an error if the update failed.
 */
pub async fn update_password<'e, E>(
    executor: E,
    user_id: uuid::Uuid,
    password_hash: &str,
) -> Result<(), sqlx::Error>
where
    E: Executor<'e, Database = Postgres>,
{
    sqlx::query(
        r#"
        UPDATE users
        SET password_hash = $2,
            updated_at = NOW()
        WHERE id = $1
        "#,
    )
        .bind(user_id)
        .bind(password_hash)
        .execute(executor)
        .await?;

    Ok(())
}

/**
 * Deletes all expired sessions from the database.
 *
 * # Arguments
 * * `pool` - The database connection pool to use for the query.
 *
 * # Returns
 * `Ok(())` if the expired sessions were successfully deleted, or an error if the deletion failed.
 */
pub async fn delete_expired_sessions(pool: &PgPool) -> Result<(), sqlx::Error> {
    sqlx::query(
        "DELETE FROM auth_sessions WHERE expires_at <= NOW()"
    )
        .execute(pool)
        .await?;

    Ok(())
}

/**
 * Creates a `User` instance from a database row.
 *
 * # Arguments
 * * `row` - The database row containing user information.
 *
 * # Returns
 * The resulting `User` or a database error.
 */
fn user_from_row(row: PgRow) -> Result<User, sqlx::Error> {
    Ok(User {
        id: row.try_get("id")?,
        username: row.try_get("username")?,
        email: row.try_get("email")?,
        password_hash: row.try_get("password_hash")?,
        created_at: row.try_get("created_at")?,
        updated_at: row.try_get("updated_at")?,
    })
}

/**
 * Maps a SQLx error to an `InsertUserError`.
 * 
 * # Arguments
 * * `error` - The SQLx error to map.
 *
 * # Returns
 * The corresponding `InsertUserError`.
 */
fn map_insert_user_error(error: sqlx::Error) -> InsertUserError {
    if let sqlx::Error::Database(database_error) = &error {
        match database_error.constraint() {
            Some("users_username_lower_uidx") => return InsertUserError::UsernameTaken,
            Some("users_email_lower_uidx") => return InsertUserError::EmailTaken,
            _ => {}
        }
    }

    InsertUserError::Database(error)
}

/**
 * Maps a SQLx error to an `UpdateProfileError`.
 *
 * # Arguments
 * * `error` - The SQLx error to map.
 *
 * # Returns
 * The corresponding `UpdateProfileError`.
 */
fn map_update_profile_error(error: sqlx::Error) -> UpdateProfileError {
    if let sqlx::Error::Database(database_error) = &error {
        match database_error.constraint() {
            Some("users_username_lower_uidx") => return UpdateProfileError::UsernameTaken,
            Some("users_email_lower_uidx") => return UpdateProfileError::EmailTaken,
            _ => {}
        }
    }

    UpdateProfileError::Database(error)
}
