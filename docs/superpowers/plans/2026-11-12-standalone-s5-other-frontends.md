# Standalone S5: import from other frontends, implementation plan

> **Status:** done, merged into `main` in November 2026. Boxes still open are checks on real hardware or with real accounts (see `docs/manual-tests/`), not code left to write.

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A user coming from RetroBat, LaunchBox / Big Box, Pegasus or Playnite brings their metadata, media, favorites, play data and collections into GameUnite with one import and a report, the same way an ES-DE user does today. One-shot import, no sync.

**Architecture:** A new crate `gu-frontends` holds one reader per frontend. Each reader only parses files and returns a common `Snapshot` (games with their absolute file path, metadata, play data, media files, collections). `gu-app::frontends` matches each snapshot game to a library game through the library roots of S1 (absolute path → root → system folder → relative path), then merges: metadata only into empty, unlocked fields; play data as the larger or later value; favorites as a union; media copied into GameUnite's media folder when the game has none of that kind; collections created or extended. Games not in the library are counted and listed in the report with a "add this folder as a game folder" suggestion. Spec: `docs/superpowers/specs/2026-11-12-standalone-design.md` section 9, and step 2 of the setup (section 7.2).

**Tech Stack:** Rust (quick-xml, existing `gu-esde` gamelist and collection readers), Svelte 5.

**Prerequisite:** S1 merged (roots and matching by absolute path), S3 merged for the setup step (the importers also work from Settings without S3). Branch `standalone-s5` from `main`.

**Order** (spec: by demand and by ease): RetroBat (ES gamelists: mostly reuse), LaunchBox (documented XML), Pegasus (text format), then Playnite after a spike (its library is a LiteDB database, no Rust reader exists).

---

## File structure

```
crates/gu-frontends/Cargo.toml
crates/gu-frontends/src/lib.rs          NEW  Snapshot, ExtGame, ExtCollection, Frontend detection
crates/gu-frontends/src/retrobat.rs     NEW
crates/gu-frontends/src/launchbox.rs    NEW
crates/gu-frontends/src/pegasus.rs      NEW
crates/gu-frontends/src/playnite.rs     NEW  after the spike (Task 6)
crates/gu-frontends/tests/fixtures/     NEW  small real files, anonymised (Task 0)
crates/gu-app/src/frontends.rs          NEW  match, merge, report
crates/gu-library/src/edit.rs etc.      MODIFY only if a merge helper is missing (Task 2)
src-tauri/src/commands.rs, state.rs     MODIFY frontends_detect, frontend_import(id, dry_run)
ui/src/views/ImportFrontend.svelte      NEW  preview (dry run) then import, report
ui/src/components/setup/Existing.svelte MODIFY list other frontends next to ES-DE
ui/src/lib/settings/sections.ts         MODIFY Library › "Import from another frontend"
ui/src/lib/i18n/en.json, fr.json        MODIFY
docs/manual-tests/standalone-s5.md      NEW
```

---

### Task 0: Fixtures from real installs

