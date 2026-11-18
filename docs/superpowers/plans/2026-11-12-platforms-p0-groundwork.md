# Platforms P0: shared groundwork, implementation plan

> **Status:** done, merged into `main` in November 2026. Boxes still open are checks on real hardware or with real accounts (see `docs/manual-tests/`), not code left to write.

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** The whole workspace builds and its tests pass on Windows, macOS, Linux and for Android in CI, with per-platform paths, per-platform system data and platform capabilities exposed to the UI, and nothing changes on Windows.

**Architecture:** Windows-only dependencies move under `cfg(windows)` targets and every `platform` module gets a non-Windows implementation that compiles (real code comes in M1, L1, A1). `gu-core` gets per-platform configuration paths. The built-in catalog of standalone S0 gets per-platform commands, imported from ES-DE's `resources/systems/{macos,linux,android}` the same way as Windows. A `Capabilities` struct tells the UI what the running platform can do. CI runs a matrix. Spec: `docs/superpowers/specs/2026-11-12-macos-android-design.md` section 4 (PR #27).

**Tech Stack:** Rust (cfg targets), GitHub Actions, Tauri 2, Svelte 5.

**Prerequisite:** none for Tasks 1 to 4 (they can start any time). Task 5 needs standalone S0 merged. Branch `platforms-p0` from `main`.

---

## File structure

```
Cargo.toml                                   MODIFY gilrs, keyring per target
crates/gu-app/Cargo.toml, crates/gu-input/Cargo.toml, crates/*/Cargo.toml  MODIFY cfg targets
crates/gu-launcher/src/platform/{mod,unix}.rs  MODIFY/NEW  compiling stubs for macOS, Linux, Android
crates/gu-core/src/paths.rs                  MODIFY per-platform paths
crates/gu-core/src/platform.rs               NEW  Platform enum, current()
crates/gu-app/src/capabilities.rs            NEW  Capabilities
crates/gu-systems/...                        MODIFY per-platform commands (Task 5)
catalog/systems.json, catalog/find_rules/    MODIFY (Task 5)
src-tauri/src/commands.rs                    MODIFY capabilities command
.github/workflows/ci.yml                     MODIFY matrix
ui/src/lib/capabilities.ts (+ test)          NEW
docs/platforms/webview-checks.md             NEW  results of Task 7
```

---

### Task 1: Compile the workspace on macOS and Linux

**Files:**
- Modify: root `Cargo.toml`, every crate `Cargo.toml` that uses `windows`, `winreg`, `webview2-com`, `gilrs`, `keyring`
- Modify: `crates/gu-launcher/src/platform/mod.rs`, `other.rs`

- [x] **Step 1: See what breaks.** On the Mac (or in CI, Task 3, if no Mac is at hand): `cargo check --workspace --all-targets 2>&1 | tee check-macos.txt`. List every error by crate in the PR description. Expected: errors on `windows::`, `winreg::`, `keyring` with `windows-native`, `gilrs` with only `xinput`, code without `#[cfg(windows)]`.
- [x] **Step 2: Dependencies per target.** In the root `Cargo.toml`:

```toml
gilrs = { version = "0.11", default-features = false }
keyring = { version = "3" }
```

and in the crates that use them:

```toml
# crates/gu-input/Cargo.toml
[target.'cfg(windows)'.dependencies]
gilrs = { workspace = true, features = ["xinput"] }
[target.'cfg(not(windows))'.dependencies]
gilrs = { workspace = true }

# crates/gu-app/Cargo.toml
[target.'cfg(windows)'.dependencies]
keyring = { workspace = true, features = ["windows-native"] }
[target.'cfg(target_os = "macos")'.dependencies]
keyring = { workspace = true, features = ["apple-native"] }
[target.'cfg(target_os = "linux")'.dependencies]
keyring = { workspace = true, features = ["sync-secret-service", "crypto-rust"] }
```

