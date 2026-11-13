# Manual checks: first-run setup (S3)

Automated checks already run: the setup state (resume, skip, failure, existing install), the
ROM folder probe within its time budget, the "start from scratch" folders, the per-step
information (ES-DE, emulators, BIOS, summary), the flow helpers, `--setup`, and the two
end-to-end runs on a clean data folder: A (Enter) all the way imports `Games/roms` and lists
SNES and GBA, Y at every step reaches the summary and the settings show the skipped count.

- [x] **Agent**: `cargo test -p gu-app setup` (33 tests) passes, `npm --prefix ui test`
      passes, `npm run e2e -- setup` passes on Windows.
- [ ] **1. Clean Windows VM (or new local account), controller only.** A USB drive with
      SNES, GBA, PS1 CHD and PS2 ROMs, a controller: install GameUnite, go through the setup
      with the controller only, time it from the end of the installer to the first game
      running. Target: under 10 minutes. Write the time and the longest steps. *(for Wabfall)*
- [ ] **2. Same over Moonlight** from another device: the setup is readable, the controller
      reaches every step, and "Start from scratch" shows the created path. *(for Wabfall)*
- [ ] **3. ES-DE user upgrading**: the setup does not open by itself; Settings › Setup ›
      Run again shows ES-DE found and its games already imported. *(for Wabfall)*
- [ ] **4. Interrupted setup**: close the window at the emulators step, open GameUnite again:
      it resumes on that step. *(for Wabfall)*
- [ ] **5. ROM drive removed**: unplug the drive and restart: the setup opens on the ROM step
      only. *(for Wabfall)*
- [ ] **6. Start from scratch**: folders created under `<drive>\Games\roms`, `_info.txt` in
      each, and no `_info.txt` imported as a game. *(for Wabfall)*

## Known limits

- Guided emulator installs (an executable downloaded by the user from the editor's page) are
  not queued by the setup: they stay listed in Settings › Emulators. Direct installs are
  queued in the background.
- The ROM step adds a folder by typing its path (or clicking "Add another folder"), not with
  the full controller folder picker of S1; S1's picker stays available in Settings › Library.
