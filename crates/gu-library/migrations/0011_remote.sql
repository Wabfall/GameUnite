-- Remote games from a paired host (R2). A local copy keeps its row and points at the host.
ALTER TABLE games ADD COLUMN remote_host TEXT;
ALTER TABLE games ADD COLUMN remote_game TEXT;
ALTER TABLE games ADD COLUMN remote_alt_host TEXT;
ALTER TABLE games ADD COLUMN remote_alt_game TEXT;