Check the feature names against the `gilrs` 0.11 and `keyring` 3 documentation (docs.rs) before writing them; on Android `keyring` is not used (A0 adds a Keystore implementation of `Secrets`), so leave it out for `target_os = "android"` and put `KeyringSecrets` under `#[cfg(not(target_os = "android"))]`.

- [x] **Step 3: Code under cfg.** For each error, either move the code into a `platform` module with a `#[cfg(windows)]` implementation and a `#[cfg(not(windows))]` one returning "unsupported" (`None`, empty list, `Err(Unsupported)`), or put the whole item under `#[cfg(windows)]` when nothing outside Windows calls it. The existing `gu-launcher/src/platform/other.rs` is the model. Keep `#[cfg(windows)]` code byte for byte as it is.
- [x] **Step 4: Verify.** `cargo check --workspace --all-targets` on macOS (or Linux) passes; `cargo test --workspace` on Windows passes and `git diff --stat` shows no change in Windows behaviour (only `cfg` attributes and moved code).
- [x] **Step 5: Commit**

```bash
git add Cargo.toml Cargo.lock crates src-tauri
git commit -m "build: compile the workspace on macOS and Linux (Windows code under cfg)"
```

---

### Task 2: Per-platform paths

**Files:**
- Create: `crates/gu-core/src/platform.rs`
- Modify: `crates/gu-core/src/paths.rs`, `crates/gu-core/src/lib.rs`

- [x] **Step 1: Write the failing tests** in `paths.rs`:

```rust
#[test]
fn default_folders_per_platform() {
    let home = Path::new("/home/u");
    let p = AppPaths::for_platform(Platform::Linux, home, None, None);
    assert_eq!(p.config_dir, home.join(".config/gameunite"));
    assert_eq!(p.cache_dir, home.join(".cache/gameunite"));
    let p = AppPaths::for_platform(Platform::Linux, home, Some(Path::new("/x/conf")), Some(Path::new("/x/data")));
    assert_eq!(p.config_dir, Path::new("/x/conf/gameunite"));
    let p = AppPaths::for_platform(Platform::MacOs, Path::new("/Users/u"), None, None);
    assert_eq!(p.config_dir, Path::new("/Users/u/Library/Application Support/GameUnite"));
    assert_eq!(p.cache_dir, Path::new("/Users/u/Library/Caches/GameUnite"));
}

#[test]
fn default_rom_root_is_roms_in_home_outside_windows() {
    assert_eq!(default_rom_root(Platform::MacOs, Path::new("/Users/u")), Path::new("/Users/u/ROMs"));
    assert_eq!(default_rom_root(Platform::Linux, Path::new("/home/u")), Path::new("/home/u/ROMs"));
}
```

The second and third arguments of `for_platform` are `XDG_CONFIG_HOME` and `XDG_DATA_HOME` (Linux only). Logs go to `<cache>/logs` on macOS and Linux, like `local.join("logs")` on Windows.

- [x] **Step 2: Run them to verify they fail.** Run: `cargo test -p gu-core`. Expected: FAIL.
- [x] **Step 3: Implement** `platform.rs`:

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Platform {
    Windows,
    MacOs,
    Linux,
    Android,
}

pub const fn current() -> Platform {
    if cfg!(windows) {
        Platform::Windows
    } else if cfg!(target_os = "macos") {
        Platform::MacOs
    } else if cfg!(target_os = "android") {
        Platform::Android
    } else {
        Platform::Linux
    }
}

