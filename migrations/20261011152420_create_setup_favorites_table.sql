CREATE TABLE setup_favorites (
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    setup_id UUID NOT NULL REFERENCES setups(id) ON DELETE CASCADE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),

    PRIMARY KEY (user_id, setup_id)
);

CREATE INDEX setup_favorites_setup_id_idx
    ON setup_favorites (setup_id);
