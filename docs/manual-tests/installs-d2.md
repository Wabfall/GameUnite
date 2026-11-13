# Manual test: installs D2 (Epic and GOG inside GameUnite)

Date: 12 November 2026. Epic games install through Legendary, GOG games through gogdl, with a
queue, pause/resume/cancel, updates and uninstall. No Epic Games Launcher nor GOG Galaxy is
needed on the PC.

Steps marked **for Wabfall** need his accounts and real games; the others were run from the
worktree's tests.

## 1. Signing in — for Wabfall

- [ ] Settings › Stores: "Connecter Epic Games" opens a GameUnite window on Epic's page; sign
      in; the window closes and the line says "Connecté".
- [ ] Same for GOG.
- [ ] "Se connecter avec un code depuis un téléphone": the hint shows the page to open on the
      phone; a code typed with the on-screen keyboard connects the store.
- [ ] The note "Via les outils open source Legendary / gogdl…" is visible, and no password was
      ever asked by GameUnite.
- [ ] Disconnect removes the tokens (`tools/legendary-config/user.json`,
      `tools/gogdl/auth.json`); the tools' folder is inside GameUnite's configuration.

## 2. Owned games — for Wabfall

- [ ] Consoles › PC lists the Epic games Legendary knows and the GOG games of the Galaxy
      database / Heroic, owned but not installed, with "Non installé".
- [ ] A game installed by the Epic launcher and also known to Legendary keeps launching through
      the Epic launcher (not twice in the list).

## 3. Installing a small Epic game — for Wabfall

- [ ] Open the game: the install panel shows the size to download, the folder
      (`<drive>\Games\Epic`) and the free space.
- [ ] "Changer de dossier" (Y) picks another folder; the next install uses it (settings.json,
      `pcGames.libraryDirs.epic`).
- [ ] Install: the game page shows the bar, downloaded size, speed and time left; the tile has
      its ring and the top bar its overall ring.
- [ ] Back on the Downloads screen the game is the current item; "Pause" stops the tool process.
- [ ] Quit GameUnite while paused, start it again: the line is still there; Resume continues
      where it stopped.
- [ ] Let it finish: the "Prêt à jouer" toast appears, the tile becomes a normal tile, Play
      starts the game through `legendary launch`.
- [ ] Start another Epic install while the first runs: the second waits in the queue ("En
      attente") and starts when the first finishes.

## 4. Installing a small GOG game — for Wabfall

- [ ] Same steps as section 3, with a GOG game; the folder is `<drive>\Games\GOG`.
- [ ] A GOG install and an Epic install run at the same time (one per store).
- [ ] Cancel ("Retirer de la file") during a download: the process stops, the game's folder
      under the GOG library folder is removed, the rest of the library is untouched.
- [ ] A real `gogdl download` of a small game and a real `legendary install`, with their output
      saved, to replace the fixture logs (`tests/fixtures/legendary/install.log`,
      `tests/fixtures/gogdl/download.log`) if any line differs.

## 5. Updates and uninstall — for Wabfall

- [ ] With an update pending, the tile shows the orange "Mettre à jour" pill and the game page
      an Update button.
- [ ] Update queues the game with `update: true` (`legendary update`, or `gogdl download`); at
      the end the pill goes.
- [ ] Uninstall from the game page removes the install (Legendary `uninstall -y`; GOG: the
      install folder) after the confirmation; the game turns "Non installé".

## 6. Pause while playing — for Wabfall

- [ ] Start a tool download, then play any game: the download pauses.
- [ ] Quit the game: the download resumes.
- [ ] Turn off "Mettre les téléchargements en pause pendant une partie": the download keeps
      running during the game.

## 7. Tests already run

- [x] `cargo test -p gu-install`: tool entries (`kind: "tool"`) are valid without systems and
      are not offered as emulators; a single-file `.exe` asset installs as is.
- [x] `cargo test -p gu-app store_auth`: Epic code from the redirect page, GOG code from the
      URL, typed code cleanup, tool folders, auth command arguments.
- [x] `cargo test -p gu-app stores`: tool caches and their TTL, CSV update column (quoted
      titles), update keys cache.
- [x] `cargo test -p gu-app pc_library`: folders per store, proposed folder, creation.
- [x] `cargo test -p gu-pcgames`: Legendary owned / installed lists, GOG installs from Heroic's
      file and `goggame-<id>.info`, launcher entry wins over Legendary's.
- [x] `cargo test -p gu-downloads`: Legendary and gogdl progress parsers, pause/resume,
      cancel deletes only a folder inside the library, failed process reports the last line.
- [x] `cargo test -p gameunite`: one tool download at a time per store, Epic and GOG side by
      side; queue actions.
- [x] `cargo test -p gu-library`: migration 0010 adds `update_available` without touching the
      existing rows; `set_updates` marks only PC games.
- [x] `npm --prefix ui test`, `npm --prefix ui run check`, `cargo clippy --workspace
      --all-targets -- -D warnings`, `cargo fmt --all --check`.

## Not captured

- The Legendary and gogdl logs in `crates/gu-downloads/tests/fixtures/` are representative lines
  written from the tools' sources (Legendary 0.21.1 `downloader/mp/manager.py`, gogdl 1.4.0
  `gogdl/dl/progressbar.py`), not captured outputs. **For Wabfall**: capture one real install of
  each and replace them if the format differs.
- The Legendary and GOG JSON fixtures are written from the tools' documented fields, not
  captured answers. **For Wabfall**: the real `legendary list --json`, `legendary
  list-installed --json` and Heroic's `gog_store/installed.json` can replace them.
- The phone fallback shows the sign-in URL and asks the code; the QR image itself is not drawn
  yet (documented in the PR).
- The release assets were checked on GitHub on 12 November 2026: Legendary 0.21.1
  (`legendary_windows_x64.exe`), gogdl 1.4.0 (`gogdl_windows_x86_64.exe`); their SHA-256 and
  size come from GitHub's release API digest.
