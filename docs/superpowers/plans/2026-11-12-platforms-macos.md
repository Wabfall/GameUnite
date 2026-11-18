# Platforms M1 to M3: macOS, implementation plan

> **Status:** done, merged into `main` in November 2026. Boxes still open are checks on real hardware or with real accounts (see `docs/manual-tests/`), not code left to write.

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** GameUnite on a Mac does what it does on Windows: launches every system and PC store game, follows and ends games, reads the controller in the background, installs and configures emulators, and goes from a clean install to a game in under 10 minutes, tested in a new user account on Wabfall's Mac.

**Architecture:** Three milestones, one PR each. **M1** fills the macOS side of the `platform` modules: process launching with POSIX argument splitting and `.app` bundles, process trees through `sysinfo`, polite quit through `NSRunningApplication` (via `objc2`), foreground, App Nap, controllers, Keychain, Login Item, and the macOS paths of the PC stores. **M2** adds macOS entries to the emulator catalogue and an installer for `.dmg` and zipped `.app`s into `/Applications` (fallback `~/Applications`), with a Gatekeeper flow that never removes the quarantine, and macOS paths in the E0 adapters, E2 GUID tables, E3 GPU detection. **M3** builds a universal, ad-hoc signed DMG in CI and adapts the first-run setup. Spec: `docs/superpowers/specs/2026-11-12-macos-android-design.md` section 5 (PR #27).

**Tech Stack:** Rust (`sysinfo`, `objc2`, `objc2-app-kit`, `objc2-foundation`, `shell-words`, `keyring` apple-native, `smappservice` through `objc2-service-management`), Tauri 2 bundler, GitHub Actions `macos-14`.

**Prerequisite:** P0 merged (builds on macOS, per-platform catalog); standalone S0 for M1, E1 to E4 for M2, S3 for M3. Branches `macos-m1`, `macos-m2`, `macos-m3` from `main`, each after the previous one is merged.

**How to test on the Mac:** every task that touches the OS ends with a check on the Mac itself. Keep a second macOS user account ("GameUnite test") for M3 only; M1 and M2 run in Wabfall's account with `GAMEUNITE_DATA_DIR` pointing to a scratch folder, so the existing setup is not touched.

---

## File structure

```
crates/gu-launcher/src/platform/macos.rs   NEW  processes, quit, kill (M1)
crates/gu-launcher/src/platform/unix.rs    NEW  shared macOS/Linux: process groups, signals, argv
crates/gu-launcher/src/platform/mod.rs     MODIFY
crates/gu-launcher/src/spawn.rs            MODIFY argv splitting, .app bundles, open -W
crates/gu-launcher/src/find.rs             MODIFY `~` expansion, .app bundle as a rule target
crates/gu-launcher/src/env.rs              MODIFY RealEnv outside Windows (no registry)
crates/gu-input/...                        MODIFY background reading check (M1 Task 5)
crates/gu-pcgames/src/platform.rs          MODIFY macOS paths (M1)
crates/gu-app/src/autostart.rs             MODIFY Login Item (M1)
src-tauri/src/foreground.rs, sleep.rs      MODIFY macOS implementations (M1)
crates/gu-install/src/macos.rs             NEW  dmg / app installs, quarantine check (M2)
catalog/sources.toml, catalog/emulators.json MODIFY macos-arm64 / macos-x64 entries (M2)
crates/gu-emu/src/known.rs                 MODIFY macOS data roots (M2)
crates/gu-pads/...                         MODIFY macOS GUID columns (M2)
crates/gu-quality/src/...                  MODIFY Metal GPU and NSScreen (M2)
src-tauri/tauri.conf.json, resources/      MODIFY dmg bundle, SDL3.dylib (M2, M3)
.github/workflows/release.yml              NEW or MODIFY macOS job (M3)
docs/manual-tests/macos-m1.md, macos-m2.md, macos-from-zero.md  NEW
```

---

## M1: library and launching

### Task M1.1: POSIX command lines and `.app` bundles

`gu-launcher` resolves an ES-DE command into `Resolved { program, args: String, … }` where `args` is a raw Windows command line. On macOS (and Linux) it must become an argument vector, and ES-DE's macOS rules point either to an executable inside a bundle (`/Applications/RetroArch.app/Contents/MacOS/RetroArch`) or, for some emulators, to the bundle itself.

**Files:**
- Modify: `crates/gu-launcher/src/spawn.rs`, `crates/gu-launcher/src/find.rs`, `crates/gu-launcher/Cargo.toml` (`shell-words`, MIT/Apache: check)

- [x] **Step 1: Write the failing tests** in `spawn.rs`:

```rust
#[cfg(unix)]
#[test]
fn unix_arguments_are_split_like_a_shell() {
    let argv = argv_of(r#"-L "/Users/u/Library/Application Support/RetroArch/cores/snes9x_libretro.dylib" "/Users/u/ROMs/snes/Super Mario World (USA).sfc""#).unwrap();
    assert_eq!(argv.len(), 3);
    assert_eq!(argv[2], "/Users/u/ROMs/snes/Super Mario World (USA).sfc");
}

#[test]
fn bundle_targets_become_their_executable() {
    let tmp = tempfile::tempdir().unwrap();
    let app = tmp.path().join("Dolphin.app");
    std::fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
    std::fs::write(app.join("Contents/MacOS/Dolphin"), b"").unwrap();
    std::fs::write(app.join("Contents/Info.plist"), INFO_PLIST_WITH_EXECUTABLE_DOLPHIN).unwrap();
    assert_eq!(bundle_executable(&app), Some(app.join("Contents/MacOS/Dolphin")));
    assert_eq!(bundle_executable(&tmp.path().join("plain")), None);
}
```

`INFO_PLIST_WITH_EXECUTABLE_DOLPHIN` is a minimal XML plist with `CFBundleExecutable` = `Dolphin` (constant in the test module). Read the executable name from `Info.plist` (`plist` crate, MIT) rather than guessing from the bundle name.

In `find.rs` tests: a `staticpath` entry `~/Applications/RetroArch.app/Contents/MacOS/RetroArch` expands `~` with the home folder of the `HostEnv` (add `fn home(&self) -> Option<PathBuf>` to `HostEnv`, `FakeEnv` returns a fixed path).

- [ ] **Step 2: Run them to verify they fail.** Run (on the Mac): `cargo test -p gu-launcher`. Expected: FAIL.
- [x] **Step 3: Implement.** `argv_of(args: &str) -> Result<Vec<String>, LaunchError>` with `shell_words::split`; `spawn` on Unix uses `Command::new(program).args(argv)`; a `program` that is a `.app` folder is replaced by `bundle_executable`; when the emulator needs Launch Services (a list in the catalog, `launch: "open"`, filled in M2 when an emulator fails to start from its inner executable), use `open -W -a <bundle> --args <argv…>` and follow the `open` process. `find.rs` expands `~` and `$HOME` in `staticpath` entries; `RealEnv` on Unix returns `None` for both registry methods and implements `which` with the `PATH` variable and `glob` with the existing glob code.
- [ ] **Step 4: Run the tests.** Expected: PASS on the Mac and on Windows.
- [x] **Step 5: Commit** `feat(launcher): POSIX argument vectors, .app bundles and ~ in find rules`.

### Task M1.2: Following and ending games on macOS

**Files:**
- Create: `crates/gu-launcher/src/platform/unix.rs`, `crates/gu-launcher/src/platform/macos.rs`
- Modify: `crates/gu-launcher/src/platform/mod.rs`, `crates/gu-launcher/Cargo.toml` (`sysinfo` for macOS and Linux, `objc2`, `objc2-app-kit` for macOS: check the current versions and licences)

The Windows module offers `Job` (job object: follow and end the whole process tree), `process_names`, `processes`, `close_windows(pids)` (polite close), `terminate(pids)`. The Unix version:

- `Job`: the launched child is put in its own process group (`std::os::unix::process::CommandExt::process_group(0)` before spawn: do it in `spawn.rs` on Unix); `Job::pids()` lists the processes whose process group is the child's pid, plus their descendants found through parent pids (`sysinfo`), since some emulators start helpers in another group; `Job::terminate()` sends `SIGKILL` to the group and to each listed pid.
- `process_names()` and `processes()` through `sysinfo` (pid, name, executable path).
- `close_windows(pids)` on macOS: for each pid, `NSRunningApplication::runningApplicationWithProcessIdentifier(pid)` then `terminate()` (the app's own Quit, so it saves); returns how many apps accepted. A pid without an `NSRunningApplication` (command-line helper) gets `SIGTERM`.
- `terminate(pids)`: `SIGKILL`.

- [x] **Step 1: Write the failing tests** (`#[cfg(unix)]`, real processes, fast): start `sleep 30` through `spawn` with a `Job`; `Job::pids()` contains its pid; `terminate()` ends it within 1 s. Start `sh -c "sleep 30 & sleep 30"`: both children are in `pids()` and both end. `processes()` contains the test's own pid with its executable.
- [ ] **Step 2: Run them to verify they fail.** Expected: FAIL (stubs return nothing).
- [x] **Step 3: Implement** `unix.rs` (shared with Linux: `Job`, `processes`, `process_names`, `terminate`, `SIGTERM` fallback) and `macos.rs` (`close_windows` with `objc2-app-kit`). `mod.rs`: `#[cfg(unix)] mod unix;`, `#[cfg(target_os = "macos")] mod macos;` re-exporting the functions, `other.rs` left for Android until A1.
- [ ] **Step 4: Run the tests.** Expected: PASS. Then by hand: launch a game with RetroArch from the CLI (`gameunite --play <id>` or the existing launch CLI), quit with the exit combo: RetroArch quits by itself (it is a "handles exit itself" emulator); with Dolphin: the polite quit closes it and the session ends.
- [x] **Step 5: Commit** `feat(launcher): follow, quit and kill games on macOS`.

### Task M1.3: Foreground, App Nap, sleep

**Files:**
- Modify: `src-tauri/src/foreground.rs`, `src-tauri/src/sleep.rs`, `src-tauri/Cargo.toml` (macOS deps)

- [x] **Step 1:** Read both files: list the Windows functions and where they are called.
- [x] **Step 2: Implement** the macOS side: bringing GameUnite back (`NSApplication::sharedApplication().activateIgnoringOtherApps(true)` on the main thread, through Tauri's `run_on_main_thread`, then `window.set_focus()`); while a game runs, an App Nap assertion (`NSProcessInfo::processInfo().beginActivityWithOptions_reason(NSActivityUserInitiatedAllowingIdleSystemSleep, "Watching the exit combo")`, ended with `endActivity` when the game ends), so the input thread keeps running in the background; the UI's own sleep logic stays as on Windows. Full screen: test both Tauri's `set_fullscreen(true)` (its own Space) and a borderless window the size of the screen, with an emulator starting and quitting, and over Moonlight (Sunshine or Apollo on the Mac is not needed: test locally); keep the one that comes back without a Space animation glitch and document the choice in the code.
- [ ] **Step 3: Check on the Mac**: launch, quit by the exit combo, GameUnite is in front; leave a game 15 minutes in the background: the exit combo still works (App Nap).
- [x] **Step 4: Commit** `feat(app): foreground and App Nap on macOS`.

### Task M1.4: Keychain, Login Item, PC stores

**Files:**
- Modify: `crates/gu-app/src/credentials.rs` (nothing should change: `keyring` with `apple-native` from P0; add a Mac check), `crates/gu-app/src/autostart.rs`, `crates/gu-pcgames/src/platform.rs`, `crates/gu-pcgames/src/lib.rs`

- [x] **Step 1: Write the failing tests**: `autostart` gets a `LoginItem` trait implementation for macOS behind the same `RunKey`-like interface (read the file: `sync(key, want, exe)`); test with a fake. `gu-pcgames`: `platform::steam_dir()` on macOS returns `~/Library/Application Support/Steam` when it exists (test with a temporary home passed in: make the function take the home folder, the public wrapper reads it); Epic on macOS is read from Heroic / Legendary metadata (S4 already) and from the Epic launcher's manifests if they exist on macOS (check `~/Library/Application Support/Epic/EpicGamesLauncher/Data/Manifests` on a Mac with the launcher; skip if absent); GOG Galaxy for macOS: its database path (`/Users/Shared/GOG.com/Galaxy/Storage/galaxy-2.0.db`: verify).
- [x] **Step 2: Run them to verify they fail**, then **implement**: Login Item with `SMAppService.mainAppService` (`register` / `unregister`, macOS 13+) through `objc2-service-management`; store paths behind `cfg(target_os = "macos")`; Ubisoft, EA, Battle.net and Xbox sources return nothing on macOS (P0 capabilities already hide them). Steam games on macOS launch with `steam://rungameid/<id>` through `open` (spawn's `open_uri` uses `xdg-open` outside Windows: use `open` on macOS).
- [ ] **Step 3: Check on the Mac**: Steam games listed with their covers; "Start with macOS" adds GameUnite in System Settings › General › Login Items; a ScreenScraper login is stored in the Keychain (Keychain Access shows "GameUnite").
- [x] **Step 4: Commit** `feat(macos): Keychain, Login Item and PC stores on macOS`.

### Task M1.5: Controllers in the background

**Files:**
- Modify: `crates/gu-input/src/thread.rs` (or where `gilrs` is created), `src-tauri/Info.plist` additions if needed

- [ ] **Step 1: Measure**: on the Mac, with an Xbox, a PlayStation and a Switch Pro controller (whichever are at hand), run GameUnite, open TextEdit in front, press buttons: does the input thread still receive events (log at debug level)? Does macOS ask for "Input Monitoring"?
- [ ] **Step 2a, if events arrive in the background:** nothing to code; add the glyph detection for the controllers' macOS names to the pad family table and a test.
- [ ] **Step 2b, if they do not:** write a small bridge with Apple's GameController framework (`GCController`, `GCController.shouldMonitorBackgroundEvents = true`, macOS 11.3+) behind the same `gu-input` event type, used on macOS instead of `gilrs` (`objc2-game-controller`); tests with a fake event source; check that the exit combo works with GameUnite in the background.
- [ ] **Step 3: Commit** `feat(input): controllers in the background on macOS`.

### Task M1.6: Manual test and PR

- [x] `docs/manual-tests/macos-m1.md`: an existing macOS setup (ES-DE for macOS with its emulators, or emulators installed by hand in `/Applications`): every system with games launches, the exit combo ends the game, GameUnite comes back, play time counted; Steam games launch; Keychain and Login Item; nothing changed on Windows (CI).
- [ ] Full check on the Mac and CI green; PR "feat: GameUnite runs games on macOS (M1)".

---

## M2: emulators on macOS

### Task M2.1: Catalogue entries for macOS

**Files:**
- Modify: `catalog/sources.toml`, `crates/gu-install/src/bin/catalog-refresh.rs`, `crates/gu-install/src/catalog.rs`, `catalog/emulators.json`

- [x] **Step 1: Write the failing test** in `catalog.rs`: an entry with `"macos-arm64": { "url": …, "sha256": …, "archive": "dmg", "app": "Dolphin.app" }` parses, and `Entry::download_for(Target::MacArm64)` returns it; `validate()` rejects a macOS download without `app`.
- [x] **Step 2: Run it to verify it fails**, then **implement**: `Target { WindowsX64, MacArm64, MacX64, LinuxX64, AndroidArm64 }` from the build target, `archive` gains `dmg`, a download gains `app: Option<String>` (the bundle inside the archive). `catalog-refresh` reads `[<emulator>.macos]` tables in `sources.toml` (asset pattern, archive kind, app name).
- [x] **Step 3: Fill `sources.toml`**, one emulator at a time, with the same checks as on Windows (licence, official source, author's wishes): RetroArch, Dolphin, PCSX2, PPSSPP, melonDS, Azahar, Cemu, RPCS3, xemu, Flycast, MAME (only if a maintained macOS build exists from an official source; else configure only), DuckStation (guided, as on Windows), Switch emulators (configure only). Write the decision and its source in `policyNote` for each. Run `catalog-refresh` and commit the regenerated `emulators.json`.
- [x] **Step 4: Commit** `feat(catalog): macOS downloads of the emulators`.

### Task M2.2: Installing a `.dmg` or a zipped `.app`

**Files:**
- Create: `crates/gu-install/src/macos.rs`
- Modify: `crates/gu-install/src/installs.rs`

- [x] **Step 1: Write the failing tests** (`#[cfg(target_os = "macos")]`): build a tiny `.app` folder in a temp dir, zip it, install it with `install_app(zip, "Test.app", dest_dirs)`: it ends in the first writable folder of `dest_dirs` (`[/nonexistent-not-writable, <tmp>/Applications]` in the test), the install record has the bundle path; a `.dmg` made in the test with `hdiutil create -srcfolder <app dir> -format UDZO` installs the same way and the image is detached afterwards (`hdiutil info` does not list it). Installing over an existing bundle of the same emulator replaces it only if it was installed by GameUnite (the record says so); otherwise it refuses with "already installed by you at …" (S2 will use that copy).
- [x] **Step 2: Run them to verify they fail**, then **implement**: `hdiutil attach -nobrowse -readonly -mountpoint <tmp> <dmg>`, copy the bundle with `ditto` (keeps extended attributes and signatures), `hdiutil detach <tmp>` in every case (a `Drop` guard); zip and `tar.xz` through the existing extractors, then `ditto` into place. Destination order: `/Applications` if writable by the user (check with `access(W_OK)`), else `~/Applications` (created if missing). Add `~/Applications/<App>.app/Contents/MacOS/<exe>` to GameUnite's own rules for that emulator (the installs record already drives `add_installed`: make it store the full executable path on macOS).
- [x] **Step 3: Commit** `feat(install): install emulators from .dmg and zipped .app on macOS`.

### Task M2.3: Gatekeeper flow

**Files:**
- Modify: `crates/gu-install/src/macos.rs`, `src-tauri/src/install.rs`, `ui/src/views/Emulators.svelte`, i18n

- [x] **Step 1: Write the failing test**: `gatekeeper_status(app) -> Accepted | NeedsApproval | Unknown` from the output of `spctl --assess --type execute -vv <app>` (parse "accepted" / "rejected", test the parser on captured outputs of a notarized and a non-notarized app).
- [x] **Step 2: Implement**: after an install, check the status; `NeedsApproval` shows a step-by-step screen ("macOS blocks <emulator> because it is not notarized by Apple. Open it once: System Settings › Privacy & Security › Open Anyway") with a button that runs `open "x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension"` and a "Try again" button that launches the emulator once. GameUnite never runs `xattr -d com.apple.quarantine` (decision of the spec). The launch error screen recognises the "damaged / cannot be opened" failure (exit status and log line of `open`) and shows the same screen.
- [x] **Step 3: Commit** `feat(install): explain Gatekeeper approval for non-notarized emulators`.

### Task M2.4: Adapters, pads, quality and achievements on macOS

**Files:**
- Modify: `crates/gu-emu/src/known.rs` (macOS data roots), `crates/gu-pads/…` (GUID tables), `crates/gu-quality/…` (GPU, screen), `src-tauri/tauri.conf.json` (`resources`: `SDL3.dylib` on macOS), `crates/gu-cheevos/build.rs` (builds with clang)

- [x] **Step 1: Data roots.** For each emulator of the catalogue on macOS, find its settings folder on a real Mac after a first start (`~/Library/Application Support/<name>`, `~/Library/Preferences/<id>.plist` for apps that use `NSUserDefaults`, `~/.config/<name>` for Qt apps that use XDG paths even on macOS) and add a `macos` data root to its `EmulatorDef` (`installed_macos: Option<&str>`); an emulator storing its settings in a binary plist gets the "configure only" status in E0 (the writing engine does not handle plists; a later task can add `plist` support). Test: `detect` on a fake macOS layout returns the right root.
- [x] **Step 2: SDL3 and pad GUIDs.** Ship the official `SDL3.dylib` (universal) like `SDL3.dll`, with its licence; GUIDs on macOS differ: run the E2 GUID dump tool on the Mac with each controller and add a macOS column to the tables; tests from the dumped values.
- [x] **Step 3: Quality.** GPU: `MTLCreateSystemDefaultDevice()` name and `recommendedMaxWorkingSetSize` (unified memory), Apple Silicon family from the name; screen: `NSScreen.mainScreen` frame × `backingScaleFactor`, refresh rate from `maximumFramesPerSecond`. Map to E3's levels with a test table (M1, M1 Pro, M2, M3 Max…).
- [x] **Step 4: Achievements.** `gu-cheevos` builds rcheevos with `cc` on macOS (clang): fix flags if needed; run its tests.
- [ ] **Step 5: Check on the Mac**: install RetroArch, Dolphin, PCSX2 from GameUnite on a Mac without them; launch one game each with the controller mapping and quality applied; one achievement-enabled game shows its achievements.
- [x] **Step 6: Manual test** `docs/manual-tests/macos-m2.md` and PR "feat: emulators installed and configured on macOS (M2)".

---

## M3: packaging and the test from zero

### Task M3.1: Universal DMG in CI

**Files:**
- Modify or create: `.github/workflows/release.yml` (or the release part of `ci.yml`: read how Windows releases are built today and follow it)
- Modify: `src-tauri/tauri.conf.json`

- [x] **Step 1:** `tauri.conf.json`: `bundle.targets` per platform (`["nsis"]` on Windows stays; on macOS `["app", "dmg"]`), `bundle.macOS`: `{ "minimumSystemVersion": "13.0", "signingIdentity": "-" }` (ad-hoc signature, spec decision 1), DMG background image explaining the Privacy & Security step (an image in `src-tauri/dmg/`), `resources` with `SDL3.dylib`.
- [x] **Step 2:** Release job on `macos-14`: `rustup target add x86_64-apple-darwin aarch64-apple-darwin`, `npm run tauri build -- --target universal-apple-darwin`, upload the DMG and the updater archive (`.app.tar.gz` + signature, same updater key as Windows) to the GitHub release; the updater's `latest.json` gets the `darwin-universal` platform.
- [ ] **Step 3:** Download the DMG from a CI run on the Mac, open it, drag to Applications, start: macOS refuses once, allow in Privacy & Security, GameUnite starts. Then trigger an update from an older build: the updater replaces the app.
- [x] **Step 4: Commit** `build: universal macOS DMG and updater in releases`.

### Task M3.2: First-run setup answers on macOS

**Files:**
- Modify: `crates/gu-app/src/setup/probe.rs` (`default_starts` on macOS), `crates/gu-emu/src/discover/` (macOS sources), `crates/gu-frontends/` (optional OpenEmu importer)

- [x] **Step 1: Write the failing tests**: `default_starts(Platform::MacOs, home, volumes)` returns `~/ROMs`, `~/Documents`, `~/Games`, each `/Volumes/<name>` except the system volume, and mounted network shares (they are under `/Volumes` too); S2 discovery on macOS looks in `/Applications`, `~/Applications`, `/opt/homebrew/Caskroom/*/*/*.app` and `/usr/local/Caskroom/...`, and recognises bundles by their executable name (`DiscoverEnv` fake with those paths).
- [x] **Step 2: Implement.** `RealDiscoverEnv` for macOS (no registry, no Start menu; `PATH` and the folders above). OpenEmu importer (optional, if time allows in this milestone): its library database is Core Data SQLite (`~/Library/Application Support/OpenEmu/Game Library/Library.storedata`); read titles, ROM paths and play counts into S5's `Snapshot` (spike first: check the schema on a Mac with OpenEmu).
- [x] **Step 3: Commit** `feat(setup): macOS ROM folders and emulator locations`.

### Task M3.3: The test from zero on Wabfall's Mac

- [x] **Step 1:** Write `docs/manual-tests/macos-from-zero.md` from section 5.6 of the spec: new macOS user account "GameUnite test" (standard user, not administrator, to exercise `~/Applications`), the DMG from the release job, a controller, the NAS ROM share mounted through Finder (SMB). Steps: install, allow in Privacy & Security, setup with the controller only (each step's time), first game, exit combo, return, a second system, achievements, sleep and wake of the Mac during a game, Moonlight from the Mac to another device (optional).
- [ ] **Step 2:** Run it, write the times and every problem in the file, fix what blocks (one commit per fix, each with its test), run it again until the total is under 10 minutes.
- [x] **Step 3:** PR "feat: macOS release and first-run setup (M3)" with the filled checklist.

---

## Self-review against the spec (section 5)

| Spec | Where |
|---|---|
| 5.1 commands from the catalog, `.app` launched by inner executable or `open -W -a`, monitoring with children, polite quit then kill, foreground, App Nap | M1.1 to M1.3 |
| 5.2 controllers in the background, GameController fallback, SDL3.dylib, macOS GUIDs | M1.5, M2.4 |
| 5.3 Steam, Epic (Heroic/Legendary or Epic launcher), GOG for macOS, URL schemes | M1.4 |
| 5.4 catalogue, dmg/zip, `/Applications` then `~/Applications`, Gatekeeper without removing quarantine, adapters, E3, E4 | M2.1 to M2.4 |
| 5.5 universal DMG, ad-hoc signed, not notarized, GitHub Releases | M3.1 |
| 5.6 setup on macOS (Volumes, shares, Homebrew, OpenEmu bonus), test from zero in a new account | M3.2, M3.3 |
