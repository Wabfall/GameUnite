# Installing store games and remote play through Moonlight

Date: 12 November 2026. Status: design, to be validated with the mockup (four screens: library with install states, game page, Downloads, remote play on the Mac; Claude canvas "GameUnite installs and remote play"), then broken into implementation plans. Extends the standalone plan (S4, store accounts) and replaces section 7.4 of the cross-platform plan (PC games on Android).

## 1. Summary

Two features that make GameUnite feel like a console:

1. **Installing games from GameUnite.** A game the user owns but has not installed (S4) gets an "Install" button. GameUnite downloads it, with a progress bar on the tile, on the game page and in a Downloads screen, then the tile turns into a normal game: "Ready to play". Steam, Epic and GOG go as far as their tools allow; the other stores open their client and GameUnite follows the install.
2. **Remote play through Moonlight.** On a Mac, a Linux machine, a Steam Deck, an Android device (or a second Windows PC), the games of the main PC show up in the library with a small **Moonlight badge**. Pressing Play wakes the PC if needed, starts the game on it and opens the stream in one smooth move; quitting the game ends the stream and brings GameUnite back with the usual session card.

## 2. Installing games

### 2.1 What the user sees

| Place | Not installed | Queued | Downloading | Paused / error | Done |
|---|---|---|---|---|---|
| Tile | dimmed art, small "download" glyph | glyph + "In queue" | progress ring around the glyph, percentage | ring stopped, "Paused" / "Error" | normal tile, "New" dot until first played |
| Game page | **Install** (size, destination) | Cancel | progress bar with size, speed, time left; Pause, Cancel | Resume, details | **Play** |
| Top bar | — | download icon with count | icon with a thin progress ring (overall) | icon in orange | — |
| Downloads screen | — | ordered queue | first line large with art, bar and figures | same, with the reason | "Completed" list, Play from there |
| Notification | — | — | — | — | toast "Ready to play: <game>" with A = Play |

Rules:
- The **Install** button shows the download size when the store gives it, the destination drive with its free space, and refuses when space is missing (with the shortfall).
- Destination: one library folder per store, chosen once (setup step "Your games on PC" or the first install): proposed on the drive with the most free space, e.g. `D:\Games\Epic`, `D:\Games\GOG`; Steam keeps its own library folders.
- Queue: one download at a time per store; the order of the GameUnite queue is editable (X on a line = move to top). Steam manages its own queue and is shown as is.
- Installing never blocks the interface; games keep launching while downloads run (with a setting "Pause downloads while playing", on by default).
- Uninstall from the game page's menu (confirmation, size freed).

### 2.2 How each store installs

| Store | Install | Progress | Pause / cancel | Account |
|---|---|---|---|---|
| **Steam** | `steam://install/<appid>`: Steam shows its install dialog once (Big Picture shows it controller-friendly), the user confirms there | read from `steamapps/appmanifest_<appid>.acf` while it downloads (`BytesDownloaded` / `BytesToDownload`, `BytesStaged` / `BytesToStage`, `StateFlags`), polled every second | through Steam (`steam://open/downloads`); cancel = `steam://uninstall/<appid>` | none (the Steam client is signed in) |
| **Epic** | **Legendary** (open-source Epic client, GPL-3.0, used by Heroic): `legendary install <app> --base-path <dir> -y` | parsed from Legendary's progress lines (percentage, downloaded size, speed, time left) | pause = stop the process, resume = start it again (Legendary resumes); cancel = stop + delete the partial folder | Epic sign-in once (section 2.3) |
| **GOG** | **gogdl** (Heroic's GOG downloader, GPL-3.0) | parsed from gogdl's progress output | same as Epic | GOG sign-in once (section 2.3) |
| Ubisoft Connect, EA app, Battle.net, Xbox app | the store's URI opens its client on the game | no percentage: indeterminate bar "Installing in <store>", the game turns ready when S4's detection sees it | in the store's client | none |

Legendary and gogdl are downloaded on demand like emulators (E1: catalogue entry with official source, version, SHA-256, licence), into GameUnite's tools folder. They talk to the stores with the official launchers' client identifiers, which the stores do not document for third parties; Heroic, Lutris and Playnite extensions work this way in the open. **Decision (12 November 2026): GameUnite does it too, opt-in**: the Epic and GOG install backends are off until the user connects the account, and the connection screen says plainly that it goes through these open-source tools.

### 2.3 Signing in to Epic and GOG

- The sign-in page of the store opens in a GameUnite window (Tauri webview) pointed at the store's own login page; GameUnite never sees the password, only the authorisation code returned on the redirect, which Legendary / gogdl exchange for tokens.
- On a TV: the same page, with the on-screen keyboard and the pad as a pointer; or "Sign in on your phone": a QR code to the store's login page on the phone, then the code shown by the store is typed on the TV (Epic shows it as a JSON page: GameUnite asks only for the 32-character code).
- Tokens stay where Legendary and gogdl keep them, inside GameUnite's tools folder (not in the user's own Legendary/Heroic config, to avoid conflicts); "Disconnect" deletes them.
- Owned games then come from these tools too (`legendary list --json`, gogdl's library), so Epic and GOG owned lists no longer depend on Heroic or Galaxy being installed (S4's local readers stay as a fallback).

### 2.4 Updates

Games installed by Legendary or gogdl get update checks at start-up (once a day): an "Update" badge on the tile and a line in Downloads. Steam and the other clients update their games themselves.

## 3. Remote play through Moonlight

