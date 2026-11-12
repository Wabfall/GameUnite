# System definitions and find rules

`systems.json` and `es_find_rules.xml` are GameUnite's own copy of ES-DE's Windows system
definitions, embedded in the executable at build time.

## Where they come from

- Source: ES-DE release **3.5.0**, files `resources/systems/windows/es_systems.xml` and
  `resources/systems/windows/es_find_rules.xml`.
- Imported on 12 November 2026 from the Scoop install of ES-DE
  (`scoop\apps\es-de\current\resources\systems\windows\`).
- Licence: MIT, see `THIRD-PARTY.md`. The commands, labels and extensions are ES-DE's;
  GameUnite adds the `emulator`, `core`, `kind`, `aliases` and `ids` fields.

## Refreshing

Run from the repository root:

```bash
cargo run -p gu-systems --bin systems-import -- <es_systems.xml> <es_find_rules.xml> catalog/systems.json
```

The tool keeps the hand-edited fields of the current catalog (`name`, `manufacturer`,
`year`, `kind`, `aliases`, `ids`) and prints the systems added, removed and whose commands
changed. Add `--keep <ids file>` (one system id per line) to import only some systems. Read
the summary and the diff, then commit.

Rules:

- **Never rename a command label.** Emulator choices (per game and per system) are stored
  by label, so renaming one loses the user's choice.
- Keep every ES-DE system: its id is the identity of existing games. Hiding a system is a
  setting, not a catalog matter.
- Add a folder alias when a system is known under another folder name (`megadrive`,
  `genesis`, `psx`/`ps1`, `gc`/`gamecube`, `n3ds`/`3ds`…). Aliases must be unique once
  folded (case, accents and separators ignored); `tests/catalog.rs` checks it.
- Add an id when a scraper or RetroAchievements knows a system: `screenscraper`,
  `launchbox`, `libretro` (one name or a list), `retroachievements`.
