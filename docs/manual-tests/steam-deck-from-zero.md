# Manual test: a Steam Deck from zero (L3)

What L3 adds: GameUnite in Steam as a non-Steam game with its artwork, the Steam Input
template, Gaming Mode behaviour, SD cards and EmuDeck layouts, and the AppImage release.

The agent ran the Windows tests and the new unit tests (binary VDF round-trip on an
anonymised fixture, shortcut fields and backup, XDG/Steam Input paths, Linux mounts and
discovery with a fake machine). Everything below needs a real Deck (SteamOS in a VM is enough for
the first steps), and nobody has done it yet. If you have one, any part of this list helps:
tell us how far you got in a [device report](https://github.com/Wabfall/GameUnite/issues/new/choose).

Start with a Deck (or a new SteamOS user after a factory reset) with **no emulator** and an
SD card holding ROMs in a random layout.

## 1. Get the AppImage in Desktop Mode

- [ ] Download the `GameUnite_<version>_amd64.AppImage` from the GitHub release, put it in
      `~/Applications`, start it (chmod is done by GameUnite when it launches an AppImage).
- [ ] The distribution is new enough for the AppImage (Ubuntu 22.04-equivalent); no missing
      library.
- [ ] The release page has the AppImage, its `.sig` and `latest.json` with `linux-x86_64`.
- [ ] Install the previous release, then update from inside GameUnite through the updater.

## 2. Setup and first game, in Gaming Mode

Switch to Gaming Mode after this step; use only the Deck's controls.

- [ ] GameUnite starts full screen in gamescope.
- [ ] The setup runs: welcome, Roms (the SD card and EmuDeck's `Emulation/roms` are found
      first), emulators, BIOS, players, quality (1280×800), accounts, start-up.
- [ ] PCSX2, Dolphin and RetroArch install as Flatpaks from GameUnite (no password).
- [ ] The summary offers "Add GameUnite to Steam" when Steam is installed; it refuses while
      Steam runs and says to close it or use Desktop Mode.
- [ ] A first game per system starts, with the right controls; the exit combo (Select +
      Start) returns to GameUnite with no click; sleep and wake during a game work.
- [ ] Time from the first start of GameUnite to the first game: **under 10 minutes**.

## 3. Steam library and artwork

- [ ] With Steam closed, "Add GameUnite to Steam" writes `shortcuts.vdf` for every account,
      keeps the previous ones, and leaves a `shortcuts.vdf.bak-<date>`.
- [ ] In Gaming Mode GameUnite appears in the library with its cover; the title and hero
      images are Steam's defaults until `hero.png` and `logo.png` are added to
      `src-tauri/steam-artwork/`.
- [ ] Starting it from Steam starts GameUnite.

## 4. Steam Input template

- [ ] Export the layout of Step L3.2 by hand (left touchpad: mouse off; right touchpad:
      scroll; L4/R4: page left/right; L5/R5: `Select + Start`; Steam + B unchanged), copy it
      to `src-tauri/steam-input/gameunite.vdf`.
- [ ] After `install_template_in`, it appears under "Templates" in the controller settings;
      pick it once and check every button in Gaming Mode.

## 5. SD card and EmuDeck

- [ ] `~/ROMs`, `~/Emulation/roms`, `/run/media/deck/<label>`, `/run/media/<label>` and
      `<mount>/Emulation/roms` are probed; EmuDeck's folder wins when present.
- [ ] Flatpak apps, AppImages in `~/Applications`, `~/AppImages`, `~/.local/bin`, `~/bin`,
      `<mount>/Emulation/tools` and `PATH` are searched for existing emulators.
- [ ] EmuDeck's folder names are recognised (ES-DE ids and S1 aliases).
