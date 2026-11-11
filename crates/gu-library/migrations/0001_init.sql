CREATE TABLE systems (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    full_name TEXT NOT NULL,
    manufacturer TEXT,
    year INTEGER,
    rom_dir TEXT NOT NULL,
    extensions TEXT NOT NULL,
    platform_ids TEXT NOT NULL,
    alt_emulator TEXT,
    sort_order INTEGER NOT NULL DEFAULT 0,
    hidden INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE games (
    id INTEGER PRIMARY KEY,
    system_id TEXT NOT NULL REFERENCES systems(id) ON DELETE CASCADE,
    path TEXT NOT NULL,
    is_dir INTEGER NOT NULL DEFAULT 0,
    name TEXT NOT NULL,
    sort_name TEXT NOT NULL,
    description TEXT,
    release_date TEXT,
    developer TEXT,
    publisher TEXT,
    genre TEXT,
    players_min INTEGER,
    players_max INTEGER,
    rating REAL,
    age_rating INTEGER,
    kid_friendly INTEGER NOT NULL DEFAULT 0,
    hidden INTEGER NOT NULL DEFAULT 0,
    source TEXT NOT NULL,
    launch_uri TEXT,
    alt_emulator TEXT,
    folderlink TEXT,
    added_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    UNIQUE (system_id, path)
);
CREATE INDEX games_system ON games(system_id);
CREATE INDEX games_sort_name ON games(sort_name);
CREATE INDEX games_rating ON games(rating);

CREATE TABLE game_user (
    game_id INTEGER PRIMARY KEY REFERENCES games(id) ON DELETE CASCADE,
    favorite INTEGER NOT NULL DEFAULT 0,
    play_count INTEGER NOT NULL DEFAULT 0,
    playtime_s INTEGER NOT NULL DEFAULT 0,
    last_played INTEGER,
    emulator_override TEXT,
    disc_choice TEXT
);

CREATE TABLE game_locks (
    game_id INTEGER NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    field TEXT NOT NULL,
    PRIMARY KEY (game_id, field)
);

CREATE TABLE media (
    game_id INTEGER NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    kind TEXT NOT NULL,
    path TEXT NOT NULL,
    width INTEGER,
    height INTEGER,
    mtime INTEGER,
    PRIMARY KEY (game_id, kind)
);

CREATE TABLE collections (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL UNIQUE,
    kind TEXT NOT NULL CHECK (kind IN ('custom', 'auto', 'filter')),
    rules_json TEXT,
    sort_order INTEGER NOT NULL DEFAULT 0,
    group_name TEXT
);

CREATE TABLE collection_games (
    collection_id INTEGER NOT NULL REFERENCES collections(id) ON DELETE CASCADE,
    game_id INTEGER NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    position INTEGER NOT NULL,
    PRIMARY KEY (collection_id, game_id)
);

CREATE INDEX collection_games_game ON collection_games(game_id);

CREATE TABLE play_sessions (
    id INTEGER PRIMARY KEY,
    game_id INTEGER NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    started_at INTEGER NOT NULL,
    ended_at INTEGER,
    exit_code INTEGER,
    emulator TEXT
);

CREATE INDEX play_sessions_game ON play_sessions(game_id);

CREATE TABLE scrape_state (
    game_id INTEGER NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    source TEXT NOT NULL,
    status TEXT NOT NULL,
    matched_by TEXT,
    last_try INTEGER,
    retry_after INTEGER,
    PRIMARY KEY (game_id, source)
);

CREATE VIRTUAL TABLE games_fts USING fts5(
    name, file, developer, publisher, genre, system,
    tokenize = 'unicode61 remove_diacritics 2'
);
