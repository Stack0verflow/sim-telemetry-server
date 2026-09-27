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
 * The corresponding insert user error.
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
