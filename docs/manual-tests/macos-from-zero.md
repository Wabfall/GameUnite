# Manual test: M3, macOS from zero

What this decides: a standard macOS user account with nothing installed for it can go
from the GitHub release to a game running in under 10 minutes, with a controller only,
ROMs on the NAS share mounted through Finder (SMB), and the emulators installed into
`~/Applications` because the account is not an administrator.

**For Wabfall only. The agent cannot run any of this**: it needs Wabfall's Mac, the new
"GameUnite test" account, the controller and the NAS share. Every time, result and problem
line below is blank on purpose; none of it was invented or copied from another machine.

## What is already prepared

- **M1** (merged): `.app` launching by inner executable, following and ending games, polite
  quit then kill, foreground, App Nap, Keychain, Login Item, Steam/Epic/GOG paths, controllers
  in the background.
- **M2**: macOS downloads in the emulator catalogue, DMG/zipped `.app` installs into
  `/Applications` then `~/Applications`, the Gatekeeper explanation without removing the
  quarantine, macOS data roots and adapters, SDL3, pad GUIDs, the Metal probe, achievements.
- **M3.1**: the universal, ad-hoc signed, not-notarized DMG and its updater archive built by
  the release job and attached to the GitHub release.
- **M3.2**: the first-run setup answers on macOS: `~/ROMs`, `~/Documents`, `~/Games`, every
  `/Volumes` share (including SMB mounts), emulators in `/Applications`, `~/Applications`
  and Homebrew's Caskroom, plus the Login Item. The OpenEmu importer reads OpenEmu's
  `Library.storedata` when one exists (titles, ROM paths, rating, favorites, play counts and
  times, cover art); it never writes to OpenEmu's library.
- **M3.3**: this checklist. Running it, writing the times and fixing what blocks is the test.

## 1. Before the clock

- [ ] Create a **Standard** account named "GameUnite test" (System Settings › Users & Groups ›
      Add User, account type not administrator) and log in to it. Standard is required so that
      GameUnite cannot write to `/Applications` and must use `~/Applications`.
- [ ] Mount the NAS ROM share through Finder: Go › Connect to Server,
      `smb://<nas>/<share>`, a registered NAS user; it must appear under `/Volumes/<share>`.
      Keep it mounted for the whole run.
- [ ] Connect one controller and write down its name. It will be player 1.
- [ ] Write down the Mac (model, chip, macOS version), the share path, the DMG version/build,
      and which emulators already exist in `/Applications` (another account may have installed
      some; do not remove them). Make sure at least one missing emulator is installed during
      the setup, to exercise `~/Applications`; if all of them are already in `/Applications`,
      write that this part was not exercised.
- [ ] Confirm the account has no `~/Applications/GameUnite.app`, no
      `~/Library/Application Support/GameUnite` and no emulator in `~/Applications`.
- [ ] Keep a text file or a notes window open for times, exact error text and log paths.

## 2. Timing

