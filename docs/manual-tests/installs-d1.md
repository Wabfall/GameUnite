# Manual test: installs D1 (Steam and the clients that only open)

Date: 12 November 2026. Steam through its own client, plus Ubisoft Connect, EA app,
Battle.net and the Xbox app (followed until S4's detection sees the game). Epic and GOG
installs inside GameUnite are D2.

Steps marked **for Wabfall** need a real store, a real client and a real game on his PC.
The others were run from the worktree's tests.

## 1. A small Steam game, from Install to Play — for Wabfall

- [ ] Settings › Stores: Steam is connected (Web API key) and "Show games I own but have not
      installed" is on.
- [ ] Consoles › PC: an owned Steam game that is not installed shows "Non installé".
- [ ] Open it: the game page shows "Installer sur Steam", the Steam library with the most free
      space and the free space left.
- [ ] Press Install: Steam's own install dialog opens, with Big Picture and the pad.
- [ ] Confirm with the pad: the game page switches to the progress block within a second
      ("Confirme dans Steam" until the manifest appears, then numbers, speed and time left).
- [ ] Back to the PC grid: the tile shows a dark veil, a ring with the percentage and stays
      non-interactive; the top bar shows the download icon and the count.
- [ ] Press X on the home (or click the top bar icon): the Downloads screen lists the game
      first, with its bar and figures, then the "In the queue" lines.
- [ ] When Steam finishes: the toast "Prêt à jouer" appears with its Play button, the tile
      becomes a normal tile and the game page shows Play.
- [ ] Play from GameUnite: Steam starts the game.

## 2. A game started then cancelled in Steam — for Wabfall

- [ ] Start an install of another owned Steam game from GameUnite.
- [ ] In Steam (Big Picture), cancel the download.
- [ ] Within a second the Downloads line turns "Failed" (`the install was cancelled`), and the
      tile shows the failure pill.
- [ ] Press Install again on the game page: the entry is retried (a new Steam dialog opens).

## 3. An Ubisoft game through Ubisoft Connect — for Wabfall

- [ ] Consoles › PC: an owned Ubisoft game that is not installed.
- [ ] Install: Ubisoft Connect opens on the game; the entry says "Installation dans Ubisoft
      Connect" with an indeterminate ring.
- [ ] Finish the install in Ubisoft Connect: within ten seconds the game turns installed, the
      toast appears and Play launches it through Ubisoft Connect.
- [ ] Cancel the install in Ubisoft Connect: the entry turns Failed after 24 hours ("not seen"),
      and can be retried.

## 4. GameUnite restarted mid-download — for Wabfall

- [ ] Start a Steam install, then quit GameUnite (Menu › Quit) while Steam downloads.
- [ ] Start GameUnite again: the Downloads screen shows the same item and its progress goes on.
- [ ] Do the same with an Ubisoft install: the entry resumes waiting for the client.

## 5. Removing a line — for Wabfall

- [ ] On the Downloads screen, "Retirer de la file" removes the line; Steam keeps downloading
      (the game becomes installed on the next import).
- [ ] "Gérer dans Steam" opens Steam's own downloads page.

## 6. Tests already run

- [x] `cargo test -p gu-downloads`: model, queue persistence, speed, Steam manifest parsing and
      tracking, client tracking, 24 h give-up.
- [x] `cargo test -p gu-app disks`: free space of a folder, drive choice.
- [x] `cargo test -p gameunite downloads`: manager start/tick/finish/report-once, queue actions.
- [x] `npm --prefix ui test`: ring values, status lines (French), tile states, overall ring.
- [x] `npm run e2e` → `downloads.spec.ts`: owned Steam game, Install, manifest written by the
      test, ring and percentage, Downloads screen, toast, tile becomes a normal game
      (with `GU_TEST_NO_OPEN=1`, no real Steam window).

## Not captured

The Steam manifests in `crates/gu-downloads/tests/fixtures/steam/` were written from the
documented `appmanifest_*.acf` fields (appid 1145360, library path `D:\SteamLibrary`), not
captured from a real download: `middle.acf` has `StateFlags` 1042 with 4.5 GB of 7.2 GB
downloaded, `done.acf` has `StateFlags` 4 and no bytes left. **For Wabfall**: capture a real
middle and a real end manifest during the test in section 1 and replace the fixtures if any
field differs.
