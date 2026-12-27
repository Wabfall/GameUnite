# Using GameUnite

The details that the [README](../README.md) leaves out: command line, event scripts, collections, settings and themes.

## Command line

- `gameunite`: opens the UI (single instance).
- `gameunite --continue`: relaunches the last game played; the UI shows up when it ends.
- `gameunite --launch <system>/<file>` or `--launch steam:<appid>` (`epic:…`, `ubisoft:…`).
- `gameunite --resolve <game>`: prints the command, emulator and rule without launching.
- `gameunite --import`: refreshes the library (PC games, ROM folders, and ES-DE if you use it) without the UI.
- `gameunite --scrape all|system:<id>|<system>/<file> [--overwrite]`: runs the scraper without the UI.
- `gameunite --scraper-login [--dev]`: stores a ScreenScraper account (user name, then password, on two lines); `--dev` for developer credentials.
- `gameunite --list recent|favorites|collection:<name>|search:<text> [--limit N] --json`: for external tools (`launch` is the argument for `--launch`, `cover` the box art).

GameUnite is a windowed program, so from `cmd.exe` its output appears after the prompt: use PowerShell, a redirection or `start /wait`.

## Event scripts

Scripts live in `%APPDATA%\GameUnite\scripts\<event>\*.bat|.cmd|.ps1|.py|.exe`. They run in alphabetical order, without a window, for at most 10 s (`events.timeoutS`).

- Events: `startup`, `quit`, `game-start`, `game-end`, `library-updated`, `screensaver-start`, `screensaver-end`.
- Game scripts receive the game path, name, system and full system name as arguments, and the variables `GU_GAME_ID`, `GU_SYSTEM`, `GU_EMULATOR` and `GU_PLAYTIME_S` (at game end).
- A line `gameunite-toast: <message>` is shown in the UI. A `game-start` script that exits with code 2 cancels the launch.

## Collections, filters and modes

- Automatic collections: All games, Favorites, Recently played (50) and Multiplayer (3+ players). They can be hidden and always come first.
- Custom collections and filters: the quick menu (Menu button) adds a game to a collection and creates, renames, moves, groups, hides or deletes collections; "Save as a custom filter…" is in the filter panel. A home row is added with `{"type":"collection","collection":"<name>"}` in `home.json`.
- With ES-DE sync on, and only while ES-DE is closed, GameUnite rewrites `collections/custom-<name>.cfg` and `CollectionSystemsCustom` in `settings/es_settings.xml` (backups as `.bak-gameunite`). Nothing is written while ES-DE is running.
- Modes in `settings.json`: `interface.mode` (`full`, `kiosk`, `kid`) and `interface.code` (4 buttons). `kid.maxAge` and `kid.collections` restrict Kid mode. Edits are refused in Kiosk and Kid modes, and leaving them asks for the code (3 wrong attempts lock input for 30 s).
- Screensaver: `screensaver.delayMin` (10; 0 = never), `kind` (`video` or `slideshow`) and `source` (`all`, `favorites`, `collection:<name>`).
- Controls: Menu (options), Select (Surprise me), LT / RT (jump by letter). Keyboard: F10, R, Page Up / Page Down.

## Library management

