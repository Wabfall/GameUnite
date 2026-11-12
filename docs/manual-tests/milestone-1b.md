# Milestone 1b: manual checks

Run with `target/release/gameunite.exe` (or `npm run tauri dev`) on a PC with a real library, ES-DE closed.

## Library
- [ ] First start: the window opens in under 2 s; "Reading the library…" then the rows.
- [ ] Count: `cargo run -p gu-app --bin gameunite-cli -- stats` gives the same total as the header of the Systems screen.
- [ ] Steam, Epic and Ubisoft games appear in the "PC" system with their images; no more duplicates in "Microsoft Windows" (non-store entries stay there).

## Navigation
- [ ] Home stays smooth while holding a direction (repeat after 360 ms, then every 105 ms), on a 3440 × 1440 screen and on a 1080p TV (F11 full screen). Developer tools (right-click › Inspect in dev mode) › Performance: 60 fps.
- [ ] The active row moves up under the presentation, the rows above fade out, going up brings them back; each row remembers the tile you left.
- [ ] Backdrop fades in; video preview after 1.3 s (home) and 0.8 s (game page), description hidden during the video; sound after the first action, X / M mutes it.
- [ ] Systems (by manufacturer), Collections, Favorites (filter by system), system and collection pages (quick filters), a large system (PS2) scrolled to the end.
- [ ] Search: typing a letter from a tab opens search; on-screen keyboard with a controller; suggestions; systems and collections are found.
- [ ] Game page: Play, Favorite (Y / F, notification, heart on tiles, kept after a restart), See also, In the same spirit.
- [ ] Mouse: hover = focus with tilt and shine; click opens; the wheel on the home screen changes rows.

## Controllers
- [ ] Xbox controller: A/B/X/Y glyphs, LB/RB switch tabs.
- [ ] PS4 controller: ✕ ○ □ △ glyphs.
- [ ] Pro Controller: A (right) confirms, B (bottom) goes back; Nintendo glyphs.
- [ ] Unplugging / plugging back in: the bottom of the screen shows it.
- [ ] Once a game is launched and in front, the controller no longer moves GameUnite.

## Launching
- [ ] One game per system launches from its page (same emulator as ES-DE; system list: `gameunite-cli stats`).
- [ ] A Steam game, an Epic game and a Ubisoft game launch.
- [ ] A missing emulator shows a "Cannot launch …" notification with the reason.

## Streaming
- [ ] Over Moonlight (a Sunshine/Apollo application pointing to `gameunite.exe`): the virtual Xbox 360 controller navigates.

## Log
- [ ] `%LOCALAPPDATA%\GameUnite\logs\gameunite.<date>.log` contains the start-up, the import and the launches.
