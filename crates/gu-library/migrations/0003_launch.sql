-- Games absent from the last import: hidden, kept with their data, purged later.
ALTER TABLE games ADD COLUMN missing_since INTEGER;
CREATE INDEX games_missing ON games(missing_since);

-- Emulator chosen in GameUnite for a whole system (never touched by an import).
ALTER TABLE systems ADD COLUMN emulator_override TEXT;

-- Changes waiting to be written back to ES-DE gamelists, by group of fields: only what
-- GameUnite changed is written (a value changed in ES-DE meanwhile is not overwritten).
CREATE TABLE esde_dirty (
    game_id INTEGER NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    field TEXT NOT NULL CHECK (field IN ('favorite', 'play', 'emulator')),
    PRIMARY KEY (game_id, field)
);
CREATE TABLE esde_dirty_systems (
    system_id TEXT PRIMARY KEY REFERENCES systems(id) ON DELETE CASCADE
);
