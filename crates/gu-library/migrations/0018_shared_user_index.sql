-- The same view with a typed key: SQLite only builds an index on a column of a view when it knows
-- its type, and COALESCE has none. Without it, each query read every played game again for every
-- game of the library.
DROP VIEW shared_user;
CREATE VIEW shared_user AS
SELECT CAST(COALESCE(g.copy_of, g.id) AS INTEGER) AS game_id, MAX(u.favorite) AS favorite,
       SUM(u.play_count) AS play_count, SUM(u.playtime_s) AS playtime_s,
       MAX(u.last_played) AS last_played
FROM game_user u JOIN games g ON g.id = u.game_id
GROUP BY COALESCE(g.copy_of, g.id);