The clock starts when you **open the DMG** (the download is not timed; network speed is not
GameUnite's). It stops when the **first game is on screen**. Set a phone timer or write the
wall-clock time of each step; `mm:ss` below is elapsed time since the start.

| Step | Target | Time (Wabfall, mm:ss) | Notes |
|---|---|---|---|
| Setup start: open the DMG, drag to `~/Applications`, eject | — | | |
| First launch refused, Open Anyway, app starts | — | | |
| Welcome | — | | |
| Existing collection (or skipped) | — | | |
| ROM folders, including the SMB share | — | | |
| Stores | — | | |
| Emulators (found and installed) | — | | |
| BIOS | — | | |
| Players | — | | |
| Quality | — | | |
| Accounts | — | | |
| Startup | — | | |
| Summary | — | | |
| First game on screen | — | | |
| **Total to first game** | **under 10:00** | | |

Per-step targets are not prescriptive: the plan's target is the total. The steps after the
first game (exit, second system, achievements, sleep/wake, Moonlight) are quality checks and
are not part of the 10-minute total.

## 3. Install and allow the app

- [ ] **Download.** From the new account, download the universal `.dmg` of the latest GitHub
      release (the asset produced by the M3.1 release job). Observe: the file downloads and
      opens; write down its exact name and version. If it fails, record the time, the browser
      error, and whether the asset is universal (`lipo -archs` on the inner executable).
- [ ] **Open and drag.** Open the DMG, drag GameUnite to the Applications folder. As a
      standard account, Finder must offer and accept the home Applications folder; verify with
      Finder › Go › Home › Applications, or `ls -d ~/Applications/GameUnite.app`. Observe: no
      administrator password is asked and the app is not in `/Applications`. On failure, write
      down the time, the exact Finder dialog, and the destination actually used.
- [ ] **Eject.** Eject the DMG; `hdiutil info` no longer lists it. On failure, write the time
      and the mount point still shown.
- [ ] **First launch refused.** Launch `~/Applications/GameUnite.app`. Observe: macOS refuses
      once with its Gatekeeper text. Write down the exact title and body, the time, and a
      screenshot. Also record `xattr -l ~/Applications/GameUnite.app` (read only; never remove
      the quarantine) and `spctl --assess --type execute -vv ~/Applications/GameUnite.app`.
- [ ] **Allow once.** System Settings › Privacy & Security › "Open Anyway", authenticate, then
      Open. Observe: the button exists, the app starts once, and the dialog says what it will
      do. On failure, write the exact text, the time, and whether the button was missing.
- [ ] **Second launch.** Quit and start GameUnite again. Observe: no more refusal. If it asks
      again, write the exact dialog and the time.

## 4. First-run setup, controller only

From the first setup screen to the summary, use the controller only. If a step cannot be done
with the pad, that is a problem: write down the step, the time lost and what the keyboard or
mouse had to do.

- [ ] **Welcome.** Observe: the pad moves the focus and changes language, density and
      fullscreen; the labels fit. On failure, write the step, time, the control that did not
      respond and the screen.
- [ ] **Existing collection.** On this fresh account nothing should be found, so the step may
      be hidden. Observe: if it shows, what it claims to have found (ES-DE, Playnite,
      LaunchBox, RetroBat, Pegasus, OpenEmu). Write down the path it reports; nothing from another
      account should appear. If it is hidden, write "skipped (nothing found)".
- [ ] **ROM folders.** Observe: the candidates include `~/ROMs`, `~/Documents`, `~/Games`, every
      `/Volumes/<name>` that is not the system volume, and the NAS share, with per-system
      counts. Select the NAS share (or the ROM folder inside it) and let the scan finish;
      check that a second folder can be added with the pad. On failure, write the candidate
      list, the chosen path, the counts, the scan time and whether the share was missing.
- [ ] **Stores.** Observe: nothing is detected on this account (Steam, Epic and GOG live in
      each user's home), no Ubisoft/EA/Battle.net/Xbox entry appears, and the toggles can be
      changed with the pad. Write down any store wrongly detected as present, the time, and
      the log lines if the step fails.
- [ ] **Emulators.** Observe: what is found in `/Applications`, `~/Applications`, Homebrew's
      Caskroom and OpenEmu; install the missing ones from the setup. Each installed `.app`
      must land in `~/Applications` (standard account), the DMG must be detached, and a
      non-notarized emulator must show the M2 Gatekeeper screen with "Open Privacy &
      Security" and "Try again". Write down each emulator, its final path, its install time,
      and the exact Gatekeeper text if it appears.
- [ ] **BIOS.** Observe: the systems that need system files, the state shown, and an import
      from a folder on the Mac or the share (copy only, nothing moved). On failure, write the
      folder, the systems left in "missing" and the exact message.
- [ ] **Players.** Observe: the controller is listed once, with the right name and glyphs, and
      can be made player 1 with the pad. Write down whether macOS asked for Input Monitoring
      and whether the pad still works with GameUnite in the background (M1.5). If the pad is
      missing or doubled, write the time, the pad name and the log lines.
- [ ] **Quality.** Observe: the GPU, memory, screen resolution and Hz, and the automatic tier
      match the Mac; the widescreen toggle works with the pad. If they are wrong, write the
      exact values shown, the time and the probe lines in the log.
- [ ] **Accounts.** Observe: the step is informative (ScreenScraper and RetroAchievements not
      connected) and says they can be set later in Settings; no typing is needed. If it asks
      for the keyboard, write the time lost and what it asked.
- [ ] **Startup.** Observe: "Start with macOS" registers the Login Item and fullscreen can be
      toggled with the pad; afterwards System Settings › General › Login Items shows GameUnite
      and switching it off removes it. Write down the time and the exact label if it still says
      "Windows".
- [ ] **Summary.** Observe: the skipped count and the finish button; the pad finishes the
      setup. Write down the time. If it does not finish, write the skipped count, the time and
      the exact message or log line.
- [ ] **First game.** From the library, start a game from a system whose emulator was found or
      just installed; stop the clock when the game is on screen. Observe: no Gatekeeper block
      at launch, the game gets the pad, and GameUnite is still running. Write down the system,
      the game, the emulator, and the total time. On failure, write the last screen, the exact
      error, and the log path from section 6.

## 5. After the first game

- [ ] **Exit combo.** In the game, press the exit combo (Select + Start twice by default).
      Observe: RetroArch quits itself, Dolphin gets a polite Quit (with its save prompt if it
      would normally show one), the game ends, and GameUnite is in front again within a
      second. Write down the game, the combo, the time to return, and whether the play time
      was counted. If the combo does nothing, write the game, the pad, the elapsed time and
      the log lines.
- [ ] **Return.** With GameUnite in front, check the game page shows the play time and the
      recap/row is updated. If the app came back behind another window or with an animation
      glitch, write the time, what was in front and the log.
- [ ] **Second system.** Start a game from another system with a different emulator (for
      example Dolphin after RetroArch), use the exit combo, and return. Observe: the same
      behavior, the right emulator, and its own play time. Write down the system, the
      emulator, the time to launch and the time to return; on failure also the exact error and
      the log path.
- [ ] **Achievements.** In Settings › Achievements, connect a RetroAchievements account (this
      is after the timed part, so the keyboard may be used; write down if it was needed), then
      start an achievement-enabled game and unlock one achievement. Observe: the achievement
      appears on the game page at return, the row is right, and a German/French translation or
      ROM hack shows no error (unknown hash). Write down the game, the achievement, and the
      hash/state shown if it fails, with the time and the log lines.
- [ ] **Sleep and wake during a game.** Start a game, then put the Mac to sleep (Apple menu ›
      Sleep, or close the lid on a laptop), wait at least ten seconds, and wake it. Observe:
      the game is still running, GameUnite still watches it, the exit combo still ends it, the
      app is in front after the return, and the play time is plausible. Write down the game,
      the sleep duration, the timestamps, and any "quit unexpectedly" dialog; on failure also
      the exact text and the Console lines.
- [ ] **Optional: Moonlight from the Mac.** If the Mac can be a streaming host (Sunshine or
      Apollo installed for this account) and another device has Moonlight, pair the device,
      stream the Mac, and open GameUnite. Observe: the interface is readable at the streamed
      resolution, the client's controller reaches the menus and the exit combo, and the return
      to GameUnite is clean. Write down the resolution/Hz, the latency and the host/device
      used, or write "not run (no host)"; on failure also the time and the streaming logs.

## 6. When something fails

For every failure write down, in this order:

1. the step and the elapsed time (`mm:ss`) when it happened;
2. the exact error text or dialog, and a screenshot;
3. the log path and the lines around the failure.

Locations to look at on macOS:

- `~/Library/Caches/GameUnite/logs/` — GameUnite's own logs (today's files).
- `~/Library/Application Support/GameUnite/` — `setup.json`, `settings.json`,
      `gameunite.db`; copy them before changing anything.
- Console.app, search `gameunite`, or from Terminal:
      `log show --last 15m --predicate 'process == "gameunite"' --style compact`.
- `~/Library/Logs/DiagnosticReports/` — crash reports.
- Gatekeeper: `spctl --assess --type execute -vv ~/Applications/GameUnite.app` and
      `xattr -l ~/Applications/GameUnite.app` (read only; GameUnite must never remove the
      quarantine).
- A silent launch crash: run `~/Applications/GameUnite.app/Contents/MacOS/gameunite` from
      Terminal and copy its output; use this only to capture the log, not for the normal
      test.
- Emulators: their own log or Console output, with the version shown in GameUnite.
- Streaming: the host's log (Sunshine/Apollo) and Moonlight's log on the other device.

## 7. Problems found

One line per problem, in the order found. Leave the table empty until the run. The commit
column takes the fix's commit on the M3 branch; **a fix never goes in without a test**, and
the whole checklist is rerun from a fresh "GameUnite test" account (or a reset: remove
`~/Applications/GameUnite.app`, `~/Library/Application Support/GameUnite`,
`~/Library/Caches/GameUnite`, the Login Item, then log out and in) until **Total to first
game is under 10:00**.

| # | Step | Problem (time lost, exact text, log file) | Commit |
|---|---|---|---|
| | | | |
| | | | |
| | | | |
| | | | |
| | | | |

Status: not run. Results, times and problem lines stay blank until Wabfall runs this on the
Mac with the new standard account.
