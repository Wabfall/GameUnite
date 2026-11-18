# Manual test: M2, emulators installed and configured on macOS

What M2 adds: macOS downloads in the emulator catalogue (DMG, zipped or tar.xz `.app`),
installation into `/Applications` or `~/Applications`, the Gatekeeper explanation for
non-notarized apps, macOS data roots for the config adapters, the SDL3 dylib and macOS pad
GUIDs, the Metal/NSScreen hardware probe, and rcheevos built with clang.

## Checked on the Mac (2026-11-17, M5 Pro, macOS 27.0.1)

- [x] The `.dmg` and zipped `.app` install tests run for real (`hdiutil` attach/detach; macOS 27
      prints a deprecation notice for `hdiutil create/detach`, which still work).
- [x] `spctl` outputs captured from the installed apps and used as fixtures. A rejected app
      without `com.apple.quarantine` (melonDS, Azahar, Cemu, Eden here) starts without a word:
      the Gatekeeper screen now only appears for quarantined bundles.
- [x] Data roots compared with this Mac: RetroArch, PCSX2, Dolphin, PPSSPP (`~/.config`),
      Azahar match; **Eden** uses XDG folders on macOS (`~/.config/eden/qt-config.ini`), fixed.
- [x] Dry runs (`--prepare … --dry-run`) for Dolphin, Eden, Azahar, RetroArch: values look right;
      Dolphin keeps its native **Metal** renderer (it was switched to Vulkan), RetroArch keeps the
      **mfi** joypad driver with its own button numbers (it was switched to sdl2).
- [x] Metal probe: Apple M5 Pro, 3024×1964 @ 120 Hz, tier "High".
- [x] SDL3.dylib (3.2.30, universal) loads and initialises gamepads; rcheevos builds with clang.
- [x] RetroArch cores are now downloaded from the macOS buildbot (`apple/osx/<arch>`) as
      `.dylib` into `~/Library/Application Support/RetroArch/cores` (it was the Windows buildbot).
- [ ] Pad GUID dump with real controllers (`macos_raw` in `crates/gu-pads/src/guids.rs`).
- [ ] Installing an emulator from the catalogue on a Mac without it, and an achievement game.

Use a scratch library so the real setup is not touched:

```bash
GAMEUNITE_DATA_DIR="$HOME/GameUnite-m2-test" /Applications/GameUnite.app/Contents/MacOS/gameunite
```

## 1. Installing from the catalogue

- [ ] Start on a Mac without RetroArch, Dolphin and PCSX2 installed.
- [ ] Install RetroArch from GameUnite: the DMG is attached, `RetroArch.app` lands in
      `/Applications` (administrator) or `~/Applications` (standard account), and the image is
      detached (`hdiutil info` does not list it).
- [ ] Install Dolphin (DMG) and PCSX2 (tar.xz): the right `.app` is installed and its full
      executable path is recorded.
- [ ] Install over an existing emulator GameUnite installed: it is replaced. Install over one
      you installed by hand: GameUnite refuses with "already installed by you at …".
- [ ] Uninstall one: its `.app` is removed; the other bundles stay.

## 2. Gatekeeper

- [ ] Install a notarized build: no Gatekeeper screen appears.
- [ ] Install a non-notarized build: the step-by-step screen appears ("macOS blocks <emulator>
      because it is not notarized by Apple."), "Open Privacy & Security" opens the right pane,
      and "Try again" launches the emulator once.
- [ ] Launch a blocked emulator from GameUnite: the launch error screen shows the same steps.
- [ ] GameUnite never runs `xattr -d com.apple.quarantine` (check `log stream` or the code).

## 3. Configuration adapters

- [ ] Read the real data roots after a first start of each emulator: does GameUnite find
      RetroArch (`~/Library/Application Support/RetroArch/config`), PCSX2, Dolphin, PPSSPP
      (`~/.config/ppsspp`), melonDS (`~/Library/Preferences/melonDS`), RPCS3, xemu, Cemu,
      Azahar, Eden, Ryujinx, MAME, Flycast, DuckStation, Vita3K?
- [ ] Approve or correct each path in `crates/gu-emu/src/known.rs` (`installed_macos`).
- [ ] No emulator with a binary plist is written: it is "configure only".

## 4. Pads, quality and achievements

- [ ] With an Xbox, a PlayStation and a Switch Pro controller, run the E2 GUID dump tool on the
      Mac and fill `macos_raw` in `crates/gu-pads/src/guids.rs` (currently empty, never guessed).
- [ ] Install SDL3 from the bundle (`SDL3.dylib` loads) and map a controller in one emulator.
- [ ] Run the quality probe (ignored test `real_probe`): GPU name, unified memory and
      screen/Hz look right; the Apple Silicon family gives the expected E3 level.
- [ ] Play one achievement-enabled game: its achievements appear.

## 5. Nothing changed on Windows

- [ ] `cargo test --workspace`, `npm --prefix ui test` and a Windows install still work
      (CI or local).
