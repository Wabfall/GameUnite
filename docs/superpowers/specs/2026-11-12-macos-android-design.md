# GameUnite on macOS, Linux / Steam Deck and Android

Date: 12 November 2026. Status: plan, decisions of section 10 taken (12 November 2026). Comes after the unified emulation work (E0 to E4) and builds on the standalone plan ([`2026-11-12-standalone-design.md`](2026-11-12-standalone-design.md), milestones S0 to S5), whose built-in system definitions and first-run setup are what make a clean install possible on a new platform.

## 1. Summary

GameUnite is built on Tauri 2, whose core (Rust) and UI (web) already run on macOS and Android; the v1 design kept everything Windows-specific behind `platform` modules (design §4.4). This plan turns that portability into three real targets:

- **macOS** (Apple Silicon first): the same experience as on Windows, from a clean install: the first-run setup finds or installs emulators, finds ROMs, connects stores, and the couch interface works with a controller and over Moonlight.
- **Linux and Steam Deck**: the same desktop experience on Linux, and on the Steam Deck a launcher that lives in Gaming Mode, with emulators installed the way the Deck expects (Flatpak, AppImage).
- **Android** (handhelds like Retroid / AYN / Anbernic, phones, Android TV boxes): GameUnite as a launcher (optionally the device's home screen) that starts Android emulators through intents and PC games through Moonlight.

Guiding rule: **do what ES-DE does** on each platform (where emulators live, where ROMs live, how they are found and launched), since ES-DE's choices are the de facto standard and its definitions are MIT licensed.

First real test: a **clean install on Wabfall's Mac**, in a new macOS user account (a clean state without touching the existing setup of the main account).

## 2. Goals and non-goals

Goals:
- one code base, one UI; platform differences live in `platform` modules and in per-platform data (system commands, emulator catalog);
- macOS, Linux and Steam Deck: clean install → playing in under 10 minutes with a controller only, like the Windows target of the standalone plan;
- Android: browse and launch the library on a handheld or a TV box with the device's controls; launch PC games on a streaming host;
- Windows keeps working exactly as before at every step (CI on all three).

Non-goals:
- iOS / iPadOS / tvOS: apps cannot launch other apps' content, and JIT-based emulators are mostly not allowed there;
- app stores at first: Mac App Store, Flathub and Google Play come after GitHub releases (section 10).

## 3. Where we start

| Area | Today | macOS | Android |
|---|---|---|---|
| Shell, UI | Tauri 2 + WebView2 | WKWebView, works as is (CSS and video codecs to check) | Android System WebView via Tauri mobile; different entry point (`lib` crate, `mobile_entry_point`) |
| Launching (`gu-launcher`) | job objects, `WM_CLOSE`, Windows `platform`; an `other` stub exists | processes + `.app` bundles, `SIGTERM` / `NSRunningApplication.terminate`, process tree with `libproc` | **intents** instead of processes (section 7.2) |
| PC games (`gu-pcgames`) | registry, Steam/Epic/Ubisoft paths; `other` stub | Steam (`~/Library/Application Support/Steam`), Epic (Heroic/Legendary or Epic's macOS launcher), GOG; no Ubisoft | none locally; PC games through Moonlight (section 7.4) |
| Controllers (`gu-input`) | `gilrs` with `xinput` | `gilrs` macOS backend (IOKit); background reading to verify | Android `InputDevice` events forwarded by a Kotlin plugin |
| Foreground, sleep (`src-tauri`) | Win32 | `NSApplication.activate`, App Nap control | activity lifecycle (`onPause` / `onResume`) |
| Credentials | `keyring` with `windows-native` | `keyring` macOS Keychain | Android Keystore (plugin) |
| Start-up | registry `Run` | Login Item (`SMAppService`) | "set as home app" option |
| Packaging | NSIS | `.app` in a DMG, signing and notarization (section 5.5) | signed APK / AAB |
| CI | `windows-latest` | `macos-14` (Apple Silicon) | `ubuntu-latest` + Android NDK |

Linux and the Steam Deck are close to macOS for most rows (processes, `gilrs`, `keyring`); their differences are in section 6.

## 4. Shared groundwork (P0)

Before any platform-specific feature:

1. **Builds everywhere**: CI jobs that build and run the Rust and UI tests on macOS, on Linux (`ubuntu-latest`) and for Android (`cargo check --target aarch64-linux-android`), with Windows-only dependencies (`windows`, `webview2-com`, `gilrs/xinput`, `keyring/windows-native`) moved under `cfg` targets and each crate compiling with its `other` stub.
2. **Paths**: `gu-core` configuration paths per platform (`%APPDATA%` / `~/Library/Application Support/GameUnite` / `$XDG_CONFIG_HOME/gameunite` and `$XDG_DATA_HOME/gameunite` / the app's files dir on Android), portable mode kept on desktop. Default ROM root as in ES-DE: `~/ROMs` on macOS and Linux.
3. **Per-platform data**: the built-in `systems.json` (standalone S0) gets commands and emulator search locations per platform (`windows`, `macos`, `linux`, `android`), taken from ES-DE's `resources/systems/<platform>` definitions (MIT, attribution in `THIRD-PARTY.md`), and the emulator catalog (E1) gets per-platform entries.
4. **Platform capabilities** exposed to the UI (`can_kill_game`, `has_exit_combo`, `can_install_emulators`, `stores`…), so that screens hide what a platform cannot do instead of failing.
5. **UI checks**: WKWebView and Android WebView differences (video codecs: H.264 everywhere, HEVC/VP9 per platform; `backdrop-filter` performance; fonts), touch input already handled by the focus engine.

Done when: CI builds and tests pass on Windows, macOS, Linux and Android, and nothing changes on Windows.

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
- Location, as ES-DE expects it: `/Applications/<Emulator>.app` (ES-DE's macOS rules look there, e.g. `/Applications/RetroArch.app/Contents/MacOS/RetroArch`, cores in `~/Library/Application Support/RetroArch/cores`). An administrator account can write there without a password prompt; for a standard account, GameUnite falls back to `~/Applications/<Emulator>.app` and adds that location to its own search rules.
- **Gatekeeper**: apps downloaded by GameUnite get the quarantine attribute like any download. Notarized apps open normally. For apps that are not notarized, GameUnite does **not** remove the quarantine on its own: it explains and opens System Settings › Privacy & Security, where the user allows the app once. This keeps macOS's protection intact.
- Config files (E0 adapters): macOS paths (`~/Library/Application Support/<emulator>`, `~/Library/Preferences/…`), with the same writing engine and registry.
- E3 quality: GPU through Metal / IOKit (Apple Silicon family, unified memory), screen through `NSScreen`; levels and internal resolutions computed the same way.
- E4 achievements: same flow (rcheevos builds on macOS).

### 5.5 Packaging and distribution (M3)

- A universal `.app` (Apple Silicon + Intel) in a DMG, built by CI on `macos-14`.
- **No Apple Developer account for now** (section 10): the app is ad-hoc signed by CI, not notarized. On first launch macOS refuses to open it until the user allows it once in System Settings › Privacy & Security; the README and the DMG background explain it. Notarization can be added later without changing anything else.
- Distribution: GitHub Releases first; Homebrew cask later.

### 5.6 First-run setup on macOS (M3)

The standalone setup (S3), with macOS answers: ROM folders on the Mac, on external disks (`/Volumes`) and on mounted shares (the NAS through SMB), emulators found in `/Applications`, `~/Applications`, Homebrew (`/opt/homebrew/Caskroom`) and OpenEmu's folder (import of its library as a bonus importer), stores, controllers, Login Item.

**Test from zero on Wabfall's Mac**: a new macOS user account, nothing installed for that user, the DMG from CI, a controller, the ROM share of the NAS mounted through SMB. Checklist in `docs/manual-tests/macos-from-zero.md`: time to first game, every setup step, Moonlight streaming from the Mac to another device, exit combo, return to GameUnite, achievements, sleep and wake.

## 6. Linux and Steam Deck

### 6.1 Desktop Linux (L1)

- **Shell**: Tauri uses WebKitGTK on Linux. Its video decoding and `backdrop-filter` performance are weaker than WebView2's: to measure early (P0) on the Steam Deck, with fallbacks in the theme (no blur, lighter backdrops) if needed.
- **Launching**: processes and process groups (`/proc`), `SIGTERM` then `SIGKILL`; Flatpak apps through `flatpak run <id>` (or their `exports/bin` launcher, as ES-DE does), AppImages directly.
- **Emulator search**, as ES-DE: `PATH` (`retroarch`, `pcsx2-qt`…), Flatpak ids (`org.libretro.RetroArch`, `net.pcsx2.PCSX2`…) in `/var/lib/flatpak/exports/bin` and `~/.local/share/flatpak/exports/bin`, AppImages in `~/Applications`, `~/AppImages`, `~/.local/bin`, `~/bin`; RetroArch cores in `~/.config/retroarch/cores` or the Flatpak's `~/.var/app/org.libretro.RetroArch/config/retroarch/cores`.
- **Controllers**: `gilrs` Linux backend (evdev, needs read access to `/dev/input/event*`, normal on desktops with `uaccess`, and on SteamOS); `libSDL3.so` for E2.
- **Credentials**: `keyring` through the Secret Service (GNOME Keyring, KWallet); if none is unlocked (common in kiosk-like sessions), GameUnite asks before falling back to an encrypted file in its config folder.
- **Stores**: Steam (native and Proton games, `~/.local/share/Steam` or the Flatpak's folder), Heroic for Epic and GOG (its JSON install records), Lutris as an option; launch through `steam://` and `heroic://`.
- **Start-up**: XDG autostart entry (`~/.config/autostart/gameunite.desktop`).

### 6.2 Emulators on Linux (L2)

- Install the way ES-DE expects to find them: **Flatpak from Flathub** first (`flatpak install --user`, no root, updates handled by Flatpak), **AppImage** in `~/Applications` when an emulator has no Flatpak or when the AppImage is the author's recommended build. The E1 policies (direct, guided, configure only) and the per-emulator checks stay the same.
- Config files: native paths (`~/.config/<emulator>`) or Flatpak paths (`~/.var/app/<id>/config/…`), chosen by E0's layout detection.
- E3: GPU through Vulkan/DRM information; the Steam Deck is a known device with its own preset (800p screen, docked output read from the display).

### 6.3 Steam Deck (L3)

- **Gaming Mode first**: GameUnite is added to Steam as a non-Steam game (with confirmation, Steam closed, artwork included), so it starts from the Deck's library and can be set as the thing to launch. Desktop Mode works like any Linux desktop.
- **Input in Gaming Mode** goes through Steam Input: GameUnite sees a virtual Xbox pad; a GameUnite controller layout (Steam Input template) is provided so that the touchpads and back buttons do sensible things.
- **Focus**: gamescope shows the newest window; when an emulator exits, GameUnite is in front again by itself. The exit combo stays useful (Steam's own quit is per game, not per emulator).
- **SteamOS is immutable**: nothing is installed system-wide; everything goes to the user's home (Flatpak `--user`, AppImages, GameUnite itself).
- **Storage**: ROMs on the SD card are common (`/run/media/<user>/<card>/ROMs`); the setup looks there. EmuDeck's layout (`Emulation/roms/<system>`) is recognised and can be imported.

### 6.4 Packaging and distribution (L3)

- **AppImage on GitHub Releases** first, built by CI (Tauri bundles AppImage, `.deb` and `.rpm`; only the AppImage is published at first). The AppImage updates itself through GameUnite's updater, like on Windows.
- Later: Flathub, AUR.

## 7. Android

### 7.1 App shell (A0)

- Tauri 2 Android build (`src-tauri` split into a library crate with a mobile entry point); landscape, full screen, immersive mode.
- **Input**: a Kotlin plugin listens to `KeyEvent` / `MotionEvent` from `InputDevice`s (gamepads, D-pads of TV remotes) and emits the same `nav` events as `gu-input` on desktop; Back button = B. Glyphs from the device name and vendor id.
- Optional **home app** mode (`CATEGORY_HOME`): pressing Home on a handheld or TV box brings GameUnite back, like ES-DE or Daijisho on Android.
- Credentials in the Android Keystore through the plugin.

### 7.2 Launching (A1)

- Android emulators are started with **intents** (component, action, data URI, extras), not command lines. ES-DE's Android system definitions document these intents for most emulators and serve as the reference for the `android` commands of `systems.json` (same MIT attribution as for the other platforms).
- ROMs are passed as `content://` URIs with read permission granted to the emulator (`FLAG_GRANT_READ_URI_PERMISSION`), or as file paths for emulators that only accept paths.
- No process monitoring and no exit combo: Android does not let an app watch or close another one. A game "ends" when GameUnite comes back to the front (`onResume`); play time is that interval, or the more accurate `UsageStatsManager` figure if the user grants usage access (asked during setup, optional).

### 7.3 Library and storage (A1)

- ROM folders on internal storage and SD cards, through the **Storage Access Framework** (section 10): the user picks folders once and GameUnite keeps the permission. Chosen so that a Play Store release stays possible later, even though it is not planned. "All files access" (`MANAGE_EXTERNAL_STORAGE`, what ES-DE uses) is not requested; emulators that only accept file paths get a path when the document provider exposes one, otherwise they are marked "needs a file path" in the setup.
- Scanner, recognition, media and scraper: the shared Rust code from standalone S1, through SAF or file paths.

### 7.4 PC games through streaming (A1)

**A1.4 spike (13 November 2026): reuse R2's GameUnite link, then Moonlight's shortcut intent.**

*What was checked.* The plan recommended a new LAN endpoint (off by default, 6-digit pairing code,
`--list --json`, "next session: launch <key>"). R2 already ships exactly that protocol as
`gu_link`: HTTPS with a pinned certificate, pairing by code, a token per device, the host's shared
library and images, `play(key)`, `status`, Wake-on-LAN, and the host's `GameUnite` app in
Apollo/Sunshine running `gameunite --stream-session` (`crates/gu-link`, `crates/gu-app/src/remote_play.rs`,
`src-tauri/src/remote.rs`, `src-tauri/src/session.rs`). A new endpoint would duplicate it, so it is
not built.

The two alternatives were checked and rejected: Moonlight's app list needs NVIDIA GameStream
pairing and client certificates that GameUnite does not own; Sunshine/Apollo's web API needs the
administrator password. Both are larger and less safe than the existing link.

*Moonlight Android contract* (sources, `master` on 13 November 2026):

- `app/src/main/AndroidManifest.xml`: `com.limelight.ShortcutTrampoline` is exported (`noHistory`).
- `app/src/main/java/com/limelight/ShortcutTrampoline.java`: reads `UUID`/`Name` (host) and
  `AppId`/`AppName`/`HDR` (application); an explicit PC UUID is preferred over its stored name.
- `app/src/main/java/com/limelight/AppView.java`: `NAME_EXTRA = "Name"`, `UUID_EXTRA = "UUID"`.
- `app/src/main/java/com/limelight/Game.java`: `EXTRA_APP_ID = "AppId"`,
  `EXTRA_APP_NAME = "AppName"`, `EXTRA_APP_HDR = "HDR"`.
- `app/src/main/java/com/limelight/utils/ServerHelper.java` (`createAppShortcutIntent`) is the
  reference payload; Moonlight uses it for its own pinned shortcuts.
- `LizardByte/Sunshine`, `src/nvhttp.cpp` (`serverinfo`): plain HTTP `/serverinfo` (default port
  47989) returns `root.uniqueid` (the persistent host UUID also stored in `state.json`) and
  `root.hostname`, before any pairing. `src/process.cpp` computes application ids as a CRC32 of
  name, image and index, so GameUnite does not reproduce them.

*Decision.* Android uses R2's link unchanged: the paired host's library already brings PC games
into the library, "Play on <host>" sends the play request, then GameUnite starts
`com.limelight/.ShortcutTrampoline` with `UUID` and `Name` read from the host's plain-HTTP
`/serverinfo`, and `AppName` from the host's `Info.moonlight_app` (`GameUnite`). No host UUID is
hard-coded and no Moonlight private data is read. Moonlight resolves the application name from its
own app-list cache, so it must be paired with the PC and the PC opened once in Moonlight; this is
stated in the manual test. The stream ends when GameUnite resumes (`app-resumed`, A1.2's
`IntentSignal`), exactly like an emulator intent. Android cannot close another app, so cancelling
from the connecting card does not stop Moonlight on the device (the host keeps streaming until the
user leaves it).

### 7.5 Emulators and setup (A2)

- **Installation**: an Android app cannot install another one silently. GameUnite proposes, per emulator: the Play Store page, F-Droid, or the official APK (downloaded from the author's source with its SHA-256 from the catalog, then handed to the system installer, which asks the user; needs the "install unknown apps" permission for GameUnite, asked once).
- **Configuration** (E2/E3/E4 on Android): since Android 11, apps cannot write into other apps' private folders. Only emulators that keep their configuration in shared storage can be configured (RetroArch can; others to check one by one). For the rest, GameUnite shows what to set by hand. Expect much less automation than on desktop, and say so in the UI.
- BIOS: checked and imported into the folder each emulator reads, when that folder is in shared storage; never downloaded.
- First-run setup: the standalone steps that make sense on Android (welcome, ROM folders, emulators, streaming host, scraper and achievements accounts, home app).

### 7.6 Distribution (A3)

Signed APK on **GitHub Releases, installable directly or through Obtainium**, first (section 10). Later: F-Droid if the build can meet its rules (reproducible builds, no non-free dependencies), then possibly the Play Store.

## 8. Milestones

| | Scope | Depends on | Done when |
|---|---|---|---|
| **P0** | Builds and tests on macOS and Android in CI, paths, per-platform data, platform capabilities | can start any time | CI green on three platforms, Windows unchanged |
| **M1** | macOS: launching, monitoring, exit, foreground, controllers, PC stores, Keychain, Login Item | P0, S0 | an existing macOS emulation setup (ES-DE files or built-in systems) launches every system and comes back to GameUnite |
| **M2** | macOS emulators: catalog, DMG/zip installs, Gatekeeper flow, E2/E3/E4 adapters | M1, E1 to E4 | emulators installed and configured by GameUnite on a Mac where none were present |
| **M3** | macOS packaging (universal DMG, signing decision), first-run setup on macOS | M2, S3 | **clean install on Wabfall's Mac, new user account, controller only, playing in under 10 minutes** |
| **L1** | Linux: launching, Flatpak/AppImage handling, controllers, stores (Steam, Heroic), Secret Service, autostart | P0, S0 | an existing Linux emulation setup (Flatpaks, AppImages) launches every system and comes back to GameUnite |
| **L2** | Linux emulators: Flatpak and AppImage installs, E2/E3/E4 adapters with Flatpak paths | L1, E1 to E4 | emulators installed and configured by GameUnite on a Linux machine where none were present |
| **L3** | Steam Deck: Gaming Mode integration, Steam Input template, SD card, AppImage release, first-run setup on Linux | L2, S3 | **clean Steam Deck (or a fresh SteamOS user), controls only, playing in under 10 minutes, from Gaming Mode** |
| **A0** | Android shell, input plugin, home app mode, Keystore | P0 | GameUnite opens on a handheld, browses a library, controller and touch work |
| **A1** | Android launching through intents, storage, scanner, play time, Moonlight for PC games | A0, S0, S1 | one game per installed emulator launches; PC games start a stream |
| **A2** | Android emulator installs (store / F-Droid / APK), configuration where possible, setup | A1, E1 | a fresh handheld is set up from GameUnite alone, except steps Android requires the user to confirm |
| **A3** | Android distribution | A2 | signed APK released, Obtainium works |

Order (section 10): P0 early (it only protects the future), then macOS (M1 to M3) right after the standalone milestones it needs, then Linux and Steam Deck (L1 to L3), then Android (A0 to A3). Each milestone gets its own implementation plan and a manual test checklist.

## 9. Tests

- CI: Rust and UI unit tests on Windows, macOS, Linux and Android targets; e2e on Windows (as today) and macOS (Playwright drives WKWebView less easily than WebView2: to evaluate, otherwise driving the core through the CLI and the UI through a WebDriver for Safari).
- Platform modules tested with fakes (process list, intent sender, storage), like `FakeHttp` today.
- Manual: macOS from zero (section 5.6); a clean Steam Deck in Gaming Mode and a desktop Linux (Flatpak-based distribution); Android on a handheld (Retroid/AYN class), a phone and an Android TV box; streaming from the PC to Android through the PC-games-via-Moonlight flow.

## 10. Decisions (12 November 2026)

1. **No Apple Developer account for now**: ad-hoc signed, not notarized; users allow the app once in Privacy & Security (section 5.5).
2. **Do what ES-DE does** on every platform: emulators in `/Applications` on macOS (fallback `~/Applications`), Flatpak or AppImage in `~/Applications` on Linux, ROMs in `~/ROMs` on macOS and Linux, ES-DE's search rules as the reference.
3. **Android storage**: Storage Access Framework, to keep a Play Store release possible later; the Play Store itself is not planned yet.
4. **Distribution**: GitHub Releases first on every platform (Obtainium for Android); Homebrew, Flathub, AUR, F-Droid and the Play Store later.
5. **Linux and Steam Deck** are in this plan, after macOS and before Android, with the same decisions.
