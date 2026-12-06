-- Local SQLite Archive for Wuthering Waves Echo Helper (PRD §4)

CREATE TABLE IF NOT EXISTS characters_profile (
    character_id   TEXT PRIMARY KEY,
    sequence       INTEGER NOT NULL DEFAULT 0,
    weapon_id      TEXT,
    weapon_name    TEXT,
    weapon_level   TEXT,
    weapon_rank    INTEGER DEFAULT 1,
    updated_at     INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS echoes_inventory (
    fingerprint           TEXT PRIMARY KEY,
    echo_name             TEXT NOT NULL,
    cost                  INTEGER NOT NULL,
    level                 INTEGER NOT NULL DEFAULT 0,
    sonata_set            TEXT,
    main_stat_json        TEXT,
    substats_json         TEXT NOT NULL,
    status                TEXT NOT NULL CHECK (status IN ('equipped', 'pinned', 'cached', 'stale')),
    equipped_character_id TEXT,
    slot_index            INTEGER,
    first_seen_at         INTEGER NOT NULL,
    last_seen_at          INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_echoes_char_slot
    ON echoes_inventory (equipped_character_id, slot_index);

CREATE TABLE IF NOT EXISTS teams (
    team_id        TEXT PRIMARY KEY,
    name           TEXT NOT NULL,
    slot1_char_id  TEXT,
    slot2_char_id  TEXT,
    slot3_char_id  TEXT,
    is_template    INTEGER NOT NULL DEFAULT 0,
    updated_at     INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS sync_events (
    id             INTEGER PRIMARY KEY AUTOINCREMENT,
    event_type     TEXT NOT NULL,
    character_id   TEXT,
    summary        TEXT NOT NULL,
    created_at     INTEGER NOT NULL
);
