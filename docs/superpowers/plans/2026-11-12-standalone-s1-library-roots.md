# Standalone S1: library roots and ROM scanner, implementation plan

> **Status:** done, merged into `main` in November 2026. Boxes still open are checks on real hardware or with real accounts (see `docs/manual-tests/`), not code left to write.

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** ROMs can live in several folders, laid out any way (ES-DE, EmuDeck, RetroBat, No-Intro names, one folder per console anywhere, a messy folder): GameUnite recognises the system of each folder and file, lists what it could not recognise with a one-button fix, keeps watching local folders, and can propose (never impose) a clean layout.

**Architecture:** Settings get `library.roots` (multi-system or single-system folders). A resolver turns the roots into `SystemDir`s (root, system, folder) using the catalog's aliases (S0), then the existing `gu-esde` scanner lists each folder's games. Loose files and unknown folders go through a recogniser: unique extension, then a small header sniffer (ISO 9660 `SYSTEM.CNF`, GameCube/Wii/3DS/Switch/Sega headers, inside a CHD or a zip), on a few kilobytes. What stays unknown is stored for a "Not recognised" screen. Games keep their identity (system, path relative to the system folder) and gain a `root_id`; the launcher computes `%ROMPATH%` and the system folder from it. A `notify` watcher triggers incremental rescans on local disks; network shares are rescanned on a timer. Spec: `docs/superpowers/specs/2026-11-12-standalone-design.md` section 5.

**Tech Stack:** Rust (notify, chd, zip, windows `GetDriveTypeW`), Svelte 5.

**Prerequisite:** S0 merged (catalog, aliases, `Sources.catalog`). Branch `standalone-s1` from `main`.

**Identity decision:** a game stays `(system_id, path)` (the `UNIQUE` constraint of `games` is not rebuilt). A new column `root_id` records which root the file was found in. The same relative path in two roots of the same system (a copy on the internal disk and on the NAS) is one game: the first root in the list wins and the other copy is reported as a duplicate in the scan report. This keeps every existing row, collection and play session valid with an `ALTER TABLE` only.

**Out of scope:** checksum identification (No-Intro / Redump / libretro databases): spec section 11 asks for a licence check first. The recogniser has a hook for it (`Confidence::Guess`), filled by a later plan.

---

## File structure

```
crates/gu-systems/src/recognise.rs     NEW  folder -> system, extension -> system, file -> system
crates/gu-systems/src/sniff/mod.rs     NEW  header sniffing entry point
crates/gu-systems/src/sniff/iso9660.rs NEW  minimal ISO 9660 root directory reader (ISO and raw BIN)
crates/gu-systems/src/sniff/headers.rs NEW  console signatures
crates/gu-systems/src/debris.rs        NEW  files that are never games
crates/gu-systems/tests/fixtures/sniff/ NEW tiny synthetic images built by the tests
crates/gu-app/src/roots.rs             NEW  LibraryRoot, resolve roots -> SystemDirs, migration from romDir
crates/gu-app/src/settings.rs          MODIFY library.roots, library.folderSystems, library.rescanMinutes
crates/gu-app/src/pipeline.rs          MODIFY build_batch iterates SystemDirs; unrecognised list
crates/gu-app/src/resolve.rs           MODIFY system folder and %ROMPATH% from the game's root
crates/gu-app/src/watch.rs             NEW  notify watcher + network rescan timer
crates/gu-app/src/organise.rs          NEW  "Organise my ROMs": plan, apply, undo
crates/gu-library/migrations/00NN_roots.sql  NEW (next free number)
crates/gu-library/src/import.rs        MODIFY root_id, unrecognised table
crates/gu-library/src/user.rs          MODIFY LaunchPrefs.root_id
src-tauri/src/commands.rs, state.rs    MODIFY roots CRUD, unrecognised list and fix, organise
ui/src/views/Roots.svelte              NEW  Settings › Library › Game folders
ui/src/views/Unrecognised.svelte       NEW
ui/src/views/Organise.svelte           NEW
ui/src/lib/settings/sections.ts        MODIFY
ui/src/lib/i18n/en.json, fr.json       MODIFY
docs/manual-tests/standalone-s1.md     NEW
```

---

### Task 1: Recognising folders and extensions

**Files:**
- Create: `crates/gu-systems/src/recognise.rs`, `crates/gu-systems/src/debris.rs`
- Modify: `crates/gu-systems/src/lib.rs` (`pub mod recognise; pub mod debris; pub mod sniff;`)

