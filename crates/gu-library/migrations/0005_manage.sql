-- Value of a field before its first manual edit, as JSON ("Reset" puts it back).
ALTER TABLE game_locks ADD COLUMN original TEXT;

-- ES-DE write-back queue: the groups of milestone 2 plus one entry per descriptive field
-- changed by the editor or filled by the scraper ('meta:name', 'meta:desc'…).
CREATE TABLE esde_dirty_new (
    game_id INTEGER NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    field TEXT NOT NULL CHECK (field IN ('favorite', 'play', 'emulator') OR field LIKE 'meta:%'),
    PRIMARY KEY (game_id, field)
);
INSERT INTO esde_dirty_new (game_id, field) SELECT game_id, field FROM esde_dirty;
DROP TABLE esde_dirty;
ALTER TABLE esde_dirty_new RENAME TO esde_dirty;

-- What a source found for a game ("fields, cover, video").
ALTER TABLE scrape_state ADD COLUMN detail TEXT;

-- Scraper work, one game per row, done in `seq` order.
CREATE TABLE scrape_jobs (
    game_id INTEGER PRIMARY KEY REFERENCES games(id) ON DELETE CASCADE,
    queued_at INTEGER NOT NULL,
    seq INTEGER NOT NULL,
    overwrite INTEGER NOT NULL DEFAULT 0,
    -- Asked for this game alone: every source is asked again.
    forced INTEGER NOT NULL DEFAULT 0,
    -- JSON list of media kinds; NULL: the fields and media kinds of the settings.
    kinds TEXT
);
CREATE INDEX scrape_jobs_seq ON scrape_jobs(seq);

-- Daily quota of a source; nothing is asked before `blocked_until` (Unix seconds).
CREATE TABLE scrape_quota (
    source TEXT PRIMARY KEY,
    used INTEGER NOT NULL,
    max INTEGER NOT NULL,
    blocked_until INTEGER
);
