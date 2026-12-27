# Manual test: M1, GameUnite runs games on macOS

What M1 adds: POSIX arguments and `.app` bundles, following and ending games, foreground
and App Nap, Keychain, Login Item, Steam/Epic/GOG paths.

## Checked on the Mac (2026-11-17, MacBook Pro M5 Pro, macOS 27.0.1)

Done by the agent with a scratch library (`GAMEUNITE_DATA_DIR`), the real ROM folder
(`~/Games/roms`, 206 games), ES-DE for macOS and the emulators in `/Applications`:

- [x] `cargo test --workspace` (with `HOME` isolated, see `docs/building.md`) and `npm --prefix ui test`
      pass; `cargo clippy --workspace --all-targets -D warnings` is clean.
- [x] Import: 13 systems and Steam's Crusader Kings III; `check-systems` resolves every system
      whose emulator works here (see below for RetroArch).
- [x] Commands: paths with spaces, parentheses, commas, `[`/`]` stay one argument; MAME's
      `%GAMEDIR%\;%ROMPATH%/x`, `%STARTDIR%=~/.mame` and nested quotes are covered by tests.
- [x] Launch and follow: Dolphin (GameCube) and Eden (Switch) start in their own process group,
      are followed to the end, play time counted; Dolphin quits cleanly (exit code 0).
- [x] Polite quit: `close_windows` reaches Eden through `NSRunningApplication`; Eden then shows
      its own "stop emulation?" question (GameUnite turns it off when it manages the pads), so
      the kill after `launch.killAfterS` is what ends it when unmanaged.
- [x] Steam: `steam://rungameid/1158310`, and the game is now found by its install folder
      (`pids_under` compared `\` against `/` before the fix).
- [x] RetroArch found here is an **Intel (x86_64) OpenGL build** while its cores are arm64: it
      crashes on any game (`dlopen` fails, then a segfault), outside GameUnite too. GameUnite
      now reports the mismatch before launching and picks another emulator where one works
      (NDS → melonDS). Fix on this Mac: install the universal RetroArch (`RetroArch_Metal.dmg`).
- [ ] Controllers: none was connected. Background reading (section 4) and glyphs remain.
- [ ] Keychain and Login Item (section 3): not run, they change the system.

The checklist below is the full manual test.

Use a scratch library so the real setup is not touched:

```bash
GAMEUNITE_DATA_DIR="$HOME/GameUnite-m1-test" /path/to/GameUnite.app/Contents/MacOS/gameunite
```

## 1. Existing emulation setup

- [ ] Start with ES-DE for macOS installed (or emulators installed by hand in
      `/Applications`), the ROM share mounted.
- [ ] Every system that has games appears; a game per system launches (RetroArch core,
      a standalone `.app`).
- [ ] A `.app` with spaces in its name and a ROM path with spaces and quotes launches
      (POSIX argument vector, no argument is split).
- [ ] The game stays running after GameUnite's own process list changes; when it quits,
      GameUnite comes back in front and the play time is counted.
- [ ] The exit combo ends the game: RetroArch quits itself; Dolphin gets a polite Quit
      (its save prompt appears if it would on a normal Quit).
- [ ] Leave a game in the background for 15 minutes: the exit combo still works (App Nap).
- [ ] Close the game window by hand: the session ends and GameUnite returns.

## 2. PC stores

- [ ] Steam games installed on the Mac are listed with their covers and launch with
      `steam://rungameid/...`.
- [ ] Epic through Heroic/Legendary and GOG Galaxy appear as far as S4 detects them; no
      Ubisoft, EA, Battle.net or Xbox entry (capabilities hide them).

## 3. Keychain and Login Item

- [ ] A ScreenScraper login is stored: Keychain Access shows `GameUnite`; it survives a
      restart and is not in `settings.json`.
- [ ] "Start with macOS" adds GameUnite to System Settings › General › Login Items, and
      switching it off removes it.
- [ ] A standard (non-administrator) account: emulators in `~/Applications` are found.

## 4. Controllers in the background

- [ ] With GameUnite in the background (TextEdit in front), press buttons: the exit combo
      and navigation still work. Write down whether macOS asks for Input Monitoring.
- [ ] Xbox, PlayStation and Switch Pro names map to the right glyphs.

## 5. Nothing changed on Windows

- [ ] Windows CI green (fmt, clippy, tests, e2e).
