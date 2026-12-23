-- One entry per game (D50): its other copies (a region, a store, a PC of the house) point to the
-- one the lists show. Worked out again after each change, see `copies.rs`.
ALTER TABLE games ADD COLUMN copy_of INTEGER REFERENCES games(id) ON DELETE SET NULL;
CREATE INDEX games_copy_of ON games(copy_of);
-- When the player chose this copy: the last one chosen is the one shown and played.
ALTER TABLE game_user ADD COLUMN chosen_at INTEGER;
-- What the player did with a game, its copies together. Each copy keeps its own row.
CREATE VIEW shared_user AS
SELECT COALESCE(g.copy_of, g.id) AS game_id, MAX(u.favorite) AS favorite,
       SUM(u.play_count) AS play_count, SUM(u.playtime_s) AS playtime_s,
       MAX(u.last_played) AS last_played
FROM game_user u JOIN games g ON g.id = u.game_id
GROUP BY COALESCE(g.copy_of, g.id);