- [x] **Step 1: Write the failing tests** in `recognise.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::Catalog;

    fn cat() -> &'static Catalog {
        crate::catalog()
    }

    #[test]
    fn folder_names() {
        let r = Recogniser::new(cat());
        assert_eq!(r.folder("snes"), Some("snes"));
        assert_eq!(r.folder("Super Nintendo"), Some("snes"));
        assert_eq!(r.folder("Nintendo - Super Nintendo Entertainment System"), Some("snes"));
        assert_eq!(r.folder("Mes jeux"), None);
    }

    #[test]
    fn unique_extensions_only() {
        let r = Recogniser::new(cat());
        assert_eq!(r.extension("Mario Kart DS.nds"), Some("nds"));
        assert_eq!(r.extension("Zelda.3ds"), Some("n3ds"));
        assert_eq!(r.extension("Game.iso"), None, ".iso is used by many systems");
        assert_eq!(r.extension("Game.zip"), None);
    }

    #[test]
    fn debris_is_never_a_game() {
        for f in ["readme.txt", "Game.nfo", "x.sfv", "cover.jpg", "setup.exe", "a.msi", "Thumbs.db"] {
            assert!(crate::debris::is_debris(f), "{f}");
        }
        assert!(!crate::debris::is_debris("Game.chd"));
    }
}
```

- [x] **Step 2: Run them to verify they fail**

Run: `cargo test -p gu-systems recognise`
Expected: FAIL.

- [x] **Step 3: Implement.** `debris.rs`:

```rust
//! Files found in ROM folders that are never games (spec 5.2).

const EXTENSIONS: &[&str] = &[
    ".txt", ".nfo", ".sfv", ".md5", ".sha1", ".diz", ".url", ".htm", ".html", ".pdf",
    ".jpg", ".jpeg", ".png", ".gif", ".bmp", ".webp", ".mp4", ".mkv",
    ".exe", ".msi", ".dll", ".bat", ".ps1", ".db", ".ini", ".xml", ".json", ".log",
    ".srm", ".sav", ".state", ".torrent", ".part", ".!qb",
];

pub fn is_debris(file_name: &str) -> bool {
    let lower = file_name.to_lowercase();
    lower == "thumbs.db" || lower == "desktop.ini" || EXTENSIONS.iter().any(|e| lower.ends_with(e))
}
```

`.bat` and `.exe` are games for the `windows` system: `is_debris` is only applied to files that are not inside a recognised system folder (Task 4 does that).

`recognise.rs`:

```rust
//! Which system a folder or a file belongs to (spec 5.2, steps 1 to 3).

use crate::{fold, Catalog};
use std::collections::HashMap;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Confidence {
    /// Folder alias, unique extension or header: used without asking.
    Sure,
    /// Shown in "Not recognised" with this guess preselected.
    Guess,
}

pub struct Recogniser<'c> {
    catalog: &'c Catalog,
    /// Extension → the only system that uses it.
    unique: HashMap<String, &'c str>,
}

impl<'c> Recogniser<'c> {
    pub fn new(catalog: &'c Catalog) -> Self {
        let mut count: HashMap<&str, Vec<&str>> = HashMap::new();
        for s in &catalog.systems {
            for e in &s.extensions {
                count.entry(e.as_str()).or_default().push(s.id.as_str());
            }
        }
        let unique = count
            .into_iter()
            .filter(|(_, ids)| ids.len() == 1)
            .map(|(e, ids)| (e.to_string(), ids[0]))
            .collect();
        Self { catalog, unique }
    }

    pub fn folder(&self, name: &str) -> Option<&'c str> {
        self.catalog.by_alias(name).map(|s| s.id.as_str())
    }

    pub fn extension(&self, file_name: &str) -> Option<&'c str> {
        let lower = file_name.to_lowercase();
        let ext = &lower[lower.rfind('.')?..];
        self.unique.get(ext).copied()
    }

    /// Extension, then content. `None` when nothing is sure enough.
    pub fn file(&self, path: &Path) -> Option<(&'c str, Confidence)> {
        let name = path.file_name()?.to_string_lossy();
        if let Some(id) = self.extension(&name) {
            return Some((id, Confidence::Sure));
        }
        let id = crate::sniff::sniff(path)?;
        let id = self.catalog.get(id).map(|s| s.id.as_str())?;
        Some((id, Confidence::Sure))
    }
}

/// Folder key used in `library.folderSystems` (case and accent insensitive).
pub fn folder_key(name: &str) -> String {
    fold(name)
}
```

Before relying on `unique_extensions_only`, print the unique extensions of the real catalog once (`cargo test -p gu-systems -- --nocapture` with a temporary `println!`): ES-DE lists `.nds` and `.3ds` for a few other systems too (multi-system cores). If so, add an `exclusiveExtensions` list to the catalog entries concerned instead of computing uniqueness, and test that list.

- [x] **Step 4: Run the tests**

Run: `cargo test -p gu-systems`
Expected: PASS (with `sniff` an empty module returning `None` for now).

- [x] **Step 5: Commit**

```bash
git add crates/gu-systems
git commit -m "feat(systems): recognise systems by folder alias and unique extension"
```

---

### Task 2: Header sniffing

Signatures (verify each against a real dump before merging; the tests below build synthetic files):

