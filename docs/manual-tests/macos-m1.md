# Manual test: M1, GameUnite runs games on macOS

What M1 adds: POSIX arguments and `.app` bundles, following and ending games, foreground
and App Nap, Keychain, Login Item, Steam/Epic/GOG paths. Everything below is **for Wabfall**
on the Mac; the agent could only run the Windows tests and a macOS `cargo check` of
`gu-launcher`.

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