- [ ] **Step 1:** For each frontend available to you (or to a tester), copy small real files into `crates/gu-frontends/tests/fixtures/<frontend>/`, anonymised (user names in paths replaced by `user`):
  - RetroBat: `roms/snes/gamelist.xml` (3 games, one favorite, one with play count and time), one `emulationstation/.emulationstation/collections/custom-*.cfg`, and `emulationstation/.emulationstation/es_settings.cfg`.
  - LaunchBox: `Data/Platforms/<platform>.xml` (3 games), `Data/Playlists/<playlist>.xml`, `Data/Platforms.xml` (platform names and folders), the folder names under `Images/<platform>/`.
  - Pegasus: a `metadata.pegasus.txt` with 3 games and a collection header, and the user's `favorites.txt` / play statistics files from Pegasus' config folder (`%LOCALAPPDATA%\pegasus-frontend\`: check the actual file names).
  - Playnite: nothing yet (Task 6).
- [x] **Step 2:** `tests/fixtures/README.md`: origin, version of the frontend, date, what was anonymised; "not captured" for the others (their readers are then written from the documentation and marked unverified in the PR).
- [x] **Step 3: Commit** `test(frontends): real files from RetroBat, LaunchBox and Pegasus`.

---

### Task 1: The common snapshot

**Files:**
- Create: `crates/gu-frontends/Cargo.toml`, `crates/gu-frontends/src/lib.rs`
- Modify: root `Cargo.toml` (member, workspace dependency)

- [x] **Step 1: Write the failing test** in `lib.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detection_lists_only_installed_frontends() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(tmp.path().join("RetroBat/emulationstation")).unwrap();
        std::fs::create_dir_all(tmp.path().join("LaunchBox/Data/Platforms")).unwrap();
        let found = detect(&[tmp.path().to_path_buf()]);
        let kinds: Vec<_> = found.iter().map(|f| f.kind).collect();
        assert_eq!(kinds, vec![Kind::RetroBat, Kind::LaunchBox]);
    }
}
```

- [x] **Step 2: Run it to verify it fails.** Run: `cargo test -p gu-frontends`. Expected: FAIL.
- [x] **Step 3: Implement**:

```rust
//! Other frontends' libraries, read into one shape (standalone spec section 9).

pub mod launchbox;
pub mod pegasus;
pub mod retrobat;