impl Platform {
    /// Key of the per-platform data (`systems.json`, emulator catalogue).
    pub fn key(self) -> &'static str {
        match self {
            Platform::Windows => "windows",
            Platform::MacOs => "macos",
            Platform::Linux => "linux",
            Platform::Android => "android",
        }
    }
}
```

In `paths.rs`, `detect()` keeps its Windows branch unchanged and calls `for_platform(current(), home, xdg_config, xdg_data)` on macOS and Linux (portable mode and `GAMEUNITE_DATA_DIR` still win). Android: `detect()` is not used; A0 passes the app's files folder to `AppPaths::in_dir`. Add `pub fn default_rom_root(platform, home) -> PathBuf` (`~/ROMs` outside Windows; Windows keeps today's rule) and use it where `pipeline.rs` falls back to `home.join("ROMs")`.

- [x] **Step 4: Run the tests.** Expected: PASS on every OS (the tests do not depend on the host).
- [x] **Step 5: Commit**

```bash
git add crates/gu-core crates/gu-app
git commit -m "feat(core): configuration and ROM folders per platform"
```

---

### Task 3: CI on four targets

**Files:**
- Modify: `.github/workflows/ci.yml`

- [x] **Step 1: Add jobs** next to the existing Windows job (keep it as is, it builds the installer and runs e2e):

```yaml
  check-unix:
    strategy:
      fail-fast: false
      matrix:
        os: [macos-14, ubuntu-24.04]
    runs-on: ${{ matrix.os }}
    steps:
      - uses: actions/checkout@v4
        with:
          submodules: recursive
      - name: Linux packages for Tauri
        if: runner.os == 'Linux'
        run: |
          sudo apt-get update
          sudo apt-get install -y libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libudev-dev libdbus-1-dev
      - uses: actions/setup-node@v4
        with:
          node-version: 24
          cache: npm
          cache-dependency-path: |
            package-lock.json
            ui/package-lock.json
      - uses: dtolnay/rust-toolchain@stable
        with:
          components: clippy
      - uses: Swatinem/rust-cache@v2
      - run: npm ci --prefix ui
      - run: npm --prefix ui test
      - run: cargo clippy --workspace --all-targets -- -D warnings
      - run: cargo test --workspace

  check-android:
    runs-on: ubuntu-24.04
    steps:
      - uses: actions/checkout@v4
        with:
          submodules: recursive
      - uses: dtolnay/rust-toolchain@stable
        with:
          targets: aarch64-linux-android
      - uses: Swatinem/rust-cache@v2
      - uses: nttld/setup-ndk@v1
        id: ndk
        with:
          ndk-version: r27c
      - name: cargo check for Android (core crates)
        env:
          CC_aarch64_linux_android: ${{ steps.ndk.outputs.ndk-path }}/toolchains/llvm/prebuilt/linux-x86_64/bin/aarch64-linux-android24-clang
          AR_aarch64_linux_android: ${{ steps.ndk.outputs.ndk-path }}/toolchains/llvm/prebuilt/linux-x86_64/bin/llvm-ar
        run: cargo check --target aarch64-linux-android --workspace --exclude gameunite
