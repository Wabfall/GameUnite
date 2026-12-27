# GameUnite

[![CI](https://github.com/Wabfall/GameUnite/actions/workflows/ci.yml/badge.svg)](https://github.com/Wabfall/GameUnite/actions/workflows/ci.yml)
[![License: GPL-3.0-or-later](https://img.shields.io/badge/license-GPL--3.0--or--later-blue.svg)](#license)
![Platform: Windows 10/11 · macOS 13+ · Linux · Android](https://img.shields.io/badge/platform-Windows%2010%2F11%20%C2%B7%20macOS%2013%2B%20%C2%B7%20Linux%20%C2%B7%20Android-0078d6.svg)

**A couch-friendly game launcher for emulators and PC games, built for a controller.**

GameUnite puts your emulated games and your PC games (Steam, Epic, GOG, Ubisoft Connect, EA app, Battle.net, Xbox app) in one library you browse from the couch. It installs the emulators, sets up your controllers and the picture before each launch, and opens the game. One button to play, one combo to come back.

It runs on Windows, macOS, Linux and Android. A phone or another computer can also play the games of your PC over the network (Moonlight with Sunshine or Apollo).

> **Status:** beta (0.5). Expect rough edges, and [tell us](https://github.com/Wabfall/GameUnite/issues) about them. What changed: [CHANGELOG.md](CHANGELOG.md).

![The home screen: the game in focus fills the screen, rows of covers below](docs/screenshots/home.png)

| Game page | Consoles | Settings |
| --- | --- | --- |
| ![A game page: play, favorite, emulator and quality](docs/screenshots/game.png) | ![The consoles, grouped by maker](docs/screenshots/systems.png) | ![Settings: theme and home](docs/screenshots/settings.png) |

<sub>Every game in these screenshots is made up, with art drawn for them: `npm run readme:shots` takes them again (headless, see `e2e/readme/`).</sub>

## What it does for you

- **Installs the emulators.** 13 open-source emulators on Windows (fewer on macOS, Linux and Android) and the RetroArch cores, each download checked against a known SHA-256 or taken from the system's own store. When a license forbids it (DuckStation), you download the file from the official page and GameUnite does the rest.
- **Sets them up, and can undo it.** Controllers for players 1 to 4 and the same shortcuts, resolution and widescreen for your graphics card and screen, RetroAchievements. A setting you change by hand is left alone, and `gameunite --release` puts the original files back. Which emulator gets what is [below](#what-is-set-up-in-each-emulator).
- **Finds your games.** Your ROM folders, the stores installed on the PC, the games you own on Steam, GOG and Epic. Covers, descriptions and videos come from ScreenScraper, LaunchBox and libretro.
- **Stays out of the way.** Favorites, collections, filters, play time, multi-disc games, PDF manuals, a kid mode, a screensaver, themes. Keyboard and mouse work too.
- **Works with what you have.** Import your [ES-DE](https://es-de.org/) library (metadata, media, collections, play statistics), and write changes back to it if you want. Scripts and a [command line](docs/usage.md) for the rest.
- **Speaks 14 languages.** All but English and French were translated by AI agents and say "beta" until a native speaker has read them. [Could that be you?](CONTRIBUTING.md#translations)

GameUnite does not download, provide or manage games, ROMs or BIOS files. It only launches what you already own.

### What is set up in each emulator

| Emulator | Controllers | Picture | RetroAchievements |
| --- | :---: | :---: | :---: |
| RetroArch, PCSX2, DuckStation, Dolphin | ✓ | ✓ | ✓ |
| Azahar, Cemu, RPCS3, xemu | ✓ | ✓ | |
| PPSSPP | | ✓ | ✓ |
| Xenia Canary | | ✓ | |
| Flycast, melonDS, MAME, Vita3K, shadPS4 | | | |

The last line starts games with the emulator's own settings. Adding one of them is [a good contribution](CONTRIBUTING.md#ways-to-help).

## Will it work on my device?

| Device | |
| --- | --- |
| Windows 10 and 11 PC, Mac with Apple Silicon, Galaxy S24 class phone | Tried for real before each release |
| Linux PC, Mac with an Intel processor | Built and tested automatically, not tried by hand each time |
| Steam Deck, Android handheld (Retroid, AYN, Anbernic), tablet, Android TV box | Never tried on the device: **you would be the first**, and [your report](https://github.com/Wabfall/GameUnite/issues/new/choose) helps a lot |

The full list, and what each line rests on: [devices](docs/reference/devices.md).

## Install

Everything is on the [releases page](https://github.com/Wabfall/GameUnite/releases). GameUnite then checks for a new version when it starts and offers to install it (Settings › About to switch it off).

### Windows

Download `GameUnite_<version>_x64-setup.exe`. It installs for your user only and needs no administrator rights. It is not code-signed yet, so Windows may say "Windows protected your PC": choose "More info", then "Run anyway". Releases after `0.5.0` will be signed: see the [code signing policy](CODE-SIGNING.md).

### macOS

Download `GameUnite_<version>_universal.dmg` from the release, open it and drag GameUnite to Applications. The app is signed ad hoc, not notarized: the first time, macOS refuses to open it; open System Settings › Privacy & Security and choose "Open Anyway" (once).

- Emulators are found in `/Applications`, `~/Applications` and Homebrew's Caskroom, ROM folders in `~/ROMs`, `~/Games`, `~/Documents` and every volume under `/Volumes` (NAS shares included). An existing ES-DE for macOS (`ES-DE.app` and `~/ES-DE`) is imported like on Windows.
- RetroArch must match its cores: an Intel RetroArch (running under Rosetta) cannot load Apple Silicon cores. GameUnite says so before launching and offers the other emulators of the system; the RetroArch it installs is the universal build.
- Store games: Steam (`~/Library/Application Support/Steam`), Epic through Heroic/Legendary or the Epic launcher, GOG Galaxy. Ubisoft, EA, Battle.net and the Xbox app do not exist on macOS.
- Secrets go to the Keychain; "Start with macOS" uses a Login Item.

### Linux and Steam Deck

Download `GameUnite_<version>_amd64.AppImage`, make it executable and run it. On a Steam Deck, follow [this checklist](docs/manual-tests/steam-deck-from-zero.md) and tell us how far you got.

### Android

`GameUnite-<version>-arm64.apk`, with its SHA-256 next to it on the release.

- **Obtainium** (it offers each new release): add `https://github.com/Wabfall/GameUnite` as an app source, and pick the file whose name ends in `-arm64.apk` if it asks.
- **By hand**: open the APK, and allow it to install unknown apps when Android asks.

Android games are listed with their icons, and PC games can run on the device through GameNative: see [Android apps](docs/manual-tests/android-apps.md).

## How GameUnite is made

GameUnite is one person's project, built with AI coding agents (Claude Code), and it does not hide it: about two commits in three carry a `Co-Authored-By: Claude` line, and the instructions the agents follow are in [AGENTS.md](AGENTS.md).

- **A person decides.** What GameUnite does, what it refuses to do and how it looks are the maintainer's choices, written down with their reasons in the [decisions](docs/reference/decisions.md). A screen is approved as a mockup before it is coded.
- **Every change is tested.** About 1,400 Rust tests, 280 interface tests and end-to-end tests on the real Windows app run before a change is merged. Each promise of the [reference](docs/reference/README.md) names the test, or the manual check, behind it.
- **Releases are tried on real devices**: the maintainer's PC, Mac and phone.
- **The emulators are watched.** GameUnite writes settings in programs it does not control. Every Monday a job downloads the newest builds of 18 apps and looks for the 400 or so names GameUnite relies on; one that is gone opens an issue. How it works, and what it cannot see: [outside apps](docs/reference/apps.md).

## Privacy

GameUnite has no account, no telemetry and no analytics. It connects to the network only for what you use:

- **GitHub**: the update check at startup (Settings › About to switch it off), and on Android the latest release;
- **Scraper sources** (ScreenScraper, LaunchBox, libretro thumbnails): the name, system and checksum of the games you scrape, with your ScreenScraper account if you entered one; GameTDB and PCSX2's game list (title lists downloaded whole, nothing sent) to name disc games;
- **Stores and accounts**: the Steam store (images and descriptions of your Steam games), the Steam Web API (your SteamID and Web API key) for owned games, RetroAchievements for achievements, Epic and GOG through Legendary / gogdl when you install their games;
- **Emulator downloads**: each emulator's own release page, only when you install or update one;
- **Remote play**: the PCs you pair, on your local network.

Passwords and keys are kept in the system's credential store (Windows Credential Manager, macOS Keychain, Secret Service on Linux, Android Keystore), never in `settings.json` or in the log. The log stays on your machine (Settings › About › Open the logs).

## Documentation

- [Using GameUnite](docs/usage.md): command line, scripts, collections, settings, themes.
- [Reference](docs/reference/README.md): what each feature promises, what is out of scope, and why.
- [Building, testing and releasing](docs/building.md) · [Architecture](docs/architecture.md) · [Design](docs/design.md) · [Performance](docs/performance.md)
- [Roadmap](ROADMAP.md): what comes next, and what will not.

## Contributing

You do not need to write code: trying GameUnite on a device nobody has tried, or reading a translation, is what helps most today. Start with [CONTRIBUTING.md](CONTRIBUTING.md) and the [Code of Conduct](CODE_OF_CONDUCT.md). Security issues go through [SECURITY.md](SECURITY.md).

## License

Copyright © 2026 Wabfall and the GameUnite contributors.

GameUnite is free software: you can redistribute it and/or modify it under the terms of the GNU General Public License as published by the Free Software Foundation, either version 3 of the License, or (at your option) any later version. See [LICENSE](LICENSE).

GameUnite is, and will stay, free and non-commercial: no paid tier, no ads, no tracking.

GameUnite is not affiliated with ES-DE, Valve, Epic Games, Ubisoft, ScreenScraper, LaunchBox or libretro. All trademarks belong to their respective owners.
