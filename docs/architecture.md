# Technical documentation

How GameUnite works inside, for someone about to change it. It describes the code as it is; [design.md](design.md) is the original design (version 1, on Windows), and [reference/](reference/README.md) says what each feature promises.

- [Overview](#overview)
- [The crates](#the-crates)
- [The application](#the-application)
- [Between the interface and the core](#between-the-interface-and-the-core)
- [Data on disk](#data-on-disk)
- [From a folder to a library](#from-a-folder-to-a-library)
- [Starting a game](#starting-a-game)
- [Writing in an emulator's settings](#writing-in-an-emulators-settings)
- [Installing an emulator](#installing-an-emulator)
- [Names GameUnite relies on](#names-gameunite-relies-on)
- [Remote play](#remote-play)
- [Controllers and focus](#controllers-and-focus)
- [Platforms](#platforms)
- [Tests](#tests)
- [How to…](#how-to)

## Overview

GameUnite is a [Tauri 2](https://v2.tauri.app/) application: a Rust core, and an interface in Svelte 5 and TypeScript shown by the system's web view. The library is a SQLite database.

```
┌───────────────────────────── GameUnite ─────────────────────────────┐
│  ui/          views · components · focus engine · themes · 14 langs │
│                  │ commands (typed)        ▲ events       ▲ gu://   │
│                  ▼                         │              │ images   │
│  src-tauri/   commands · game session · media protocol · updates    │
│                  │                                                  │
│                  ▼                                                  │
│  crates/gu-app   settings · import · preparation · launch · remote  │
│    + gu-setup (first start) · gu-cli (command line)                 │
│                  │                                                  │
│                  ▼                                                  │
│  crates/gu-*     one subject each, no Tauri                         │
└─────────────────────────────────────────────────────────────────────┘
        │ settings, then launch      │ launch             │ HTTPS, LAN
     emulators               Steam, Epic, GOG…      GameUnite on a PC
```

Three rules hold it together:

1. **The interface decides nothing.** It shows what the core sends and calls commands. It never reads a file or starts a program.
2. **The crates do not know Tauri.** Everything that can be tested without a window is in `crates/`; `src-tauri/` joins the parts.
3. **What belongs to someone else is handled with care.** Emulator settings and ES-DE files are changed line by line, with the original kept.

## The crates

| Crate | What it does | Uses |
|---|---|---|
| `gu-core` | Shared types (`GameId`, `MediaKind`…), folders of the application, processor detection | |
| `gu-library` | The database: schema, migrations, import, search, collections, copies of a game | `gu-core` |
| `gu-systems` | The consoles GameUnite knows (`catalog/systems.json`, built in) and their launch commands | `gu-core`, `gu-emu`, `gu-esde` |
| `gu-esde` | Reads and writes ES-DE's files | `gu-core` |
| `gu-frontends` | Reads other frontends' libraries into one shape | `gu-core`, `gu-esde` |
| `gu-pcgames` | PC games installed or owned: Steam, Epic, GOG, Ubisoft Connect, EA app, Battle.net, Xbox app… | `gu-core`, `gu-winreg` |
| `gu-winreg` | Reads the Windows registry | |
| `gu-scraper` | Identifies a game and merges ScreenScraper, LaunchBox and libretro | `gu-core`, `gu-http`, `gu-library`, `gu-systems` |
| `gu-media` | Reduced images, cached on disk | |
| `gu-http` | HTTP behind a trait, so that no test touches the network | |
| `gu-emu` | The emulators' settings files: where they are, how to change them safely | `gu-core`, `gu-pcgames`, `gu-winreg` |
| `gu-pads` | Controllers for the emulators: who is player 1, what to write for each | `gu-emu` |
| `gu-quality` | Picture: what the graphics card and the screen can do, what to write for each emulator | `gu-emu`, `gu-http` |
| `gu-cheevos` | RetroAchievements: game hashes, web API, the account in the emulators | `gu-emu`, `gu-http`, `gu-systems` |
| `gu-install` | Installs emulators and RetroArch cores, checks system files | `gu-core`, `gu-emu`, `gu-http` |
| `gu-downloads` | Queue of store game downloads | `gu-pcgames` |
| `gu-launcher` | Finds the emulator, builds the command, follows the process | `gu-core`, `gu-esde` |
| `gu-events` | Event scripts | |
| `gu-input` | Controllers for GameUnite itself: navigation, repeat, exit combo | |
| `gu-link` | The protocol between two GameUnite on the same network | `gu-downloads` |
| `gu-secrets` | Passwords, tokens and keys, in the credential store of each system | `gu-core` |
| `gu-remote` | Remote play, on both sides: pairing, a session from the wake-up to the end, Moonlight, Sunshine and Apollo, the firewall | `gu-install`, `gu-launcher`, `gu-library`, `gu-link`, `gu-secrets` |
| `gu-device` | The computer or the phone it runs on: starting with the system, disks, Android apps, the Steam shortcut of a Deck | `gu-install`, `gu-launcher`, `gu-pcgames` |
| `gu-app` | Application services shared by the window and the command line | most of the above |
| `gu-setup` | The first start: what is on this device, the steps, what was done | `gu-app` |
| `gu-cli` | The command line: `gameunite --…` and `gameunite-cli` | `gu-app` |

`plugins/gu-android` is the Android side (Kotlin and Rust): controllers, intents, credential store, system installer.

## The application

`src-tauri/src/` joins the crates to the window. Three folders and files hold most of it:

| Where | What |
|---|---|
| `state/` | `AppState`, what lives as long as the application, one file per subject: `playing` (sources, launch), `controls` (pads, keyboard), `emulators`, `scraping`, `stores`, `remote`… A group of fields that belong together is a struct (`Hosting`, `Scraping`, `Import`) |
| `commands/` | What the interface can ask, one file per subject. A command checks its arguments, calls `AppState` or a crate, and turns an error into text |
| `session.rs` | A game from Play to the end screen |
| `protocol.rs` | Images and videos (`gu://`) |

Everything that takes time runs outside the main thread: a command that reads a disk or a network is `(async)` or goes through `commands::blocking`. One connection writes in the library (`AppState::lib`, behind a lock); the screens read through three others (`state/readers.rs`), so a list never waits for an import. A connection of a reader sees what was written as soon as it is committed. Kid mode's limits are set on all of them at once (`AppState::restrict`).

A lock is taken with `gu_core::locked`, and held for as short as possible: what is slow (a folder, the network, an image) is read before or after. A missing value says why it cannot be missing (`expect("…")`): Clippy refuses `unwrap()` outside tests.

## Between the interface and the core

**Commands** go from the interface to the core. They are the `#[tauri::command]` functions of `src-tauri/src/commands/`, called from `ui/src/lib/api.ts`.

**Types** exchanged are Rust structs with `#[derive(TS)]`. `cargo test` writes their TypeScript version in `ui/src/lib/bindings/`; CI fails when the committed files are out of date, so both sides cannot drift apart.

**Events** go from the core to the interface:

| Event | When |
|---|---|
| `nav`, `pad_changed`, `pad_button` | A controller moves, is plugged in, or is being remapped |
| `game_started`, `game_ended`, `launch_failed`, `game_abandoned` | The life of a game session |
| `library_changed`, `scrape_progress`, `home_changed` | The lists must be read again |
| `install_progress`, `downloads-changed`, `emulator_updates` | Installs |
| `remote_hosts_changed`, `remote_devices_changed` | Paired PCs and devices |
| `update_available`, `toast` | A new version, a short message |

**Images and videos** go through the `gu://` protocol (`src-tauri/src/protocol.rs`), addressed by game and kind, never by path. Images come reduced from the cache; videos are served by byte ranges.

## Data on disk

`gu_core::AppPaths` is the only place that knows the folders.

| | Windows | macOS | Linux |
|---|---|---|---|
| Configuration and database | `%APPDATA%\GameUnite` | `~/Library/Application Support/GameUnite` | `$XDG_CONFIG_HOME/gameunite` |
| Emulators installed by GameUnite | `%LOCALAPPDATA%\GameUnite\emulators` | `…/GameUnite/installed-emulators` | `$XDG_DATA_HOME/gameunite/emulators` |

With a `portable.txt` file next to the executable, everything goes to a `data` folder beside it. `GAMEUNITE_DATA_DIR` moves everything elsewhere: the tests use it.

In the configuration folder:

| File | Content |
|---|---|
| `gameunite.db` | The library |
| `settings.json`, `home.json` | Settings, and the rows of the home screen (read again when edited by hand) |
| `emulators/<id>/registre.json` | What GameUnite wrote in each emulator, and what was there before |
| `emulators/etat.json` | What GameUnite may set in each emulator |
| `scripts/`, `themes/`, `systems/` | What the player adds: scripts, themes, consoles |

Passwords, tokens and keys are in the system's credential store, never in these files.

### The database

SQLite in WAL mode, with foreign keys on. Migrations are the numbered files of `crates/gu-library/migrations/`; the version reached is in `PRAGMA user_version`. Before a migration, the database is copied to `gameunite.db.bak-<date>`. A migration that shipped is never edited: a change is a new file.

| Tables | Content |
|---|---|
| `systems`, `games`, `media` | What the imports found. A game is identified by its console and its path. |
| `game_user`, `play_sessions` | What the player did: favorite, play time, chosen emulator. An import never overwrites them. |
| `game_locks` | Fields corrected by hand, which imports and scrapers leave alone |
| `collections`, `collection_games` | Custom, automatic and filter collections |
| `games_fts` | Full-text search (FTS5) |
| `scrape_state`, `scrape_jobs`, `scrape_quota` | The scraper's queue |
| `esde_dirty*` | Changes still to be written back to ES-DE |

A game with several copies (two regions, a store, a PC of the house) keeps one row per copy. `games.copy_of` points to the one the lists show (`copies.rs`).

## From a folder to a library

1. `gu_app::roots` holds the folders of games. A folder is matched to a console by its name, then its file types, then what the files contain.
2. `gu_app::pipeline` gathers the sources (folders, ES-DE, stores, paired PCs) into one batch.
3. `Library::apply_import` compares the batch with the database and writes the difference in one transaction. A game that disappeared is hidden for 30 days, with its play time, before it is forgotten.
4. `src-tauri/src/rom_watch.rs` watches local folders and starts an import when something changes. Network folders are read again at start-up or on request.
5. The scraper (`gu_scraper::engine`) then asks each source only for what is still missing. The first source wins, for each field and each kind of image.

## Starting a game

`gu_app::play::start` does everything, for the window and the command line alike:

1. **Resolve** (`resolve.rs`). The game becomes a plan: a command, an Android intent, a store link or a stream. The emulator is the one chosen for the game, else for the console, else the first one found. `gameunite --resolve <console>/<file>` prints the plan without starting anything.
2. **Prepare** (`prepare.rs`). Controllers, picture and achievements are written in the emulator's settings ([below](#writing-in-an-emulators-settings)). A failure here is reported and never blocks the game.
3. **`game-start` scripts** (`gu-events`). A script that exits with code 2 cancels the launch.
4. **Start** (`gu_launcher`), and open a play session in the database.
5. **Follow** (`watch.rs`). An emulator is followed with its child processes; a store game, by the programs running from its install folder, because Steam or Epic only hands over.
6. **End.** Play time is saved, `game-end` scripts run, the window comes back in front. When a launch fails after step 3, the `game-end` scripts run too, so that what `game-start` set up is undone.

During a game the interface sleeps: on Windows its renderer is suspended and the process runs in efficiency mode. What stays awake is the core, the game's thread and the exit combo.

## Writing in an emulator's settings

This is the most delicate part: these files belong to the player. Every change of a setting goes through `gu_emu::apply` (`crates/gu-emu/src/apply.rs`).

`gu-pads`, `gu-quality` and `gu-cheevos` do not write. They return **intents**: this file, this key, this value, for this reason. Then, for each file, `apply`:

1. does nothing while the emulator is running (it would overwrite the file when it closes);
2. opens the file with an editor for its format (INI, TOML, YAML, XML, JSON, RetroArch's `cfg`…) that changes only the lines concerned and keeps comments and order;
3. leaves alone a key that GameUnite wrote before and whose value is different now: **the player changed it, the player is right**;
4. records in `registre.json` the value found before the first write, and the one written;
5. copies the file to `<file>.gameunite-origine` before the first write, then writes to a temporary file and swaps it in.

A file that exists but cannot be read is an error, never an empty file. `gameunite --release` puts back every value found before GameUnite, except those changed by hand since.

### What is set today

| Emulator | Controllers | Picture | RetroAchievements |
| --- | :---: | :---: | :---: |
| RetroArch, PCSX2, DuckStation, Dolphin | ✓ | ✓ | ✓ |
| Azahar, Cemu, RPCS3, xemu, Eden, melonDS, mGBA | ✓ | ✓ | |
| PPSSPP | | ✓ | ✓ |
| Xenia Canary, Flycast, Vita3K, ScummVM | | ✓ | |
| Ryujinx | ✓ | | |
| ares, MAME, shadPS4, Stella, SameBoy, openMSX | | | |

The emulators of the last line start with their own settings. On Android, only emulators whose files can be reached are set up; for the others, GameUnite says what to set by hand.

## Installing an emulator

GameUnite hosts nothing: a file comes from its author, when the player asks. The catalogue is `catalog/emulators.json`, built into the application and generated from `catalog/sources.toml`. Each entry has, for each system, a version, an address, a size and a SHA-256.

| Policy | What happens |
|---|---|
| `direct` | Downloaded, checked against its SHA-256, unpacked and set up |
| `guided` | The license or the author does not allow it: the player downloads the file from the official page, GameUnite recognises it and does the rest |
| `configure-only` | Never installed. One that is already there can be set up |

On Linux an emulator can come from Flathub, and on Android from the Play Store, F-Droid or an APK opened with the system's installer. What GameUnite installed is listed in `installs.json`, next to the emulators. An update replaces the program and keeps saves and settings.

System files (BIOS) are never downloaded: `gu_install::bios` checks by MD5 those the player has, and copies them where they are expected.

## Names GameUnite relies on

An emulator can rename a setting at any version, and GameUnite would then write a line that nobody reads. So every name it uses is a **contract**:

- `catalog/contracts.json` lists them by application: files, settings, options, Android screens. A test generates it from the code (`UPDATE_CONTRACTS=1 cargo test -p gu-app --test contracts`), so it cannot be forgotten.
- Every Monday, `.github/workflows/apps.yml` downloads the newest builds of 18 apps and looks for those names inside. One that is gone opens an issue.
- `npm run contracts` does the same by hand, `npm run contracts -- --offline` checks the file alone.

A name found proves that it still exists, not that it still means the same. The full list, and what is lost when one breaks: [outside apps](reference/apps.md).

## Remote play

A PC shares its games, another device plays them. GameUnite carries the library and the orders; Sunshine or Apollo on the PC and Moonlight or Artemis on the device carry the picture.

`gu-link` is the protocol:

- **Discovery**: mDNS, service `_gameunite._tcp`.
- **Transport**: HTTPS with a certificate the PC makes for itself; the device remembers its fingerprint when pairing and refuses any other.
- **Pairing**: a six-digit code shown on the PC, valid for two minutes and five tries, with a limit on wrong codes per hour. The code is typed on the device and never sent: SPAKE2 (`proof.rs`) lets each side prove to the other that it has the same code and sees the same certificate, so a computer in between, which has a certificate of its own, gets nothing. The device receives a token; the PC keeps only its SHA-256.
- **Routes** (`server.rs`): `/v1/info`, `/v1/pair/*`, `/v1/library`, `/v1/image/…`, `/v1/play`, `/v1/quit`, `/v1/status`, `/v1/downloads`, `/v1/install`, `/v1/moonlight/pin`.

`gu_remote::play` runs a session: reach the PC, wake it if needed (Wake-on-LAN), ask for the game, open the stream, wait for the end. The streaming server starts `gameunite --stream-session` on the PC, which talks to the running GameUnite through a local address protected by a secret (`local.rs`).

## Controllers and focus

`gu-input` reads controllers in its own thread and sends navigation commands (`nav`), with key repeat. The keyboard and, on Android, the plugin give the same commands, so a view does not know what is in the player's hands.

In the interface, `ui/src/lib/focus/` moves the focus: `spatial.ts` picks the nearest element in a direction, `engine.ts` remembers where the player was in each row and each view. A view only marks what can take the focus.

`gu-pads` is something else: it says which controller is which player **for the emulators**, as SDL names them, and writes it with the intents above.

## Platforms

Code that depends on the system is in the `platform` module of its crate, or behind `cfg`. What a device can do is described once, in `gu_app::capabilities`; the interface hides what is not possible instead of testing the system's name.

| | Windows | macOS | Linux | Android |
|---|---|---|---|---|
| Web view | WebView2 | WKWebView | WebKitGTK | System WebView |
| A game is | a job object | a process group | a process group | an intent |
| Closing it with the combo | yes | yes | yes | not allowed by the system |
| Secrets | Credential Manager | Keychain | Secret Service | Keystore |

## Tests

| Level | Where | What it proves |
|---|---|---|
| Unit and integration (about 1,400) | in each crate, `cargo test --workspace` | The logic, on real sample files and with a fake network |
| Interface (about 280) | next to the code in `ui/src/lib/`, Vitest | Focus, formats, translations complete |
| End to end | `e2e/tests/`, Playwright | The real application, with fake emulators that play, crash or are missing |
| Gallery | `e2e/gallery/` | A picture of every screen, compared with the last ones |
| Contracts | `scripts/contracts/` | The names in other people's applications |
| Reference | `scripts/reference/` | Every promise names a test or a manual check that exists |
| Speed | `e2e/perf/` | Start-up and browsing with 3,000 games: [performance](performance.md) |

On Windows, the end-to-end tests drive the real web view. On macOS and Linux it cannot be driven, so the core serves its interface to a test browser (`src-tauri/src/e2e_bridge.rs`, built only for tests). Commands: [building](building.md#testing).

## How to…

**…set up one more emulator.** Its files are described in `crates/gu-emu/src/known.rs`. Add a preset in `crates/gu-quality/src/presets/` (`xemu.rs` is the shortest) or an adapter in `crates/gu-pads/src/adapters/`, and register it in the `mod.rs` next to it. Regenerate the contracts, then check that the names are really in the emulator with `npm run contracts`.

**…make an emulator installable.** Add it to `catalog/sources.toml` with its license, and run the `catalog-refresh` binary of `gu-install`, which finds the release and writes its SHA-256.

**…add a console.** `catalog/systems.json`: name, extensions, launch commands for each system.

**…add a command.** A function in the file of its subject in `src-tauri/src/commands/`, registered in `lib.rs`; its logic in a crate; its call in `ui/src/lib/api.ts`. Then `cargo test`, to write the types.

**…add a screen.** A view in `ui/src/views/`, its texts in every file of `ui/src/lib/i18n/`, its entry in `e2e/gallery/screens.ts` and its promise in a sheet of `docs/reference/features/`. Screens are discussed as a mockup before the code: open an issue first.

**…change the database.** A new numbered file in `crates/gu-library/migrations/`, its line in the list of `crates/gu-library/src/lib.rs`, and a test that opens a database of the previous version.