```

Pin the action versions that the repository's Dependabot already tracks (same majors as the Windows job). `gameunite` (the Tauri app) is excluded from the Android check until A0 splits it into a library crate.

- [x] **Step 2:** Push the branch, open the PR as draft, and fix what the new jobs report (Task 1 may have missed Linux-only or Android-only errors: `gu-cheevos`' C build needs the NDK compiler, given by `CC_aarch64_linux_android`).
- [x] **Step 3: Commit**

```bash
git add .github/workflows/ci.yml crates
git commit -m "ci: check, lint and test on macOS and Linux, check for Android"
```

---

### Task 4: Platform capabilities

**Files:**
- Create: `crates/gu-app/src/capabilities.rs`, `ui/src/lib/capabilities.ts`, `ui/src/lib/capabilities.test.ts`
- Modify: `src-tauri/src/commands.rs` (command `capabilities`), the UI places listed in Step 3

- [x] **Step 1: Write the failing tests.** Rust:

```rust
#[test]
fn windows_can_do_everything_android_cannot_watch_games() {
    let w = Capabilities::of(Platform::Windows);
    assert!(w.can_kill_game && w.has_exit_combo && w.can_install_emulators && w.can_configure_emulators);
    assert_eq!(w.stores, vec!["steam", "epic", "gog", "ubisoft", "ea", "battlenet", "xbox"]);
    let a = Capabilities::of(Platform::Android);
    assert!(!a.can_kill_game && !a.has_exit_combo && !a.can_watch_process);
    assert!(a.stores.is_empty());
    assert!(a.launches_by_intent);
}
```

Vitest:

```ts
it("hides what the platform cannot do", () => {
  const caps = { canKillGame: false, hasExitCombo: false } as Capabilities;
  expect(visibleLaunchSettings(caps)).not.toContain("pcKillAfterS");
  expect(visibleLaunchSettings(caps)).not.toContain("exitCombo");
});
```

- [x] **Step 2: Run them to verify they fail.** Expected: FAIL.
- [x] **Step 3: Implement**: `Capabilities { platform, can_kill_game, has_exit_combo, can_watch_process, can_install_emulators, can_configure_emulators, launches_by_intent, can_autostart, stores: Vec<&'static str> }` (`#[derive(Serialize, TS)]`), `of(platform)` with today's Windows answers and the target answers of the spec for the others (macOS: everything but Ubisoft, EA, Battle.net, Xbox stores; Linux: stores `steam`, `heroic`; Android: intents, no kill, no exit combo, no stores). The UI loads it once at start-up into `ui` state; settings items and actions that depend on a capability get a `needs?: keyof Capabilities` field in `items.ts`, filtered in one place (`visibleLaunchSettings` is that filter applied to the launch section).
- [x] **Step 4: Run** `cargo test -p gu-app && npm --prefix ui test`. Expected: PASS; on Windows nothing disappears from the UI.
- [x] **Step 5: Commit**

```bash
git add crates src-tauri ui
git commit -m "feat: platform capabilities, settings hide what a platform cannot do"
```

---

### Task 5: Per-platform system commands and find rules (needs S0)

**Files:**
- Modify: `crates/gu-systems/src/lib.rs`, `convert.rs`, `bin/systems-import.rs`
- Move: `catalog/es_find_rules.xml` → `catalog/find_rules/windows.xml`; Create: `catalog/find_rules/{macos,linux,android}.xml`
- Modify: `catalog/systems.json`, `catalog/SYSTEMS.md`, `THIRD-PARTY.md`

- [x] **Step 1: Write the failing tests** in `gu-systems`:

```rust
#[test]
fn commands_per_platform() {
    let c = Catalog::parse(r#"{"catalogVersion":2,"systems":[{"id":"snes","name":"SNES","fullName":"SNES",
        "extensions":[".sfc"],"commands":{
          "windows":[{"label":"Snes9x","template":"%EMULATOR_RETROARCH% -L %CORE_RETROARCH%\\snes9x_libretro.dll %ROM%"}],
          "macos":[{"label":"Snes9x","template":"%EMULATOR_RETROARCH% -L %CORE_RETROARCH%/snes9x_libretro.dylib %ROM%"}]}}]}"#).unwrap();
    let s = c.get("snes").unwrap();
    assert!(s.commands_for(Platform::MacOs)[0].template.contains(".dylib"));
    assert!(s.commands_for(Platform::Linux).is_empty(), "no Linux command: the system is not offered there");
    assert!(convert::to_def(s, Platform::Windows).commands[0].template.contains(".dll"));
}

#[test]
fn every_platform_has_find_rules() {
    for p in [Platform::Windows, Platform::MacOs, Platform::Linux, Platform::Android] {
        let rules = gu_esde::find_rules::parse_find_rules(find_rules_xml(p)).unwrap();
        assert!(rules.emulators.contains_key("RETROARCH"), "{p:?}");
    }
}
```

- [x] **Step 2: Run them to verify they fail.** Expected: FAIL.
- [x] **Step 3: Implement.** `System.commands` becomes `BTreeMap<String, Vec<Command>>` keyed by `Platform::key()` (`catalogVersion` 2; a `#[serde(deserialize_with)]` accepting the old list as `windows` keeps old user override files readable), `commands_for(platform)`, `to_def(system, platform)`; `load_sources` passes `gu_core::platform::current()`; a system with no command for the platform is hidden from the library on that platform (not deleted from the catalog). `find_rules_xml(platform)` embeds the four files. `systems-import --platform <key>` refreshes one platform's commands from ES-DE's `resources/systems/<platform>/es_systems.xml` and copies its `es_find_rules.xml`. ES-DE's Android rules use rule types that the Windows parser ignores (`androidpackage`): extend `RuleKind` with `AndroidPackage` now so the file parses (A1 uses it), and check the other types of the macOS and Linux files (`staticpath` with `~`, `systempath`) are all known. Run the import for `macos`, `linux` and `android`, update `SYSTEMS.md` (ES-DE version per platform) and `THIRD-PARTY.md` (same MIT notice, now four folders).
- [x] **Step 4: Run** `cargo test --workspace`. Expected: PASS; Windows commands unchanged (`git diff` of the Windows part of `systems.json` is empty apart from the new nesting).
- [x] **Step 5: Commit**

```bash
git add catalog crates THIRD-PARTY.md
git commit -m "feat(systems): commands and find rules for macOS, Linux and Android"
```

The emulator catalogue (E1, `catalog/emulators.json`) already keys downloads by target (`windows-x64`); its macOS, Linux and Android entries come with M2, L2 and A2.

---

### Task 6: Release build of the app on macOS and Linux

**Files:**
- Modify: `src-tauri/tauri.conf.json` (bundle `targets` per platform), `src-tauri/src/*.rs` (any remaining Windows-only code in the app crate)

- [x] **Step 1:** `npm run tauri build -- --bundles app` on the Mac and `npm run tauri build -- --bundles appimage` on Linux (or in the CI jobs of Task 3, as an extra step `npm run tauri build -- --no-bundle` to keep the job short). Fix what fails in `src-tauri` with the same `cfg` approach as Task 1 (`foreground.rs`, `sleep.rs`, `console.rs`, `input.rs` probably have Win32 calls: give each a `#[cfg(not(windows))]` no-op for now; M1 and L1 fill them).
- [ ] **Step 2:** Start the built app on the Mac with `GAMEUNITE_DATA_DIR` pointing to a test folder and an ES-DE-less setup: the window opens, Home shows the empty library message, Settings opens. Note anything visibly broken for Task 7.
- [x] **Step 3: Commit**

```bash
git add src-tauri .github
git commit -m "build: the app builds and starts on macOS and Linux"
```

---

### Task 7: WebView checks

**Files:**
- Create: `docs/platforms/webview-checks.md`
- Modify: theme CSS only if a fix is needed (with a test page or screenshot in the PR)

- [ ] **Step 1:** On WKWebView (Mac), WebKitGTK (Linux, ideally a Steam Deck in Desktop Mode) and later Android WebView, check and write down: video previews (H.264 MP4 plays; HEVC, VP9 and AV1 as found in the media folders), `backdrop-filter` blur performance on Home with previews (frames per second with the browser's own tools or a simple `requestAnimationFrame` counter added behind a debug flag), fonts (the theme's web fonts load), focus outline and scrolling, keyboard and pad navigation.
- [ ] **Step 2:** For each problem: the fix (CSS fallback, a theme option "light effects" that removes blur, a codec note for the scraper's video choice) or the milestone that will handle it. A `@supports` fallback is preferred over a platform check.
- [x] **Step 3: Commit and open the PR** "build: macOS, Linux and Android groundwork (P0)", with the CI results and the WebView notes.

```bash
git add docs/platforms ui themes
git commit -m "docs(platforms): WebView checks on macOS and Linux"
git push -u origin platforms-p0
```

---

## Self-review against the spec (section 4)

| Spec | Where |
|---|---|
| 4.1 builds everywhere, Windows-only deps under cfg, CI | Tasks 1, 3, 6 |
| 4.2 paths per platform, portable mode, `~/ROMs` | Task 2 |
| 4.3 per-platform systems and search locations from ES-DE (MIT) | Task 5; emulator catalogue per platform in M2, L2, A2 |
| 4.4 platform capabilities to the UI | Task 4 |
| 4.5 UI checks (codecs, blur, fonts, touch) | Task 7 |
| Done when: CI green on all targets, Windows unchanged | Tasks 3, 4 (Windows job unchanged, nothing hidden on Windows) |
