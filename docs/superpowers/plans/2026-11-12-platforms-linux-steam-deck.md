# Platforms L1 to L3: Linux and Steam Deck, implementation plan

> **Status:** done, merged into `main` in November 2026. Boxes still open are checks on real hardware or with real accounts (see `docs/manual-tests/`), not code left to write.

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** GameUnite runs on desktop Linux like on Windows and macOS, installs emulators the way the Steam Deck expects (Flatpak `--user`, AppImages in `~/Applications`), and lives in the Deck's Gaming Mode: from a clean Deck, controls only, playing in under 10 minutes.

**Architecture:** Most of the Unix work is done by macOS M1 (`platform/unix.rs`: process groups, `sysinfo`, signals, argument vectors, `~` in find rules). **L1** adds what is Linux-specific: `/proc`-free process handling already covered by `sysinfo`, Flatpak and AppImage launch targets (ES-DE's Linux find rules already list them: `systempath`, `/var/lib/flatpak/exports/bin/<id>`, `~/Applications/*.AppImage` globs), foreground through the window manager or gamescope, evdev controllers, Secret Service with an explicit fallback, Steam and Heroic stores, XDG autostart. **L2** installs emulators with `flatpak install --user` or by downloading AppImages, and gives the E0 adapters Flatpak data roots. **L3** adds GameUnite to Steam as a non-Steam game, ships a Steam Input template, looks for ROMs on the SD card and in EmuDeck's layout, and publishes an AppImage. Spec: `docs/superpowers/specs/2026-11-12-macos-android-design.md` section 6 (PR #27).

**Tech Stack:** Rust (`sysinfo`, `keyring` with Secret Service, `zbus` if needed), Flatpak CLI, Tauri AppImage bundle, Steam's binary VDF.

**Prerequisite:** P0 and macOS M1 merged (shared Unix code); E1 to E4 for L2; S3 for L3. Test machines: a desktop Linux with Flatpak (Fedora or Ubuntu in a VM is fine for L1/L2) and a Steam Deck (or SteamOS in a VM for most of L3; the final test needs a real Deck). Branches `linux-l1`, `linux-l2`, `linux-l3`.

---

## File structure

```
crates/gu-launcher/src/platform/linux.rs   NEW  close_windows (SIGTERM), gamescope detection
crates/gu-launcher/src/find.rs             MODIFY Flatpak export names, AppImage globs (check, tests)
crates/gu-launcher/src/spawn.rs            MODIFY xdg-open, AppImage exec bit
crates/gu-app/src/credentials.rs           MODIFY Secret Service fallback (encrypted file)
crates/gu-app/src/autostart.rs             MODIFY XDG autostart entry
crates/gu-pcgames/src/platform.rs          MODIFY Linux Steam paths (native, Flatpak)
crates/gu-pcgames/src/heroic.rs            NEW  Heroic installs (Epic, GOG) on Linux
src-tauri/src/foreground.rs                MODIFY Linux: window focus, gamescope
crates/gu-install/src/linux.rs             NEW  flatpak --user, AppImage downloads (L2)
catalog/sources.toml, emulators.json       MODIFY linux-x64 entries: flatpak id or AppImage (L2)
crates/gu-emu/src/known.rs                 MODIFY XDG and Flatpak data roots (L2)
crates/gu-quality/src/...                  MODIFY Vulkan/DRM GPU, Steam Deck preset (L2)
crates/gu-app/src/steam_shortcut.rs        NEW  add GameUnite to Steam (L3)
crates/gu-pcgames/src/vdf_binary.rs        NEW  binary VDF read/write (shortcuts.vdf) (L3)
src-tauri/steam-input/gameunite.vdf        NEW  Steam Input template (L3)
crates/gu-app/src/setup/probe.rs           MODIFY SD card, EmuDeck (L3)
.github/workflows/release.yml              MODIFY AppImage job (L3)
docs/manual-tests/linux-l1.md, linux-l2.md, steam-deck-from-zero.md  NEW
```

---

## L1: Linux desktop

### Task L1.1: Launch targets of ES-DE's Linux rules

**Files:**
- Modify: `crates/gu-launcher/src/find.rs`, `crates/gu-launcher/src/spawn.rs`

- [x] **Step 1: Write the failing tests** with `FakeEnv` (home `/home/u`):

```rust
#[test]
fn linux_rules_find_flatpaks_and_appimages() {
    let rules = parse_find_rules(r#"<ruleList><emulator name="RETROARCH">
        <rule type="systempath"><entry>retroarch</entry><entry>org.libretro.RetroArch</entry></rule>
        <rule type="staticpath"><entry>/var/lib/flatpak/exports/bin/org.libretro.RetroArch</entry>
          <entry>~/.local/share/flatpak/exports/bin/org.libretro.RetroArch</entry>
          <entry>~/Applications/RetroArch-Linux*.AppImage</entry></rule></emulator></ruleList>"#).unwrap();
    let mut env = FakeEnv::home("/home/u");
    env.files.insert("/home/u/.local/share/flatpak/exports/bin/org.libretro.RetroArch".into());
    let f = find_emulator(&rules, "RETROARCH", None, &env).unwrap();
    assert_eq!(f.path, PathBuf::from("/home/u/.local/share/flatpak/exports/bin/org.libretro.RetroArch"));

    let mut env = FakeEnv::home("/home/u");
    env.files.insert("/home/u/Applications/RetroArch-Linux-x86_64.AppImage".into());
    let f = find_emulator(&rules, "RETROARCH", None, &env).unwrap();
    assert!(f.path.ends_with("RetroArch-Linux-x86_64.AppImage"));
}
```

Copy a few real rules from `catalog/find_rules/linux.xml` (P0 Task 5) into the test rather than inventing them.

- [x] **Step 2: Run them to verify they fail.** Expected: FAIL only if M1's `~` expansion misses `~/.local/...` or the glob in `~/Applications`; otherwise the test passes at once: keep it as a regression test and move on.
- [x] **Step 3: Implement** what fails; in `spawn.rs` on Linux, an AppImage without the exec bit gets it (`chmod u+x`) before launch, with a log line; `open_uri` uses `xdg-open` (already) and `steam://` URIs go through `steam` when `xdg-open` has no handler (Steam Deck in Gaming Mode).
- [ ] **Step 4: Commit** `feat(launcher): Flatpak exports and AppImages from ES-DE's Linux rules`.

### Task L1.2: Ending games and coming back on Linux

**Files:**
- Create: `crates/gu-launcher/src/platform/linux.rs`
- Modify: `src-tauri/src/foreground.rs`

- [x] **Step 1: Write the failing test** (`#[cfg(target_os = "linux")]`): `close_windows(&[pid])` of a `sleep` child sends `SIGTERM` and returns 1; the process ends.
- [x] **Step 2: Implement**: `close_windows` = `SIGTERM` to each pid (Linux apps save on `SIGTERM` or on their window close; X11/Wayland window closing per pid is not portable, so do not try); `in_gamescope()` = `GAMESCOPE_WAYLAND_DISPLAY` or `SteamDeck`/`SteamOS` session variables (`XDG_CURRENT_DESKTOP=gamescope`): in gamescope the newest window is shown, nothing to do; on a desktop, `window.set_focus()` plus `window.set_always_on_top(true)` then `false` (Wayland compositors refuse focus stealing: document that GameUnite may stay behind on some desktops and the user clicks it; KDE and GNOME behaviour noted in the manual test).
- [ ] **Step 3: Check** on the Linux VM: launch through a Flatpak RetroArch and a Flatpak Dolphin, quit by the exit combo, the session ends, GameUnite is shown again (or noted).
- [x] **Step 4: Commit** `feat(linux): end games with SIGTERM, come back after a game`.

### Task L1.3: Controllers, credentials, autostart

**Files:**
- Modify: `crates/gu-input/...` (check only), `crates/gu-app/src/credentials.rs`, `crates/gu-app/src/autostart.rs`

- [ ] **Step 1: Controllers.** Run GameUnite on the VM with a USB controller passed through, and on the Deck in Desktop Mode: `gilrs` (evdev) sees the pad, in the background too. Record the pad names for glyphs (Steam Deck's built-in pad appears as "Steam Deck" or as a virtual Xbox pad under Steam Input) and add them to the pad family table with a test.
- [ ] **Step 2: Credentials — failing test**: `ChainSecrets(primary, fallback)`: when `primary.set` fails with "no secret service", the value goes to `fallback` only if `settings.secrets.allow_file_fallback` is true; otherwise the error reaches the UI, which asks "No password keyring is unlocked. Store GameUnite's account keys in an encrypted file in its config folder?" and sets the flag on yes. `FileSecrets` stores entries in `config_dir/secrets.bin`, encrypted with ChaCha20-Poly1305 (`chacha20poly1305` crate) with a key in `config_dir/secrets.key` (mode 0600). Test both with a temp folder and a failing fake primary.
- [ ] **Step 3: Autostart — failing test**: `sync(want)` writes or removes `~/.config/autostart/gameunite.desktop` (`[Desktop Entry] Type=Application Name=GameUnite Exec=<path> --hidden X-GNOME-Autostart-enabled=true`), with `$APPIMAGE` as the path when running from an AppImage.
- [x] **Step 4: Implement**, run the tests, commit `feat(linux): controllers, Secret Service with an opt-in file fallback, XDG autostart`.

### Task L1.4: Steam and Heroic on Linux

**Files:**
- Modify: `crates/gu-pcgames/src/platform.rs`
- Create: `crates/gu-pcgames/src/heroic.rs`

- [x] **Step 1: Write the failing tests**: `steam_dirs(home)` returns the existing ones among `~/.local/share/Steam`, `~/.steam/steam` (symlink: deduplicate by canonical path) and the Flatpak `~/.var/app/com.valvesoftware.Steam/.local/share/Steam`; Steam games found there are listed like on Windows (same VDF code), Proton games included (they are just Steam apps; tools like "Proton 9.0" and "Steam Linux Runtime" are already excluded). Heroic: `heroic_games(config_dir)` reads `legendaryConfig/legendary/installed.json` (Epic installs) and `gog_store/installed.json` (GOG installs) under Heroic's config folder (`~/.config/heroic` or the Flatpak `~/.var/app/com.heroicgameslauncher.hgl/config/heroic`), and launches them with `heroic://launch/<runner>/<app name>` (check the URI format in Heroic's documentation; it was `heroic://launch/<app name>` in older versions). Use fixtures captured from a Heroic install (anonymised).
- [x] **Step 2: Implement**, behind `cfg(target_os = "linux")` for the paths (parsers are not cfg'd, so they are tested everywhere). S4's owned lists (Steam Web API, Legendary metadata, GOG Galaxy) work unchanged; Galaxy does not exist on Linux, so GOG owned games come only through Heroic's `gog_store/library.json` if present (add it with a test).
- [x] **Step 3: Commit** `feat(pcgames): Steam (native, Flatpak, Proton) and Heroic on Linux`.

### Task L1.5: Manual test and PR

- [x] `docs/manual-tests/linux-l1.md`: a Linux desktop with Flatpak emulators and an ES-DE-style `~/ROMs`: every system launches; exit combo; Steam native and Flatpak; Heroic Epic and GOG games; keyring and fallback; autostart. PR "feat: GameUnite runs games on Linux (L1)".

---

## L2: emulators on Linux

### Task L2.1: Flatpak and AppImage entries in the catalogue

**Files:**
- Modify: `crates/gu-install/src/catalog.rs`, `catalog/sources.toml`, `crates/gu-install/src/bin/catalog-refresh.rs`, `catalog/emulators.json`

- [x] **Step 1: Write the failing test**: a `linux-x64` entry is either `{ "flatpak": "org.libretro.RetroArch" }` or `{ "url": …, "sha256": …, "archive": "appimage", "file": "RetroArch-Linux-x86_64.AppImage" }`; `validate` requires one of the two, and a Flatpak id must look like a reverse-DNS id.
- [x] **Step 2: Implement**, then fill `sources.toml` per emulator: Flatpak from Flathub when the emulator's authors publish or endorse it there (RetroArch, Dolphin, PCSX2, PPSSPP, melonDS, Azahar, Cemu, RPCS3, xemu, Flycast, DuckStation: check each Flathub page's "verified" badge and the project's own recommendation); AppImage when the authors recommend it (e.g. RPCS3 and Cemu publish AppImages; prefer what their download page puts first). `catalog-refresh` reads the latest AppImage like other GitHub assets; Flatpak entries need no version (Flatpak updates them).
- [x] **Step 3: Commit** `feat(catalog): Linux emulators from Flathub or as AppImages`.

### Task L2.2: Installing

**Files:**
- Create: `crates/gu-install/src/linux.rs`
- Modify: `crates/gu-install/src/installs.rs`, `src-tauri/src/install.rs`

- [x] **Step 1: Write the failing tests** with a fake command runner (`trait Runner { fn run(&self, program, args) -> Result<Output> }`): installing a Flatpak entry runs `flatpak remote-add --user --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo` then `flatpak install --user --noninteractive flathub <id>`; progress lines of `flatpak install` are parsed into percentages (capture a real output into a fixture); an AppImage is downloaded with the existing downloader, checked against its SHA-256, moved to `~/Applications/<file>` and made executable; uninstall runs `flatpak uninstall --user --noninteractive <id>` or deletes the AppImage (only if GameUnite installed it).
- [x] **Step 2: Implement.** No `sudo`, never `--system`. If `flatpak` is missing (rare on desktops, never on SteamOS), the emulator falls back to its AppImage entry if any, else shows "Install Flatpak from your distribution" with a link.
- [x] **Step 3: Commit** `feat(install): Flatpak --user and AppImage installs on Linux`.

### Task L2.3: Adapters, pads, quality and achievements on Linux

**Files:**
- Modify: `crates/gu-emu/src/known.rs`, `crates/gu-emu/src/detect.rs`, `crates/gu-pads/…`, `crates/gu-quality/…`, `src-tauri/tauri.conf.json` (`libSDL3.so` resource on Linux)

- [x] **Step 1: Data roots — failing tests**: `detect` on a Flatpak export (`…/exports/bin/net.pcsx2.PCSX2`) gives the data root `~/.var/app/net.pcsx2.PCSX2/config/PCSX2`; on a native or AppImage binary, `~/.config/PCSX2` (portable markers next to an AppImage are not possible: AppImages are read-only; RetroArch AppImage uses `~/.config/retroarch`). Add per emulator a `flatpak_id` and `xdg_root` to `EmulatorDef`, filled from a real first start of each emulator on the Linux VM.
- [x] **Step 2: SDL3 and GUIDs**: ship `libSDL3.so` (or rely on the system's SDL3 if present: decide by testing on SteamOS, which may not ship SDL3), add Linux GUID columns from the dump tool, tests.
- [x] **Step 3: Quality — failing test**: GPU from Vulkan (`vulkaninfo --summary` parsed, or `ash` enumeration if already a dependency; the summary parser is enough and testable with a fixture) and from `/sys/class/drm/card*/device/{vendor,device}`; screen from the Tauri monitor API; the Steam Deck (`/sys/devices/virtual/dmi/id/board_vendor` = `Valve`, product `Jupiter` or `Galileo`) gets its own preset: 1280×800 handheld, docked output when the current monitor is external.
- [x] **Step 4: Achievements**: `gu-cheevos` builds with gcc; tests run in the Linux CI job.
- [x] **Step 5: Check on the VM and the Deck (Desktop Mode)**: RetroArch, PCSX2 and Dolphin installed from GameUnite as Flatpaks; one game each with mappings, quality and achievements. Manual test `docs/manual-tests/linux-l2.md`, PR "feat: emulators installed and configured on Linux (L2)".

---

## L3: Steam Deck

### Task L3.1: Binary VDF and the Steam shortcut

Steam keeps non-Steam games in `~/.local/share/Steam/userdata/<account id>/config/shortcuts.vdf`, a binary VDF (type bytes `0x00` map, `0x01` string, `0x02` int32, `0x08` end). The shortcut's app id is `crc32(exe + name) | 0x80000000` (32-bit, used for the artwork file names `<appid>p.png`, `<appid>_hero.png`, `<appid>_logo.png`, `<appid>.png` in `config/grid/`). Steam rewrites the file while running: write it with Steam closed.

**Files:**
- Create: `crates/gu-pcgames/src/vdf_binary.rs`, `crates/gu-app/src/steam_shortcut.rs`

- [x] **Step 1: Write the failing tests**: `vdf_binary::parse(bytes)` → tree and `write(tree)` → bytes round-trip on a fixture `shortcuts.vdf` captured from a real Steam (anonymised, two shortcuts); `shortcut_app_id("\"/home/deck/Applications/GameUnite.AppImage\"", "GameUnite")` equals the value Steam shows for that shortcut (capture it on the Deck: Steam shows it in the shortcut's URL `steam://rungameid/<64-bit id>`; the 32-bit id is `id >> 32`); `add_shortcut(tree, exe, name, start_dir, launch_options)` appends an entry with the next index, does nothing if an entry with the same `Exe` exists, and sets `AllowDesktopConfig`, `AllowOverlay` to 1 and `tags` to `{ "0": "GameUnite" }`.
- [x] **Step 2: Implement**, then `steam_shortcut::install(steam_dir, exe, artwork)`: refuses while Steam runs (process list) with a message ("Close Steam (Steam menu › Exit) or switch to Desktop Mode, then try again"), adds the shortcut for every `userdata/<id>` that has a `config` folder (one per account on the machine), copies the artwork (GameUnite's icon and hero images, shipped in `src-tauri/steam-artwork/`) to `config/grid/`, and writes a backup `shortcuts.vdf.bak-<date>` first. The setup's last step offers it on Linux when Steam is installed (with confirmation, spec 6.3); Settings › Start-up has "Add GameUnite to Steam".
- [ ] **Step 3: Check on the Deck**: Desktop Mode, add, switch to Gaming Mode: GameUnite is in the library with its artwork and starts.
- [x] **Step 4: Commit** `feat(steamdeck): add GameUnite to Steam as a non-Steam game, with artwork`.

### Task L3.2: Gaming Mode behaviour and Steam Input template

**Files:**
- Create: `src-tauri/steam-input/gameunite.vdf`
- Modify: `crates/gu-app/src/steam_shortcut.rs`, `src-tauri/src/foreground.rs`

- [ ] **Step 1: Template.** On the Deck, in Gaming Mode, configure GameUnite's controller layout by hand (left touchpad: mouse disabled, scroll on the right touchpad, back buttons L4/R4 = page left/right, L5/R5 = `Select + Start` exit combo, Steam + B unchanged), export it as a personal template, copy the resulting `.vdf` from `~/.local/share/Steam/steamapps/common/Steam Controller Configs/<account id>/config/<app id>/` into the repository, and document the layout in a comment block of the file.
- [ ] **Step 2: Install it with the shortcut**: copy the template to `~/.local/share/Steam/controller_base/templates/gameunite.vdf` (or the folder Steam reads personal templates from: verify on the Deck which location makes it appear under "Templates") so the user picks it once in the controller settings; the setup explains this in one line. Check that `steam://controllerconfig/<appid>/…` URIs cannot do it silently; if one can, use it.
- [ ] **Step 3: Gaming Mode checks**: GameUnite starts full screen in gamescope; launching a Flatpak emulator shows it, quitting brings GameUnite back with no action; the exit combo (Select + Start held) works through Steam Input's virtual pad; the Steam button and the quick access menu still work; sleep and wake of the Deck during a game. Fix what fails in `foreground.rs` (gamescope branch) with a test where possible.
- [ ] **Step 4: Commit** `feat(steamdeck): Steam Input template and Gaming Mode behaviour`.

### Task L3.3: SD card and EmuDeck

**Files:**
- Modify: `crates/gu-app/src/setup/probe.rs`, `crates/gu-emu/src/discover/` (Linux sources), `crates/gu-frontends/` (EmuDeck recognition)

- [x] **Step 1: Write the failing tests**: `default_starts(Platform::Linux, home, mounts)` includes `~/ROMs`, `~/Emulation/roms`, every `/run/media/<user>/<label>` and `/run/media/<label>` (SteamOS mounts SD cards at `/run/media/deck/<label>` or `/run/media/mmcblk0p1`: list what the Deck shows), and `<mount>/Emulation/roms` first when present (EmuDeck layout, `source: EmuDeck`); S2 discovery on Linux: Flatpak apps from `flatpak list --user --app --columns=application` and the system list, AppImages in `~/Applications`, `~/AppImages`, `~/.local/bin`, `~/bin`, `<mount>/Emulation/tools` (EmuDeck keeps some there), and `PATH`.
- [x] **Step 2: Implement**; EmuDeck's folder names are mostly ES-DE ids (S1 aliases cover the rest: add aliases if a test with its real folder list fails).
- [x] **Step 3: Commit** `feat(setup): SD cards, EmuDeck layout and Linux emulator locations`.

### Task L3.4: AppImage release and updates

**Files:**
- Modify: `.github/workflows/release.yml`, `src-tauri/tauri.conf.json`

- [x] **Step 1:** `bundle.targets` on Linux: `["appimage"]`; release job on `ubuntu-22.04` (the oldest supported glibc that still has the WebKitGTK 4.1 packages, so the AppImage runs on SteamOS and older distributions: check SteamOS's glibc version and pick the runner accordingly); upload the AppImage and the updater signature; `latest.json` gets `linux-x86_64`.
- [ ] **Step 2:** On the Deck: download the AppImage in Desktop Mode, put it in `~/Applications`, start it, run the setup, add to Steam; then update from an older build through the updater.
- [x] **Step 3: Commit** `build: AppImage in releases, with updates`.

### Task L3.5: The test from zero on a Steam Deck

- [x] **Step 1:** Write `docs/manual-tests/steam-deck-from-zero.md` from spec section 6.3: a Deck (or a new SteamOS user after a factory reset, if acceptable) with no emulator; an SD card with ROMs in a random layout; only Desktop Mode for downloading the AppImage, then everything in Gaming Mode with the Deck's controls: setup, emulators installed as Flatpaks, first game, exit combo, return, sleep, a second system. Time to first game: under 10 minutes from the first start of GameUnite.
- [ ] **Step 2:** Run it, write times and problems, fix (one commit each, with tests), run again.
- [ ] **Step 3:** PR "feat: Steam Deck in Gaming Mode, AppImage release (L3)" with the filled checklist.

---

## Self-review against the spec (section 6)

| Spec | Where |
|---|---|
| 6.1 WebKitGTK performance measured early | P0 Task 7; theme fallback there |
| 6.1 processes, SIGTERM then SIGKILL, Flatpak and AppImage launch, ES-DE's Linux rules | M1.1, M1.2 (shared), L1.1, L1.2 |
| 6.1 evdev controllers, SDL3, Secret Service with asked fallback, Steam/Heroic/Lutris, XDG autostart | L1.3, L1.4 (Lutris left out: Heroic covers Epic and GOG; add later on demand), L2.3 |
| 6.2 Flathub first, `--user`, AppImage in `~/Applications`, E1 policies, Flatpak config paths, Deck preset | L2.1 to L2.3 |
| 6.3 Gaming Mode shortcut with confirmation, Steam Input template, focus, immutable OS, SD card, EmuDeck | L3.1 to L3.3 |
| 6.4 AppImage on GitHub Releases with updates | L3.4 |
| Milestone test: clean Deck, controls only, under 10 minutes, from Gaming Mode | L3.5 |
