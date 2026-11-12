# Milestone 4: manual checks

Run with `target/release/gameunite.exe` (`npm run tauri build -- --no-bundle`) on a PC with a real library, ES-DE closed unless stated otherwise. Set the ScreenScraper developer credentials once: `gameunite --scraper-login --dev` (login, then password, on two lines).

## Metadata editor
- [ ] Menu → "Edit the sheet…" on a game: name, genre (list, then "Other…"), players, rating, date (`20 03 2020`, then `1994`), developer, publisher, description, kid-friendly, hidden; each edited field shows ✎.
- [ ] X on an edited field restores the previous value and removes ✎.
- [ ] An edited field survives a re-import (`gameunite --import`); a restored field follows ES-DE again.
- [ ] After closing GameUnite, the system's `gamelist.xml` contains the edited elements (`name`, `genre`, `players`, `rating`, `releasedate`…) and nothing else changed (compare with `gamelist.xml.bak-gameunite`); with ES-DE open during the edit, it is written within a minute after ES-DE closes.
- [ ] "Change the cover…": the screenshot becomes the cover, visible right away in GameUnite and in ES-DE; the old one is kept as `.bak-gameunite`.
- [ ] Rejected value (date `32 13 2020`): "Invalid value" message, nothing changes.

## Hidden games
- [ ] "Hide this game" from its page: back to the list, the game is gone (home, system, search).
- [ ] "Show hidden games": it comes back greyed out and its page says "Hidden"; "Unhide this game" restores it; ES-DE hides it too (`<hidden>true</hidden>`).
- [ ] In Kiosk or Kid mode, none of these entries appear and hidden games stay hidden.

## Scraper
- [ ] Without an account: Menu → "Scraper…" → ScreenScraper account, enter the login and password (shown as dots); "No developer credentials" does not appear.
- [ ] Check the ScreenScraper system ids in `crates/gu-scraper/src/platforms.rs` against `systemesListe.php` (at least snes, n64, gc, wii, nds, n3ds, psx, ps2, psp, megadrive, dreamcast, switch); fix the table if an id differs.
- [ ] "Fetch info (scraper)" on a game without metadata: description in the configured language, genre, date, cover, screenshot, logo, video and manual arrive within a minute; the files are in `downloaded_media/<system>/<type>/` and ES-DE shows them.
- [ ] A whole system (Menu on its page): the Scraper screen moves on, lines show ✓ / ≈ / ✕ / —; a game that is already complete is skipped without a request.
- [ ] "Fill empty fields only" unchecked + "Whole library": an unlocked name or genre is replaced, a locked field never is.
- [ ] Quota: with an account whose quota is nearly used up (or by simulating HTTP 430 through a proxy), the queue stops on "Out of quota, resumes …", the current game stays queued, nothing is marked as not found; it resumes on its own the next day.
- [ ] During a game, the scraper stops (`scrape_progress` stays still) and starts again when the game ends.
- [ ] PC games (Epic, Ubisoft): LaunchBox metadata (`Windows`) and images in `%APPDATA%\GameUnite\media\pcgames\`.
- [ ] GameCube/Wii (`.rvz`) and PS2 (`.iso`) with scene names: found by internal id (`matched_by = id` in `scrape_state`).
- [ ] The log (`%LOCALAPPDATA%\GameUnite\logs`) contains no password and no ScreenScraper URL.
- [ ] `gameunite --scrape system:gb` prints one line per game and stops cleanly on the quota.

## Manuals
- [ ] A game with a PDF: "Manual" button on its page; LB / RB and ← → turn pages, LT / RT zoom, A toggles full width, the stick scrolls, B goes back to the page.
- [ ] Keyboard: arrows, Page Up / Page Down, `+` / `-`, Enter, Esc.
- [ ] A 100-page manual stays smooth (never more than one page drawn at a time).
- [ ] Manuals can be read in Kid mode too.