- **Metadata editor**: Menu → "Edit the sheet…" on a game. Name, genre, players, rating (half stars), date (`DD MM YYYY` or a year), developer, publisher, description, kid-friendly and hidden. An edited field is locked (✎): re-imports and the scraper leave it alone; X restores it.
- **Hidden games**: "Hide this game" in the quick menu or the editor. "Show hidden games" shows them greyed out, with a "Hidden" label on their page. Never available in Kiosk or Kid mode.
- **Box art**: "Change the cover…" copies a screenshot, title screen, artwork… or "Fetch from the scraper" (box art only, overwriting). The previous image is kept as `.bak-gameunite`.
- **Scraper**: Menu → "Scraper…" or "Fetch info (scraper)" on a game, "Fetch info: <system>" on a system. Sources `scraper.sources` (default `screenscraper`, `launchbox`, `libretro`), regions `scraper.regions` (`fr`, `eu`, `us`, `wor`, `jp`), languages `scraper.languages` (`fr`, `en`), fields and media `scraper.fields` / `scraper.media`, `scraper.overwrite`, `scraper.duringGame`, `scraper.retryDays` (30). The ScreenScraper quota is respected (it stops 15 requests before the limit) and scraping resumes the next day; the queue also resumes after a game.
- **ScreenScraper account**: Scraper screen or `gameunite --scraper-login` (user), `--scraper-login --dev` (developer credentials). Stored in the Windows Credential Manager or the macOS Keychain, never in `settings.json` or the log.
- **Media**: written to `%APPDATA%\GameUnite\media\`, or to ES-DE's `downloaded_media` when ES-DE sync is on (store games always stay in GameUnite's folder).
- **Manuals**: a "Manual" button appears when the game has a PDF. LB / RB and ← → turn pages, LT / RT zoom (1 to 3), A toggles full page / full width, the directions scroll and B closes. Keyboard: arrows, Page Up / Page Down, `+` / `-`, Enter, Esc.

## Settings, themes and installation

**Settings** open from Menu → Settings… (Full mode only): Interface, Home, Theme and display, Controls, Launching, Library, Scraper, Screensaver, Modes and parental controls, Events and About. LB / RB switch sections, A edits, B goes back. Everything is saved to `settings.json`.

`settings.json` and `home.json` live in `%APPDATA%\GameUnite\` (or in `data\` next to the executable in portable mode, enabled by a `portable.txt` file). `home.json` can be edited by hand and the home screen reloads it within 2 seconds. A rejected file is reported and the previous home screen stays; `home.json.bak` keeps the previous version.

### Sounds, previews and sleep

- **UI sounds**: small synthesized sound effects (move, end of row, confirm, back, tab, menu, favorite, launch, error). `interface.uiSounds` (on by default) and `interface.uiSoundVolume` (0 to 100, default 60).
- **Preview carried into the game page**: pressing A on a game whose video is playing on the home screen opens its page without stopping or restarting the video; the video also keeps playing when you go back home.
- **Window in the background**: when another window comes to the front, GameUnite mutes its previews and sound effects (no double audio with a game).
- **Sleep during a game** (with `launch.pauseInterface`): 1.5 s after the game comes to the front, the WebView2 engine is suspended (no scripts, video or sound; less memory), the process switches to efficiency mode (EcoQoS) and the controller is only polled at 20 Hz, which is enough for the exit combo. Switching back to GameUnite during the game wakes it up, and so does the end of the game, before the window reappears.
- **Quitting**: B (circle) on the home screen goes up to the tab bar, then asks "Quit GameUnite?" (Cancel first); also Menu → Quit GameUnite.
- **Exit combo** (Select + Start twice within 3 s): tracked button by button, so a short press counts; a Windows beep on the first press during a game. The game gets a close request, is killed after `launch.killAfterS` seconds, and GameUnite comes back to the front. Back in GameUnite during a game, Menu → "Close the game" does the same.

### Themes

A theme is a folder `themes\<id>\` (in the configuration folder) containing:

- `theme.json`: name, version, author, colors (`#rgb` or `#rrggbb`), fonts, sizes in percent, corner radius, backdrop blur and dimming, row anchor, videos and animations;
- `theme.css` (optional), loaded after the base style;
- `.woff2`, `.woff`, `.ttf` or `.otf` fonts referenced by `fonts.display` / `fonts.text` (file names without spaces).

Minimal example:

```json
{
  "name": "My theme",
  "version": "1.0",
  "author": "Me",
  "colors": { "background": "#0b1426", "surface": "#15171d", "glass": "#2a2c36", "glassOpacity": 0.55, "text": "#f4f5f7", "accent": "#4da3ff", "accentText": "#0b0c10", "favorite": "#ff5a6e" },
  "fonts": { "display": null, "text": null },
  "sizes": { "tile": 100, "poster": 100, "system": 100 },
  "shapes": {},
  "radius": 100,
  "backdrop": { "blur": 18, "dim": 0.75 },
  "anchor": 55,
  "videos": true,
  "animations": "normal"
}
```

The built-in Salon theme can be duplicated from Settings › Theme and display to customize it. Deleting a theme only renames it (`<id>.deleted-<date>`); an unreadable theme is replaced by Salon with a message.
