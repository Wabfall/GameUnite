-- Library roots (standalone S1). The identity stays (system_id, path).
ALTER TABLE games ADD COLUMN root_id TEXT NOT NULL DEFAULT 'main';
CREATE INDEX games_root ON games(root_id);
CREATE TABLE unrecognised (
    root_id TEXT NOT NULL,
    path TEXT NOT NULL,
    is_dir INTEGER NOT NULL,
    guess TEXT,
    seen_at INTEGER NOT NULL,
    PRIMARY KEY (root_id, path)
);