use gu_core::MediaKind;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    RetroBat,
    LaunchBox,
    Pegasus,
    Playnite,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Installed {
    pub kind: Kind,
    pub dir: PathBuf,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ExtGame {
    /// Absolute path of the game file or folder.
    pub file: PathBuf,
    /// The frontend's platform or system name, as a hint when the path is not under a root.
    pub platform: Option<String>,
    pub name: Option<String>,
    pub description: Option<String>,
    pub release_date: Option<String>,
    pub developer: Option<String>,
    pub publisher: Option<String>,
    pub genre: Option<String>,
    pub players: Option<(u8, u8)>,
    /// 0 to 1.
    pub rating: Option<f32>,
    pub favorite: bool,
    pub hidden: bool,
    pub play_count: u32,
    pub playtime_s: u64,
    /// Unix seconds.
    pub last_played: Option<i64>,
    pub media: Vec<(MediaKind, PathBuf)>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ExtCollection {
    pub name: String,
    pub files: Vec<PathBuf>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Snapshot {
    pub games: Vec<ExtGame>,
    pub collections: Vec<ExtCollection>,
    pub warnings: Vec<String>,
}

/// Frontends installed under the given folders (drive roots, user folders, Program Files).
pub fn detect(starts: &[PathBuf]) -> Vec<Installed> {
    let mut out = Vec::new();
    for s in starts {
        for (kind, rel, marker) in [
            (Kind::RetroBat, "RetroBat", "emulationstation"),
            (Kind::LaunchBox, "LaunchBox", "Data/Platforms"),
        ] {
            let dir = s.join(rel);
            if dir.join(marker).is_dir() && !out.iter().any(|i: &Installed| i.dir == dir) {
                out.push(Installed { kind, dir });
            }
        }
    }
    out
}
```

Pegasus has no fixed install folder (its metadata files sit next to the games): it is detected through S1's roots (a `metadata.pegasus.txt` at a root or system folder) in Task 4. Playnite is detected by `%APPDATA%\Playnite\library` in Task 6.

- [x] **Step 4: Run the test.** Expected: PASS.
- [x] **Step 5: Commit** `feat(frontends): common snapshot of another frontend's library`.

---

### Task 2: Matching and merging into the library

**Files:**
- Create: `crates/gu-app/src/frontends.rs`

- [x] **Step 1: Write the failing tests** (build a library with the module helpers of `crates/gu-app/tests/pipeline.rs`: one root `C:/r` with `snes/a.sfc` imported, `a.sfc` has a name and no description, play time 100 s):

```rust
#[test]
fn a_snapshot_game_is_merged_into_its_library_game() {
    // ExtGame { file: C:/r/snes/a.sfc, description: Some("D"), name: Some("Other name"),
    //           favorite: true, playtime_s: 500, play_count: 3, last_played: Some(10) }
    let report = merge(&mut lib, &dirs, &snapshot, &media_dir, false).unwrap();
    // description filled (was empty), name kept (was set), favorite on,
    // playtime 500 (max), play count 3, last played 10; report.matched == 1
}

#[test]
fn locked_fields_and_existing_media_are_kept() {
    // the game's description is locked (game_locks): unchanged;
    // it has a cover: the snapshot's cover is not copied; its missing screenshot is copied
    // into media_dir/snes/screenshots/a.png
}

#[test]
fn games_outside_the_roots_are_reported_with_their_folder() {
    // ExtGame { file: E:/other/snes/b.sfc } → report.not_found == 1,
    // report.suggested_roots == [E:/other] (the folder above the system folder when the
    // folder name is a system alias, else the file's folder)
}

#[test]
fn collections_are_created_or_extended() {
    // ExtCollection { name: "RPG", files: [a.sfc] } with an existing "RPG" collection
    // holding another game: both games in it, no duplicate collection
}

#[test]
fn a_dry_run_changes_nothing() {
    // merge(.., dry_run = true) returns the same counts and leaves the database unchanged
}
```

Write each test fully with the helpers you find; the comments state the setup and the assertions.

- [x] **Step 2: Run them to verify they fail.** Run: `cargo test -p gu-app frontends`. Expected: FAIL.
- [x] **Step 3: Implement** `merge(lib, dirs: &[SystemDir], snap, media_dir, dry_run) -> Report { matched, updated_fields, favorites, media_copied, collections, not_found, suggested_roots, warnings }`:
  - match: the `SystemDir` whose `dir` is a prefix of `file` (case-insensitive on Windows), relative path with `/`, then the library game `(system, path)`; for a folder game or an `.m3u`, the same rule applies to the folder or playlist path;
  - metadata: for each field, write only when the library value is empty and the field is not locked, through the library's existing edit API (`edit_game`), so locks and the ES-DE write-back rules stay in one place; if `edit_game` locks the field it writes (an "edited by the user" lock), add a variant that does not lock, since an import is not a user edit;
  - play data: `play_count = max`, `playtime_s = max`, `last_played = max`, favorite = existing OR imported; hidden is not imported (the user hid it in another frontend, maybe for reasons that do not apply here; list it in the report instead);
  - media: copy (never move) into `media_dir/<system>/<kind folder>/<game stem>.<ext>` with the same naming as ES-DE compatible media (`media_files.rs`), only when the game has no media of that kind;
  - collections: `create_collection` when the name does not exist, then add the matched games not already in it;
  - everything in one transaction; `dry_run` rolls it back and skips the file copies.
- [x] **Step 4: Run the tests.** Expected: PASS.
- [x] **Step 5: Commit** `feat(app): merge another frontend's snapshot into the library`.

---

### Task 3: RetroBat

RetroBat is EmulationStation-based: `roms\<system>\gamelist.xml` next to the games (paths relative to the system folder, `./` prefix), media under `roms\<system>\images\`, `videos\`, `manuals\` referenced by the gamelist (`<image>`, `<thumbnail>`, `<marquee>`, `<video>`, `<fanart>`, `<manual>`), custom collections in `emulationstation\.emulationstation\collections\custom-<name>.cfg`, `ROMs` folder possibly moved (`es_settings.cfg`, setting `RomsFolder` or similar: check the fixture).

**Files:**
- Create: `crates/gu-frontends/src/retrobat.rs`

- [x] **Step 1: Write the failing test** on the Task 0 fixture (or an inline gamelist if not captured):

```rust
#[test]
fn reads_gamelists_media_and_collections() {
    let dir = fixture("retrobat");
    let snap = read(&dir);
    let a = snap.games.iter().find(|g| g.file.ends_with("snes/Game A.sfc")).unwrap();
    assert!(a.favorite);
    assert_eq!(a.play_count, 3);
    assert!(a.media.iter().any(|(k, p)| *k == MediaKind::Cover && p.ends_with("images/Game A-image.png")));
    assert_eq!(snap.collections[0].files.len(), 2);
}
```

- [x] **Step 2: Run it to verify it fails.** Expected: FAIL.
- [x] **Step 3: Implement** `read(dir) -> Snapshot` with `gu_esde::gamelist::parse_gamelist` for each `roms\*\gamelist.xml` and `gu_esde::collections::read_collections` for the collections (their paths use `%ROMPATH%`: replace by the RetroBat ROM folder). Map RetroBat's media tags to `MediaKind` (`image` → cover or screenshot depending on RetroBat's scraper setting: take `thumbnail` as cover when both exist, `image` as screenshot; check the fixture). Playtime: EmulationStation stores `<gametime>` in seconds and `<lastplayed>` as `YYYYMMDDTHHMMSS`; reuse what `gu-esde` already parses.
- [x] **Step 4: Run the test.** Expected: PASS.
- [x] **Step 5: Commit** `feat(frontends): RetroBat reader`.

---

### Task 4: LaunchBox and Pegasus

**LaunchBox:** `Data\Platforms\<platform>.xml` (`<LaunchBox><Game>` with `Title`, `ApplicationPath` (relative to the LaunchBox folder or absolute), `Platform`, `Favorite`, `PlayCount`, `PlayTime` (seconds), `LastPlayedDate` (ISO 8601), `Notes`, `Developer`, `Publisher`, `ReleaseDate`, `Genre`, `MaxPlayers`, `CommunityStarRating` (0 to 5), `Hide`), playlists in `Data\Playlists\*.xml` (`<Playlist><Name>`, `<PlaylistGame><GameId>` matching `<Game><ID>`), images in `Images\<platform>\<image type>\<title>-01.<ext>` (`Box - Front` → cover, `Screenshot - Gameplay` → screenshot, `Clear Logo` → marquee, `Fanart - Background` → fanart; titles with `:` and other invalid characters replaced by `_`).

**Pegasus:** `metadata.pegasus.txt` (or `.metadata.txt`) in a ROM folder: `collection: <name>` blocks with `files:`/`extensions:`, then `game: <title>` blocks with `file:` (relative to the metadata file), `developer:`, `publisher:`, `genre:`, `players:`, `release:`, `rating:` (percent), `description:` (multi-line, continuation lines indented, a line with only `.` is an empty line); media in `media\<game title>\<boxFront|screenshot|logo|background>.<ext>` next to the metadata file. Favorites and play statistics live in Pegasus' config folder (Task 0 tells the file names and format).

**Files:**
- Create: `crates/gu-frontends/src/launchbox.rs`, `crates/gu-frontends/src/pegasus.rs`

- [x] **Step 1: Write the failing tests** (fixtures of Task 0, or inline files): LaunchBox: a game with a relative `ApplicationPath` gets an absolute `file`, `PlayTime` and `PlayCount` read, the `Box - Front` image found with the `_` replacement, a playlist becomes a collection; Pegasus: two games with a multi-line description, a relative `file:`, a `media\<title>\boxFront.png` cover, the `rating: 80%` read as 0.8, a `collection:` header becomes a collection holding its games.
- [x] **Step 2: Run them to verify they fail.** Expected: FAIL.
- [x] **Step 3: Implement** both readers with `quick-xml` (LaunchBox) and a line parser (Pegasus: `key: value`, continuation lines start with whitespace, `#` comments). Pegasus detection: `detect_in_roots(roots) -> Vec<PathBuf>` returns every `metadata.pegasus.txt` / `.metadata.txt` at a root or in a system folder.
- [x] **Step 4: Run the tests.** Expected: PASS.
- [x] **Step 5: Commit** `feat(frontends): LaunchBox and Pegasus readers`.

---

### Task 5: Import screen and setup step

**Files:**
- Modify: `src-tauri/src/commands.rs`, `state.rs` (`frontends_detect() -> Vec<{kind, dir, games}>`, `frontend_import(kind, dir, dry_run) -> Report`)
- Create: `ui/src/views/ImportFrontend.svelte`
- Modify: `ui/src/components/setup/Existing.svelte` (S3), `ui/src/lib/settings/sections.ts`, i18n files

- [x] **Step 1: Write the failing Vitest test** for a `reportLines(report)` helper (new `ui/src/lib/frontends.ts`): "212 games matched", "48 descriptions and 30 covers added", "12 favorites", "3 collections", "15 games not in your game folders: add E:\other?" (only the non-zero lines, in this order).
- [x] **Step 2: Run it to verify it fails**, then **implement**: the screen runs a dry run first and shows its report, A imports, then shows the final report with "Add this folder" buttons for the suggested roots (S1's `root_add`, then a re-import). The setup's `existing` step lists every detected frontend next to ES-DE with "Import" ticked for the most recently used one only (most recent modification date of its data files). Settings › Library gets "Import from another frontend".
- [x] **Step 3: Run** `npm --prefix ui run test && npm --prefix ui run check && cargo test --workspace`. Expected: PASS.
- [x] **Step 4: Commit** `feat(ui): import from another frontend, with a preview and a report`.

---

### Task 6: Playnite (spike, then reader)

Playnite keeps its library in LiteDB files (`%APPDATA%\Playnite\library\games.db`, or the `library` folder of a portable install). There is no maintained LiteDB reader in Rust.

- [x] **Step 1: Spike (time-boxed, half a day)**, write the result in `docs/superpowers/specs/2026-11-12-standalone-design.md` section 9 (or a short note under `docs/`):
  1. LiteDB file format (v4 for Playnite 9 / 10: check the version): can the `games` collection be read with a small Rust reader (pages, BSON documents)? Estimate the size.
  2. Alternative: a tiny Playnite extension (C#, MIT) that exports the library as JSON (`Name`, `Roms[].Path`, `Platforms`, `Favorite`, `Playtime`, `PlayCount`, `LastActivity`, `CoverImage`, `BackgroundImage`, `Description`, `Developers`, `Genres`, categories and tags as collections), installed by the user and run once.
  3. Alternative: ask the user to export with an existing community extension (search Playnite's add-on database for a library exporter and check its licence and output).
- [x] **Step 2:** Implement the chosen option as `playnite.rs` returning a `Snapshot` (PC store games are skipped: GameUnite already has them through S4; only emulated games with `Roms` are imported), with tests on a fixture made from a real Playnite library, then add Playnite to `detect` and to the import screen.
- [x] **Step 3: Commit** `feat(frontends): Playnite reader`.

---

### Task 7: Manual test and PR

**Files:**
- Create: `docs/manual-tests/standalone-s5.md`

- [ ] **Step 1: Manual test**, for each frontend available: a real install with its ROM folder added as a GameUnite root; dry run report, import, then check five games (metadata, cover, favorite, play time) and one collection; import a second time: nothing changes (idempotent); a game outside the roots: suggestion shown, "Add this folder" works. (Automated checks and the Playnite reader validation are done; the GUI steps await Wabfall, see `docs/manual-tests/standalone-s5.md`.)
- [x] **Step 2: Full check**: `cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace && npm --prefix ui run test && npm --prefix ui run check && npm run e2e`. Expected: PASS.
- [x] **Step 3: Commit and open the PR** "feat: import from RetroBat, LaunchBox, Pegasus and Playnite (standalone S5)".

---

## Self-review against the spec

| Spec | Where |
|---|---|
| Same importer model as ES-DE: metadata, media, collections, play data | Tasks 2 to 4 |
| Emulator choices | not imported: other frontends name emulators their own way; S2 already finds the same executables. Listed in the report as "emulator choices not imported" when the source has them |
| One at a time, in order of demand: Playnite, LaunchBox, RetroBat, Pegasus | order changed to ease of implementation (RetroBat and LaunchBox first, Playnite after a spike); say so in the PR |
| One-shot import with a report, no sync | Tasks 2, 5 (dry run, report, idempotent) |
| Setup step 2 lists other frontends | Task 5 |
