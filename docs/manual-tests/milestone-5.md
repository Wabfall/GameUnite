# Milestone 5: manual checks

Run on an ultrawide screen (3440 × 1440), then on a TV (1080p), with Xbox, PS4 and Pro Controller pads, then with the keyboard.

## Settings
- [ ] Menu → Settings… opens the screen; it is not available in Kiosk or Kid mode.
- [ ] LB / RB switch sections; B goes back.
- [ ] Language → Français: the UI reloads in French; switch back to English.
- [ ] Forced-kill delay set to 10 s: `settings.json` says so (`launch.killAfterS`), and a forced exit respects it.
- [ ] Video previews unchecked: no more videos on the home screen or the game page; sound "Always": previews have sound from the start.
- [ ] Start in full screen: on the next launch, GameUnite is full screen.
- [ ] Start with Windows checked: `GameUnite` value in `HKCU\…\CurrentVersion\Run`; GameUnite starts when you sign in; unchecked: the value is gone.
- [ ] Reset the settings: everything goes back to defaults, except the mode and the code.

## Library
- [ ] Consoles shown: hiding a system removes its games from search and the home screen; Y picks up a system, ↑ ↓ move it: the Systems tab follows after the import.
- [ ] Menu on a Steam game → "Leave out of GameUnite…": it disappears; it comes back after removing it from "Excluded PC games".
- [ ] Unreadable files: the list matches the log of the last import.

## Home
- [ ] Editor: A picks up a row, ↑ ↓ move it, A drops it; the home screen behind changes immediately.
- [ ] Add a "A collection" row (any collection), wide shape, 12 games: it appears.
- [ ] Add a "Custom filter" row: RPG genre, rating 4/5: the row only shows well-rated RPGs.
- [ ] Y deletes a row (with confirmation); the last row cannot be deleted.
- [ ] Back to the default home; `home.json.bak` keeps the previous one.
- [ ] `home.json` edited by hand (a row removed): the home screen follows within 2 s, without a restart.

## Themes and display
- [ ] Duplicate Salon ("My Salon"): the folder `%APPDATA%\GameUnite\themes\<id>\` exists.
- [ ] Blue accent: focused tiles, buttons and tabs turn blue, with readable text on top.
- [ ] Tile size 130 %, corners 0 %, blur 30 px: the UI follows without a restart.
- [ ] Font: a `.woff2` copied into the theme folder and declared in `theme.json` (`fonts.display`) is used for titles.
- [ ] `theme.css` with `.tile { outline: 2px solid red; }`: applied.
- [ ] `theme.json` broken by hand: "Unreadable theme" message, Salon is used.
- [ ] Density Large then Compact; text 130 %; 3 % margins on the TV: nothing is cropped, no horizontal scrolling.
- [ ] Delete the theme: back to Salon, the folder is renamed `<id>.deleted-<date>`.

## Controls
- [ ] Xbox controller: Favorite on X → Y takes "Sound"; hints show X for Favorite.
- [ ] Menu on R3: it opens when R3 is released on its own; Start does R3's former action (none).
- [ ] Back to the default buttons.
- [ ] Keyboard: Favorite on G; F no longer does anything; Enter, Esc and the arrows still work.
- [ ] "PlayStation" glyphs forced with an Xbox controller: hints show ✕ ○ △ □.
- [ ] Exit combo on LB + RB: two presses within 3 s close the game; Select + Start no longer does.
- [ ] Capture: 8 s without pressing anything closes the dialog without changing anything; Esc cancels.

## Events and About
- [ ] A `scripts\game-start\test.bat` script that prints `gameunite-toast: hello`: "Test" shows exit code 0 and "hello".
- [ ] About: version, open the configuration and log folders.
- [ ] Check for updates (updates disabled): "Updates are switched off" message.

## Installer
- [ ] `GameUnite_0.1.0_x64-setup.exe` installs without an administrator prompt, in `%LOCALAPPDATA%\Programs\GameUnite` (or the proposed folder), with a "GameUnite" Start menu shortcut.
- [ ] Uninstalling through Settings › Apps: `%APPDATA%\GameUnite` (settings, database) stays.
- [ ] The CI `gameunite-setup` artifact contains the same installer.
