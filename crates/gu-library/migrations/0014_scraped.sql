-- What the scraper found, by column of `games`. An import knows nothing of it when no ES-DE
-- gamelist holds it (always on Android): these values fill what the import leaves empty.
CREATE TABLE game_scraped (
    game_id INTEGER NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    field TEXT NOT NULL,
    value,
    PRIMARY KEY (game_id, field)
) WITHOUT ROWID;

-- Times a job was put off because the network failed.
ALTER TABLE scrape_jobs ADD COLUMN attempts INTEGER NOT NULL DEFAULT 0;

-- Until now a start erased those values, and a download cut short counted as done: such games
-- are asked for again, once.
CREATE TEMP TABLE lost_scrape AS
    SELECT g.id FROM games g
    WHERE g.missing_since IS NULL AND g.remote_host IS NULL
      AND EXISTS (SELECT 1 FROM scrape_state s WHERE s.game_id = g.id AND s.status = 'found')
      AND ((g.description IS NULL AND g.genre IS NULL AND g.release_date IS NULL)
           OR NOT EXISTS (SELECT 1 FROM media m WHERE m.game_id = g.id AND m.kind = 'cover'));
DELETE FROM scrape_state WHERE status = 'found' AND game_id IN (SELECT id FROM lost_scrape);
INSERT OR IGNORE INTO scrape_jobs (game_id, queued_at, seq)
    SELECT id, unixepoch(), (SELECT COALESCE(MAX(seq), 0) FROM scrape_jobs) + row_number() OVER (ORDER BY id)
    FROM lost_scrape;
DROP TABLE lost_scrape;