| System | Where | What |
|---|---|---|
| GameCube | ISO offset `0x1C` | `C2 33 9F 3D` |
| Wii | ISO offset `0x18` | `5D 1C 9E A3` |
| GameCube / Wii in RVZ, WIA | magic `RVZ\x01` / `WIA\x01` at 0, disc header copy in the file header (Dolphin `WIABlob.h`: `disc_header` in header 2) | then same two magics |
| 3DS (`.cci`, `.3ds` already unique) | offset `0x100` | `NCSD` |
| Switch XCI | offset `0x100` | `HEAD` |
| Saturn | offset 0 (ISO) or `0x10` (raw 2352 BIN) | `SEGA SEGASATURN` |
| Mega-CD | same places | `SEGADISCSYSTEM` |
| Dreamcast | same places (first data track) | `SEGA SEGAKATANA` |
| PS1 / PS2 | ISO 9660 root, `SYSTEM.CNF` | `BOOT2` → ps2, `BOOT` → psx |
| PSP | ISO 9660 root | `UMD_DATA.BIN` or `PSP_GAME` folder |
| PS3 folder game | `PS3_GAME/PARAM.SFO` | ps3 |
| CHD | `MComprHD` at 0 | first sectors read with the `chd` crate, then the rules above |
| zip | central directory | one entry whose extension is unique (Task 1) |

**Files:**
- Create: `crates/gu-systems/src/sniff/mod.rs`, `iso9660.rs`, `headers.rs`
- Modify: `crates/gu-systems/Cargo.toml` (`chd.workspace = true`, `zip.workspace = true`)

- [x] **Step 1: Write the failing tests** in `sniff/mod.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn file_with(bytes: &[(usize, &[u8])], len: usize) -> tempfile::NamedTempFile {
        let mut buf = vec![0u8; len];
        for (at, b) in bytes {
            buf[*at..*at + b.len()].copy_from_slice(b);
        }
        let mut f = tempfile::Builder::new().suffix(".iso").tempfile().unwrap();
        f.write_all(&buf).unwrap();
        f
    }

    #[test]
    fn gamecube_and_wii_discs() {
        let gc = file_with(&[(0x1C, &[0xC2, 0x33, 0x9F, 0x3D])], 0x100);
        let wii = file_with(&[(0x18, &[0x5D, 0x1C, 0x9E, 0xA3])], 0x100);
        assert_eq!(sniff(gc.path()), Some("gc"));
        assert_eq!(sniff(wii.path()), Some("wii"));
    }

    #[test]
    fn sega_discs_iso_and_raw() {
        let iso = file_with(&[(0, b"SEGA SEGASATURN ")], 0x1000);
        let raw = file_with(&[(0x10, b"SEGA SEGAKATANA ")], 0x1000);
        assert_eq!(sniff(iso.path()), Some("saturn"));
        assert_eq!(sniff(raw.path()), Some("dreamcast"));
    }

    #[test]
    fn playstation_by_system_cnf() {
        let ps2 = iso9660::tests::image(&[("SYSTEM.CNF;1", b"BOOT2 = cdrom0:\\SLES_123.45;1\r\n")]);
        let ps1 = iso9660::tests::image(&[("SYSTEM.CNF;1", b"BOOT = cdrom:\\SLUS_000.01;1\r\n")]);
        let psp = iso9660::tests::image(&[("UMD_DATA.BIN;1", b"ULES-00001|")]);
        assert_eq!(sniff(ps2.path()), Some("ps2"));
        assert_eq!(sniff(ps1.path()), Some("psx"));
        assert_eq!(sniff(psp.path()), Some("psp"));
    }

    #[test]
    fn unknown_content() {
        let f = file_with(&[], 0x9000);
        assert_eq!(sniff(f.path()), None);
    }
}
```

`iso9660::tests::image` is a test helper (`pub(crate)` inside `#[cfg(test)] pub mod tests`) that writes a minimal ISO: 16 empty sectors, a Primary Volume Descriptor at sector 16 (`\x01CD001\x01`, root directory record at byte 156 of the PVD pointing to sector 18), a terminator at sector 17, and the root directory at sector 18 with one record per file pointing to the following sectors, 2048-byte sectors. Write it in `iso9660.rs` next to the reader.

- [x] **Step 2: Run them to verify they fail**

Run: `cargo test -p gu-systems sniff`
Expected: FAIL.

