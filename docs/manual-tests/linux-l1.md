# Manual test: L1, GameUnite runs games on Linux

What L1 adds: Flatpak exports and AppImages from ES-DE's Linux rules, `SIGTERM` to end
games, gamescope detection, the Deck's pad names, Secret Service with an opt-in encrypted
file, XDG autostart, native and Flatpak Steam, Heroic (Epic and GOG).

Use a scratch library so the real setup is not touched:

```bash
GAMEUNITE_DATA_DIR="$HOME/GameUnite-l1-test" ./gameunite
```

The agent could run: `cargo test --workspace` and `npm --prefix ui test` on Windows,
`cargo check --target x86_64-unknown-linux-gnu -p gu-launcher`, and the Heroic format
checks against Heroic's public source. Everything below is **for Wabfall** on a Linux
desktop (Fedora/Ubuntu VM is fine) with Flatpak.

## 1. ES-DE style setup

- [ ] A `~/ROMs` tree (or an ES-DE gamelist configuration) imports; every system that has
      games appears.
- [ ] RetroArch and Dolphin installed as Flatpaks (`flatpak install --user flathub
      org.libretro.RetroArch org.DolphinEmu.dolphin-emu`) are found through
      `/var/lib/flatpak/exports/bin/...` or `~/.local/share/flatpak/exports/bin/...`.
- [ ] A game per system launches (RetroArch core, Dolphin).
- [ ] An AppImage in `~/Applications` without the exec bit starts (GameUnite sets it and
      writes the log line).
- [ ] The exit combo ends the game with `SIGTERM`; GameUnite comes back. Note what happens
      on GNOME and KDE (Wayland may refuse focus stealing: GameUnite can stay behind and a
      click brings it back).
- [ ] On a SteamOS/gamescope session the newest window is shown without forcing focus.

## 2. PC stores

- [ ] Steam native (`~/.local/share/Steam`, `~/.steam/steam`) lists installed games with
      covers; Proton games are listed and launch with `steam://rungameid/...`.
- [ ] Steam Flatpak (`~/.var/app/com.valvesoftware.Steam/.local/share/Steam`) is found and
      its games launch.
- [ ] Heroic native (`~/.config/heroic`) lists Epic and GOG installs; a game of each
      launches through `heroic://launch?appName=...&runner=legendary|gog`.
- [ ] Heroic Flatpak (`~/.var/app/com.heroicgameslauncher.hgl/config/heroic`) does the same.
- [ ] Owned GOG games from Heroic's library appear (installed or not).

## 3. Keyring, fallback and autostart

- [ ] With an unlocked keyring, a ScreenScraper login or Steam key is stored through Secret
      Service and survives a restart; nothing is in `settings.json`.
- [ ] With a locked/absent Secret Service, saving shows the question "No password keyring
      is unlocked... encrypted file..."; answering yes stores it in
      `$XDG_CONFIG_HOME/gameunite/secrets.bin`, with `secrets.key` in mode 0600.
- [ ] The value is read back after a restart; `secrets.bin` does not contain it in clear.
- [ ] "Start with Windows" (same label) writes
      `~/.config/autostart/gameunite.desktop` with `Exec=<path> --hidden` and removes it
      when switched off. From an AppImage, `Exec` uses `$APPIMAGE`.

## 4. Controllers

- [ ] A USB pad is seen in the background too (navigate, exit combo).
- [ ] On a Deck in Desktop Mode the built-in pad maps to Xbox glyphs ("Steam Deck
      Controller"), and with Steam Input as a virtual Xbox pad.
- [ ] Record the exact pad names seen with `evtest`/`jstest` if a glyph is wrong.

## 5. Nothing changed on Windows

- [ ] Windows tests and e2e pass (fmt, clippy, tests).
