# GameUnite design (v1)

First written on 11 November 2026, then completed with the decisions taken while building each milestone (sections 17 to 22). It explains how the first version was built and stops there.

What is true today is in [`docs/reference/`](reference/README.md): the features and their limits, the decisions taken and reversed since, the supported devices, and pictures of every screen. Where the two disagree, the reference wins.

Mockups:
- interactive prototype (home, systems, collections, favorites, search, game page, videos): [`docs/mockups/prototype/`](mockups/prototype/);
- screens added by v1: [`docs/mockups/screens-v1.html`](mockups/screens-v1.html) (12 screens, neutral illustrations).

## 1. Summary

GameUnite is a standalone couch launcher for emulators and PC games, used with a controller on a TV, a desktop monitor or over game streaming (Moonlight). Its interface is built around a full-screen backdrop of whatever has the focus, video previews, horizontal rows and a game page. It has its own library database, scraper, collections, themes and launcher; an existing ES-DE library can be imported and, optionally, kept in sync.

It is generic software: it must work on any Windows PC, whether or not ES-DE was ever installed. Personal setups (NAS, save synchronisation, game-streaming hosts, helper scripts) plug in through event scripts and the command line, never through hard-coded behavior.

## 2. Goals and non-goals

v1 goals:
- browse 3,000 games at 60 fps, start in under 2 s with a cached database;
- do everything with a controller (Xbox, PlayStation, Switch Pro), with keyboard and mouse working too;
- launch PC games (Steam, Epic, Ubisoft) and emulated games, with per-system and per-game emulator choice;
- offer the library features people expect from a frontend (section 8);
- import an existing ES-DE library without losing or breaking anything, launch its games with the same emulator rules and variables, and optionally write changes back so both frontends stay usable;
- be adaptable: composable home screen, themes, controls, display density, event scripts.

