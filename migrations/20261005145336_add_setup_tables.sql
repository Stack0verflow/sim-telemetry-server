CREATE TABLE setups (
    id UUID PRIMARY KEY,
    name TEXT NOT NULL,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    game_id UUID NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    track_id UUID NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
    car_id TEXT REFERENCES cars(id) ON DELETE CASCADE,
    conditions TEXT NOT NULL,
    source_path TEXT,
    values_hash TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL,
    last_updated_at TIMESTAMPTZ NOT NULL,
    is_public BOOLEAN NOT NULL DEFAULT FALSE
);

CREATE INDEX setups_user_id_idx ON setups (user_id);
CREATE INDEX setups_game_id_idx ON setups (game_id);
CREATE INDEX setups_track_id_idx ON setups (track_id);
CREATE INDEX setups_car_id_idx ON setups (car_id);
CREATE INDEX setups_public_game_track_car_idx
    ON setups (game_id, track_id, car_id)
    WHERE is_public = TRUE;

CREATE TABLE setup_values (
    setup_id UUID NOT NULL REFERENCES setups(id) ON DELETE CASCADE,
    category TEXT NOT NULL,
    key TEXT NOT NULL,
    value DOUBLE PRECISION NOT NULL,
    additional_value TEXT,
    unit TEXT,
    PRIMARY KEY (setup_id, category, key)
);