- [x] **Step 3: Implement.**
  - `iso9660.rs`: `pub struct Image { file: File, sector: u64, offset: u64 }` where `(sector, offset)` is `(2048, 0)` for an ISO and `(2352, 24)` for a raw Mode 2 BIN (`(2352, 16)` for Mode 1; detect by finding `CD001` at sector 16 with each layout); `pub fn open(path) -> Option<Image>`; `pub fn root_entry(&mut self, name: &str) -> Option<Entry { lba: u32, size: u32, is_dir: bool }>` (reads the root directory extent, compares names case-insensitively without the `;1` version); `pub fn read_file(&mut self, e: &Entry, max: usize) -> Option<Vec<u8>>`. Never read more than the root directory and 4 KiB of one file.
  - `headers.rs`: `pub fn by_signature(head: &[u8]) -> Option<&'static str>` with the table above for the first 64 KiB (`gc`, `wii`, `saturn`, `segacd`, `dreamcast`, `n3ds`, `switch`), and `pub fn by_iso(img: &mut Image) -> Option<&'static str>` for `SYSTEM.CNF` (`BOOT2` before `BOOT`), `UMD_DATA.BIN` / `PSP_GAME`.
  - `mod.rs`: `pub fn sniff(path: &Path) -> Option<&'static str>`: folder → `PS3_GAME/PARAM.SFO` gives `ps3`; `.zip` → central directory names, first entry whose extension `Recogniser` finds unique (pass the unique map in: change the signature to `sniff(path, unique: &dyn Fn(&str) -> Option<&'static str>)` if needed); `.chd` → open with `chd::Chd::open`, read the first hunks into a buffer (64 KiB), then `by_signature` and, for CD images, the ISO rules on the decompressed sectors (read sectors through the hunk API: CD hunks hold 2352 + 96 bytes per frame); `.rvz`/`.wia` → the disc header copy, then `by_signature`; other files → read 64 KiB, `by_signature`, then `iso9660::open` and `by_iso`.

The CHD branch is the longest: write its own test with a tiny CHD made by `chdman createcd` from the synthetic PS2 image (commit it under `tests/fixtures/sniff/ps2.chd`, a few KiB) if `chdman` is available on the dev machine; otherwise test the CHD branch by hand (manual test, Task 9) and say so in the PR.

- [x] **Step 4: Run the tests**

Run: `cargo test -p gu-systems`
Expected: PASS.

- [x] **Step 5: Commit**

```bash
git add crates/gu-systems
git commit -m "feat(systems): recognise discs and cartridges by their headers"
```

---

### Task 3: Library roots in the settings

**Files:**
- Create: `crates/gu-app/src/roots.rs`
- Modify: `crates/gu-app/src/settings.rs`, `crates/gu-app/src/lib.rs`

- [x] **Step 1: Write the failing tests** in `roots.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rom_dir_becomes_the_main_root_once() {
        let mut lib = LibrarySettings::default();
        assert!(migrate_rom_dir(&mut lib, Some(Path::new(r"D:\Games\roms"))));
        assert_eq!(lib.roots.len(), 1);
        assert_eq!(lib.roots[0].id, MAIN);
        assert_eq!(lib.roots[0].system, None);
        assert!(!migrate_rom_dir(&mut lib, Some(Path::new(r"E:\other"))), "only when there is no root");
    }

    #[test]
    fn new_ids_are_unique() {
        let mut lib = LibrarySettings::default();
        let a = add_root(&mut lib, PathBuf::from(r"E:\PS2 ISOs"), Some("ps2".into()));
        let b = add_root(&mut lib, PathBuf::from(r"\\nas\roms"), None);
        assert_ne!(a, b);
        assert!(lib.roots.iter().all(|r| r.watch));
    }
}
```

- [x] **Step 2: Run them to verify they fail.** Run: `cargo test -p gu-app roots`. Expected: FAIL.

- [x] **Step 3: Implement.** In `settings.rs`, `LibrarySettings` gets:

```rust
    /// Folders that contain games (spec 5.1). Empty: `romDir`, ES-DE's ROMDirectory or ~/ROMs,
    /// as before, through `roots::effective_roots`.
    pub roots: Vec<LibraryRoot>,
    /// Folder name (folded, see `gu_systems::recognise::folder_key`) → system, written by the
    /// "Not recognised" screen.
    pub folder_systems: std::collections::BTreeMap<String, String>,
    /// Network roots are rescanned this often (minutes); 0 = only on demand.
    pub rescan_minutes: u32,
```

with `LibraryRoot { id: String, path: PathBuf, system: Option<String>, watch: bool }` (serde camelCase, `TS`), default `rescan_minutes: 60`. In `roots.rs`: `pub const MAIN: &str = "main";`, `migrate_rom_dir(lib, rom_dir) -> bool` (adds `{ id: MAIN, path, system: None, watch: true }` when `roots` is empty), `add_root(lib, path, system) -> String` (id `r<n>` with the first free n), `effective_roots(settings, sources_rom_root) -> Vec<LibraryRoot>` (the roots, or one `MAIN` root on `Sources.rom_root` when the list is empty, so nothing changes for a user who never opens the new screen). Call `migrate_rom_dir` once at start-up in `state.rs` with the resolved `rom_root` and save.

- [x] **Step 4: Run the tests.** Run: `cargo test -p gu-app`. Expected: PASS.