v1 non-goals:
- macOS, Linux/Steam Deck (v2), Android (v3): the code stays portable (section 4.4), but only Windows is built and tested (reversed: every platform ships together, [D17](reference/decisions.md));
- adding games (downloading, ROM management): GameUnite reads what exists (reversed for the stores' games, [D18](reference/decisions.md); ROMs are still never downloaded);
- synchronising saves: that is the job of external tools, which can hook into events;
- accounts, networking, telemetry: nothing leaves the machine except the scraper and on-demand Steam images;
- ES-DE (XML) themes: not supported, GameUnite has its own theme format.

## 3. Decisions

Those of the first day. The log kept since is [`docs/reference/decisions.md`](reference/decisions.md).

| Topic | Decision |
|---|---|
| Foundation | Tauri 2: Rust core, UI in Windows' WebView2 (no embedded Chromium) |
| UI | Svelte 5 + TypeScript + Vite, CSS without a framework, CSS variables for themes |
| Controllers | Read in the Rust core, also in the background; the UI does not use the Gamepad API. `gilrs` everywhere; on macOS Apple's GameController framework reads the pads it decodes (Xbox, PlayStation, Switch, MFi: its Xbox driver hides their buttons from plain HID) and `gilrs` the others, each pad read once (`GCController.supportsHIDDevice`) |
| Database | Local SQLite (`rusqlite`, bundled), source of truth for GameUnite's data |
| ES-DE | Optional import (gamelists, media, collections, systems, emulator rules); write-back to gamelists, on by default when an ES-DE library is found |
| Language | Code, identifiers, commits and docs in English; UI in French and English from v1 |
| Platform v1 | Windows 10/11 x64 (then macOS, Linux and Android: [D17](reference/decisions.md)) |
| Repository | GitHub `Wabfall/GameUnite`, licensed GPL-3.0-or-later (free, open, non-commercial) |
| Work breakdown | 5 milestones, one implementation plan each (section 13) |

## 4. Architecture

```
┌──────────────────────── GameUnite.exe ────────────────────────┐
│  UI (WebView2, Svelte)                                        │
│   views · focus engine · themes · i18n                        │
│        ▲ typed Tauri commands        │ events                 │
│        │ (request → response)        ▼ (core → UI)            │
│  Rust core (src-tauri)                                        │
│   app ─┬─ library (SQLite)        ┌─ input (gilrs, combos)    │
│        ├─ pcgames (Steam, Epic,   ├─ media (cache, protocol)  │
│        │   Ubisoft)               ├─ scraper                  │
│        ├─ launcher (commands,     ├─ events (scripts)         │
│        │   processes, play time)  └─ settings, i18n, logs     │
│        └─ esde (optional import / sync)                       │
└───────────────────────────────────────────────────────────────┘
        │ launches                            │ imports (optional)
   emulators, Steam,                    an ES-DE library
   Epic, Ubisoft
```

### 4.1 Rust crates

One Cargo workspace; each crate has a single responsibility and its own tests. The domain crates do not depend on Tauri: they can be tested and reused (command line, cross-platform v2) without the UI.

| Crate | Role | Depends on |
|---|---|---|
| `gu-core` | Shared types (`GameId`, `System`, `Game`, `MediaKind`…), errors, configuration paths | — |
| `gu-library` | SQLite database: schema, migrations, queries (lists, filters, search, home rows) | `gu-core` |
| `gu-esde` | Optional ES-DE import and sync: reading and writing ES-DE formats | `gu-core` |
| `gu-pcgames` | Steam, Epic and Ubisoft game detection | `gu-core` |
| `gu-launcher` | Command resolution, launching, process monitoring, forced quit | `gu-core`, `gu-esde` |
| `gu-media` | Thumbnails, disk cache, image and video path resolution | `gu-core` |
| `gu-scraper` | ScreenScraper, LaunchBox, libretro thumbnails; work queue and quota | `gu-core`, `gu-library` |
| `gu-input` | Controllers (`gilrs`, GameController on macOS), key repeat, combos, mapping, glyphs | `gu-core` |
| `gu-events` | Event scripts | `gu-core` |
| `gameunite` (src-tauri) | The application: assembles the crates, Tauri commands and events, window, command line | all |

Planned libraries: `rusqlite` (`bundled` feature), `quick-xml`, `serde`/`serde_json`, `gilrs`, `sysinfo`, `image` (+ WebP encoder), `notify` (folder watching), `keyring` (scraper credentials), `reqwest` (scraper), `tracing` + `tracing-appender` (log), `windows` (foreground, windows, registry).

### 4.2 Core ↔ UI communication

- **Commands** (UI → core, typed response): `home_rows()`, `list_games(query)`, `game(id)`, `similar(id)`, `systems()`, `collections()`, `search(text)`, `toggle_favorite(id)`, `launch(id, options)`, `settings_get/set`, `collection_edit(...)`, `game_edit(id, fields)`, `scrape(scope)`, etc. Types are generated for TypeScript so that the UI and the core never drift apart (section 18).
- **Events** (core → UI): `nav` (navigation command from a controller), `pad_changed` (controller connected, type for glyphs), `game_started`, `game_ended` (duration, exit code, script message), `library_changed` (after an import or scraping), `scrape_progress`, `toast`.
- **Media**: internal `gu://media/<key>` protocol served by the core (cached thumbnails, original images and videos with range requests for video playback). The UI never accesses the disk directly.

### 4.3 Files and folders

- Configuration: `%APPDATA%\GameUnite\` (`settings.json`, `home.json`, `themes\`, `scripts\`, `gameunite.db`); in portable mode (a `portable.txt` file next to the executable), everything lives in `data\` next to the executable.
- Cache: `%LOCALAPPDATA%\GameUnite\cache\` (thumbnails, Steam images), safe to delete.
- Log: `%LOCALAPPDATA%\GameUnite\logs\gameunite-<date>.log`, kept for 14 days.

### 4.4 Portability (preparing v2 without building it)

Everything Windows-specific (registry, window foreground, `WM_CLOSE`, `%APPDATA%` paths) is isolated behind a `platform` module in each crate, with only a Windows implementation in v1. ES-DE rules are read for the current platform (`resources/systems/windows/`); the code already accepts `linux` and `macos`.

## 5. Library

### 5.1 Game identity

- ROM or folder game: `(system, path relative to the system folder)`, for example `("snes", "Super Metroid (Europe).zip")`. Renaming a file creates a new game; user data (favorite, play time, emulator choice) is carried over by file name without extension when the old path disappeared in the same import (ISO → CHD conversions).
- PC game: `("steam", appid)`, `("epic", app_name)`, `("ubisoft", install_id)`.

### 5.2 SQLite schema (v1)

- `systems(id, name, full_name, manufacturer, year, rom_dir, extensions, platform_ids, sort_order, hidden, alt_emulator)`
- `games(id, system_id, path, name, sort_name, description, release_date, developer, publisher, genre, players_min, players_max, rating, age_rating, kid_friendly, hidden, source, added_at, updated_at, is_dir, launch_uri, alt_emulator, folderlink)`; `age_rating` = minimum age (PEGI or equivalent), filled by the scraper when the source provides it; indexes on `system_id`, `sort_name`, `rating`
- `game_user(game_id, favorite, play_count, playtime_s, last_played, emulator_override, disc_choice)`: user data, never overwritten by an import
- `game_locks(game_id, field)`: fields edited by hand, which imports and the scraper no longer overwrite
- `media(game_id, kind, path, width, height, mtime)`; `kind` ∈ cover, back, fanart, screenshot, titlescreen, marquee (logo), 3dbox, physical, video, manual, miximage
- `collections(id, name, kind, rules_json, sort_order, group_name)`; `kind` ∈ custom, auto, filter
- `collection_games(collection_id, game_id, position)`
- `play_sessions(game_id, started_at, ended_at, exit_code, emulator)`
- `scrape_state(game_id, source, status, matched_by, last_try, retry_after)`
- `games_fts`: FTS5 table on name, developer, publisher, genre and system, for search

Numbered migrations, applied at start-up; a `gameunite.db.bak-<date>` backup is made before each migration.

### 5.3 ES-DE import

Detection, in order: path set by hand; `%USERPROFILE%\ES-DE`; portable install (`ES-DE` folder next to `ES-DE.exe`, including the Scoop install `persist\es-de\ES-DE`). In the folder found:
- `settings/es_settings.xml`: `ROMDirectory`, `MediaDirectory`, `CollectionSystemsCustom` (collection order);
- `gamelists/<system>/gamelist.xml`: every ES-DE field (`name`, `desc`, `rating` 0-1, `releasedate`, `developer`, `publisher`, `genre`, `players`, `favorite`, `hidden`, `kidgame`, `playcount`, `lastplayed`, `playtime`, `altemulator`, `folderlink`, and `<alternativeEmulator>` at the top of the file); unknown fields are kept as they are on write-back;
- `downloaded_media/<system>/<type>/<name>.<ext>`: file name without extension, except for folder games (`Demon's Souls.ps3.jpg`); extensions png, jpg, webp, mp4, pdf;
- `collections/custom-<name>.cfg`: one `%ROMPATH%/<system>/<file>` path per line;
- `custom_systems/es_systems.xml` and `es_find_rules.xml`, merged with those shipped by ES-DE (`resources/systems/windows/` of the install); a custom system or rule replaces the original one with the same name, as in ES-DE.

An unreadable XML file or a corrupt image is skipped and logged; the rest of the import continues. Games in a ROM folder that are missing from the gamelists are added under their file name, like ES-DE does. Files ignored by ES-DE (extensions not listed for the system, `_hidden` folders marked `<hidden>`) are ignored too.

Full import on first start, then incremental: folder watching (`notify`) and comparison of modification dates at start-up. An import never touches `game_user` or locked fields.

### 5.4 Writing back to ES-DE ("Sync changes back to ES-DE" option, on by default when an ES-DE library is imported)

Favorite, hidden, kid-friendly, play count, last played, play time, per-game alternative emulator and fields changed in the editor are written back to the system's `gamelist.xml`, and custom collections to their `custom-<name>.cfg`. Rules:
- never while ES-DE is running (`ES-DE.exe` process detected): writes wait and are grouped;
- written to a temporary file then atomically replaced, with a `gamelist.xml.bak-gameunite` backup (only one, the latest);
- entry order and unknown fields are preserved; only managed fields change.

### 5.5 PC games

- Steam: `SteamPath` from the registry (`HKCU\Software\Valve\Steam`), `steamapps/libraryfolders.vdf`, `appmanifest_<appid>.acf` in each library; tools and redistributables excluded (appid list and `StateFlags`). Images: Steam's local cache (`appcache/librarycache/<appid>/`), otherwise the Steam CDN (`library_600x900`, `library_hero`, `logo`), cached.
- Epic: manifests in `%ProgramData%\Epic\EpicGamesLauncher\Data\Manifests\*.item`.
- Ubisoft Connect: `HKLM\SOFTWARE\WOW6432Node\Ubisoft\Launcher\Installs\<id>`.
- Metadata: Steam store (`appdetails`) in the UI language, cached; Epic and Ubisoft through the scraper (LaunchBox).
- PC games form a system with the id `pcgames` (named "PC"; `pc` is ES-DE's DOS system); games can be excluded (a configurable "not playable with a controller" list).

## 6. Launching

### 6.1 Command resolution

Emulated systems and their commands use the ES-DE file format (`es_systems.xml`, `es_find_rules.xml`), so they behave exactly as they would in ES-DE. In v1 these definitions come from an ES-DE install or a `custom_systems` folder; built-in definitions are a natural next step for a fully standalone setup.

- a system provides one or more `<command label="…">`; the first one is the default; the gamelist's `<alternativeEmulator>` changes the system default, `<altemulator>` a game's, and the choice made in GameUnite (`emulator_override`) takes precedence over everything;
- `%EMULATOR_<NAME>%` is looked up with the `es_find_rules.xml` rules: `winregistrypath`, `winregistryvalue`, `systempath`, `staticpath` (with `%ESPATH%`), in rule order; `%CORE_<NAME>%<file>` through the `corepath` rule (`%EMUPATH%` = emulator folder);
- supported variables: `%ROM%`, `%ROMRAW%`, `%ROMPATH%`, `%BASENAME%`, `%FILENAME%`, `%ESPATH%`, `%EMUDIR%`, `%GAMEDIR%`, `%STARTDIR%`, `%RUNINBACKGROUND%`, `%HIDEWINDOW%`, `%INJECT%`, `%ESCAPESPECIALS%`; an unknown variable is an explicit error (never a silently wrong launch);
- folder games: the gamelist's `<folderlink>`, otherwise ES-DE's rules (`.ps3`, `.wua` folders…);
- multi-disc: the `.m3u` is the game; the discs listed in the `.m3u` are hidden from lists;
- PC games: `steam://rungameid/<appid>`, `com.epicgames.launcher://apps/<app>?action=launch&silent=true`, `uplay://launch/<id>/0`, or a direct executable if configured.

Every resolution can be tested without launching: `gameunite --resolve <system/game>` prints the command, the emulator found and the rule used.

### 6.2 During a game

- The game is started in a Windows job object when possible, to track its child processes. For Steam, Epic and Ubisoft the launcher only hands over: the game is the process whose executable lives under the game's install folder (waiting at most 3 min for it to appear).
- The UI is paused: videos stopped, rendering frozen, controllers ignored by the UI, window minimized if the option is on. The core uses negligible resources (process polling every 2 s, controllers at 60 Hz for the combo).
- Configurable exit combo (default: Select + Start twice within 3 s, triggered on release; a press with LB or RB held does not count, so as not to clash with Moonlight's combo): `WM_CLOSE` to the game's windows, forced kill after a configurable delay (6 s by default, 12 s for a PC game). A list of emulators that "handle exiting themselves" (RetroArch by default) is excluded.
- End of game: session recorded (`play_sessions`, `game_user`), GameUnite comes back to the front on the game played (working around Windows' foreground lock with `AllowSetForegroundWindow` and simulated input if needed), "Back from game" screen (mockup 12).
- Failure: a missing emulator is reported before launching, with the paths tried; a game that closes within 3 s shows the exit code and the last lines of the emulator's log if its path is known (per-emulator table, extensible in settings), and offers the alternative emulator (mockup 11).

### 6.3 Event scripts

Scripts live in `scripts\<event>\*` (`.bat`, `.cmd`, `.ps1`, `.py`, `.exe`; the same layout as ES-DE, so existing scripts can be reused) and run in alphabetical order, without a window, with a timeout (10 s, configurable; beyond that, logged and ignored). Events: `startup`, `quit`, `game-start`, `game-end`, `screensaver-start`, `screensaver-end`, `library-updated`. Arguments: game path, name, system, full system name (like ES-DE), plus the environment variables `GU_GAME_ID`, `GU_SYSTEM`, `GU_EMULATOR`, `GU_PLAYTIME_S` (end of game). A `gameunite-toast: <message>` line written by a script to its output is shown in the UI. `game-start` can block the launch by exiting with code 2 (and a message), for a preparation script that fails.

This is how personal setups plug in (switching power plans, controller remapping tools, save synchronisation…) without GameUnite knowing about them.

### 6.4 Command line

- `gameunite`: opens the UI (single instance: a second launch passes its arguments to the first);
- `gameunite --continue`: relaunches the last game played, then opens the UI when it ends;
- `gameunite --launch <system>/<file>` or `--launch steam:<appid>`;
- `gameunite --resolve <game>`: prints the command without launching;
- `gameunite --import`: ES-DE and PC game import without the UI;
- `gameunite --list recent|favorites|collection:<name> --json`: for external tools (for example tiles in a game-streaming host).

## 7. User interface

### 7.1 Views

Taken from the validated prototype (`docs/mockups/prototype/`):
- **Home**: presentation of what has the focus (logo or name, system, year, genre, players, rating, favorite, last played and play time, start of the description), full-screen backdrop, horizontal rows; the focused row sits at 55 % of the height, the rows above fade out.
- **Systems** (by manufacturer), **Collections** (by group), **Favorites** (filter by system), **Search** (on-screen keyboard usable with a controller, physical keyboard, suggestions; typing a letter from any tab opens search).
- **System / collection page**: header, quick filters (All, Favorites, Top rated, Newest, A to Z, Never played), box-art grid.
- **Game page**: Continue or Play, New game, Favorite, Manual buttons; emulator and disc pickers; description, developer, publisher, release date, players, play time, launch count; shortcuts to the system and collections; a "More like this" row (score: shared collections × 3, shared genres × 2, rating × 2, same system + 0.5, favorite + 0.5).
- **Settings**, **home editor**, **quick menu**, **screensaver**, **code entry**, **metadata editor**, **scraper**, **launch error**, **back from game**: [`docs/mockups/screens-v1.html`](mockups/screens-v1.html).

### 7.2 Focus engine

Taken from the prototype, as a tested TypeScript module:
- spatial navigation between the focusable elements of the active view (and the tab bar for a root view): candidates in the half-plane of the direction, score `main distance + cross distance × 4` horizontally, `main distance × 1.2 + cross distance × 0.6` vertically;
- remembered position per row (you find the tile you left) and per view;
- key repeat: 360 ms before the first repeat, then every 105 ms;
- scrolling: a row scrolls to keep the tile visible with a margin; a grid keeps the element in the 120 px – (height − 70 px) band;
- mouse: hovering gives focus without scrolling, with tilt and shine on tiles; touch: vertical swipe on the home screen, native scrolling elsewhere.

### 7.3 Default controls

| Button | Action |
|---|---|
| D-pad, left stick | Navigate |
| A | Open, select |
| B | Back; from a root view, goes to the tabs then to Home |
| Y | Favorite |
| X | Preview sound |
| LB / RB | Previous / next tab |
| LT / RT | Previous / next letter in a list sorted by name |
| Menu (Start) | Quick menu |
| View (Select) | Surprise me, on release and only if no other button was pressed in the meantime (so as not to clash with Moonlight's combos) |

Glyphs follow the connected controller (Xbox, PlayStation, Nintendo, with Nintendo's A/B swap on by default, configurable). Keyboard: arrows, Enter, Esc, Backspace, Tab / Shift+Tab, F favorite, M sound, R Surprise me, Menu key or F10 quick menu.

### 7.4 Video previews

On the home screen, the focused game's video starts after 1.3 s, fading in over the artwork; the description fades out 2.5 s later; at the end, back to the artwork. On the game page, after 0.8 s. Sound: muted until the user's first action (a WebView rule), then on with a fade-in; configurable (always muted, always on). Videos are played from their original file through the `gu://media` protocol, without re-encoding.

### 7.5 Performance

- Thumbnails resized on the fly by the core (240 px for box art, 560 px for wide tiles, 1,280 px for backdrops; JPEG q85 for opaque images, lossless WebP when there is transparency) and cached; the UI never receives multi-megabyte original images except as a game page backdrop.
- Grids and rows virtualized beyond 60 items.
- One video at a time; WebView2 hardware decoding.
- List data paginated by the core; search through FTS5.
- Budget: 60 fps while navigating on a high-end PC (RTX 5070) and on a modest reference PC (Intel UHD 630 iGPU); UI memory under 400 MB.

## 8. Library features

| Feature | Behavior in GameUnite | Milestone |
|---|---|---|
| Automatic collections | All games, Favorites, Recently played (50), Multiplayer (3+ players); each can be hidden | 3 |
| Custom collections | Created, renamed, deleted; games added and removed from the quick menu; configurable order and group; imported and written back as `custom-*.cfg` | 3 |
| Filters and sorting | Genre, players, minimum rating, system, favorites, never played, text; sort by name, rating, release date, last played, play time, play count; a filter can be saved as a "filter" collection, reusable as a row | 3 |
| Jump to letter | LT / RT in a list sorted by name, letter shown large, position scrubber | 3 |
| Surprise me | Random game from the current view (filters included) or from the whole catalog on the home screen; opens its page | 3 |
| Alternative emulator | Per system (settings) and per game (game page, quick menu), read and written back in ES-DE format | 2 |
| Multi-disc, folder games | `.m3u`, `folderlink`, `.ps3` / `.wua` folders | 2 |
| Screensaver | After N idle minutes (10 by default), never during a game: random videos or an artwork slideshow, configurable source (all, favorites, a collection); A launches the game shown | 3 |
| Full / Kiosk / Kid modes | Kiosk: no settings, editing or hiding. Kid: also only `kid_friendly` games (or, if the age rule is on, those whose `age_rating` is at most the configured age) and allowed rows. A 4-button code to leave, 30 s lockout after 3 errors | 3 |
| Hide a game | Quick menu or editor; a setting shows them again | 4 |
| Metadata editor | Name, description, genre, players, rating, date, developer, publisher, kid-friendly, hidden, box art; an edited field is locked | 4 |
| Scraper | Section 9 | 4 |
| Manuals | PDFs from `downloaded_media/<system>/manuals/` or downloaded by the scraper, read in a controller-friendly viewer (pdf.js: next/previous page, zoom, stick scrolling) | 4 |
| Event scripts | Section 6.3 | 2 |

## 9. Scraper

- Sources, in a configurable order: ScreenScraper (the user's account, credentials in the Windows Credential Manager; GameUnite needs its own ScreenScraper developer credentials before any public release), the public LaunchBox database (`Metadata.zip`, cached), libretro thumbnails (box art, screenshots, title screens).
- Matching: checksum (CRC/MD5/SHA1) for cartridges, internal identifier when readable (PS1/PS2 serial, GameCube/Wii disc ID, NDS code, Switch/3DS title ID), then normalized name. The method is recorded (`matched_by`) and shown.
- Language and region: French first, then Europe, then USA, then world (configurable).
- Fields: everything on the game page (section 5.2), including the age rating; media: box art, back, artwork, screenshot, title screen, logo, 3D box, physical media, video, manual (configurable types).
- Only fills empty fields and missing images, unless explicitly asked; never a locked field.
- Quota: tracked from ScreenScraper's responses; when the quota runs out, work stops and resumes the next day where it stopped, without marking anything as "not found". A game that really cannot be found is retried after 30 days.
- Media written to GameUnite's media folder, or to ES-DE's `downloaded_media` when ES-DE sync is on, so that ES-DE benefits too.
- Runs in the background, followed on the Scraper screen and through a discreet indicator elsewhere; never during a game (configurable).

## 10. Adaptability

### 10.1 Composable home screen (`home.json`)

```json
{
  "rows": [
    { "type": "continue", "title": "Continue", "shape": "wide", "limit": 12 },
    { "type": "favorites", "shape": "poster", "limit": 18 },
    { "type": "because_you_played", "basedOn": 1, "shape": "poster", "excludePlayed": true },
    { "type": "systems" },
    { "type": "top_rated", "shape": "wide", "perSystemMax": 2, "limit": 16 },
    { "type": "collection", "collection": "Couch co-op", "shape": "wide" },
    { "type": "collections" },
    { "type": "never_played", "minRating": 0.8, "shape": "wide" },
    { "type": "random", "limit": 12, "reshuffle": "startup" },
    { "type": "filter", "title": "Top-rated Nintendo RPGs", "filter": { "genre": ["RPG"], "manufacturer": ["Nintendo"], "minRating": 0.8 } },
    { "type": "system", "system": "switch", "sort": "recent" },
    { "type": "recently_added", "days": 14 }
  ]
}
```

Each row also has `visibleInKidMode` (false by default) and `title` (otherwise a translated default title). The home editor (mockup 6) writes this file; a manual edit is reloaded live.

### 10.2 Themes

A theme is a `themes/<name>/` folder:
- `theme.json`: name, version, author; colors (background, glass, text, accent, favorite); fonts (display, text; files shipped with the theme, never downloaded); sizes (wide tile, box art, system); shapes per row type; corner radius; backdrop blur and gradient strength; row anchor position; videos on or off; animations (normal, reduced);
- an optional `theme.css`, loaded after the base theme, for what the variables do not cover.

The "Salon" theme (the prototype's) is built in. "Duplicate" creates an editable copy from the settings (colors, sizes, blur); built-in themes are never modified. An invalid theme is reported and replaced by Salon.

The full list of fields, CSS variables and attributes is in docs/themes.md.

### 10.3 Display

Automatic density based on window size (16:9 TV, 21:9 ultrawide, 16:10, small screen), configurable: text size, tile size, safe margins for TVs that crop the picture (overscan, 0 to 5 %).

### 10.4 Controls

Every action can be remapped (controller and keyboard); profiles are saved per controller type. Configurable exit combo (section 6.2).

## 11. Settings

Sections in four titled groups (spec `2026-11-14-menus-reorganisation-design.md`, then the UX audit of 2026-11-17), all also stored in `settings.json`. Rule: each setting has one home; elsewhere only a shortcut that opens the same dialog. What only a tinkerer changes lives in **Advanced**, so the other sections read as a couch user's settings.
- **Games and emulation**: **Emulators** (manage, emulator per system, system files), **Default quality** (level, widescreen when a patch exists), **In-game controllers** (players, exit combo and its buttons), **Launching** (window, UI pause, minimise, return to the front, play time), **Achievements**.
- **Library**: **Folders and systems** (game folders, unrecognised, systems shown and their order, hidden games, import from another frontend, ES-DE write-back, purge, re-import, warnings), **PC games** (each store and its account, local tools, owned games, duplicates, exclusions, downloads while playing), **Info and images** (the scraper). The ES-DE lines (write-back, PC duplicates) only show when ES-DE is part of the library (an ES-DE path is set or a system comes from ES-DE).
- **Interface**: **Language and sounds** (language, video previews, UI sounds), **Theme and home** (theme, its colours, home rows, density, text size, overscan), **Navigation** (glyphs, Nintendo A/B swap, GameUnite's controller and keyboard mapping), **Screensaver**, **Modes and parental controls** (mode, code, age rule, collections and rows visible in Kid mode).
- **System**: **Startup** (full screen, start with the system, add to Steam, Android home app), **Remote play**, **Share this PC**, **Advanced** (forced-kill delays, emulators that handle exiting, ROM and ES-DE folders, event scripts, update address, configuration and log folders), **About** (version, updates, setup assistant and its skipped or failed steps, reset).

## 12. Errors, logging, security

- Typed errors in the core (`thiserror`), a translated user message and technical details in the log; no error crashes the UI: a view that fails shows a "could not load" state with a retry action.
- Import: unreadable files are skipped and listed in the log and in Settings › Library.
- File writes: temporary file then atomic replace, backup, never while ES-DE is running.
- Tauri security: minimal capabilities; the `gu://media` protocol only serves known media folders; no remote URL is loaded in the WebView; scraper credentials in the Windows Credential Manager, never in `settings.json` or the log.
- Event scripts: only run from the configuration's `scripts\` folder.

## 13. Milestones

Each milestone has its own implementation plan (`docs/archive/plans/`, written in French during development) and ends with a usable version and a manual test checklist ([`docs/manual-tests/`](manual-tests/)).

1. **Library and UI**: Cargo workspace and Tauri project; `gu-core`, `gu-library` (schema, migrations, FTS), `gu-esde` (read only), `gu-pcgames` (Steam, Epic, Ubisoft), `gu-media` (thumbnail cache, protocol), `gu-input` (controller navigation); UI: focus engine, Home (default `home.json` rows), Systems, Collections, Favorites, Search, system and collection pages with quick filters, game page, video previews, Salon theme, French and English; simple launching: first part of `gu-launcher` (system default command, emulator rules and variables resolved), without alternative emulators, monitoring or play time; favorites saved to the database. *Criterion: a real library of about 3,000 games displays in full and smoothly, and one game per system launches.*
2. **Full launching**: `gu-launcher` (all variables, alternative emulators, multi-disc, folders, PC games), monitoring and play time, exit combo, return to the front, error and back-from-game screens, `gu-events`, command line, ES-DE write-back (favorites, plays, play time, emulator). *Criterion: a week of use without ES-DE, both locally and over game streaming; `--continue` replaces ad-hoc "resume last game" scripts.*
3. **Couch and navigation**: quick menu, full filters and sorting, saved filters, jump to letter, Surprise me, automatic collections, custom collections (editing, `.cfg` write-back), screensaver, Kiosk and Kid modes.
4. **Management**: metadata editor and locks, hiding, `gu-scraper` (three sources, quota, resume), PDF manuals.
5. **Personalization and distribution**: home editor, themes (duplication, settings), density and overscan, remapping, start with Windows, installer (Tauri's NSIS), updates (`tauri-plugin-updater`, disabled for now).

Milestone 1 was split into **1a** (Rust core and `gameunite-cli`) then **1b** (Tauri UI). Reading ES-DE's alternative emulators was brought forward to 1a.

After v1: macOS and Linux/Steam Deck (v2), Android with intent-based launching (v3, reusing ES-DE's Android commands).

## 14. Tests

- **Rust**: unit tests per crate. Fixtures in `tests/fixtures/`: anonymized excerpts of real `gamelist.xml`, `es_systems.xml`, `es_find_rules.xml`, `custom-*.cfg`, `libraryfolders.vdf`, `appmanifest_*.acf`, Epic manifests, `.m3u`; edge cases (broken XML, corrupt image, unknown fields to preserve, folder game, unknown variables). ES-DE write-back is tested as a round trip (read → write → read: nothing lost, only managed fields change).
- **UI**: Vitest for the focus engine (grids, offset rows, memory), home composition, filters and i18n (every locale file has every English key with the same placeholders).
- **Integration**: `gameunite --resolve` and `--import` run on the fixtures in CI.
- **End-to-end**: Playwright drives the built executable on a generated library (see [building](building.md#testing)).
- **Manual**: a checklist per milestone (Xbox, PS4 and Pro Controller pads; game streaming from a laptop and a phone; returning after a game; 3440 × 1440 ultrawide screen and 1080p TV).
- **CI**: GitHub Actions on Windows: `cargo fmt --check`, `cargo clippy -D warnings`, `cargo test`, `npm run check` (svelte-check), `npm test`, Tauri build, end-to-end tests.

## 15. Repository layout

```
GameUnite/
  Cargo.toml                 workspace
  crates/
    gu-core/ gu-library/ gu-esde/ gu-pcgames/ gu-launcher/
    gu-media/ gu-scraper/ gu-input/ gu-events/ gu-app/
  src-tauri/                 Tauri application (gameunite crate)
  ui/                        Svelte 5 + TypeScript UI (Vite)
    src/lib/focus/           focus engine
    src/lib/i18n/            languages.ts, one <id>.json per language (en, fr, de, es, it, pt, nl, pl, ru, uk, tr, ja, ko, zh)
    src/views/               Home, Systems, Collections, Favorites, Search, Game, Settings…
  themes/salon/              built-in theme
  tests/fixtures/            test data
  e2e/                       Playwright end-to-end tests
  docs/
    design.md                this document
    manual-tests/            one checklist per milestone
    mockups/                 prototype and screens
    archive/                 the plans GameUnite was built from, kept as history
  .github/workflows/ci.yml
```

## 16. Integrating with an existing setup

GameUnite replaces common ES-DE companion scripts through generic features:

- "resume the last game" scripts → `gameunite --continue` / `--launch`;
- game-streaming host tiles (for example Sunshine or Apollo applications) → built from `gameunite --list … --json`;
- "close the emulator with a controller combo" tools → the built-in exit combo;
- "game mode" scripts (power plan, notifications, launchers) → `game-start` / `game-end` event scripts (or the streaming host's own preparation commands);
- "recently added" collections → the `recently_added` home row.

If you come from ES-DE, the optional write-back keeps your ES-DE library up to date, so you can switch between the two.

## 17. Decisions taken during milestone 1a

- System id for store games (Steam, Epic, Ubisoft): `pcgames`; `pc` remains ES-DE's DOS system.
- Thumbnails: JPEG q85 for opaque images, lossless WebP when the image has transparency (section 7.5 had planned WebP everywhere).
- Folder games with `<folderlink>` (Wii U, Xbox 360 in GOD format): imported as games, launched with `<path>/<folderlink>`.
- `%INJECT%` is handled from 1a (needed for Xenia).
- Epic and Steam entries whose install folder is missing are skipped.
- `load_sources` warns when the ROM folder does not exist.

### To do before milestone 2 (final review of 1a)

- Done in milestone 2: a game missing from an import is deleted with its data (`ON DELETE CASCADE` on `game_user`, `play_sessions`). Harmless as long as that data comes from ES-DE, but to be replaced by a soft delete (`missing_since`, purge after N days) before GameUnite writes its own sessions (milestone 2): a library on a synced or shared drive can change often.
- Done in milestone 2: the emulator choice made in GameUnite (`emulator_override`, section 6.1) was planned for milestone 2 and not yet taken into account.

## 18. Decisions taken during milestone 1b

- TypeScript types generated by `ts-rs` (not `specta`, still a release candidate) into `ui/src/lib/bindings/`, committed; CI checks that they are up to date. Calls written by hand in `ui/src/lib/api.ts`.
- No file paths in summaries any more: `media` lists the kinds present, and the UI requests `gu://localhost/<id>/<kind>[?s=poster|wide|backdrop]` (`http://gu.localhost/…` under WebView2); `art` = first image among artwork, screenshot, title screen, box art. A second, read-only SQLite connection serves the protocol.
- `games.install_dir` (migration 0002) and Steam images read from `appcache/librarycache/<appid>/`.
- `windows` / `pcgames` duplicates: `pcGames.hideEsdeDuplicates` setting (true by default), matched by `steam://rungameid/<appid>` in the `.bat`, otherwise by normalized name.
- Generic default home screen (no named collection); the `recently_added` row is omitted when every game is "new" (first import).
- Import at every start-up, in the background; `library_changed` event.
- Grids: rendered in slices of 120 tiles with `loading="lazy"` images instead of full virtualization.
- Salon theme = `ui/src/styles/salon.css` (the prototype's CSS); `themes/` format in milestone 5. Inter and Inter Tight fonts embedded (`@fontsource`).
- WebView2 started with `--autoplay-policy=no-user-gesture-required`: controller actions (read by the core) do not count as user gestures for the WebView. Sound stays muted until the first action.
- Controllers: `gu-input` only emits `nav` when the window has the focus; Select, LT/RT and Menu are emitted but do nothing before milestone 3.
- Settings added: `language`, `input.nintendoConfirmEast` (true by default), `pcGames.hideEsdeDuplicates`.

## 19. Decisions taken during milestone 2

- Soft delete: `games.missing_since`; a missing game is hidden everywhere and keeps its data, purged after `library.purgeMissingAfterDays` (30) days.
- Emulator choice: game (GameUnite) > `<altemulator>` > system (GameUnite, `systems.emulator_override`) > `<alternativeEmulator>` > first command; "Default" also clears the ES-DE value. The system's choice is made on its page (in Settings from milestone 5). "Try with" changes nothing that is saved.
- `%RPCS3_GAMEID%` left as is for RPCS3; `%GAMEENTRYDIR%` = the entry's folder for a folder game, otherwise the file's folder.
- Discs listed in an `.m3u` are not imported; `game_user.disc_choice` launches a specific disc.
- Game page: "Play" only; "Continue" / "New game" require knowing each emulator's save states: postponed.
- Monitoring: Windows job object without `KILL_ON_JOB_CLOSE`; store games tracked by their processes under `install_dir` (3 min to appear); polling every 2 s; `%RUNINBACKGROUND%` tracked without pausing the UI.
- Exit: `WM_CLOSE` then forced kill after 6 s (12 s for a PC game); RetroArch excluded by default (`launch.selfExitEmulators`).
- Combo: in `gu-input`, all controllers, whether or not the window is in the foreground; on/off only (remapping in milestone 5).
- Closing within 3 s without being asked: error screen (code, 12 log lines, alternatives). Default log table + `launch.emulatorLogs`.
- Foreground: simulated Alt (`SendInput`) then `SetForegroundWindow`.
- Scripts: `gu-events`, `.bat/.cmd` run directly, `.ps1` through PowerShell, `.py` through `python` or `py`; startup, quit, game-start, game-end, library-updated (screensaver in milestone 3).
- ES-DE write-back: queue per game and per field group (`favorite`, `play`, `emulator`) + per system; only fields changed by GameUnite are written; never while `ES-DE.exe` is running; custom collections in milestone 3.
- Command line: `gu_app::cli` shared by `gameunite.exe` and `gameunite-cli`; parent console through `AttachConsole`; single instance (`tauri-plugin-single-instance`); `--list` returns `launch` and `cover`.

## 20. Decisions taken during milestone 3

- Automatic collections: four `kind = 'auto'` rows created by migration 0004 (`auto:all`, `auto:favorites`, `auto:recent`, `auto:multiplayer`); technical names translated by the UI, can be hidden, cannot be renamed or deleted, first in the order. "Recently played" = the last 50 launched; "Multiplayer" = 3 or more players.
- "Filter" collections: `kind = 'filter'`, `rules_json = {"filter": GameFilter, "sort": SortBy}`; a query on an auto or filter collection is rewritten as conditions, only a custom collection joins on `collection_games`. They can be used as home rows by name.
- Origin of a custom collection: `collections.source` is `esde` (read, or already written) or `gameunite` (created or renamed, not yet written). An import only replaces `esde` collections, skips those with a pending write, keeps store games, and ignores an ES-DE collection with the same name as a GameUnite one.
- ES-DE write-back: `esde_dirty_collections(name)` queue (empty name = order only), written by the milestone 2 ES-DE thread, never while ES-DE is running: removals first, then the `custom-<name>.cfg` files (temporary file and `.bak-gameunite`), then `CollectionSystemsCustom` (`es_settings.xml.bak-gameunite` backup). A collection that ES-DE hid stays hidden; without ES-DE, or with `esde.writeBack` false, nothing is written.
- Collection names: 1 to 60 characters, no leading or trailing space, none of `\ / : * ? " < > | ,` or control characters, unique case-insensitively; refusals returned as codes (`name_invalid`, `name_taken`, `not_editable`, `not_found`, `mode_locked`).
- Filters and sorting: `GameQuery` gains `genres`, `systems`, `text`, `with_art`, `with_video`; `GameFilter` is the panel state and the content of a filter collection. Lists are filtered and sorted by the core; sorting by name ignores accents (`sort_name`, recomputed at the next import).
- List chips: All, Favorites, Top rated, Never played, one per system on Favorites, "Custom filter" when none matches, "Sort: …", "Filter…" and "Surprise me". System: sorted by name by default; collection: its own order; favorites: name.
- Jump to letter: LT / RT in a list sorted by name (otherwise a message says so), letter without accent, `#` for everything else, letter shown large for 0.8 s, scrubber on the right; "Go to letter…" switches to sorting by name if needed.
- Select and Menu: emitted by `gu-input` on release, only if no other button or direction was pressed during the press; Moonlight's and the exit combos do not trigger them. Keyboard: R, F10, Page Up / Page Down.
- Surprise me: a random game from the displayed list (filters included) in a list, from the whole visible catalog elsewhere; opens its page.
- Quick menu: choice dialog titled with what has the focus; entries grouped under headings (This list, This game, This system, Collections) with GameUnite's own entries last (Settings, Screensaver, Mode…, Quit); in Kiosk and Kid, only Surprise me, filters, letter, screensaver, Mode… and Quit remain.
- Modes: `interface.mode` (`full`, `kiosk`, `kid`) and `interface.code` (4 buttons out of 9) in `settings.json`. Kid applies a restriction to every query, hides rows that are not `visibleInKidMode`, and limits `game(id)` and `kid.collections`; every edit is refused in Kiosk and Kid. Leaving Kiosk or Kid asks for the code; 3 errors lock for 30 s, enforced in the core.
- Screensaver: `screensaver.delayMin` (10; 0 = never), `kind` (`video` or `slideshow`) and `source` (`all`, `favorites`, `collection:<name>`) in `settings.json` until the milestone 5 Settings screen. Starts after the idle delay, never during a game or with the window hidden; muted videos or slideshow, A launches the game shown, any other button goes back; `screensaver-start` / `screensaver-end` scripts run without waiting.
- Collections screen: groups in the order of their first collection, automatic collections first in the default group, hidden collections greyed out when "Show hidden collections" is on.
- During implementation: the plan was followed; milestone 1b tests that assumed a single collection were adapted to automatic collections.

## 21. Decisions taken during milestone 4

- Editor: name, description, genre, players, rating (half stars), date (`DD MM YYYY` or a year, stored as `YYYY-MM-DD`), developer, publisher, kid-friendly, hidden. An edited field is locked per column (`game_locks`); the value before the first edit is kept (`game_locks.original`) and "Restore" (X) brings it back. Saved immediately, B closes.
- ES-DE write-back: `esde_dirty` queue per element (`meta:<element>`), for the editor and the scraper alike; the age rating is never written (ES-DE does not have it).
- Hidden games: `library.showHiddenGames` (Settings › Folders and systems), Full mode only; greyed out in lists, "Hidden" on the game page.
- Box art: copy of another image of the game, or a forced scraper job (box art only, overwriting); previous images of the same game and kind kept as `.bak-gameunite`.
- Media: ES-DE's `downloaded_media` if compatibility is on and ES-DE was found, otherwise `<configuration>\media\` (always for store games); on import, GameUnite's media come first.
- Scraper: `gu-scraper` crate without writes (`Http` trait, `FakeHttp` for tests); sources in `scraper.sources` order, each one only asked for what is still missing; ScreenScraper by checksums (64 MiB at most, inner file of a single-file zip), LaunchBox through a local SQLite index of `Metadata.zip` (Files.xml, Mame.xml, alternate names; English descriptions, translated genres), libretro by exact name then title and region.
- Internal identifiers read: GameCube/Wii disc, NDS code, PS2 serial (ISO); titles from GameTDB and the PCSX2 database. PS1, Switch, 3DS and CHD: postponed.
- ScreenScraper credentials: developer credentials at build time (`GU_SS_DEVID`, `GU_SS_DEVPASSWORD`) or in the Credential Manager (`GameUnite` / `screenscraper-dev`); user credentials in `GameUnite` / `screenscraper`. Without developer credentials, the source is skipped. No ScreenScraper URL is ever logged.
- Quota: stops 15 requests before the limit or on HTTP 430; the whole queue waits until midnight (local time) + 5 min, without marking anything. Not found per source, retried after `scraper.retryDays` (30) days; a game requested on its own asks every source again.
- `scraper` thread in the application, never during a game (`scraper.duringGame`); `library_changed` every 20 changed games and at the end. Command line: `--scrape all|system:<id>|<game> [--overwrite]`, `--scraper-login [--dev]`.
- Manuals: pdf.js 4.10.38, one page drawn at a time; LB / RB and ← → pages, LT / RT zoom (1 to 3), A full page ↔ full width; wider CSP (`connect-src` gu, `wasm-unsafe-eval`, worker).
- Scraper settings other than "empty fields only" and the account: `settings.json` only until milestone 5.

## 22. Decisions taken during milestone 5

- Settings screen (quick menu, Full mode only): sections on the left, settings on the right, LB / RB switch sections; each line is a `settings.json` key changed by its path (`launch.killAfterS`), with type checks, bounds and side effects.
- Language: changing it reloads the UI (`location.reload()`).
- Previews: `interface.previews`, `interface.previewDelayMs` (1300; the game page caps it at 800 ms) and `interface.previewSound` (`auto`, `always`, `never`); a theme can turn videos off.
- Start-up: `interface.startFullscreen` and `interface.startWithWindows` (`GameUnite` value in `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`, rewritten at launch if the executable moved).
- Systems: `library.hiddenSystems` and `library.systemOrder` applied after each import (`apply_system_prefs`), without a migration; changing either one triggers an import.
- Home: `home.json` exported and validated (`HomeSpec::check`), saved compactly with `home.json.bak`, reloaded live every 2 s (`home_changed`).
- Themes: `themes\<id>\` folder with `theme.json`, `theme.css` and fonts; Salon built in (`include_str!`), user themes in `<configuration>\themes\`, translated into CSS variables; duplicate, edit and delete (folder renamed, never erased).
- Display: density (`auto`, `compact`, `normal`, `large`), text 80 to 140 % (`--fs`), safe margins 0 to 5 % (`body.overscan` and `#app` with `transform`).
- Controllers: one full profile per type (`input.profiles`); assigning an action to a button swaps it with the button that had it; the D-pad and left stick always navigate; no profile = defaults.
- Capture: core capture mode (8 s at most), the button or key is sent as is; remappable keyboard (`input.keyboard`), Esc, Enter and arrows always active.
- Glyphs: `input.glyphs` (`auto` or a forced style); hints show the button actually bound (`input_map`).
- Exit combo: `launch.exitCombo` and `input.exitButtons` (two distinct buttons, Select + Start by default), two presses within 3 s; a press with LB / RB outside the combo does not count.
- Postponed: "Extra emulator folders" (covered by an ES-DE `es_find_rules.xml`); "UI sounds" done after v1 ([usage](usage.md#sounds-previews-and-sleep)).
- Updates: `tauri-plugin-updater` wired with a signing key, but `updates.enabled` false and `updates.endpoint` empty for now; updater artifacts are not built.
- Installer: per-user NSIS (`currentUser`, no administrator rights), French and English, WebView2 bootstrapped if missing, published as an artifact by CI.
