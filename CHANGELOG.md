# Changelog

What changes from one GameUnite release to the next. Versions follow [Semantic Versioning](https://semver.org/); a version with a suffix (`0.5.0-rc.1`) is a release candidate, published as a GitHub pre-release and offered as an update only to copies that are release candidates themselves.

## Unreleased

### Changed

- TVs and computers: a grid has ten covers in a row again, and the letters of a long list are out of the edge that some TVs crop.

## 0.6.0 (31 December 2026)

The first version without a suffix since 0.1.0. It holds everything the release candidates of 0.5 brought (their sections are below), and what follows.

### Added

- Six more emulators to install and play with: ares, mGBA, Stella, SameBoy, openMSX and ScummVM.
- Nintendo DS: melonDS gets your pad. It knows none by itself, each button had to be set by hand.
- The picture of Flycast, melonDS and Vita3K follows the screen and the graphics card, like the one of the other 3D consoles.

### Changed

- The very first start is quicker: the games of your folders are there as soon as the window opens. The PC games, which take longer to find on Windows, join them right after.
- Long lists scroll at 48 to 59 images a second on a computer without a graphics card, where they fell under 40, and ask less of a laptop or a handheld.

### Fixed

- While GameUnite waits for another PC (pairing, its games, its downloads), its menus answer at once. On a machine with few cores, each of these questions could hold them.
- Mac: Azahar, Flycast, melonDS, PPSSPP and xemu start once GameUnite installed them. They were unpacked without the right to run. The ones already installed this way are offered as an update.
- Linux and Steam Deck: an emulator from Flathub opens games on a card or a second disk. Several only see the home folder: GameUnite opens your game folders to them, where their saves go too, and nothing else.
- On a slow device, the very first start no longer shows the empty home for a few seconds before the setup.
- Wii U: the first game opens right away, with the picture settings GameUnite chose. Cemu showed its own assistant instead, once.
- Linux, with the screen reader Orca: each new screen of the first start is announced, with its title. Continue was pressed and nothing was said.
- ScummVM and openMSX open the game without a window of their own on top, and so do Cemu, Azahar and SameBoy on Mac: with a pad alone, nothing could close it.
- Mac: ScummVM gets the picture settings GameUnite chose. They were written to a file it does not read.

## 0.5.0-rc.12 (release candidate, 30 December 2026)

### Changed

- TVs and computers: texts are larger, to be read from a couch. None is under 24 pixels on a 1080p TV, and most are 29. Phones and tablets keep their sizes, and the text size in the settings still applies.
- TVs and computers: the pages stay 5 % away from the left and right edges, which some TVs crop. The safe margins of the settings still add to it.
- The faintest texts (counts, notes, group names) are lighter, to be read without effort.
- A start lists the game folders once instead of three times: quicker with games on a network share, or on Android.

### Fixed

- With the system's animations reduced, a page could open at the wrong scale for a moment, and the description of an achievement stay away from its medal.
- With the screen reader NVDA, the first start always follows the arrows. About one time in six, NVDA took it for a web page to read.
- First start, on a TV or a computer: the collection found on the device is no longer cut off by the Continue button.
- Remote play: a PC whose port was taken when GameUnite started can be found and played from as soon as the port is free. It stayed unreachable until GameUnite restarted.
- With the system set to more contrast, the grey texts become nearly white, as announced: the theme put its own greys back.

### Security

- Linux: the D-Bus libraries are up to date. Another program of the same session could cut GameUnite off from notifications until it restarted.

## 0.5.0-rc.11 (release candidate, 28 December 2026)

### Changed

- The home of a large library shows about three times as fast: with 3,000 games, 0.7 s instead of 1.9 on a PC, 0.5 s instead of 1.7 on a Mac. GameUnite no longer counts the games of every collection before showing it, and an import writes only the games that changed.
- Screen readers and magnifiers follow what is selected with a controller or the keyboard: the game, the button or the setting is announced as it is reached, from the first start.
- Remote play: pairing a device proves that the PC that answers is the one showing the code, and the code itself is never sent. A new pairing needs this version on both sides; the devices already paired stay paired.
- The interface is lighter to load: a language and the manual reader are read when they are used.

### Fixed

- Updates on macOS and Linux: GameUnite starts again once the new version is installed. It closed and had to be opened by hand, which is still the case for the update to this version.
- Updates: a GameUnite started hidden, with the computer or for remote play, shows its window again after an update.
- When GameUnite cannot start, its log says why.
- The command line answers in English everywhere.
- The home: down pressed right after up goes to the next row again, no longer to the heart of the game shown at the top.
- Consoles and emulators are shown by their name everywhere. The first start listed the games it found under "SNES" or "N3DS", and some missing emulators under their internal name.

### Security

- The libraries with a known vulnerability are up to date, and a new one now stops every change until it is dealt with.

## 0.5.0-rc.10 (release candidate, 26 December 2026)

### Fixed

- Remote play: a PC that does not answer is no longer said to be asleep, and a PC that is on with GameUnite closed is said to be on.
- Remote play: away from the PC's network, or with the VPN off, Play says so within a few seconds. It used to try to wake the PC for a minute and a half, then spoke of its BIOS.
- Remote play: "Connecting" is ticked once the PC answers, and no longer while it is being woken.

## 0.5.0-rc.9 (release candidate, 25 December 2026)

### Changed

- Phones and tablets: the home is one page that scrolls, with the picture of the last game played at its top and more games in sight. Covers are smaller and four fit side by side on an upright phone, the bar floats over the page, and a tablet says more of the last game played.
- Phones and tablets: a game's page has its picture up to the top, its description opens with a press, and it goes on with games like it and the others of its console.
- Phones and tablets: the consoles are one grid. The emulator of a console moved to the Options button of its page.
- Phones and tablets: settings, emulators, consoles and downloads are plain lists, grouped, with more lines in sight. A missing emulator installs from its line, and what can be done with a download is in its options.
- Phones and tablets: the search opens on pictures to browse, and shows the games it finds before the consoles and collections.
- Tablets: a menu opens in the corner of its button instead of over the whole page.
- The filter says how many games it leaves, and is cleared with one button at its top.
- A game that cannot start says why in one line; the paths tried are behind "See the details".
- A game opened from a PC has its picture on the whole screen of a phone or a tablet while it starts.
- TV and PC: the pages are the new ones of tablets, drawn larger, and fill a 1080p and a 4K screen the same way. What is selected has a ring around it, and there are fewer hints at the bottom.
- TV and PC: the home has Play and the heart under the game selected, one press up from the first row, with when it was last played and for how long.
- TV and PC: a game's emulator, quality, disc and manual moved to the Options button of its page.
- Every screen has the new pages: a Steam Deck, a small laptop, a window, a handheld, an 11-inch tablet. A low window shows them a little smaller.
- Screens wider than 21:9: the page stays in the middle, and the picture fills the screen.
- Settings on a large screen: the list of sections and the lines scroll apart, and the page's name and Back stay in sight.

### Fixed

- Turning a phone with a controller keeps the console that was selected.
- The filter fits the screen of a handheld.
- With a controller, the filter opens on its first choice, and the emulators on the first emulator.
- The line selected while editing a game can be read again on a TV.
- Back pressed right after making a collection closes the menu for good: its list no longer comes back.
- By touch, the home no longer jumps back to its top when an import ends while it is scrolled.

## 0.5.0-rc.8 (release candidate, 24 December 2026)

### Fixed

- Remote play works when GameUnite is closed on the PC: the stream opens it, then the game starts. Before, GameUnite said that the PC did not wake up.
- GameUnite opened on the PC by a stream stays open afterwards. Apollo and Sunshine closed it with the stream, together with the game it was running, and the PC then seemed to be asleep.
- When another game is already open on the PC, its name is given, with how to go back to it. Before, only "409 Conflict" was.
- A game asked of the PC and cancelled, or taken back after a cut and then quit, no longer starts by itself in the next stream.

## 0.5.0-rc.7 (release candidate, 24 December 2026)

### New

- Phones have screens of their own, held upright or sideways, that follow what is used. By touch nothing is selected, lists follow the finger, a menu is pulled down to close, and the manual turns with a swipe and zooms with two fingers. With a controller, the selection and a bar with its buttons come back. The last one used decides.
- One entry per game: the regions of a game, its copies in several stores and the one on a paired PC share one tile. The game's page says where it plays, lets you choose, and keeps the choice. Favourites, play time and collections count for the game.
- The Kiosk and Kid code is made of digits, touched, typed or pressed on the controller, where each digit has its button. Codes chosen before still work.
- Long lists: the letters on the edge follow the finger.

### Changed

- Downloads show the picture of each game. One that stopped says why, with the space to free when the drive is full, and starts again with one button.
- Settings are easier to read on a TV, and on a phone the list says what each section is set to.
- Files GameUnite did not recognise, and the players' controllers, have clearer lists with a button for each action.
- Two copies of the same game are no longer two games in the lists (they were in rc.5). ROM hacks keep their own entry.

### Fixed

- Android: by touch, the navigation bar stays on screen, so that going back takes one gesture instead of two. With a controller and in a game, GameUnite keeps the whole screen.
- Setup: the button that goes on is on screen from the start on a handheld and on a phone held sideways.
- A game whose file is empty says so and offers to look again, instead of a Play button that fails.
- The button hints at the bottom of the screen are those of the open dialog, not of the page behind it.

## 0.5.0-rc.6 (release candidate, 23 December 2026)

### New

- Android: GameUnite installs RetroArch's cores itself. Android asks once for access to RetroArch, from the setup or when a game needs a core; then every console with games gets its core, also the ones added later, and the game starts by itself.

### Fixed

- Installing a RetroArch core works again, on every system: the download was compared with a checksum that is not its own, and always refused.
- Android: GameUnite is no longer closed by Android during a game on devices with many apps. It asked for the list of apps over and over, and its interface no longer answered.
- The setup opens by itself on a first start again: rc.5 took a new device for one already set up.
- The setup no longer comes back at every start when no ROM folder was chosen, with PC or Android games only.
- Setup: Android's and the stores' games are no longer counted as a console to prepare, nor as part of an ES-DE collection. On Android, a console whose core RetroArch does not have is no longer said to be ready: the core is named.
- Android: games of a PC open in Artemis too, not only in Moonlight. With both installed, the one that works is kept. Neither has to be opened by hand first to know GameUnite's app.
- Remote play: "Try again" after a failure asks the PC again; it started the game on this device when it could. The failure is said in the interface's language, with what to do.
- Remote play: a game asked for while the PC already streams GameUnite's interface starts there; nothing happened.
- Android: the pairing code closes as soon as the PC accepts it; the games and their images arrive afterwards. The PC lists the device under its own name.
- Remote play: pairing the same PC again no longer lists it and its games twice, and "Forget" takes its games out of the library, as it says. Games already listed twice are cleaned up, and favourites, play time and collections stay.
- Android: a sleeping PC is woken up before its streamer is looked for, and the settings stay on "Remote play" once Android has allowed the local network.
- Android: a page's title is no longer under the Back button in landscape on phones with a camera in the screen's edge, and FullRoid, an emulator, is no longer listed as a game.
- Emulators: Azahar and Xenia on Windows get their updates again; their files had been renamed, and GameUnite went on installing an older version. PPSSPP 2.0.2 and Vita3K 4715 (Android) come with the catalogue.
- PPSSPP: vertical sync is set again. PPSSPP had renamed the setting, and GameUnite went on writing the old name.
- The version of the emulators already installed is shown on macOS and Linux too, and of several copies the newest is preferred, as on Windows.

## 0.5.0-rc.5 (release candidate, 23 December 2026)

### New

- Remote play: GameUnite uses the Moonlight, Sunshine or Apollo already there, or installs them, and pairs them without a PIN to type.

- PC games that belong to no store are found without adding them by hand. On Windows: the games folders of every drive (`D:\Games`, `D:\Jeux`…), the shortcuts and the installed programs; on macOS: the applications filed under games; on Linux: the menu's games and `~/Games`. Setups, tools, emulators and launchers are left out. Settings › Stores has a switch.

- Ankama: Dofus, Dofus Retro, Wakfu… have an entry each and start signed in, instead of one entry that opens the launcher.

- Search understands joined words, initials, years, numbers in Roman or Arabic figures and small typing mistakes: `mariokart`, `gta 5`, `ff7`, `botw`.
- Collections of a series (Mario, Zelda, Pokémon…) from three of its games, also without ES-DE.
- Android: rows and consoles are reordered by dragging their dots, the Kiosk and Kid codes are typed on a touch pad, and RetroAchievements asks for the account on the phone itself.

### Changed

- Updates and add-on content are no longer listed as games, on any console, and neither are system files or the parts of a disc. On PC, programs sold on Steam and what comes beside a game (editor, dedicated server, soundtrack) are left out too.
- Two copies of the same game stay two games; a ROM hack is shown under its own name.

### Fixed

- Descriptions, years, genres and names found online are kept when the library is read again, and pictures cut off by a lost network are fetched later.
- Games in a second folder of the same console, or in a mixed folder, start; `.gb`, `.sfc`, `.iso`, `.rvz` and `.cia` files are recognised there too. The discs of a game without `.m3u` are offered.
- The blur behind bars, menus and dialogs is back on Windows and Android.
- Collections side by side no longer share one picture.
- Android: every Install button uses Android's own installer and asks for the permission first; a setup left half-way goes on where it stopped; RetroArch's missing core is said before the game starts; pairing works on Android 17.
- Android: the game editor, the scraper and the lists fit a phone, the keyboard no longer hides the field being typed in, and settings that only make sense on a PC are gone.
- Android: tools such as ES-DE, Artemis or Moonlight are no longer listed as games.
- After a change of language, the settings open again on the language section.
- Remote play: a game starts again after GameUnite was updated on the PC. The update changed the icon in Sunshine or Apollo, and with it the number Moonlight asks for: every launch failed until Moonlight had been opened by hand. The icon no longer changes, and a number that did is corrected before the launch.
- Remote play: the stream has the resolution and frame rate chosen in Moonlight, else those of the screen. It had the size of GameUnite's window, which made games blurred or badly framed; on a MacBook the band around the camera is left out.
- Remote play: a launch that failed says so. The time Moonlight's error message stayed open was counted as play time.
- A game that starts or runs has the whole screen, and the menus wait until it ends. The launch card used to come back after a stream, over menus that still moved behind it. The same screen closes the game, also on the PC it is streamed from.
- Remote play: videos of the PC's games play on the other device, and the launch screen shows the game's wide picture and a spinner that turns.
- First start: every store on the device is recognised, not only Steam, Epic and GOG, and a store installed later is read too.
- A PC game that asks for administrator rights starts: Windows shows its question.
- Emulators: GameUnite looks at the processor a program is built for (Intel or AMD, Apple Silicon, ARM). It starts the build made for this device, never pairs an emulator with cores of another processor, says so when only that is left, and installs the right version. This is why retro games did not start on Macs with an Intel RetroArch.
- Emulators already on the device are no longer announced as missing.
- An installed PC game is no longer hidden by an entry of the same name in another store.
- What GameUnite finds about a game (description, date, studio, genre) is kept: each library update erased it for Epic, GOG, Ubisoft and other store games, and for every game on a device without ES-DE. The games concerned are looked up again.
- A disc left in another console's folder is listed under its own console (a PSP game in `psx`, a PlayStation 2 one in `saturn`). The file does not move, and play time, favourites and collections follow.
- Loose files and mixed folders start even when their console also has a folder of its own.
- Store names with an edition or a translated subtitle find their game.
- An empty game file says so instead of opening an emulator on a black screen.
- Collections made by GameUnite (Mario, Pokémon, Animal Crossing…) take in every game of the series, also the ones added later. Games removed by hand stay out.
- Genres written differently by two sources are one genre; consoles removed from the disk leave the library.
- Settings › Shared consoles opens again, an empty list can be closed, and values still being read show "…" instead of 0.
- The home's emulator banner no longer covers the game's logo or its Play button, and a tile's caption no longer touches the next row.
- "Surprise me" on an empty page picks from the whole library.
- Texts: a Mac is called a Mac, consoles have their full names, and a failed update check says what to do.
- The tabs stay centred while games are scraped or downloaded.
- "Start in full screen" works every time, also when GameUnite comes back after a game.

## 0.5.0-rc.4 (release candidate, 22 December 2026)

Install this one by hand: rc.3 and older cannot find it. From rc.4 on, GameUnite offers the next candidates and then 0.5.0 by itself.

### Fixed

- Updates: a release candidate is offered the next one, on Windows, macOS, Linux and Android.
- On-screen keyboard: X (Square on PlayStation) erases the last letter.
- The Quit button closes GameUnite on every desktop.
- The setup no longer takes code folders and saves for games.
- macOS: more controllers are recognised, in GameUnite and in RetroArch.
- Remote play: GameUnite prepares the PC whichever streaming app it uses (Sunshine or Apollo), and the pairing code always shows on its screen.
- Remote play: a paired PC's games stay in the library after an import, and their images no longer block it.
- Remote play: the stream no longer stops after 45 seconds while the game goes on running on the PC.
- Remote play: starting the game that already runs on the PC goes back to it instead of being refused.
- Remote play: the bitrate chosen in Moonlight is kept when GameUnite passes the resolution.
- The setup no longer opens at every start when a system has no emulator installed, or none on this device.
- macOS: the Keychain no longer asks for the password after each update because of a paired PC.

## 0.5.0-rc.3 (release candidate, 10 December 2026)

The candidate for testing the update from one release to the next before 0.5.0.

### Fixed

- A release candidate is published as a pre-release, so installed copies are never offered it as an update (rc.2 was briefly marked as the latest release).
- Updated libraries, Tauri 2.12.7 among them, and the list of third-party licenses shipped with the app.

### Documentation

- The code signing policy for Windows builds, ahead of signing with the SignPath Foundation after 0.5.0.

## 0.5.0-rc.2 (release candidate, 30 November 2026)

### New

- Add a game by hand: a program, an app, a shortcut or a link, from Settings › Stores.
- More stores and launchers: Amazon Games, itch.io, Rockstar, HoYoPlay, Wargaming, Roblox, Riot Games, Ankama, Minecraft and Prism instances, Lutris and 15 more launchers of popular games.
- Smart collections built from the games' metadata.
- Controllers: GameCube, handhelds, 8BitDo, hat D-pads, analog triggers and your own mappings.
- The new GameUnite icon on every platform.
- The 12 languages no native speaker has read yet say "(beta)" in the language list.

### Fixed

- Windows: a game added to a watched folder is imported again.
- Themes: a theme's own stylesheet and fonts apply again (the Néon theme showed only its colours).
- Search: the letters typed right after the first one go to the search instead of acting as shortcuts.
- Sign-in from a phone: the QR code points to the home network, not to a VPN tunnel.
- Settings: contrast and scrolling, the back button, the splash screen, the system keyboard without a pad.
- The release builds no longer carry the builder's folder paths.
- Security updates of two libraries (url, cookie).

## 0.5.0-rc.1 (release candidate, 18 November 2026)

The first release for every platform: Windows, macOS, Linux (AppImage, Steam Deck) and Android. Versions 0.2.0 to 0.4.0 were never published.

### Library and launching

- Standalone launcher: library folders scanned and ROMs recognised from built-in system definitions (no ES-DE needed), with optional import from ES-DE, RetroBat, LaunchBox, Pegasus and Playnite.
- PC games from Steam, Epic, GOG and the other store clients, with store accounts and owned games; installing store games from GameUnite (Steam, Epic, GOG, the clients).
- Launching in full screen, in a window or as the emulator decides; Continue / New game, sleep while playing, an exit combo (Select + Start twice) and closing the game from the menu.
- Library management: scraper (box art, screenshots, descriptions), PDF manuals, cover changes, favourites and collections.
- Checked on a 3,000-game library: one compositing layer per tile keeps scrolling smooth.

### Emulation

- Installs open-source emulators and RetroArch cores from a catalogue with pinned SHA-256 hashes, guided downloads where the license forbids redistribution, BIOS checked by MD5 (never downloaded), PS3 firmware before RPCS3, and update checks for installed emulators.
- Before each launch: controllers for players 1 to 4 with the same shortcuts in every emulator, graphics quality for the GPU and screen (resolution scale, 60 fps and widescreen patches), and RetroAchievements; every key written is tracked and `--release` puts the original files back.

### Platforms

- macOS: universal app (Intel and Apple Silicon) in a DMG, signed ad hoc, emulators installed and configured.
- Linux and Steam Deck: AppImage, Gaming Mode, emulators installed and configured.
- Android: handhelds, phones and TV boxes (arm64); emulators and setup on Android, native Android games and PC games through GameNative, touch-only use without a pad, screen formats for phones, foldables, tablets and handhelds.
- Remote play: GameUnite as a host, clients on desktop and Android through Moonlight, installing games on the host from a client.

### Interface

- First-run setup that asks how you play and sets up only that.
- The Salon look: new setup, top bar, settings, drawers and theme cards; themes can be duplicated and customised (Néon example theme).
- 14 languages: English, French, German, Spanish, Italian, Portuguese, Dutch, Polish, Russian, Ukrainian, Turkish, Japanese, Korean and Chinese. Navigation sounds.
- Sign in to Steam and RetroAchievements from a phone (QR code).

### Updates, security and privacy

- Updates on by default on Windows, macOS and Linux (signed, verified before installing; Settings › About to switch off); Android checks the latest release and hands the APK to the system installer.
- Security audit: limits on pairing attempts, private files readable by their owner only, safe names when extracting archives.
- Crashes are written to the log file; the installers carry the license texts of every bundled library.

### Fixed in this release candidate

- Android: a copy installed from a release candidate is offered the final release (`0.5.0` is newer than `0.5.0-rc.1`).

## 0.1.0 (13 November 2026)

- First Android APK, signed with the project's release key.
