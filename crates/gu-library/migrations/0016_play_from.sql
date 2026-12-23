-- Where the player starts this game: `local`, `remote`, or NULL while they have not chosen.
ALTER TABLE game_user ADD COLUMN play_from TEXT;
