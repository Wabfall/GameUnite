-- Times a job was put off because the network failed.
ALTER TABLE scrape_jobs ADD COLUMN attempts INTEGER NOT NULL DEFAULT 0;

-- Until now a download cut short counted as done: games left without a cover are asked for
-- again, once.
CREATE TEMP TABLE lost_scrape AS
    SELECT g.id FROM games g
    WHERE g.missing_since IS NULL AND g.remote_host IS NULL
      AND EXISTS (SELECT 1 FROM scrape_state s WHERE s.game_id = g.id AND s.status = 'found')
      AND NOT EXISTS (SELECT 1 FROM media m WHERE m.game_id = g.id AND m.kind = 'cover');
DELETE FROM scrape_state WHERE status = 'found' AND game_id IN (SELECT id FROM lost_scrape);
INSERT OR IGNORE INTO scrape_jobs (game_id, queued_at, seq)
    SELECT id, unixepoch(), (SELECT COALESCE(MAX(seq), 0) FROM scrape_jobs) + row_number() OVER (ORDER BY id)
    FROM lost_scrape;
DROP TABLE lost_scrape;