- [x] **Step 5: Commit**

```bash
git add crates/gu-app src-tauri
git commit -m "feat(app): library roots in the settings, migrated from romDir"
```

---

### Task 4: From roots to system folders

**Files:**
- Modify: `crates/gu-app/src/roots.rs`

- [x] **Step 1: Write the failing tests**:

```rust
    fn touch(p: &Path) {
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, b"").unwrap();
    }

    #[test]
    fn multi_system_root_with_any_folder_names() {
        let tmp = tempfile::tempdir().unwrap();
        touch(&tmp.path().join("snes/a.sfc"));
        touch(&tmp.path().join("Nintendo - Game Boy Advance/b.gba"));
        touch(&tmp.path().join("Mes jeux/c.nds"));
        touch(&tmp.path().join("loose.nds"));
        touch(&tmp.path().join("readme.txt"));
        let root = LibraryRoot { id: MAIN.into(), path: tmp.path().into(), system: None, watch: true };
        let r = resolve(&[root], gu_systems::catalog(), &Default::default());
        let dirs: Vec<_> = r.dirs.iter().map(|d| (d.system.as_str(), d.dir.file_name().unwrap().to_string_lossy().into_owned())).collect();
        assert!(dirs.contains(&("snes", "snes".into())));
        assert!(dirs.contains(&("gba", "Nintendo - Game Boy Advance".into())));
        assert_eq!(r.unknown_folders, vec![tmp.path().join("Mes jeux")]);
        assert_eq!(r.loose, vec![(tmp.path().join("loose.nds"), "nds".to_string())]);
        assert!(r.unrecognised.is_empty(), "debris is not reported");
    }

    #[test]
    fn single_system_root_and_folder_fix() {
        let tmp = tempfile::tempdir().unwrap();
        touch(&tmp.path().join("ps2/x.iso"));
        touch(&tmp.path().join("Mes jeux/c.md"));
        let single = LibraryRoot { id: "r1".into(), path: tmp.path().join("ps2"), system: Some("ps2".into()), watch: true };
        let multi = LibraryRoot { id: MAIN.into(), path: tmp.path().into(), system: None, watch: true };
        let mut fixes = std::collections::BTreeMap::new();
        fixes.insert(gu_systems::recognise::folder_key("Mes jeux"), "megadrive".to_string());
        let r = resolve(&[single, multi], gu_systems::catalog(), &fixes);
        assert!(r.dirs.iter().any(|d| d.root_id == "r1" && d.system == "ps2" && d.dir == tmp.path().join("ps2")));
        assert!(r.dirs.iter().any(|d| d.system == "megadrive"));
    }
```

- [x] **Step 2: Run them to verify they fail.** Run: `cargo test -p gu-app roots`. Expected: FAIL.

- [x] **Step 3: Implement**:

```rust
#[derive(Debug, Clone, PartialEq)]
pub struct SystemDir {
    pub root_id: String,
    /// The root folder: `%ROMPATH%` for this system's commands.
    pub root: PathBuf,
    pub system: String,
    pub dir: PathBuf,
}

#[derive(Debug, Default)]
pub struct Resolved {
    pub dirs: Vec<SystemDir>,
    /// Sub-folders of a multi-system root whose name is not a system and whose files are
    /// not recognised either.
    pub unknown_folders: Vec<PathBuf>,
    /// Files at the top of a multi-system root, recognised.
    pub loose: Vec<(PathBuf, String)>,
    /// Files at the top of a multi-system root, not recognised (debris excluded).
    pub unrecognised: Vec<PathBuf>,
}

pub fn resolve(
    roots: &[LibraryRoot],
    catalog: &gu_systems::Catalog,
    fixes: &std::collections::BTreeMap<String, String>,
) -> Resolved { … }
```

Rules: a single-system root gives one `SystemDir` (`dir = root.path`). A multi-system root: for each sub-folder, `fixes[folder_key(name)]`, else `Recogniser::folder(name)`; a hit gives a `SystemDir`; a miss looks at up to 20 files of the folder with `Recogniser::file`: if they all agree on a system, the folder is a `SystemDir` for it (a "Mes jeux" folder full of `.nds`); else it goes to `unknown_folders`. Top-level files: debris skipped, `Recogniser::file` hit → `loose`, else `unrecognised`. Skip hidden folders (`.` prefix) and `_hidden`-like folders exactly as `gu_esde::scan` does.

Loose files of a multi-system root are imported as games of their system with a path relative to the root, prefixed `../` is not possible: put them in a `SystemDir` whose `dir` is the root itself and pass only those files to the import (Task 5 handles a `files: Option<Vec<String>>` filter on `SystemDir`). Add that field now (`pub only: Option<Vec<String>>`).

- [x] **Step 4: Run the tests.** Run: `cargo test -p gu-app`. Expected: PASS.

- [x] **Step 5: Commit**

