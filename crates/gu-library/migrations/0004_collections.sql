-- Automatic collections can be hidden; any collection can be.
ALTER TABLE collections ADD COLUMN hidden INTEGER NOT NULL DEFAULT 0;

-- 'esde': read from (or already written to) a custom-<name>.cfg.
-- 'gameunite': made or renamed in GameUnite and not written to ES-DE yet; imports leave it alone.
ALTER TABLE collections ADD COLUMN source TEXT NOT NULL DEFAULT 'esde';
UPDATE collections SET source = 'gameunite' WHERE kind <> 'custom';

-- custom-<name>.cfg files to rewrite (the collection exists) or remove (it does not);
-- '' means only the order of CollectionSystemsCustom changed.
CREATE TABLE esde_dirty_collections (name TEXT PRIMARY KEY);

-- Automatic collections (spec §8). ':' cannot appear in an ES-DE collection (file name).
INSERT OR IGNORE INTO collections (name, kind, rules_json, sort_order, source) VALUES
    ('auto:all', 'auto', '{"auto":"all"}', -40, 'gameunite'),
    ('auto:favorites', 'auto', '{"auto":"favorites"}', -30, 'gameunite'),
    ('auto:recent', 'auto', '{"auto":"recent"}', -20, 'gameunite'),
    ('auto:multiplayer', 'auto', '{"auto":"multiplayer"}', -10, 'gameunite');
