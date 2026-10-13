CREATE TABLE sessions (
    id UUID PRIMARY KEY,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    game_id UUID NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    layout_id UUID NOT NULL REFERENCES track_layouts(id) ON DELETE CASCADE,
    car_id TEXT NOT NULL REFERENCES cars(id) ON DELETE CASCADE,
    status TEXT NOT NULL,
    length BIGINT NOT NULL,
    session_type TEXT NOT NULL,
    is_online BOOLEAN NOT NULL DEFAULT FALSE,
    started_at TIMESTAMPTZ NOT NULL,
    ended_at TIMESTAMPTZ NOT NULL,
    conditions TEXT NOT NULL,
    average_temperature DOUBLE PRECISION NOT NULL,
    analysis_status TEXT NOT NULL,
    analysis_generated_at TIMESTAMPTZ,
    reference_lap_id UUID,
    analysis_metrics JSONB NOT NULL,
    analysis_feedback JSONB NOT NULL,
    metadata_hash TEXT NOT NULL,
    is_public BOOLEAN NOT NULL DEFAULT FALSE
);

CREATE TABLE laps (
    id UUID PRIMARY KEY,
    session_id UUID NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
    lap_number INTEGER NOT NULL,
    lap_time BIGINT NOT NULL,
    sector1_time BIGINT NOT NULL,
    sector2_time BIGINT NOT NULL,
    sector3_time BIGINT NOT NULL,
    is_valid BOOLEAN NOT NULL DEFAULT TRUE,
    setup_id UUID REFERENCES setups(id) ON DELETE SET NULL,
    track_conditions TEXT NOT NULL,
    weather TEXT NOT NULL,
    air_temperature DOUBLE PRECISION NOT NULL,
    track_temperature DOUBLE PRECISION NOT NULL,
    grip_level TEXT NOT NULL,
    rubber_level DOUBLE PRECISION NOT NULL,
    wind_speed DOUBLE PRECISION NOT NULL,
    wind_direction TEXT NOT NULL,

    CONSTRAINT laps_session_id_id_key UNIQUE (session_id, id)
);

-- Add foreign key constraint for reference lap in sessions table
ALTER TABLE sessions
    ADD CONSTRAINT sessions_reference_lap_id_fkey
    FOREIGN KEY (id, reference_lap_id)
    REFERENCES laps (session_id, id)
    ON DELETE SET NULL (reference_lap_id)
    DEFERRABLE INITIALLY DEFERRED;

-- Index for the sessions table for querying sessions by user and start time
CREATE INDEX sessions_user_started_at_idx
    ON sessions (user_id, started_at DESC, id);

-- Index for the sessions table for querying public sessions by start time
CREATE INDEX sessions_public_started_at_idx
    ON sessions (started_at DESC, id)
    WHERE is_public = TRUE;

-- Indexes for the sessions table to get sessions by game, layout and car
CREATE INDEX sessions_game_id_idx ON sessions (game_id);
CREATE INDEX sessions_layout_id_idx ON sessions (layout_id);
CREATE INDEX sessions_car_id_idx ON sessions (car_id);

-- Index for the sessions table for querying public sessions by game, layout and car
CREATE INDEX sessions_public_game_layout_car_idx
    ON sessions (game_id, layout_id, car_id)
    WHERE is_public = TRUE;

-- Index for the laps table for querying laps by session and lap number
CREATE INDEX laps_session_lap_number_id_idx
    ON laps (session_id, lap_number, id);

-- Index for the laps table for querying laps by setup
CREATE INDEX laps_setup_id_idx ON laps (setup_id);
