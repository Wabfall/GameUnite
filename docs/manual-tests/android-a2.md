# Manual checks: emulators and setup on Android (A2)

Automated checks already run: `cargo fmt --all --check`, `cargo clippy -p gu-app -p gu-install
-p gu-android --all-targets -j 1 -- -D warnings`, `cargo test -p gu-app -j 1`,
`cargo test -p gu-install -j 1`, `npm --prefix ui run check` and
`npm --prefix ui test -- --run --no-file-parallelism`. The Rust tests cover the Android setup
answers (SAF roots, official install channels, no BIOS import), and the interface tests cover
the Android step list, the channel defaults and the SAF folder answers. They touch no device and
no network.

**For Wabfall: this whole page needs a handheld, a ROM card and a PC for the streaming host.**

## Reset and first run

1. [ ] Reset the handheld to factory settings (or uninstall GameUnite, clear its data and its
       permissions). Install the A2 build from the APK or Obtainium.
2. [ ] Start GameUnite: the first-run setup opens on **Welcome**. It offers the language and the
       screen density, and no ES-DE, store, controller-order or graphics step appears.
3. [ ] **ROM folders**: press the picker button. Android shows its folder picker; choose the ROM
       folder on the SD card and confirm. Choose whether it holds several systems or one. Add a
       second folder to check "Add another folder". *(confirmation 1: folder picker)*
4. [ ] **Emulators**: for each system with games, the step lists the official channels from the
       catalogue (Play Store, F-Droid, APK). Keep the proposed channel and press **Do it**.
       *Count the system confirmations*: Play Store install screen, F-Droid install screen, or
       Android's installer for an APK (the APK is downloaded and its SHA-256 checked first).
       *(confirmation 2: store or installer)*
5. [ ] On the first APK install, Android says GameUnite may not install unknown apps: the
       explanation appears and the "install unknown apps" screen opens. Allow it, go back and
       press Do it again. *(confirmation 3: install unknown apps)*
6. [ ] **System files**: the step lists the missing BIOS files for the systems with games. No
       download button appears. Copy the files into the emulator's own folder by hand (Android
       does not let GameUnite write there), then press Do it.
7. [ ] **Accounts**: both are optional; leave them for Settings or sign in to ScreenScraper and
       RetroAchievements with the on-screen keyboard.
8. [ ] **Start-up**: turn on "Use GameUnite as home screen". Android asks which home app to use:
       choose GameUnite and confirm. *(confirmation 4: home app)*
9. [ ] Press the optional "Usage access" line: Android's usage-access screen opens. Grant it to
       GameUnite (or leave it off). *(confirmation 5: usage access)*
10. [ ] **Ready**: the summary lists the steps that ran and omits the desktop-only ones. Press
        **Do it** to reach Home; the systems imported from the picked folders are there.
11. [ ] Start a game: the emulator opens on it and Back returns to GameUnite. With usage access
        the play time matches the emulator's foreground time; without it, the time between
        leaving and coming back is counted.

Total system confirmations on a clean device: folder picker (1), store/installer per emulator (2),
install unknown apps once (3), home app (4), usage access (5).

## Checks that do not need a reset

- [ ] **Desktop unchanged**: on Windows the setup still shows Existing collection, Stores,
      Controllers and Graphics, and installs emulators through the desktop flow.
- [ ] **Re-run**: Settings > Setup > Run the setup again shows the same Android steps, with the
      already-picked ROM folders still in the library and no duplicate root.
- [ ] **Skip**: pressing Y on every step reaches the summary with the steps marked skipped; the
      setup does not reopen by itself on the next start.
- [ ] **BIOS by hand**: after copying a missing BIOS file into the emulator's shared folder,
      running the setup again reports that system as OK where the folder is in shared storage;
      otherwise it stays a by-hand checklist (this is the hardware-verified limit, not a guessed
      path).
- [ ] **Streaming host**: Settings > Remote play pairs with the PC (the A1 manual test), not the
      setup; no PC-store step appears on the handheld.
