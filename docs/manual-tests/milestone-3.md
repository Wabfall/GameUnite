# Milestone 3: manual checks

Run with a controller only (Xbox, PS4, Pro Controller), locally then over game streaming (Moonlight).

## Lists, filters, letters
- [ ] System page: sorted by name by default; "Sort: …" changes the sort on each press; the All, Favorites, Top rated and Never played chips filter.
- [ ] "Filter…": genres, players, rating, systems (on Favorites), favorites, never played, search; the list follows live; "Clear all" goes back to All.
- [ ] "Save as a custom filter…": the filter appears in Collections; `{"type":"collection","collection":"<name>"}` in `home.json` turns it into a row.
- [ ] LT / RT jump from letter to letter (Écho under E, 1942 under #), letter shown large, scrubber on the right; when not sorted by name, a message says so.
- [ ] Menu › "Go to letter…" switches to sorting by name, then jumps to the chosen letter.

## Surprise me, quick menu
- [ ] Select (released on its own) opens a random game: from the filtered list in a list, from the whole catalog elsewhere; Select + Start does not trigger it, nor does Start + Select + LB + RB (Moonlight).
- [ ] Menu (released on its own) opens the quick menu, titled with the game or collection that has the focus; B closes it and the focus goes back where it was.
- [ ] Keyboard: R Surprise me, F10 menu, Page Up / Page Down for letters.

## Collections
- [ ] Add a game to a collection, create one from the menu, remove a game from it on the collection's page.
- [ ] Rename, move up, move down, put in a group, delete (with confirmation).
- [ ] Hide "Multiplayer", then show it again with "Show hidden collections".
- [ ] ES-DE closed: `collections/custom-<name>.cfg` written, the old one kept as `.bak-gameunite`, `CollectionSystemsCustom` updated in `es_settings.xml`; the collection appears in ES-DE; a collection that ES-DE hid stays hidden.
- [ ] ES-DE open: nothing is written while it runs; written within a minute after it closes.
- [ ] A Steam game in a collection stays there in GameUnite after a re-import (it is not in the `.cfg`).

## Screensaver
- [ ] With `"screensaver": {"delayMin": 1}`: starts after one minute; muted videos, otherwise a slideshow; name, system, time.
- [ ] A launches the game shown; any other button goes back with no other effect; never during a game; `screensaver-start` / `screensaver-end` scripts.
- [ ] Menu › "Screensaver" starts it right away.

## Modes
- [ ] Mode › Kid the first time: choose the code (twice); only "kid-friendly" games and allowed rows remain; search finds nothing else.
- [ ] Kiosk mode: reduced menu (Surprise me, filters, letter, screensaver, Mode, Quit); changing the emulator on a game page is refused.
- [ ] Leaving a mode asks for the code; B cancels; three mistakes lock for 30 s, even after reloading the UI (F5).
- [ ] `kid.maxAge` in `settings.json` adds the games rated up to that age (once the scraper has filled the rating).

## Display
- [ ] 3440 × 1440 and 1080p TV: the filter panel and the letter list scroll with the controller, the scrubber is readable.
