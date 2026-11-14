# System definitions and find rules

`systems.json` and `find_rules/<platform>.xml` are GameUnite's own copy of ES-DE's system
definitions for Windows, macOS, Linux and Android, embedded in the executable at build time.

## Where they come from

- Source: ES-DE release **3.5.0**, files
  `resources/systems/<platform>/es_systems.xml` and `es_find_rules.xml`, for `windows`,
  `macos`, `linux` and `android`.
- Imported on 12 November 2026 from the Scoop install of ES-DE
  (`scoop\apps\es-de\current\resources\systems\<platform>\`).
- Licence: MIT, see `THIRD-PARTY.md`. The commands, labels and extensions are ES-DE's;
  GameUnite adds the `emulator`, `core`, `kind`, `aliases` and `ids` fields.

`systems.json` keeps one command list per platform under `commands`
(`{"windows": [...], "macos": [...]}`). A system without a command for the running platform
is hidden from the library there, not removed from the catalog. Old files with a plain
command list still read as Windows.

`extensionsByPlatform` (optional, `{"android": [".steam", ...]}`, lower case with the dot)
replaces `extensions` on that platform, like ES-DE's per-platform files do (Android's
`steam` system reads `.desktop .pcgame .steam` shortcut files). `System::extensions_for`
picks the list; a user override that sets `extensions` replaces every platform's list, and
`addExtensions` is added to all of them. `systems-import` keeps the map.

## Refreshing

Run from the repository root, once per platform:

```bash
cargo run -p gu-systems --bin systems-import -- --platform macos <es_systems.xml> <es_find_rules.xml> catalog/systems.json
```

The tool refreshes only that platform's commands; the current catalog keeps its hand-edited
fields (`name`, `manufacturer`, `year`, `kind`, `aliases`, `ids`) and the other platforms'
commands. It copies `es_find_rules.xml` to `catalog/find_rules/<platform>.xml` and prints
the systems added and whose commands changed. Add `--keep <ids file>` (one system id per
line) to import only some systems. Read the summary and the diff, then commit.

Rules:

- **Never rename a command label.** Emulator choices (per game and per system) are stored
  by label, so renaming one loses the user's choice.
- Keep every ES-DE system: its id is the identity of existing games. Hiding a system is a
  setting, not a catalog matter.
- Add a folder alias when a system is known under another folder name (`megadrive`,
  `genesis`, `psx`/`ps1`, `gc`/`gamecube`, `n3ds`/`3ds`...). Aliases must be unique once
  folded (case, accents and separators ignored); `tests/catalog.rs` checks it.
- Add an id when a scraper or RetroAchievements knows a system: `screenscraper`,
  `launchbox`, `libretro` (one name or a list), `retroachievements`.