```bash
git add crates/gu-app
git commit -m "feat(app): roots resolved into system folders, unknown folders and loose files"
```

---

### Task 5: Import and launch from the roots

**Files:**
- Create: `crates/gu-library/migrations/00NN_roots.sql` (next free number after S4's and S0's)
- Modify: `crates/gu-library/src/import.rs`, `crates/gu-library/src/user.rs`, `crates/gu-library/src/lib.rs`
- Modify: `crates/gu-app/src/pipeline.rs` (`Sources`, `build_batch`), `crates/gu-app/src/resolve.rs`

- [x] **Step 1: Migration**

```sql
-- Library roots (standalone S1). The identity stays (system_id, path).
ALTER TABLE games ADD COLUMN root_id TEXT NOT NULL DEFAULT 'main';
CREATE TABLE unrecognised (
    root_id TEXT NOT NULL,
    path TEXT NOT NULL,          -- absolute
    is_dir INTEGER NOT NULL,
    guess TEXT,                  -- system id, when there is a guess
    seen_at INTEGER NOT NULL,
    PRIMARY KEY (root_id, path)
);
```

- [x] **Step 2: Write the failing tests.**
  - `gu-library`: an `ImportGame` with `root_id = "r1"` is stored and returned by `launch_prefs` (`LaunchPrefs.root_id`); the same `(system, path)` imported from two roots in one batch keeps the first and counts one `duplicates` in `ImportReport`.
  - `gu-app` (`tests/pipeline.rs`): two roots, `main` with `snes/a.sfc` and `r1` (single-system `snes`) with `b.sfc`; `build_batch` gives one `snes` system with both games, each with its `root_id`; `prepare` (resolve) of `b.sfc` gives a command whose `%ROM%` is `<r1>\b.sfc` and whose `%ROMPATH%` is `<r1>`.
- [x] **Step 3: Run them to verify they fail.** Run: `cargo test -p gu-library && cargo test -p gu-app`. Expected: FAIL.
- [x] **Step 4: Implement.**
  - `ImportGame.root_id: String` (default `"main"`), written by `INSERT_SQL`/`update_sql` (append parameters, as in S4 Task 8). `ImportReport.duplicates: usize`; in `apply_import`, a path already seen in this batch for the same system is skipped and counted.
  - `Sources` gets `pub dirs: Vec<SystemDir>` and `pub unrecognised: Vec<(String, PathBuf, bool, Option<String>)>`, filled in `load_sources` by `roots::resolve(effective_roots(..), catalog, &settings.library.folder_systems)`; `rom_root` stays (main root) for `%ROMPATH%` of commands launched outside a root (none today).
  - `build_batch`: iterate over `src.dirs` grouped by system (in catalog order) instead of `src.systems`; the per-system code stays the same with `dir = d.dir`, the gamelist is read once per system, `scan_system` runs per `SystemDir` (filtered by `only` when set), and every `ImportGame` gets `root_id = d.root_id`. `system_info(def, dir, …)` takes the first dir.
  - Replace `Library::unrecognised` rows on each import: `replace_unrecognised(root rows)`.
  - `resolve::prepare`: `let d = src.dirs.iter().find(|d| d.root_id == p.root_id && d.system == p.system_id)` (fallback: the first dir of the system, then `system_dir(def, &src.rom_root)` as today) gives `dir` and the `rom_root` passed in `LaunchContext`.
- [x] **Step 5: Run everything.** Run: `cargo test --workspace`. Expected: PASS.
- [x] **Step 6: Commit**

```bash
git add crates
git commit -m "feat(library): games know their root; import and launch from every root"
```

---

### Task 6: Watching folders

**Files:**
- Create: `crates/gu-app/src/watch.rs`
- Modify: root `Cargo.toml` (`notify = "8"`, `notify-debouncer-full = "0.5"`; check the latest versions on crates.io at implementation time and pin them), `crates/gu-app/Cargo.toml`
- Modify: `src-tauri/src/state.rs` (start the watcher after the first import, restart it when the roots change)

