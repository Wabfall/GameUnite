# GameUnite standalone: own systems, first-run setup, accounts

Date: 12 November 2026. Status: plan, decisions of section 14 taken; to be broken into implementation plans. Comes **after** the unified emulation work (E0 to E4): it builds on its emulator table (`gu-emu`), catalog and installer (`gu-install`), controllers (`gu-pads`), quality and achievements.

## 1. Summary

Today GameUnite is standalone for PC games, but not for emulation: the list of systems (`es_systems.xml`), the emulator search rules (`es_find_rules.xml`), the ROM folder and the media folder are read from an ES-DE install. Without ES-DE, only PC games show up; E1 does not change that ("without ES-DE, it has no systems").

The goal is a GameUnite that sets itself up on a clean Windows PC:

1. **its own definitions** of systems and emulator commands, shipped with the executable;
2. **its own library layout**: ROM folders anywhere, scanned and recognised by GameUnite, media and collections in GameUnite's folders;
3. **a first-run setup**, similar in spirit to EmuDeck: detect what is already there (ROMs, emulators, BIOS, stores, an ES-DE or other frontend install), install what is missing, configure everything, and ask the user a few questions when that's the only way to do things right (folders, accounts);
4. **store accounts** (Steam, Epic, GOG, Ubisoft Connect) connected once, to list owned games (installed or not) and install them through the stores' own clients;
5. **ES-DE as an importer and an optional sync target**, never as a requirement.

Guiding rule: do as much as possible for the user, but never anything irreversible without asking (moving or deleting files, installing software, connecting an account).

## 2. Goals and non-goals

Goals:
- on a fresh Windows install with no frontend: install GameUnite, plug in a controller, point at a ROM folder (or let GameUnite find it), and be playing in under 10 minutes, with emulators installed and configured;
- everything doable with a controller only, including the setup (on-screen keyboard for the rare text fields, QR code or "open on your phone" for account logins);
- the setup can be re-run, skipped step by step, and every step is also reachable later from Settings;
- existing ES-DE users keep their data (game ids, play time, favorites, collections, emulator choices) when they switch to GameUnite's own definitions;
- nothing that GameUnite did not create is ever moved or deleted without an explicit confirmation.

Non-goals:
- downloading games, ROMs, BIOS, firmware or keys, in any form (same rule as the emulation spec);
- replacing the stores' clients: games from Steam, Epic, GOG or Ubisoft are installed and launched through their own client;
- cloud saves (left to the stores, Syncthing and event scripts);
- macOS, Linux and Android: the design stays portable (system definitions per platform), but only Windows is built.

## 3. What depends on ES-DE today

| Area | Today | Target |
|---|---|---|
| Systems (id, name, extensions, folder, commands) | `es_systems.xml` of the ES-DE install + `custom_systems` | built-in `catalog/systems.json`, user overrides in GameUnite's config, ES-DE files as an optional import |
| Emulator search | `es_find_rules.xml` (+ GameUnite-installed emulators first, from E1) | `gu-emu` table (E0) + discovery scan (section 6), ES-DE rules only for imported custom systems |
| ROM folder | setting `romDir`, else ES-DE's `ROMDirectory`, else `~/ROMs` | one or more **library roots**, chosen or found during setup |
| Folder ↔ system | the ES-DE folder name (`snes/`, `ps2/`…) | folder aliases + extensions + content (section 5) |
| Media | ES-DE's `downloaded_media` when compatible, else GameUnite's | GameUnite's media folder by default; `downloaded_media` only when ES-DE sync is on |
| Metadata, collections, play data | SQLite (source of truth), imported from gamelists / `.cfg` | unchanged: SQLite stays the source of truth |
| Launch variables (`%ROM%`, `%EMULATOR_…%`…) | ES-DE syntax | the same syntax, kept as GameUnite's own command language (no reason to invent a new one, and imports stay trivial) |

The game identity (`system id`, path relative to the system folder) is what must survive the switch: built-in system ids are the ES-DE ids (`snes`, `ps2`, `n3ds`…), so existing rows match.

## 4. Built-in system definitions (S0)

### 4.1 Catalog

`catalog/systems.json`, embedded at build time and validated by a test, one entry per system:

