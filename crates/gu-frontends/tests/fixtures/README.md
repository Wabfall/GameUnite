# Frontend fixtures

Small hand-written files for the `gu-frontends` readers. They were **written from the
published ES-DE / RetroBat / LaunchBox / Pegasus documentation, not captured from a real
install**. Paths that would carry a user name in a real install are generic (`roms/snes`,
`emulationstation`).

## RetroBat

Origin: hand-written, November 2026. Format assumptions:

- A RetroBat install has `roms/<system>/gamelist.xml` next to the games, with paths relative to
  the system folder and a `./` (or `.\`) prefix.
- Media sits under `roms/<system>/images`, `videos`, `manuals`, … and the gamelist points at it
  with `<image>`, `<thumbnail>`, `<marquee>`, `<video>`, `<fanart>` and `<manual>`.
- `<gametime>` is the play time in seconds (EmulationStation's field); `<playcount>` and
  `<lastplayed>` (`YYYYMMDDTHHMMSS`, local time) are EmulationStation's too.
- Custom collections live in
  `emulationstation/.emulationstation/collections/custom-<name>.cfg`, one
  `%ROMPATH%/<system>/<relative path>` per line.
- `emulationstation/.emulationstation/es_settings.cfg` is XML-ish (one element per line) with
  `<string name="ROMDirectory" value="…" />` or `<string name="RomsFolder" value="…" />`
  moving the ROMs folder. This fixture keeps the default (`RomsFolder` is `roms`, relative).
- `Game A` has both `<image>` and `<thumbnail>`: the thumbnail is the cover, the image a
  screenshot. `Game B` has only `<image>`, which then becomes the cover. `Game C` points at a
  missing image on purpose, to exercise the warning path.

## Playnite

Origin: no personal fixture committed. `tests/playnite.rs` builds a **synthetic LiteDB v4
fixture** (header page 0, collection page 2, data page 3, plus an Extend chain for one large
document) with two emulated games (one multi-ROM, one with cover, fanart, HTML description and
GUID metadata) plus two PC-only games that must be skipped, and small `platforms.db`,
`companies.db`, `genres.db` and `sources.db` companions. It was validated against a real
Playnite 10.47 library (2329 games, LiteDB 4.1.4, file version 7, 4096-byte pages) during the
spike; that database and its media are not in the repo.


## LaunchBox

Origin: hand-written, November 2026, **written from the published documentation, not captured from a real install**.

Format assumptions:

- `Data/Platforms/<platform>.xml` holds `<LaunchBox><Game>` entries with `<ID>`, `<Title>`,
  `<ApplicationPath>` (relative to the LaunchBox folder, `..` allowed, or absolute),
  `<Platform>`, `<Favorite>`, `<PlayCount>`, `<PlayTime>` (seconds), `<LastPlayedDate>` (ISO
  8601), `<Notes>`, `<Developer>`, `<Publisher>`, `<ReleaseDate>`, `<Genre>`, `<MaxPlayers>`,
  `<CommunityStarRating>` (0 to 5) and `<Hide>`.
- `Data/Playlists/*.xml` holds `<Playlist><Name>` and `<GameId>` entries matching `<Game><ID>`.
  Each playlist becomes a collection of the game files it references; unknown ids are ignored.
- Images are `Images/<platform>/<image type>/<title>-01.<ext>`. LaunchBox replaces the Windows
  invalid characters `: / \ * ? " < > |` in `<title>` with `_`, so `Sonic: The Hedgehog` uses
  `Sonic_ The Hedgehog-01.png`. `Box - Front`, `Screenshot - Gameplay`, `Clear Logo` and
  `Fanart - Background` map to cover, screenshot, marquee and fanart.
- The fixture has three valid games (one relative path containing `..`, one favorite with play
  data, one hidden), a game without `ApplicationPath` to exercise the warning, and a playlist
  with two known games and one unknown id.

## Pegasus

Origin: hand-written, November 2026, **written from the published documentation, not captured from a real install**.

Format assumptions:

- `metadata.pegasus.txt` next to the ROMs, Debian-control-like: `key: value`, `#` comments,
  indented continuation lines, and a line with only `.` as a paragraph break.
- `collection: <name>` starts a collection; the following `game: <title>` blocks belong to it
  until the next collection. Game fields used: `file`, `developer`, `publisher`, `genre`,
  `players`, `release`, `rating` (`80%`), `description`.
- Media is `media/<game title>/<boxFront|screenshot|logo|background>.<png|jpg|jpeg|webp>`.
- A game keeps the first `file:` when it lists several; games that only rely on a collection's
  `extensions:` (no `file:`) are not discovered yet. `platform` is the enclosing collection name.
- Favorites and play statistics are **not imported**. Real Pegasus keeps them in its config
  folder (on Windows `%LOCALAPPDATA%\pegasus-frontend\`): `favorites.txt` (one path per line,
  `#` comments) and `stats.db` (SQLite with `paths(id, path)` and
  `plays(id, path_id, start_time, duration)`). Verified in Pegasus' source:
  `src/backend/providers/pegasus_favorites/Favorites.cpp` and
  `src/backend/providers/pegasus_playtime/PlaytimeStats.cpp`
  (https://github.com/mmatyas/pegasus-frontend). The reader only receives a metadata file path,
  so the config folder is not read yet.
