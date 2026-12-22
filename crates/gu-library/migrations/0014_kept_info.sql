-- A disc found in another console's folder is listed under its own console; this is the system
-- whose folder holds the file. NULL: the game is in its system's folder.
ALTER TABLE games ADD COLUMN kept_in TEXT;
CREATE INDEX games_kept_in ON games(kept_in) WHERE kept_in IS NOT NULL;

-- Imports used to erase what the scraper had found when no gamelist kept it (store games, or
-- every game without ES-DE): those games are asked for again, as are PC games not found by
-- name, now that names are compared less strictly.
CREATE TEMP TABLE asked_again AS
    SELECT g.id FROM games g
    WHERE g.remote_host IS NULL AND g.missing_since IS NULL
      AND g.description IS NULL AND g.release_date IS NULL AND g.developer IS NULL
      AND EXISTS (SELECT 1 FROM scrape_state s WHERE s.game_id = g.id
                  AND ((s.status = 'found' AND s.detail LIKE '%fields%')
                       OR (s.status = 'not_found' AND g.system_id = 'pcgames')));
DELETE FROM scrape_state WHERE game_id IN (SELECT id FROM asked_again);
INSERT OR IGNORE INTO scrape_jobs (game_id, queued_at, seq)
    SELECT id, 0, id FROM asked_again;
DROP TABLE asked_again;