- `id` (the ES-DE id), `name`, `fullName`, `manufacturer`, `year`, `kind` (console, handheld, arcade, computer);
- `extensions`, and **folder aliases** used by the scanner (`snes`, `sfc`, `super nintendo`, `Nintendo - Super Nintendo Entertainment System`…);
- `commands`: ordered list of launch commands, each pointing to a `gu-emu` emulator id (and a RetroArch core when relevant) plus arguments in the existing variable syntax; the first one is the default;
- `folderGame` rules (`.ps3`, `.wua`, `folderlink` detection), multi-disc handling;
- ids used by the scraper (ScreenScraper, LaunchBox, libretro) and by RetroAchievements, today spread over several tables (`platforms.rs`, `known.rs`, the E4 table): one source of truth.

Source for the first version: ES-DE's `es_systems.xml` for Windows, which is MIT licensed (to confirm when importing it; keep the copyright notice in `THIRD-PARTY.md`), reduced to the systems GameUnite supports and rewritten to point to `gu-emu` ids instead of find-rule names. A maintenance tool (like `catalog-refresh` for emulators) reports differences with new ES-DE releases; changes go through a reviewed PR.

### 4.2 Overrides and imports

- **User overrides** in `config_dir\systems\*.json`, same format: add a system, change the extensions, add or reorder commands. Editable from Settings › Systems (with a controller for the common cases: default emulator, folder, hidden), by hand for the rest.
- **ES-DE import**: custom systems from `custom_systems/es_systems.xml` are converted into overrides once (with a report); find rules that point to emulators GameUnite does not know are kept as "custom emulator paths".
- Priority: user override > imported ES-DE custom system > built-in.

### 4.3 Migration

At the first start of the version that ships S0, for an install that used ES-DE:
- systems whose ES-DE definition is identical to the built-in one switch silently;
- systems with differences (custom command, extra extension) become user overrides, so nothing changes for the user;
- per-game and per-system emulator choices are mapped from ES-DE command labels to `gu-emu` ids; labels that don't map stay as custom commands;
- a one-page report lists what was converted; the previous state is kept (`gameunite.db.bak-<date>`, migration reversible until the next major version).

## 5. Library roots and ROM scanner (S1)

### 5.1 Library roots

A library root is a folder that contains games, with an optional fixed system:
- **multi-system root**: `D:\Games\roms` with one sub-folder per system (the ES-DE, EmuDeck and RetroBat layouts all fit);
- **single-system root**: `E:\PS2 ISOs` declared as `ps2`;
- several roots per system are allowed (internal disk + external disk + NAS share).

Settings: `library.roots = [{ path, system?, watch }]`. `romDir` and ES-DE's `ROMDirectory` become one multi-system root during migration.

### 5.2 Recognising a folder and a file

In order, stopping at the first confident answer:
1. folder name matched against the system aliases (case- and accent-insensitive);
2. file extension, when only one system uses it (`.nds`, `.3ds`, `.gba`, `.n64`/`.z64`, `.wbfs`/`.rvz`, `.xci`/`.nsp`…);
3. content: the internal identifiers the scraper already reads (GameCube/Wii disc id, NDS code, PS2 serial) plus cheap headers (PS1/PS2 `SYSTEM.CNF`, Saturn/Sega CD/Dreamcast IP headers, PSP `UMD_DATA.BIN`, `PARAM.SFO` for PS3/PSP, Switch and 3DS headers), read on a few kilobytes;
4. checksum against a game database (optional, slower, only for ambiguous extensions like `.bin`, `.iso`, `.chd`, `.zip`): candidate sources are the libretro database (rdb) and No-Intro / Redump DATs; their licenses must be checked before shipping any of them (section 11).

Unrecognised files are listed in a "Not recognised" screen with a guess and a one-button fix ("this folder is Mega Drive"), which writes a root or an override. Debris (`.txt`, `.nfo`, `.sfv`, images, `.exe`/`.msi` installers) is ignored and never reported as a game.

### 5.3 Scanning

- Full scan at setup, then incremental through `notify` (already used) and modification dates at start-up, like today.
- Network shares: no watcher (unreliable over SMB), periodic rescan (setting) and on demand.
- Budget: 3,000 games under 10 s without checksums; checksums in the background, cached by size + mtime.

