-- A collection read from ES-DE and named after a series (Mario, Zelda) also takes the games of
-- that series added since; one made in GameUnite holds only what the player put in it.
ALTER TABLE collections ADD COLUMN follows_name INTEGER NOT NULL DEFAULT 1;
UPDATE collections SET follows_name = 0 WHERE source <> 'esde';

-- Games the player took out of such a collection: never put back.
CREATE TABLE collection_removed (
    collection_id INTEGER NOT NULL REFERENCES collections(id) ON DELETE CASCADE,
    game_id INTEGER NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    PRIMARY KEY (collection_id, game_id)
) WITHOUT ROWID;
