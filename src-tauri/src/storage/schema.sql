-- Local SQLite Archive for Wuthering Waves Echo Helper (UID-bound multi-account schema)

CREATE TABLE IF NOT EXISTS accounts (
    uid               TEXT PRIMARY KEY,
    player_name       TEXT NOT NULL DEFAULT '',
    server_id         TEXT,
    avatar_path       TEXT,
    last_seen_at      INTEGER NOT NULL,
    kuro_last_sync_at INTEGER
);

CREATE TABLE IF NOT EXISTS characters_profile (
    uid                   TEXT NOT NULL DEFAULT 'default',
    character_id          TEXT NOT NULL,
    sequence              INTEGER NOT NULL DEFAULT 0,
    weapon_id             TEXT,
    weapon_name           TEXT,
    weapon_level          TEXT,
    weapon_rank           INTEGER DEFAULT 1,
    source                TEXT NOT NULL DEFAULT 'vision',
    needs_metadata_update INTEGER NOT NULL DEFAULT 0,
    updated_at            INTEGER NOT NULL,
    PRIMARY KEY (uid, character_id)
);

CREATE TABLE IF NOT EXISTS echoes_inventory (
    uid                   TEXT NOT NULL DEFAULT 'default',
    fingerprint           TEXT NOT NULL,
    echo_name             TEXT NOT NULL,
    cost                  INTEGER NOT NULL,
    level                 INTEGER NOT NULL DEFAULT 0,
    sonata_set            TEXT,
    main_stat_json        TEXT,
    substats_json         TEXT NOT NULL,
    status                TEXT NOT NULL CHECK (status IN ('equipped', 'pinned', 'cached', 'stale')),
    equipped_character_id TEXT,
    slot_index            INTEGER,
    source                TEXT NOT NULL DEFAULT 'vision',
    needs_metadata_update INTEGER NOT NULL DEFAULT 0,
    first_seen_at         INTEGER NOT NULL,
    last_seen_at          INTEGER NOT NULL,
    PRIMARY KEY (uid, fingerprint)
);

CREATE INDEX IF NOT EXISTS idx_echoes_uid_char_slot
    ON echoes_inventory (uid, equipped_character_id, slot_index);

CREATE TABLE IF NOT EXISTS teams (
    uid            TEXT NOT NULL DEFAULT 'default',
    team_id        TEXT NOT NULL,
    name           TEXT NOT NULL,
    slot1_char_id  TEXT,
    slot2_char_id  TEXT,
    slot3_char_id  TEXT,
    is_template    INTEGER NOT NULL DEFAULT 0,
    updated_at     INTEGER NOT NULL,
    PRIMARY KEY (uid, team_id)
);

CREATE TABLE IF NOT EXISTS sync_events (
    id             INTEGER PRIMARY KEY AUTOINCREMENT,
    uid            TEXT NOT NULL DEFAULT 'default',
    event_type     TEXT NOT NULL,
    character_id   TEXT,
    summary        TEXT NOT NULL,
    created_at     INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS app_meta (
    key            TEXT PRIMARY KEY,
    value          TEXT NOT NULL,
    updated_at     INTEGER NOT NULL
);
