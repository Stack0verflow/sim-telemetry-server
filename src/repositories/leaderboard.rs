use sqlx::PgPool;

use crate::models::leaderboard::{
    LeaderboardCategoryOption, LeaderboardFilter, LeaderboardPageRow, LeaderboardResponse,
};

/**
 * Retrieves the available leaderboard category options from the database.
 *
 * # Arguments
 * * `pool` - The database connection pool to use for the query.
 *
 * # Returns
 * A vector of `LeaderboardCategoryOption` representing the available leaderboard categories,
 * or the database error that occurred.
 */
pub async fn get_options(pool: &PgPool) -> Result<Vec<LeaderboardCategoryOption>, sqlx::Error> {
    sqlx::query_as::<_, LeaderboardCategoryOption>(
        r#"
        SELECT DISTINCT
            sessions.game_id,
            games.name AS game_name,
            sessions.layout_id,
            tracks.name AS track_name,
            track_layouts.name AS layout_name,
            cars.class AS car_class,
            sessions.conditions
        FROM sessions
        INNER JOIN laps ON laps.session_id = sessions.id
        INNER JOIN games ON games.id = sessions.game_id
        INNER JOIN track_layouts ON track_layouts.id = sessions.layout_id
        INNER JOIN tracks ON tracks.id = track_layouts.track_id
        INNER JOIN cars ON cars.id = sessions.car_id
        WHERE sessions.is_public = TRUE
          AND laps.is_valid = TRUE
          AND laps.lap_time > 0
        ORDER BY
            game_name,
            sessions.game_id,
            track_name,
            layout_name,
            sessions.layout_id,
            car_class,
            sessions.conditions
        "#,
    )
        .fetch_all(pool)
        .await
}

/**
 * Retrieves the leaderboard entries based on the specified filter.
 *
 * # Arguments
 * * `pool` - The database connection pool to use for the query.
 * * `filter` - The filter criteria for the leaderboard query.
 *
 * # Returns
 * A `LeaderboardResponse` object containing the leaderboard entries and the total number of entries,
 * or the database error that occurred.
 */
pub async fn get_leaderboard(
    pool: &PgPool,
    filter: &LeaderboardFilter,
) -> Result<LeaderboardResponse, sqlx::Error> {
    /*
        Selects the eligible laps based on the filter criteria,
        gets the personal best laps for each user and orders them,
        so every user's fastest lap gets personal_best_order = 1,
        then ranks the personal best laps from all users to determine the overall leaderboard positions,
        gets the total number of ranked entries,
        applies limit and pagination,
        and returns the final leaderboard page along with the total count.
    */
    let rows = sqlx::query_as::<_, LeaderboardPageRow>(
        r#"
        WITH eligible_laps AS (
            SELECT
                sessions.user_id,
                users.username,
                cars.name AS car_name,
                laps.lap_time,
                sessions.id AS session_id,
                sessions.ended_at AS session_ended_at,
                laps.id AS lap_id,
                ROW_NUMBER() OVER (
                    PARTITION BY sessions.user_id
                    ORDER BY
                        laps.lap_time ASC,
                        sessions.ended_at ASC,
                        sessions.id ASC,
                        laps.id ASC
                ) AS personal_best_order
            FROM sessions
            INNER JOIN laps ON laps.session_id = sessions.id
            INNER JOIN users ON users.id = sessions.user_id
            INNER JOIN cars ON cars.id = sessions.car_id
            WHERE sessions.is_public = TRUE
              AND laps.is_valid = TRUE
              AND laps.lap_time > 0
              AND sessions.game_id = $1
              AND sessions.layout_id = $2
              AND cars.class = $3
              AND sessions.conditions = $4
        ),
        personal_bests AS (
            SELECT *
            FROM eligible_laps
            WHERE personal_best_order = 1
        ),
        ranked AS (
            SELECT
                ROW_NUMBER() OVER (
                    ORDER BY
                        lap_time ASC,
                        session_ended_at ASC,
                        session_id ASC,
                        lap_id ASC
                ) AS rank,
                username,
                car_name,
                lap_time,
                session_id,
                session_ended_at
            FROM personal_bests
        ),
        totals AS (
            SELECT COUNT(*) AS total
            FROM ranked
        ),
        page AS (
            SELECT *
            FROM ranked
            ORDER BY rank
            LIMIT $6
            OFFSET $5
        )
        SELECT
            page.rank,
            page.username,
            page.car_name,
            page.lap_time,
            page.session_id,
            page.session_ended_at,
            totals.total
        FROM totals
        LEFT JOIN page ON TRUE
        ORDER BY page.rank NULLS LAST
        "#,
    )
        .bind(filter.game_id)
        .bind(filter.layout_id)
        .bind(&filter.car_class)
        .bind(&filter.conditions)
        .bind(filter.offset)
        .bind(filter.limit)
        .fetch_all(pool)
        .await?;

    let total = rows.first()
        .map_or(0, |row| row.total);
    let entries = rows
        .into_iter()
        .filter_map(LeaderboardPageRow::into_entry)
        .collect();

    Ok(LeaderboardResponse { entries, total })
}
