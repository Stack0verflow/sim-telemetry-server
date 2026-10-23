CREATE INDEX sessions_public_leaderboard_category_idx
    ON sessions (game_id, layout_id, conditions, car_id, user_id, ended_at, id)
    WHERE is_public = TRUE;

CREATE INDEX laps_valid_leaderboard_time_idx
    ON laps (session_id, lap_time, id)
    WHERE is_valid = TRUE AND lap_time > 0;

CREATE INDEX cars_class_id_idx ON cars (class, id);