- [x] **Step 1: Write the failing tests**:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn network_paths_are_not_watched() {
        assert!(is_network(Path::new(r"\\nas\roms")));
        assert!(!is_network(Path::new(r"C:\Games\roms")) || cfg!(not(windows)));
    }

    #[test]
    fn events_are_mapped_to_system_folders() {
        let dirs = vec![
            SystemDir { root_id: "main".into(), root: "C:/r".into(), system: "snes".into(), dir: "C:/r/snes".into(), only: None },
            SystemDir { root_id: "main".into(), root: "C:/r".into(), system: "gba".into(), dir: "C:/r/gba".into(), only: None },
        ];
        let hit = affected(&dirs, &[PathBuf::from("C:/r/snes/sub/a.sfc"), PathBuf::from("C:/r/new-folder")]);
        assert_eq!(hit.systems, vec!["snes".to_string()]);
        assert!(hit.roots_changed, "a new top-level folder may be a new system");
    }
}
```

- [x] **Step 2: Run them to verify they fail.** Run: `cargo test -p gu-app watch`. Expected: FAIL.
- [x] **Step 3: Implement.** `is_network(path)`: UNC prefix `\\`, or on Windows `GetDriveTypeW` of the drive root equals `DRIVE_REMOTE` (add the `Win32_Storage_FileSystem` feature to the workspace `windows` dependency if missing). `affected(dirs, paths) -> Affected { systems: Vec<String>, roots_changed: bool }`. `Watcher::start(roots, on_change: impl Fn(Affected) + Send + 'static)`: one debounced watcher (2 s) per local root with `watch: true`, recursive; events mapped by `affected` and passed to `on_change`. A timer thread rescans network roots every `rescan_minutes` (0 = never). In `state.rs`, `on_change` starts the existing import (`start_import`); a later optimisation can import one system only, not in this plan (YAGNI: the import of 3,000 games is under 10 s, spec 5.3).
- [x] **Step 4: Run the tests.** Expected: PASS.
- [x] **Step 5: Commit**

```bash
git add Cargo.toml Cargo.lock crates src-tauri
git commit -m "feat(app): watch local game folders, rescan network ones on a timer"
```

---

### Task 7: Game folders and "Not recognised" screens

**Files:**
- Modify: `src-tauri/src/commands.rs`, `src-tauri/src/state.rs` (`roots_list`, `root_add(path, system)`, `root_remove(id)`, `root_set_watch(id, on)`, `unrecognised_list`, `unrecognised_fix(path, system, scope)` with `scope` = `folder` | `root`, `list_dirs(path)` for the folder picker: drives when `path` is empty, else sub-folders)
- Create: `ui/src/views/Roots.svelte`, `ui/src/views/Unrecognised.svelte`, `ui/src/components/FolderPicker.svelte`
- Modify: `ui/src/App.svelte` (register the views like `Emulators`), `ui/src/lib/settings/sections.ts` (Library section: "Game folders" and "Not recognised (N)" entries), i18n files
- Test: `ui/src/lib/roots.test.ts` (new `ui/src/lib/roots.ts` with the pure helpers: label of a root, summary line "SNES 120 · GBA 45", sorting of unrecognised items)

- [x] **Step 1: Write the failing Vitest tests** for `roots.ts` helpers (summary line from a `{ system: count }` map in catalog order, at most 4 systems then "+N"; unrecognised items sorted by root then path; a guess shown first in the system choice).
- [x] **Step 2: Run them to verify they fail.** Run: `npm --prefix ui run test`. Expected: FAIL.
- [x] **Step 3: Implement** the helpers, then the views:
  - `FolderPicker.svelte`: a list (drives, then folders) navigable with the pad: A enters, B goes up, X ("Choose this folder") returns the path; uses `list_dirs`. No native dialog (it is not usable with a controller).
  - `Roots.svelte`: one line per root (path, "all consoles" or the console, game counts, watch on/off, "network: rescanned every N min"), actions add (picker, then "Several consoles / One console" choice), remove (confirm: games are kept as missing, then purged after `purgeMissingAfterDays`), rescan now.
  - `Unrecognised.svelte`: one line per unknown folder or file with its guess; A opens a system choice (guess first, then systems by name); choosing calls `unrecognised_fix` (a folder → `library.folderSystems`; a file at the top of a root → "Move into the <system> folder?" is not offered here: that is Organise, Task 8; the fix for a file is "this root is only <system>" or ignore). "Ignore" stores the path in `library.ignored` (add the setting) so it is not reported again.
- [x] **Step 4: Run** `npm --prefix ui run test && npm --prefix ui run check && cargo test --workspace`. Expected: PASS.
- [x] **Step 5: Commit**

```bash
git add src-tauri ui crates
git commit -m "feat(ui): game folders, controller folder picker and Not recognised screen"
```

---

### Task 8: "Organise my ROMs"

**Files:**
- Create: `crates/gu-app/src/organise.rs`, `ui/src/views/Organise.svelte`
- Modify: `src-tauri/src/commands.rs` (`organise_plan(root_id)`, `organise_apply(root_id)`, `organise_undo(root_id)`)

- [x] **Step 1: Write the failing tests** in `organise.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plan_moves_recognised_files_into_system_folders_only() {
        let tmp = tempfile::tempdir().unwrap();
        let r = tmp.path();
        std::fs::write(r.join("a.nds"), b"").unwrap();
        std::fs::write(r.join("b.gba"), b"").unwrap();
        std::fs::write(r.join("notes.txt"), b"").unwrap();
        std::fs::create_dir_all(r.join("gba")).unwrap();
        std::fs::write(r.join("gba/b.gba"), b"existing").unwrap();
        let p = plan(r, gu_systems::catalog());
        assert_eq!(p.moves, vec![(r.join("a.nds"), r.join("nds/a.nds"))]);
        assert_eq!(p.conflicts, vec![r.join("b.gba")], "never overwrite");
        assert!(p.moves.iter().all(|(f, _)| f != &r.join("notes.txt")));
    }

    #[test]
    fn apply_then_undo_restores_everything() {
        let tmp = tempfile::tempdir().unwrap();
        let r = tmp.path();
        std::fs::write(r.join("a.nds"), b"x").unwrap();
        let p = plan(r, gu_systems::catalog());
        let undo = r.join(".gameunite-organise.json");
        apply(&p, &undo).unwrap();
        assert!(r.join("nds/a.nds").is_file() && !r.join("a.nds").exists());
        undo_from(&undo).unwrap();
        assert!(r.join("a.nds").is_file() && !r.join("nds").exists());
    }
}
```

- [x] **Step 2: Run them to verify they fail.** Run: `cargo test -p gu-app organise`. Expected: FAIL.
- [x] **Step 3: Implement.** `plan(root, catalog) -> Plan { moves: Vec<(PathBuf, PathBuf)>, conflicts: Vec<PathBuf>, unknown: Vec<PathBuf> }`: top-level files and unknown folders of the root, recognised with `Recogniser::file` (sure only), target `<root>\<system id>\<name>`; a folder whose name is a system alias is never moved (it is already organised); different volume → not proposed (rename only, never copy + delete). `apply(plan, undo_file)`: creates folders, `std::fs::rename` each move, writes the undo file (JSON list of `[to, from]`, written before the first move and updated after each one, so an interruption is undoable). `undo_from(undo_file)`: moves back in reverse order, removes the folders it created when empty, deletes the undo file. Never deletes a file. The command refuses a root that another frontend uses (`es_settings.xml` ROMDirectory equal to the root, or EmuDeck/RetroBat layout detected) unless called with `confirm_shared: true`; the UI asks a second confirmation then.
  - `Organise.svelte`: shows the plan grouped by system with counts, conflicts and unknown files listed, "Do it" (A), "Cancel"; after applying, "Undo" stays available in Roots for this root until the undo file is removed.
- [x] **Step 4: Run** `cargo test --workspace && npm --prefix ui run check`. Expected: PASS.
- [x] **Step 5: Commit**

```bash
git add crates/gu-app src-tauri ui
git commit -m "feat: Organise my ROMs, with a plan first and an undo file"
```

---

### Task 9: Performance check, manual test, PR

**Files:**
- Create: `crates/gu-app/benches/` is not needed: add an ignored test `scan_3000_files_under_10_s` in `crates/gu-app/tests/pipeline.rs` that creates 3,000 empty files in 15 system folders and asserts `build_batch` takes less than 10 s (`#[ignore]`, run with `--ignored` in the PR description).
- Create: `docs/manual-tests/standalone-s1.md`

- [x] **Step 1:** Run the ignored test, write the measured time in the PR.
- [x] **Step 2: Manual test**:
  1. ES-DE layout (`roms/snes`…): same games and play data as before S1.
  2. No-Intro names (`Nintendo - Game Boy Advance/`), French names (`Super Nintendo`), EmuDeck layout: all recognised.
  3. A messy folder with mixed `.nds`, `.gba`, PS2 `.iso`, GameCube `.iso`, PS1 `.chd`, `.txt` and `.jpg`: recognition rate (target > 95 % without checksums), the rest in "Not recognised", one-button fix works.
  4. Second root on an external disk, unplugged: its games become missing, come back when plugged in.
  5. NAS share root: no watcher, rescan after N minutes and on demand.
  6. Organise on a copy of the messy folder: plan, apply, undo; nothing deleted.
- [x] **Step 3: Full check**: `cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace && npm --prefix ui run test && npm --prefix ui run check && npm run e2e`. Expected: PASS.
- [x] **Step 4: Commit and open the PR** "feat: library roots and ROM recognition (standalone S1)".

---

## Self-review against the spec

| Spec | Where |
|---|---|
| 5.1 multi- and single-system roots, several per system, migration of `romDir` / ES-DE `ROMDirectory` | Tasks 3, 4, 5 |
| 5.2 steps 1 to 3 (alias, unique extension, headers) | Tasks 1, 2 |
| 5.2 step 4 (checksums) | out of scope (licence check, section 11) |
| 5.2 "Not recognised" with guess and one-button fix, debris ignored | Tasks 1, 4, 7 |
| 5.3 incremental scan, network shares on a timer, budget | Tasks 6, 9 |
| 5.4 Organise: plan first, same disk, no deletion, report, undo, second confirmation on a shared root | Task 8 |
| 5.5 media in GameUnite's folder unless ES-DE sync | already the case (`media_files::media_root` with `write_back`); nothing to change |
| Folder picker usable with a controller | Task 7 |
