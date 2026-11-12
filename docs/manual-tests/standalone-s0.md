# Manual checks: built-in system definitions (S0)

Automated checks already run (tests below): the catalog is valid, every command points to a
known emulator, a PC without ES-DE gets the built-in systems and find rules, ES-DE custom
systems and user overrides are layered, and the one-time migration writes overrides and a
database backup.

- [ ] **PC without ES-DE** (new Windows local account or VM): start GameUnite, use a ROM folder
      with SNES, PS1 and PS2 games, install the emulators from Settings › Emulators (E1). Every
      system appears and every game launches. *(for Wabfall: needs a clean Windows account/VM)*
- [ ] **Existing ES-DE user**: take a screenshot of the systems list before and after the
      update. A game with a per-game emulator choice still launches with that emulator, play
      time and favorites are intact, and the migration log (Settings › Library warnings, or
      `%LOCALAPPDATA%\GameUnite\logs`) lists the systems kept from ES-DE. *(for Wabfall)*
- [ ] **User override adds an extension**: write `%APPDATA%\GameUnite\systems\mine.json` with
      `[{"id":"snes","addExtensions":[".bs"]}]`, re-import, and check the `.bs` file appears.
      The systems editor shows the "Custom" badge next to SNES. *(for Wabfall)*
- [ ] **Broken override file**: put invalid JSON in a `systems\*.json` file, restart: the log
      has a warning and every other system still loads. *(for Wabfall)*
- [ ] **ES-DE uninstalled after the migration**: remove the ES-DE install, restart GameUnite:
      the systems and their emulator choices do not change. *(for Wabfall)*
