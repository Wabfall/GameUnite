# Manual test: import from another frontend (standalone S5)

What this covers: detection of RetroBat, LaunchBox, Pegasus and Playnite; the preview (dry
run), the import and its report; "Add this folder"; the setup's "existing" step; idempotence.

Automated checks already done by the agent (12 November 2026, Windows):

- [x] `cargo fmt --all --check`
- [x] `cargo clippy --workspace --all-targets -- -D warnings`
- [x] `cargo test --workspace`
- [x] `npm --prefix ui run check`
- [x] `npm --prefix ui test` (114 tests, including `ui/src/lib/frontends.test.ts`)
- [x] `npm run e2e:build` then `npm run e2e` (71 tests)
- [x] Playnite reader validated in the spike on a real Playnite 10.47 library: 2329/2329
  documents read (LiteDB 4.1.4, file version 7), 2162 games with ROMs, platform/genre/company
  GUIDs 100% resolved, 2075/2233 ROM paths still present.

Fixtures in `crates/gu-frontends/tests/fixtures/` are hand-written from the published
documentation for RetroBat, LaunchBox and Pegasus (no real install on the development PC); the
Playnite tests use a synthetic LiteDB v4 fixture. The steps below on real installs are for
Wabfall.

## 1. Playnite (real library on this PC)

- [ ] Start GameUnite, Settings › Library › "Import from another frontend".
- [ ] Playnite is listed with its library folder and its game count (about 2329).
- [ ] Select it: the preview appears and nothing changes yet (check the library is identical
      before/after, e.g. a game's play time and a favourite).
- [ ] Add the ROM folder shown in "Add this folder" (usually the folder that holds the
      systems) as a game folder, wait for the normal import, then preview again: the
      "not in your game folders" count drops.
- [ ] Import: the report shows matched games, descriptions/covers, favourites, play time,
      collections; the interface refreshes.
- [ ] Check five games: name, description (plain text, no HTML tags), cover, favourite, play
      time and last played.
- [ ] One collection, if Playnite has any categories/tags (this library has none: the import
      must simply not invent collections).
- [ ] Import a second time: the report is empty/zero and nothing changes (idempotent).
- [ ] Playnite itself is unchanged (same library, same media).
- [ ] A game whose ROM file is missing (all drives connected?) appears with a warning, not as
      a broken library game.

## 2. RetroBat

Only if a RetroBat install is available (fixtures were written from the docs, not a real
install).

- [ ] `C:\RetroBat` (or another drive) is detected with its game count.
- [ ] Dry run: no file written in RetroBat, no library change.
- [ ] Import: metadata, cover (thumbnail preferred, image as screenshot), favourite, play
      count/time and `custom-*.cfg` collections come through.
- [ ] Re-import changes nothing.
- [ ] If the ROMs folder was moved with `es_settings.cfg`, the games still match.

## 3. LaunchBox / Big Box

- [ ] `LaunchBox\Data\Platforms\*.xml` games are detected, relative `ApplicationPath` resolved.
- [ ] Play time, play count, last played, favourite, rating (0–5 → 0–1), notes/description.
- [ ] `Images\<platform>\Box - Front\<title>-01.*` becomes the cover (titles with `:` use `_`).
- [ ] Playlists (`Data\Playlists\*.xml`) become collections.
- [ ] Re-import changes nothing.

## 4. Pegasus

- [ ] A `metadata.pegasus.txt` at a game folder root (or a system folder) is detected.
- [ ] Two games with a multi-line description, relative `file:`, `media\<title>\boxFront.png`,
      `rating: 80%` → 0.8.
- [ ] A `collection:` block becomes a collection holding its games.
- [ ] Known limitation: Pegasus favourites (`favorites.txt`) and play statistics (`stats.db`)
      are not imported yet; emulator choices are not imported either.

## 5. Setup step and shared behaviour

- [ ] With ES-DE absent but another frontend found, the wizard shows the "existing" step and
      lists the frontend next to ES-DE.
- [ ] Only the most recently used frontend is ticked by default (most recent data file;
      ties: Playnite, LaunchBox, RetroBat, Pegasus).
- [ ] Ticking it and finishing the setup imports it; a failure shows one toast and does not
      block the rest of the setup.
- [ ] "Add this folder" works from the import screen: the folder is added as a game folder,
      the normal import starts, and the suggestion disappears.
- [ ] Hidden games in the source frontend stay visible in GameUnite (listed in the report).
- [ ] Emulator choices from the source frontend are not imported (S2 discovers the same
      executables); the report says so when relevant.

## 6. Things to check in the PR

- [ ] Bindings are regenerated and committed (`ui/src/lib/bindings/`).
- [ ] No personal path, Playnite file or media sample in the repository.
- [ ] The real Playnite dry run above was done on this PC (the Playnite data stays in
      `%APPDATA%\Playnite`; the test never reads it).