### 3.1 Roles

- **Host**: the Windows PC with the games, running GameUnite and Apollo or Sunshine (Wabfall's setup today).
- **Client**: GameUnite on a Mac, a Linux machine, a Steam Deck, an Android device, or another Windows PC, with Moonlight installed and paired with the host (Moonlight's own PIN pairing, done once in Moonlight).

### 3.2 GameUnite link

The host's GameUnite offers a small local service, off by default (Settings › Remote play › "Let other devices play my games"):
- announced on the LAN through mDNS (`_gameunite._tcp`), HTTPS with a certificate created at first start;
- **pairing**: the client finds the host, the host's screen (or its notification) shows a 6-digit code, the user types it on the client; both keep each other's certificate;
- **library**: the host lists what it shares (PC games installed, and emulated games of the systems marked "streamable", by default the heavy ones: PS3, Switch, Wii U, Xbox 360, PS2 if the client is a phone), with names and images (served from the host's media folder, cached by the client);
- **play**: "launch next session: <game>", then the client starts Moonlight; **quit**: ends the game on the host; **status**: is a game running, which one;
- **install** (bonus): the client can start an install on the host and sees its progress (section 2) on its own Downloads screen;
- **wake**: the host's MAC address is kept at pairing; the client sends Wake-on-LAN and waits for the service.

### 3.3 Apollo / Sunshine side

GameUnite adds one application to Apollo/Sunshine at pairing time (with the user's confirmation, through their configuration file `apps.json`, Apollo/Sunshine restarted): **"GameUnite"**, command `gameunite --stream-session`. When Moonlight opens it, GameUnite on the host does not show its interface: it starts the game it was told to launch, follows it, and ends the stream session when the game ends (Apollo's "terminate on game exit" behaviour, or by stopping its own process, which ends the app). If no game was requested (someone opened the app from Moonlight directly), it shows the normal GameUnite interface, which is also a good way to browse the host's library from any Moonlight client.

### 3.4 What the client user sees

- Host games appear in the library like local games, with a small **Moonlight badge** (top-left of the tile, the stream icon) and, on the game page, "Plays on <host name> through Moonlight".
- A game installed both locally and on the host appears once, local first; the game page offers "Play here" and "Play on <host>".
- A "PC" system (and the streamed consoles) show the host's games; a home row "On <host>" lists recently played host games.
- **Play** sequence, kept under 3 seconds when the host is awake:
  1. full-screen card with the game art: "Connecting to <host>…" (and "Waking <host>…" when needed, with a progress dots animation);
  2. GameUnite link: launch request accepted;
  3. Moonlight starts on the "GameUnite" app (Android: Moonlight's intent with host and app; macOS / Linux / Windows: `moonlight stream <host> GameUnite` from Moonlight's command line);
  4. the stream shows the game directly (no host interface visible);
  5. when the game ends, the host ends the session, Moonlight closes, the client's GameUnite comes back with the session card (play time counted on the host and copied to the client).
- The client's quit combo during a stream asks the host to end the game (through the link), so the game saves and quits like at home.
- Moonlight not installed: the badge still shows, Play offers to install Moonlight (official sources: Play Store / GitHub / Flathub / Homebrew) and explains the pairing.

### 3.5 Quality and smoothness

- Moonlight keeps its own stream settings; GameUnite passes resolution and frame rate on desktop clients (`--resolution`, `--fps` from the client's screen) when the user has not set them in Moonlight.
- The host prepares while the client is connecting: the link request arrives before Moonlight's, so the game is already starting when the video appears.
- The client's previews and sounds stop during the stream (same as a local game).
- Errors (host off and not waking, Moonlight not paired, Apollo not running) end on a clear card with the fix, never a hang.

## 4. Milestones

| | Scope | Depends on | Done when |
|---|---|---|---|
| **D1** | Downloads screen, tile and page states, Steam installs with progress, other stores' "installing in client" | S4 | a Steam game owned but not installed goes from Install to Play with a live progress bar |
| **D2** | Legendary and gogdl as tools, Epic and GOG sign-in, owned lists from them, installs, pause, resume, cancel, updates | D1 | the same for an Epic and a GOG game, without the Epic launcher or GOG Galaxy installed |
| **R1** | Host: GameUnite link (mDNS, pairing, library, play, quit, wake), Apollo/Sunshine app, `--stream-session` | S4 | a test client (CLI) lists the host's games and starts one through Moonlight on Windows |
| **R2** | Clients on macOS, Linux and Windows: host games with the badge, Play sequence through `moonlight`, session end | R1, M1 / L1 | from the Mac, a PC game and a PS3 game start in under 3 s and return to GameUnite at the end |
| **R3** | Android client (replaces A1.4) | R1, A1 | the same from the handheld |
| **R4** | Remote installs from a client | R1, D1 | an install started from the Mac shows its progress on the Mac |

Order: D1, then R1 and R2 (they serve Wabfall's own setup at once: the Mac and the S24 already stream from the PC), then D2, R3, R4.

## 5. Decisions (12 November 2026)

1. Installs inside GameUnite, with progress like a console, for every store as far as its tools allow (Steam with one confirmation in its dialog; Epic and GOG fully, through Legendary and gogdl; the others through their client).
2. Epic and GOG installs use open-source clients with the stores' launcher identifiers, opt-in, clearly labelled.
3. Remote play through Moonlight on every client platform, with a badge, a one-press Play and a return to GameUnite at the end; the host side is GameUnite plus Apollo/Sunshine.
