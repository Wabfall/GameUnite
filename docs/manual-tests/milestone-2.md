# Milestone 2: manual checks

Run with `target/release/gameunite.exe` (`npm run tauri build -- --no-bundle`) on a PC with a real library, ES-DE closed unless stated otherwise.

## Launching
- [ ] One game per system launches from its page with ES-DE's emulator (`gameunite --resolve <system>/<file>` gives the same command as ES-DE).
- [ ] Alternative emulator: chosen on a game's page, then on its system's page; "Default" goes back to the system's choice. After closing GameUnite, ES-DE shows the same choices (`<altemulator>`, `<alternativeEmulator>`).
- [ ] Multi-disc game (`.m3u`): the discs are not listed; "Disc: …" starts the chosen disc.
- [ ] PS3 in a `.ps3` folder, Wii U in a folder (`<folderlink>`) and Xbox 360 in GOD format launch.
- [ ] PC games: a Steam, an Epic and a Ubisoft game launch; the session lasts until the game (not the launcher) closes; play time is counted.
- [ ] Missing emulator (rename an executable): error screen with the paths tried and the other emulators; "Try with …" launches without changing the saved choice.
- [ ] Quick exit (a crashing game or a corrupt ROM): exit code (hexadecimal for a crash), last lines of the emulator's log when it exists (Eden, Cemu, RPCS3…), "Open the log".

## During and after a game
- [ ] Select + Start twice closes Dolphin, PCSX2, Eden, Azahar, Cemu, RPCS3, xemu and Xenia (window first, then forced kill after 6 s); it does not close RetroArch; a PC game is closed (12 s).
- [ ] The combo with LB or RB held does nothing (Moonlight's combo).
- [ ] The controller does not move GameUnite during the game; video previews are stopped.
- [ ] End of game: GameUnite comes back to the front (even when launched from Steam Big Picture or with another program in front), "Session over · duration / Total" panel, the game is first in "Continue" and has the focus.
- [ ] `launch.minimizeOnLaunch: true` in `settings.json`: the window minimizes on launch and comes back at the end.

## Event scripts
- [ ] `%APPDATA%\GameUnite\scripts\game-start\<script>.bat` and `game-end\<script>.bat` calling a "game mode" helper: same behavior as the streaming host's preparation commands.
- [ ] A `game-end` script that prints `gameunite-toast: save synced`: the line appears in the end-of-game panel.
- [ ] A `game-start` script that exits with code 2 prevents the launch and shows its message.
- [ ] A script that runs too long (> 10 s) is stopped and logged; GameUnite does not hang.

## Command line and streaming
- [ ] `gameunite --continue` relaunches the last game with the window hidden; at the end, GameUnite shows up on that game.
- [ ] `gameunite --launch steam:<appid>` while GameUnite is open: the first instance launches the game.
- [x] `gameunite --list recent --json` (from PowerShell or Python): JSON with `launch` and `cover`.
- [ ] Streaming host applications "GameUnite" (`gameunite.exe`) and "Continue" (`gameunite.exe --continue`): from a laptop and a phone, the virtual Xbox 360 controller navigates and launches, and the combo closes the game.

## ES-DE
- [ ] After a game and a favorite, `gamelists/<system>/gamelist.xml` contains `playcount`, `lastplayed`, `playtime` and `favorite`; `gamelist.xml.bak-gameunite` exists; entry order and unknown fields are unchanged (compare with `git diff --no-index`).
- [ ] ES-DE open during a game launched by GameUnite: nothing is written while ES-DE runs, everything is written within a minute after it closes.
- [ ] A game removed from the ROM folder disappears from the lists and comes back with its play time when it is put back.
- [ ] A week of use without ES-DE (the milestone's criterion).