### 5.4 Organising (optional, never by default)

For users who start from scratch or from a messy folder, an "Organise my ROMs" action proposes a layout (`<root>\<system>\<file>`) and shows the plan first: moves within the same disk, nothing deleted, a report and an undo file. Never run automatically, never on a root that another frontend uses without a second confirmation.

### 5.5 Media and collections

Media go to GameUnite's media folder (`%APPDATA%\GameUnite\media\<system>\<kind>\`), with the existing ES-DE-compatible naming so that an export stays possible. Collections already live in SQLite; `.cfg` files are only written when ES-DE sync is on.

## 6. Emulator discovery (S2)

E1 installs emulators into GameUnite's folder. S2 finds the ones that are already on the machine, so that a user with a working setup gets it used instead of a second copy:

- sources: the `gu-emu` table (executable names, layouts), Windows "Uninstall" registry keys, Scoop (`scoop\apps`), winget/MSIX packages, Start menu shortcuts, `PATH`, Steam (RetroArch is on Steam), common folders (`C:\Emulators`, `D:\Emulation`, EmuDeck/RetroBat/LaunchBox install folders), and the ES-DE find rules when an ES-DE install exists;
- each find gets a version (file metadata) and a layout (portable, Scoop, installed) through E0's detection;
- conflicts (two PCSX2 installs) are shown once with a recommendation (the most recent; the one that already has the user's saves), the choice is stored per emulator;
- the result feeds the system commands: a system's default command uses the first emulator that is present; missing ones are offered for installation (E1 policies: direct, guided, configure only).

## 7. First-run setup (S3)

### 7.1 Principles

- Full-screen, controller first, same look as the rest of GameUnite; works over Moonlight.
- **Ask how the user plays first, then set up only that.** One question ("How do you play?") replaces a fixed list of steps: a pure PC gamer never sees ROMs or BIOS, a Mac used as a remote-play client goes straight to pairing.
- Each screen: a title and one sentence on the left, the choices on the right (one column on a phone). The focus opens on **Continue**, so pressing A all the way gives a good result; up reaches the choices, A ticks them. Menu = Continue, B = Back, Y = Skip. No "Change" dialog duplicating the list.
- Questions only when the answer cannot be guessed. The language follows the system (a "change" chip on the first screen, then Settings › Language and sounds); the display density stays `auto`.
- Everything runs in the background (drive probe, network discovery, scan, downloads): the first screen shows at once and the next ones fill in as their information arrives. Continue only waits when pressing it now would lose something (the ways of playing before the detections answered, the consoles before the scan ended).
- Folders are chosen with the controller-friendly folder browser (desktop) or the system picker (Android, SAF), never typed.
- Re-run: Settings › Setup, `gameunite --setup`, or automatically for a step whose state got worse (e.g. a root folder disappeared). A re-run keeps the ways chosen last time.

### 7.2 Screens

1. **Welcome**: "press A on your controller" (detects the controller type for glyphs), language chip (system language until changed). No question to answer.
2. **How do you play?** (step `profile`, multiple choice): cards, pre-ticked from what the machine shows:
   - **PC games** (Windows, macOS, Linux when the platform has stores): ticked when a store is detected;
   - **Emulation**: ticked when ROM folders with games, an ES-DE library or another frontend are found, and always on Android;
   - **Remote play** (Moonlight client): ticked when a GameUnite host is seen on the network or already paired; listed first on a Mac;
   - **Share this PC** (Windows, Linux): ticked when Apollo/Sunshine is installed or sharing is on.
   Under the cards, the **existing collections** (ES-DE, Playnite, LaunchBox, RetroBat, Pegasus, OpenEmu) to take over (step `existing`): "Import" and "Keep ES-DE in sync" (off when ES-DE was not used in the last 30 days), the most recent frontend ticked. Nothing ticked goes straight to the last screen.
3. **Your PC games** (PC games): stores detected first and on; the others folded under "Other stores". Optional: connect accounts (section 8).
4. **Where are your games?** (Emulation): candidate folders with a game count per console (console names, not ids); add a folder; "I'm starting from scratch" creates `<chosen folder>\Games\roms\<system>`. The scan starts and the setup moves on.
5. **Your consoles** (Emulation; steps `emulators` and `bios`): one line per console with games: Ready / BIOS missing / Will be installed / Later. "Set up everything missing" (E1) installs from the official sources; "My BIOS files are in a folder" imports them (never downloaded). Android: one install channel per emulator (Play Store, else APK, else F-Droid), BIOS as a by-hand checklist. The list fills in as the scan advances.
6. **Your gaming PC** (Remote play; step `remote`): hosts found on the network, pairing with the six-digit code the host shows, "Add a PC by address" for networks without multicast.
7. **Share this PC** (step `host`): turn the GameUnite server on, Apollo/Sunshine status, "Add GameUnite to Apollo".
8. **You're all set!** (steps `startup` and `summary`): what the setup ended up with in the user's terms (games and consoles, stores on, emulators installing, PCs paired, sharing on, failed steps to redo), then the start-up options named after the system (start with Windows / at login / with the session, full screen; Android: home app, usage access) and "Add to Steam" on Linux. "Play".

Controller order, quality level and accounts (ScreenScraper, RetroAchievements) are no longer setup steps: the defaults are good (recommended quality, widescreen patches on), and each has its own Settings section; accounts are proposed where they are needed.

### 7.3 State

`config_dir\setup.json`: per step, done / skipped / failed, date, and the answers given (the chosen ways of playing under `profile`); used to resume an interrupted setup and to show "Setup incomplete" in Settings. Steps of the ways not chosen are recorded as skipped when the setup ends. A setup finished with the first version (summary answered) counts the steps added since (`profile`, `remote`, `host`) as skipped and does not open again; its old `players`, `quality` and `accounts` entries are ignored.

## 8. Store accounts (S4)

Local detection (already in `gu-pcgames`) stays the base: it needs no account and covers installed games. Accounts add owned but not installed games, a few extra fields, and installs through the store's client.

| Store | Owned games | Install / launch | Notes |
|---|---|---|---|
| Steam | Steam Web API `GetOwnedGames` with the user's own Web API key and SteamID64, or Steam OpenID sign-in for the SteamID and a public profile | `steam://install/<appid>`, `steam://rungameid/<appid>` | official API; key stored in the Credential Manager; play time from Steam can complement GameUnite's |
| GOG | GOG Galaxy's local database when Galaxy is installed; otherwise the GOG API with OAuth sign-in in the browser | `goggalaxy://` or the game's own executable | the OAuth client used by open-source launchers is not an official public API: check before relying on it |
| Epic | local manifests (today); owned list through Epic's sign-in flow as done by Legendary / Heroic | `com.epicgames.launcher://apps/<app>?action=install|launch` | unofficial API, may break or conflict with Epic's terms: optional, off by default, clearly labelled |
| Ubisoft Connect | registry (today); owned list only through unofficial endpoints | `uplay://install/<id>`, `uplay://launch/<id>/0` | same caution as Epic; may stay "installed games only" |
| EA app, Battle.net, Xbox app | local detection only | their URI schemes | new in S4, no accounts |

Rules:
- sign-in always happens in the user's browser (or on their phone via a QR code shown on the TV), never in a GameUnite form that sees the password;
- tokens and keys live in the Windows Credential Manager, like ScreenScraper's; "Disconnect" removes them;
- an uninstalled game appears greyed out with "Install" (opens the store client on that game); filters "Installed only" / "Everything I own";
- no store is required; the setup step is skippable as a whole.

## 9. Other frontends (S5, optional)

Same importer model as ES-DE (metadata, media, collections, play data, emulator choices), one at a time, in order of demand: Playnite, LaunchBox / Big Box, RetroBat (ES-based, close to ES-DE), Pegasus. Each importer is a one-shot import with a report; no sync except for ES-DE.

## 10. ES-DE after the switch

- `gu-esde` becomes an importer (first import, re-import on demand) and an optional sync target (gamelists, `.cfg`, `downloaded_media`).
- Default for new setups: no sync. For existing users: the current behavior (sync on) stays until they turn it off.
- Settings › Library › ES-DE: import now, sync on/off, "Stop using ES-DE" (turns sync off, keeps everything in GameUnite, leaves ES-DE's files untouched).

## 11. Legal and licensing checks

- System definitions derived from ES-DE: license and attribution (section 4.1).
- Game databases for checksum matching (libretro-database, No-Intro, Redump): GameUnite never bundles them. They are downloaded at runtime from their official source, by the user's copy of GameUnite, and only for sources whose terms allow free, non-commercial use; a source whose terms forbid it is simply not used (those systems rely on names, headers and internal ids).
- Store APIs: Steam's Web API is official; Epic, Ubisoft and GOG flows used by open-source launchers are not documented public APIs. Keep them optional, isolated in one module each, and easy to disable remotely (catalog flag).
- No ROM, BIOS, firmware or key is ever downloaded or linked (same rule as the emulation spec).
- GameUnite's own license: GPL-3.0-or-later (decided 12 November 2026, section 14). GameUnite stays free, open and non-commercial: no paid tier, no ads, no tracking, and it never redistributes third-party data whose terms forbid it.

## 12. Milestones

| | Scope | Depends on | Done when |
|---|---|---|---|
| **S0** | Built-in `systems.json`, overrides, launcher and import pipeline read it, migration from ES-DE definitions, one table for scraper / RetroAchievements ids | E0, E1 | GameUnite launches every supported system on a PC where ES-DE was never installed (emulators installed by E1); an existing ES-DE user sees no change after migration |
| **S1** | Library roots, scanner (aliases, extensions, headers; checksums if a database is cleared), "Not recognised" screen, own media folder, optional "Organise my ROMs" | S0 | a messy ROM folder (mixed systems, scene names) is recognised at more than 95 % without checksums; the rest is fixable with one button |
| **S2** | Emulator discovery (registry, Scoop, Steam, common folders, other frontends' folders), conflict choice, default commands based on what is present | S0, E1 | an existing emulation setup (portable emulators in random folders) is found and used without installing duplicates |
| **S3** | First-run setup (section 7), `setup.json`, Settings › Setup, `--setup` | S1, S2, E2, E3 (E4 optional) | clean Windows VM + ROM folder + controller → playing in under 10 minutes, controller only |
| **S4** | Store accounts and owned-but-not-installed games, EA app / Battle.net / Xbox detection | none (scheduled after E0 to E4) | Steam owned games visible and installable from GameUnite; Epic, GOG and Ubisoft as far as section 8 allows |
| **S5** | Other frontend importers | S1 | Playnite and LaunchBox libraries imported with play time and favorites |

Order (section 14): **S4 first**, right after the emulation work, since it does not depend on S0 to S3; then S0, S1, S2, S3, S5. Each milestone gets its own implementation plan in `docs/superpowers/plans/` and a manual test checklist in `docs/manual-tests/`.

## 13. Tests

- Unit tests per crate as usual; `systems.json` validated by a schema test (unique ids, aliases not shared between systems, every command points to a known `gu-emu` id).
- Scanner: a fixture tree of fake ROM folders (headers only, a few bytes each) covering aliases, ambiguous extensions, scene names and debris.
- Migration: real anonymised ES-DE setups (fixtures) migrated and compared: same game ids, same emulator choices, same collections.
- End-to-end: the setup driven by Playwright on a generated machine state (fake emulators, fake store manifests, a fake ES-DE), as the current e2e suite does for the library.
- Manual: a clean Windows VM (no ES-DE, no emulator), then an existing ES-DE setup, then an existing non-ES-DE setup (portable emulators, LaunchBox).

## 14. Decisions (12 November 2026)

1. **Layout for users starting from scratch**: ES-DE folder names (`<drive>\Games\roms\<system>`), the de facto standard shared with EmuDeck and RetroBat.
2. **Saves and states**: GameUnite manages one `saves` root for the emulators it installs (easy to back up or sync); opt-in for emulators that were already installed.
3. **Stores**: S4 (all stores of section 8) comes first after E0 to E4, before S0.
4. **Checksum databases**: downloaded at runtime from official sources whose terms allow free, non-commercial use; never bundled (section 11).
5. **License**: GPL-3.0-or-later, free and non-commercial (section 11).
