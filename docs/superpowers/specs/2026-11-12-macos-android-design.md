# GameUnite on macOS and Android

Date: 12 November 2026. Status: plan, to be reviewed before any implementation plan. Comes after the unified emulation work (E0 to E4) and builds on the standalone plan ([`2026-11-12-standalone-design.md`](2026-11-12-standalone-design.md), milestones S0 to S5), whose built-in system definitions and first-run setup are what make a clean install possible on a new platform.

## 1. Summary

GameUnite is built on Tauri 2, whose core (Rust) and UI (web) already run on macOS and Android; the v1 design kept everything Windows-specific behind `platform` modules (design §4.4). This plan turns that portability into two real targets:

- **macOS** (Apple Silicon first): the same experience as on Windows, from a clean install: the first-run setup finds or installs emulators, finds ROMs, connects stores, and the couch interface works with a controller and over Moonlight.
- **Android** (handhelds like Retroid / AYN / Anbernic, phones, Android TV boxes): GameUnite as a launcher (optionally the device's home screen) that starts Android emulators through intents and PC games through Moonlight.

First real test: a **clean install on Wabfall's Mac**, in a new macOS user account (a clean state without touching the existing setup of the main account).

## 2. Goals and non-goals

Goals:
- one code base, one UI; platform differences live in `platform` modules and in per-platform data (system commands, emulator catalog);
- macOS: clean install → playing in under 10 minutes with a controller only, like the Windows target of the standalone plan;
- Android: browse and launch the library on a handheld or a TV box with the device's controls; launch PC games on a streaming host;
- Windows keeps working exactly as before at every step (CI on all three).

Non-goals:
- iOS / iPadOS / tvOS: apps cannot launch other apps' content, and JIT-based emulators are mostly not allowed there;
- Linux / Steam Deck: close to macOS in effort and very welcome later, but not in this plan (the work below keeps it in reach: no macOS-only shortcuts in shared code);
- the Google Play Store at first (its "all files access" policy, section 6.3).

## 3. Where we start

| Area | Today | macOS | Android |
|---|---|---|---|
| Shell, UI | Tauri 2 + WebView2 | WKWebView, works as is (CSS and video codecs to check) | Android System WebView via Tauri mobile; different entry point (`lib` crate, `mobile_entry_point`) |
| Launching (`gu-launcher`) | job objects, `WM_CLOSE`, Windows `platform`; an `other` stub exists | processes + `.app` bundles, `SIGTERM` / `NSRunningApplication.terminate`, process tree with `libproc` | **intents** instead of processes (section 6.2) |
| PC games (`gu-pcgames`) | registry, Steam/Epic/Ubisoft paths; `other` stub | Steam (`~/Library/Application Support/Steam`), Epic (Heroic/Legendary or Epic's macOS launcher), GOG; no Ubisoft | none locally; PC games through Moonlight (section 6.4) |
| Controllers (`gu-input`) | `gilrs` with `xinput` | `gilrs` macOS backend (IOKit); background reading to verify | Android `InputDevice` events forwarded by a Kotlin plugin |
| Foreground, sleep (`src-tauri`) | Win32 | `NSApplication.activate`, App Nap control | activity lifecycle (`onPause` / `onResume`) |
| Credentials | `keyring` with `windows-native` | `keyring` macOS Keychain | Android Keystore (plugin) |
| Start-up | registry `Run` | Login Item (`SMAppService`) | "set as home app" option |
| Packaging | NSIS | `.app` in a DMG, signing and notarization (section 5.5) | signed APK / AAB |
| CI | `windows-latest` | `macos-14` (Apple Silicon) | `ubuntu-latest` + Android NDK |

## 4. Shared groundwork (P0)

Before any platform-specific feature:

1. **Builds everywhere**: CI jobs that build and run the Rust and UI tests on macOS and for Android (`cargo check --target aarch64-linux-android`), with Windows-only dependencies (`windows`, `webview2-com`, `gilrs/xinput`, `keyring/windows-native`) moved under `cfg` targets and each crate compiling with its `other` stub.
2. **Paths**: `gu-core` configuration paths per platform (`%APPDATA%` / `~/Library/Application Support/GameUnite` / the app's files dir on Android), portable mode kept on Windows and macOS.
3. **Per-platform data**: the built-in `systems.json` (standalone S0) gets commands per platform (`windows`, `macos`, `android`), and the emulator catalog (E1) gets per-platform entries; ES-DE ships `resources/systems/macos` and `android` definitions that serve as a reference, as they do for Windows.
4. **Platform capabilities** exposed to the UI (`can_kill_game`, `has_exit_combo`, `can_install_emulators`, `stores`…), so that screens hide what a platform cannot do instead of failing.
5. **UI checks**: WKWebView and Android WebView differences (video codecs: H.264 everywhere, HEVC/VP9 per platform; `backdrop-filter` performance; fonts), touch input already handled by the focus engine.

Done when: CI builds and tests pass on Windows, macOS and Android, and nothing changes on Windows.

## 5. macOS

### 5.1 Library and launching (M1)

- System commands for macOS from the built-in catalog; `.app` bundles launched by their inner executable (`Foo.app/Contents/MacOS/Foo`) with arguments, so the process can be followed, or with `open -W -a` when an app needs Launch Services.
- Monitoring: the launched process and its children (`libproc`), polling like on Windows; store games: the process under the game's install folder.
- Exit: `NSRunningApplication.terminate` (the app's own quit, so it saves), then `SIGKILL` after the configured delay; RetroArch stays a "handles exit itself" emulator.
- Back to the front at the end of a game: `NSApplication.activate(ignoringOtherApps:)`; the window covers the screen (full-screen space or borderless window, to test with game streaming).
- App Nap: disabled while a game runs (the exit combo must keep being read), sleep mode of the UI kept as on Windows.

### 5.2 Controllers (M1)

- `gilrs` on macOS reads gamepads through IOKit HID; to verify: reading while another app is in front (needed for the exit combo), and whether macOS asks for the "Input Monitoring" permission. Fallback: Apple's GameController framework through a small Swift/Objective-C bridge, which handles Xbox, PlayStation and Switch Pro controllers natively but only delivers input to the front app unless configured otherwise.
- E2 (pads in emulators): `SDL3.dylib` bundled in the app instead of `SDL3.dll`; GUIDs differ per platform, so the adapters' tables get macOS columns.

### 5.3 PC games (M1)

Steam for macOS (`libraryfolders.vdf`, `appmanifest_*.acf`, same format), Epic through Heroic/Legendary's install records or Epic's macOS launcher manifests, GOG Galaxy for macOS; launch through each store's URL scheme. Store accounts (standalone S4) work the same, since they run in the browser.

### 5.4 Emulators (M2)

The E1 catalog gains macOS entries. Candidates (to check one by one, as on Windows: license, official source, author's wishes): RetroArch, Dolphin, PCSX2, PPSSPP, melonDS, Azahar, Cemu, RPCS3, xemu, Flycast, MAME (through a maintained macOS build), DuckStation (guided install, same reason as on Windows), Switch emulators (configure only, same reason as on Windows).

- Formats: `.dmg` (attached with `hdiutil attach -nobrowse -readonly`, app copied, image detached), `.zip` / `.tar.xz` containing an `.app`.
- Location: `~/Applications/GameUnite/` (visible to the user, Launchpad and Spotlight find the apps) or GameUnite's Application Support folder; to decide in the implementation plan.
- **Gatekeeper**: apps downloaded by GameUnite get the quarantine attribute like any download. Notarized apps open normally. For apps that are not notarized, GameUnite does **not** remove the quarantine on its own: it explains and opens System Settings › Privacy & Security, where the user allows the app once. This keeps macOS's protection intact.
- Config files (E0 adapters): macOS paths (`~/Library/Application Support/<emulator>`, `~/Library/Preferences/…`), with the same writing engine and registry.
- E3 quality: GPU through Metal / IOKit (Apple Silicon family, unified memory), screen through `NSScreen`; levels and internal resolutions computed the same way.
- E4 achievements: same flow (rcheevos builds on macOS).

### 5.5 Packaging and distribution (M3)

- A universal `.app` (Apple Silicon + Intel) in a DMG, built by CI on `macos-14`.
- **Signing and notarization** need an Apple Developer account (99 USD a year). Without it, the app works but macOS shows a warning on first launch (the user allows it once in Privacy & Security), and the auto-updater cannot be trusted as much. Decision for Wabfall (section 9); the first tests on his Mac can use an unsigned build.
- Homebrew cask as an extra channel once releases are public.

### 5.6 First-run setup on macOS (M3)

The standalone setup (S3), with macOS answers: ROM folders on the Mac, on external disks (`/Volumes`) and on mounted shares (the NAS through SMB), emulators found in `/Applications`, `~/Applications`, Homebrew (`/opt/homebrew/Caskroom`) and OpenEmu's folder (import of its library as a bonus importer), stores, controllers, Login Item.

**Test from zero on Wabfall's Mac**: a new macOS user account, nothing installed for that user, the DMG from CI, a controller, the ROM share of the NAS mounted through SMB. Checklist in `docs/manual-tests/macos-from-zero.md`: time to first game, every setup step, Moonlight streaming from the Mac to another device, exit combo, return to GameUnite, achievements, sleep and wake.

## 6. Android

### 6.1 App shell (A0)

- Tauri 2 Android build (`src-tauri` split into a library crate with a mobile entry point); landscape, full screen, immersive mode.
- **Input**: a Kotlin plugin listens to `KeyEvent` / `MotionEvent` from `InputDevice`s (gamepads, D-pads of TV remotes) and emits the same `nav` events as `gu-input` on desktop; Back button = B. Glyphs from the device name and vendor id.
- Optional **home app** mode (`CATEGORY_HOME`): pressing Home on a handheld or TV box brings GameUnite back, like ES-DE or Daijisho on Android.
- Credentials in the Android Keystore through the plugin.

### 6.2 Launching (A1)

- Android emulators are started with **intents** (component, action, data URI, extras), not command lines. ES-DE's Android system definitions document these intents for most emulators and serve as the reference for the `android` commands of `systems.json` (same MIT attribution as for the other platforms).
- ROMs are passed as `content://` URIs with read permission granted to the emulator (`FLAG_GRANT_READ_URI_PERMISSION`), or as file paths for emulators that only accept paths.
- No process monitoring and no exit combo: Android does not let an app watch or close another one. A game "ends" when GameUnite comes back to the front (`onResume`); play time is that interval, or the more accurate `UsageStatsManager` figure if the user grants usage access (asked during setup, optional).

### 6.3 Library and storage (A1)

- ROM folders on internal storage and SD cards. Two options, to choose in the implementation plan: the Storage Access Framework (the user picks folders once, GameUnite keeps the permission; works with the Play Store), or "all files access" (`MANAGE_EXTERNAL_STORAGE`), simpler for scanning and passing paths, used by ES-DE, but not accepted by the Play Store for most apps.
- Scanner, recognition, media and scraper: the shared Rust code from standalone S1, through SAF or file paths.

### 6.4 PC games through streaming (A1)

On Android, PC games come from the host: GameUnite asks the streaming host for its app list (Sunshine/Apollo expose their applications to Moonlight; the GameUnite instance on the PC can also expose `--list … --json` through a small local endpoint, to decide) and launches them with Moonlight's intent (host and app), so that "Play" on a PC game starts the stream directly. Optional, configured in the setup if a host is found on the network.

### 6.5 Emulators and setup (A2)

- **Installation**: an Android app cannot install another one silently. GameUnite proposes, per emulator: the Play Store page, F-Droid, or the official APK (downloaded from the author's source with its SHA-256 from the catalog, then handed to the system installer, which asks the user; needs the "install unknown apps" permission for GameUnite, asked once).
- **Configuration** (E2/E3/E4 on Android): since Android 11, apps cannot write into other apps' private folders. Only emulators that keep their configuration in shared storage can be configured (RetroArch can; others to check one by one). For the rest, GameUnite shows what to set by hand. Expect much less automation than on desktop, and say so in the UI.
- BIOS: checked and imported into the folder each emulator reads, when that folder is in shared storage; never downloaded.
- First-run setup: the standalone steps that make sense on Android (welcome, ROM folders, emulators, streaming host, scraper and achievements accounts, home app).

### 6.6 Distribution (A3)

Signed APK on GitHub Releases, installable directly or through Obtainium; F-Droid later if the build can meet its rules (reproducible builds, no non-free dependencies); Play Store only if the storage and launcher model fits its policies.

## 7. Milestones

| | Scope | Depends on | Done when |
|---|---|---|---|
| **P0** | Builds and tests on macOS and Android in CI, paths, per-platform data, platform capabilities | can start any time | CI green on three platforms, Windows unchanged |
| **M1** | macOS: launching, monitoring, exit, foreground, controllers, PC stores, Keychain, Login Item | P0, S0 | an existing macOS emulation setup (ES-DE files or built-in systems) launches every system and comes back to GameUnite |
| **M2** | macOS emulators: catalog, DMG/zip installs, Gatekeeper flow, E2/E3/E4 adapters | M1, E1 to E4 | emulators installed and configured by GameUnite on a Mac where none were present |
| **M3** | macOS packaging (universal DMG, signing decision), first-run setup on macOS | M2, S3 | **clean install on Wabfall's Mac, new user account, controller only, playing in under 10 minutes** |
| **A0** | Android shell, input plugin, home app mode, Keystore | P0 | GameUnite opens on a handheld, browses a library, controller and touch work |
| **A1** | Android launching through intents, storage, scanner, play time, Moonlight for PC games | A0, S0, S1 | one game per installed emulator launches; PC games start a stream |
| **A2** | Android emulator installs (store / F-Droid / APK), configuration where possible, setup | A1, E1 | a fresh handheld is set up from GameUnite alone, except steps Android requires the user to confirm |
| **A3** | Android distribution | A2 | signed APK released, Obtainium works |

Suggested order: P0 early (it only protects the future), then macOS (M1 to M3) right after the standalone milestones it needs, then Android (A0 to A3). Each milestone gets its own implementation plan and a manual test checklist.

## 8. Tests

- CI: Rust and UI unit tests on Windows, macOS and Android targets; e2e on Windows (as today) and macOS (Playwright drives WKWebView less easily than WebView2: to evaluate, otherwise driving the core through the CLI and the UI through a WebDriver for Safari).
- Platform modules tested with fakes (process list, intent sender, storage), like `FakeHttp` today.
- Manual: macOS from zero (section 5.6); Android on a handheld (Retroid/AYN class), a phone and an Android TV box; streaming from the PC to Android through the PC-games-via-Moonlight flow.

## 9. Open questions

1. **Apple Developer account** (99 USD a year) for signing and notarization, or unsigned builds with a one-time "allow" step? Recommendation: unsigned for the first tests and early releases; decide before a public macOS release.
2. Where GameUnite installs macOS emulators: `~/Applications/GameUnite/` (visible) or its Application Support folder (hidden)?
3. Android storage: Storage Access Framework (Play Store compatible) or all-files access (simpler, sideload only)?
4. Android distribution: GitHub/Obtainium only, F-Droid, or Play Store as a goal?
5. Linux / Steam Deck after macOS and Android, or before Android? (Much of the macOS work applies; the Steam Deck is a very natural target for a controller-first launcher.)
