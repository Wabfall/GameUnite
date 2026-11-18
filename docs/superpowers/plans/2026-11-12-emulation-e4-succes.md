# Émulation E4 — succès RetroAchievements : implementation plan

> **Status:** done, merged into `main` in November 2026. Boxes still open are checks on real hardware or with real accounts (see `docs/manual-tests/`), not code left to write.

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [x]`) syntax for tracking.

**Goal:** One RetroAchievements account, entered once in GameUnite, works in every emulator that supports achievements; each game's sheet shows its achievements; a home row lists the games in progress.

**Architecture:** New crate `gu-cheevos`: ES-DE system → RetroAchievements console table, game hashing with `rc_hash` from the official `rcheevos` C library (MIT, git submodule compiled with `cc`; CHD read with the `chd` crate through rcheevos' CD reader callbacks), Web API client (user name + web API key) for display, the emulators' login call (`login2`) once to get a token, caches, and intents that write user name + token into RetroArch, PCSX2, DuckStation, Dolphin and PPSSPP. A `CheevosSource` (`IntentSource`) applies them before each launch. Spec: `docs/superpowers/specs/2026-11-12-emulation-unifiee-design.md` §8, §11.

**Tech Stack:** Rust, C (`cc` crate, MSVC), `chd` crate, RetroAchievements Web API, Svelte 5.

**Prerequisite:** E0 merged. Branch `emulation-e4` from `main`. **Before publishing GameUnite** (not before coding): ask the RetroAchievements team whether writing a `login2` token into emulators is fine (spec §11.1); if not, Task 6 keeps only the "enable" keys and the user logs in once per emulator.

**Conventions:** as in E0. API docs: https://api-docs.retroachievements.org (read the pages of the endpoints used before each task). Never log URLs (they carry the key) — `gu-http` already does not.

---

## File structure

```
crates/gu-cheevos/
  Cargo.toml
  build.rs                 compiles rcheevos' rhash sources
  rcheevos/                git submodule, pinned tag
  src/lib.rs
  src/consoles.rs          ES-DE system → RA console id
  src/hash.rs              FFI rc_hash, CHD reader callbacks
  src/api.rs               Web API + login2, JSON types
  src/cache.rs             game lists (30 days), progress (10 min), badges
  src/emulators.rs         intents per emulator
  tests/fixtures/          API answers, tiny homebrew ROMs with known hashes
crates/gu-library/migrations/0007_cheevos.sql
crates/gu-library/src/cheevos.rs      ra_hash table access
crates/gu-app/src/cheevos.rs          account, CheevosSource, game sheet data, home row
crates/gu-app/src/credentials.rs      MODIFY: RetroAchievements entries
crates/gu-app/src/cli.rs              MODIFY: --cheevos-login, --cheevos-logout, --cheevos-status
src-tauri/…                           commands cheevos_account, cheevos_login, game_cheevos
ui/src/components/Achievements.svelte NEW  block of the game sheet
ui/src/views/Game.svelte              MODIFY
ui/src/lib/settings/sections.ts       MODIFY: section "cheevos"
docs/manual-tests/emulation-e4.md    NEW
```

---

### Task 1: Crate, rcheevos submodule, build

**Files:**
- Create: `crates/gu-cheevos/Cargo.toml`, `build.rs`, `src/lib.rs`, submodule `crates/gu-cheevos/rcheevos`
- Modify: workspace `Cargo.toml` (`gu-cheevos` path, `cc = "1"`, `chd = "0.3"`)

- [x] **Step 1: Submodule**

```bash
git submodule add https://github.com/RetroAchievements/rcheevos crates/gu-cheevos/rcheevos
cd crates/gu-cheevos/rcheevos && git checkout $(git describe --tags --abbrev=0) && cd -
```

Note the tag in the spec's decisions. Open `rcheevos/include/rc_hash.h` and note the API of this version: either the classic `int rc_hash_generate_from_file(char hash[33], uint32_t console_id, const char* path)` with `rc_hash_init_custom_cdreader(struct rc_hash_cdreader*)`, or the newer iterator/callbacks API. The code below uses the classic API; if the tag only has the newer one, write the FFI of Task 3 against it (same behaviour: hash from a path, CD access through callbacks).

- [x] **Step 2: Crate files**

`Cargo.toml`:

```toml
[package]
name = "gu-cheevos"
version.workspace = true
edition.workspace = true
license.workspace = true
publish.workspace = true
build = "build.rs"

[dependencies]
gu-emu.workspace = true
gu-http.workspace = true
chd.workspace = true
serde.workspace = true
serde_json.workspace = true
thiserror.workspace = true
ts-rs.workspace = true

[build-dependencies]
cc.workspace = true

[dev-dependencies]
tempfile.workspace = true
```

`build.rs`:

```rust
//! Compiles the hashing part of rcheevos (MIT): `rhash` and what it needs.

fn main() {
    let root = std::path::Path::new("rcheevos");
    let src = root.join("src");
    let mut b = cc::Build::new();
    b.include(root.join("include")).include(&src).warnings(false);
    for f in ["rhash/hash.c", "rhash/md5.c", "rhash/cdreader.c", "rc_compat.c", "rc_util.c"] {
        let p = src.join(f);
        if p.exists() {
            b.file(&p);
            println!("cargo:rerun-if-changed={}", p.display());
        }
    }
    // rc_hash only: no network client, no runtime.
    b.compile("rcheevos_hash");
}
```

ROMs in `.zip` must be hashed: if this version's ZIP support lives in other source files (see `hash.c`'s `#include`s), add them to the list.

`src/lib.rs`:

```rust
//! RetroAchievements (spec emulation §8): game hashes with rcheevos, the Web API, and the
//! account written into the emulators.

pub mod api;
pub mod cache;
pub mod consoles;
pub mod emulators;
pub mod hash;
```

- [x] **Step 3: Build**

Run: `git submodule update --init && ~/.cargo/bin/cargo build -p gu-cheevos`
Expected: compiles with MSVC (empty modules). Add `submodules: recursive` to the checkout step of the CI workflow (`.github/workflows/*.yml`).

- [x] **Step 4: Commit**

```bash
git add .gitmodules Cargo.toml Cargo.lock crates/gu-cheevos .github
git commit -m "build(cheevos): rcheevos submodule, rc_hash compiled"
```

---

### Task 2: Consoles table

**Files:**
- Modify: `crates/gu-cheevos/src/consoles.rs`
- Create: `crates/gu-cheevos/tests/fixtures/console_ids.json` (answer of `API_GetConsoleIDs.php`, saved once with Wabfall's key: `curl "https://retroachievements.org/API/API_GetConsoleIDs.php?y=<key>"`; the key is in the URL, not in the file)

- [x] **Step 1: Failing tests**

```rust
//! ES-DE system ids → RetroAchievements console ids (and the rcheevos `RC_CONSOLE_*` value,
//! which is the same number).

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_systems() {
        assert_eq!(console_of("snes"), Some(3));
        assert_eq!(console_of("psx"), Some(12));
        assert_eq!(console_of("ps2"), Some(21));
        assert_eq!(console_of("gc"), Some(16));
        assert_eq!(console_of("nds"), Some(18));
        assert_eq!(console_of("switch"), None);
    }

    #[test]
    fn names_match_the_api() {
        let api: Vec<serde_json::Value> = serde_json::from_str(include_str!("../tests/fixtures/console_ids.json")).unwrap();
        for (system, id, name) in TABLE {
            let entry = api.iter().find(|c| c["ID"] == *id).unwrap_or_else(|| panic!("{system}: id {id} unknown"));
            assert_eq!(entry["Name"].as_str().unwrap(), *name, "{system}");
        }
    }
}
```

- [x] **Step 2: Run them to see them fail**

Run: `~/.cargo/bin/cargo test -p gu-cheevos consoles`
Expected: FAIL to compile.

- [x] **Step 3: Implement**

```rust
/// `(ES-DE system, console id, name in API_GetConsoleIDs)`. Names are checked by a test
/// against the saved API answer: fix the table, not the fixture, when they differ.
pub const TABLE: &[(&str, u32, &str)] = &[
    ("megadrive", 1, "Genesis/Mega Drive"),
    ("genesis", 1, "Genesis/Mega Drive"),
    ("n64", 2, "Nintendo 64"),
    ("snes", 3, "SNES/Super Famicom"),
    ("sfc", 3, "SNES/Super Famicom"),
    ("gb", 4, "Game Boy"),
    ("gba", 5, "Game Boy Advance"),
    ("gbc", 6, "Game Boy Color"),
    ("nes", 7, "NES/Famicom"),
    ("famicom", 7, "NES/Famicom"),
    ("pcengine", 8, "PC Engine/TurboGrafx-16"),
    ("tg16", 8, "PC Engine/TurboGrafx-16"),
    ("segacd", 9, "Sega CD"),
    ("megacd", 9, "Sega CD"),
    ("sega32x", 10, "32X"),
    ("mastersystem", 11, "Master System"),
    ("psx", 12, "PlayStation"),
    ("atarilynx", 13, "Atari Lynx"),
    ("ngp", 14, "Neo Geo Pocket"),
    ("ngpc", 14, "Neo Geo Pocket"),
    ("gamegear", 15, "Game Gear"),
    ("gc", 16, "GameCube"),
    ("atarijaguar", 17, "Atari Jaguar"),
    ("nds", 18, "Nintendo DS"),
    ("wii", 19, "Wii"),
    ("ps2", 21, "PlayStation 2"),
    ("atari2600", 25, "Atari 2600"),
    ("arcade", 27, "Arcade"),
    ("virtualboy", 28, "Virtual Boy"),
    ("saturn", 39, "Saturn"),
    ("dreamcast", 40, "Dreamcast"),
    ("psp", 41, "PlayStation Portable"),
    ("3do", 43, "3DO Interactive Multiplayer"),
    ("colecovision", 44, "ColecoVision"),
    ("intellivision", 45, "Intellivision"),
    ("vectrex", 46, "Vectrex"),
    ("atari7800", 51, "Atari 7800"),
    ("wonderswan", 53, "WonderSwan"),
    ("wonderswancolor", 53, "WonderSwan"),
    ("neogeocd", 56, "Neo Geo CD"),
    ("pcenginecd", 76, "PC Engine CD/TurboGrafx-CD"),
];

pub fn console_of(system: &str) -> Option<u32> {
    TABLE.iter().find(|(s, _, _)| *s == system).map(|(_, id, _)| *id)
}
```

- [x] **Step 4: Run the tests**

Run: `~/.cargo/bin/cargo test -p gu-cheevos consoles`
Expected: PASS after fixing names to the fixture.

- [x] **Step 5: Commit**

```bash
git add crates/gu-cheevos
git commit -m "feat(cheevos): ES-DE systems to RetroAchievements consoles"
```

---

### Task 3: Hashing

**Files:**
- Modify: `crates/gu-cheevos/src/hash.rs`
- Create: `crates/gu-cheevos/tests/fixtures/roms/` (free homebrew ROMs with hashes listed on RetroAchievements, or tiny files whose MD5 the test computes)

- [x] **Step 1: Failing tests**

```rust
//! Game hashes as RetroAchievements computes them (rcheevos `rc_hash`). CHD discs are read
//! through rcheevos' CD reader callbacks, implemented with the `chd` crate.

use std::ffi::{c_char, c_int, CStr, CString};
use std::path::Path;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cartridge_hash_is_the_md5_of_its_content() {
        // NES: rc_hash skips the 16-byte iNES header.
        let d = tempfile::tempdir().unwrap();
        let mut rom = b"NES\x1a".to_vec();
        rom.extend_from_slice(&[0u8; 12]);
        rom.extend_from_slice(b"hello world");
        let p = d.path().join("game.nes");
        std::fs::write(&p, &rom).unwrap();
        assert_eq!(hash(7, &p).as_deref(), Some("5eb63bbbe01eeed093cb22bb8f5acdc3"), "md5('hello world')");
    }

    #[test]
    fn unknown_files_have_no_hash() {
        assert_eq!(hash(7, Path::new("does-not-exist.nes")), None);
    }
}
```

- [x] **Step 2: Run them to see them fail**

Run: `~/.cargo/bin/cargo test -p gu-cheevos hash`
Expected: FAIL to compile.

- [x] **Step 3: Implement (classic API)**

```rust
extern "C" {
    fn rc_hash_generate_from_file(hash: *mut c_char, console_id: u32, path: *const c_char) -> c_int;
    fn rc_hash_init_default_cdreader();
}

static INIT: std::sync::Once = std::sync::Once::new();

/// The RetroAchievements hash of a game file, `None` if rcheevos cannot hash it.
pub fn hash(console_id: u32, path: &Path) -> Option<String> {
    INIT.call_once(|| {
        // SAFETY: registers rcheevos' default CD reader (BIN/CUE, ISO); CHD is added in Step 5.
        unsafe { rc_hash_init_default_cdreader() };
        crate::hash::chd_reader::install();
    });
    let c = CString::new(path.to_string_lossy().as_bytes()).ok()?;
    let mut buf = [0 as c_char; 33];
    // SAFETY: `buf` has the 33 bytes rc_hash writes; `c` is a valid C string.
    let ok = unsafe { rc_hash_generate_from_file(buf.as_mut_ptr(), console_id, c.as_ptr()) };
    if ok == 0 {
        return None;
    }
    // SAFETY: rc_hash wrote a NUL-terminated string.
    Some(unsafe { CStr::from_ptr(buf.as_ptr()) }.to_string_lossy().into_owned())
}
```

Paths with non-ASCII characters: rcheevos opens files with `fopen` (ANSI code page on Windows). Register file callbacks that open with UTF-8 → wide paths if the version has `rc_hash_init_custom_filereader`: implement `open/seek/tell/read/close` in Rust on `std::fs::File` (Rust handles Unicode paths) and register them in `INIT`. Add a test with a ROM named `Pokémon (France).nes`.

- [x] **Step 4: Run the tests**

Run: `~/.cargo/bin/cargo test -p gu-cheevos hash`
Expected: PASS.

- [x] **Step 5: CHD reader**

Add `mod chd_reader` in `hash.rs`: implement rcheevos' `struct rc_hash_cdreader { open_track, read_sector, close_track, first_track_sector }` with the `chd` crate (open the CHD, read hunks, map a sector of the asked track to its hunk and offset, return 2048 bytes of user data for mode 1 / mode 2 form 1 tracks as rcheevos expects; read the track list from the CHD's `CHTR`/`CHT2` metadata). `install()` calls `rc_hash_init_custom_cdreader` with a reader that falls back to rcheevos' default reader for non-CHD files (keep the default reader's struct, from `rc_hash_get_default_cdreader` if the version has it). Test: a CHD made in the test is too heavy; instead mark the test `#[ignore]` and run it on Wabfall's PC on a PS1 CHD of `D:\Games\roms\psx` whose hash is known (RetroAchievements' hash list of the game, `API_GetGameHashes.php`), and note the result in the verification list.

- [x] **Step 6: Commit**

```bash
git add crates/gu-cheevos
git commit -m "feat(cheevos): game hashes with rcheevos, CHD and Unicode paths"
```

---

### Task 4: Web API client and login

**Files:**
- Modify: `crates/gu-cheevos/src/api.rs`
- Create: fixtures `game_list_3.json`, `game_progress.json`, `completion.json`, `login_ok.json`, `login_bad.json` (from the docs' examples, or real answers saved once)

- [x] **Step 1: Failing tests**

```rust
//! RetroAchievements: Web API (user name + web API key, for display) and the emulators'
//! login (`dorequest.php?r=login2`, once, to get a token). Spec emulation §8.1.

use gu_http::Http;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub const SITE: &str = "https://retroachievements.org";

#[cfg(test)]
mod tests {
    use super::*;
    use gu_http::FakeHttp;

    #[test]
    fn game_list_gives_hashes() {
        let h = FakeHttp::new();
        h.on("API_GetGameList.php", 200, r#"[{"ID":228,"Title":"Super Mario World","Hashes":["CDD3C8C37322978CA8669B34BC89C804"]}]"#);
        let list = game_list(&h, "me", "key", 3).unwrap();
        assert_eq!(list[0].id, 228);
        assert_eq!(list[0].hashes[0], "cdd3c8c37322978ca8669b34bc89c804", "lower case");
        assert!(h.calls()[0].contains("i=3") && h.calls()[0].contains("h=1"));
    }

    #[test]
    fn game_progress_lists_achievements() {
        let h = FakeHttp::new();
        h.on("API_GetGameInfoAndUserProgress.php", 200, r#"{"ID":228,"Title":"Super Mario World","NumAchievements":2,"NumAwardedToUser":1,"Achievements":{
            "1":{"ID":1,"Title":"A","Description":"d","Points":5,"BadgeName":"00001","DateEarned":"2026-11-01 10:00:00","DisplayOrder":1},
            "2":{"ID":2,"Title":"B","Description":"e","Points":10,"BadgeName":"00002","DisplayOrder":2}}}"#);
        let g = game_progress(&h, "me", "key", 228).unwrap();
        assert_eq!((g.earned, g.total, g.points_earned, g.points_total), (1, 2, 5, 15));
        assert_eq!(g.achievements[0].title, "A");
        assert!(g.achievements[0].earned.is_some() && g.achievements[1].earned.is_none());
        assert_eq!(g.achievements[0].badge_url, "https://media.retroachievements.org/Badge/00001.png");
    }

    #[test]
    fn login_gives_a_token_or_an_error() {
        let h = FakeHttp::new();
        h.on("dorequest.php", 200, r#"{"Success":true,"User":"me","Token":"abc"}"#);
        assert_eq!(login(&h, "me", "pw").unwrap(), "abc");
        let h = FakeHttp::new();
        h.on("dorequest.php", 401, r#"{"Success":false,"Error":"Invalid user/password combination."}"#);
        assert!(login(&h, "me", "bad").unwrap_err().contains("Invalid"));
        assert!(!h.calls()[0].contains("pw="), "password never in the URL");
    }
}
```

- [x] **Step 2: Run them to see them fail**

Run: `~/.cargo/bin/cargo test -p gu-cheevos api`
Expected: FAIL to compile.

- [x] **Step 3: Implement**

```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RaGame {
    pub id: u32,
    pub title: String,
    pub hashes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Achievement {
    pub id: u32,
    pub title: String,
    pub description: String,
    pub points: u32,
    pub badge_url: String,
    /// Date earned (softcore or hardcore), `None` if locked.
    pub earned: Option<String>,
    pub order: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct GameProgress {
    pub ra_id: u32,
    pub title: String,
    pub earned: u32,
    pub total: u32,
    pub points_earned: u32,
    pub points_total: u32,
    pub achievements: Vec<Achievement>,
}

fn get_json(http: &dyn Http, url: &str) -> Result<serde_json::Value, String> {
    let r = http.get(url)?;
    if r.status != 200 {
        return Err(format!("RetroAchievements: HTTP {}", r.status));
    }
    serde_json::from_slice(&r.body).map_err(|e| format!("RetroAchievements: {e}"))
}

fn enc(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

pub fn game_list(http: &dyn Http, user: &str, key: &str, console: u32) -> Result<Vec<RaGame>, String> {
    let url = format!("{SITE}/API/API_GetGameList.php?z={}&y={}&i={console}&h=1&f=1", enc(user), enc(key));
    let v = get_json(http, &url)?;
    Ok(v.as_array()
        .map(|a| {
            a.iter()
                .filter_map(|g| {
                    Some(RaGame {
                        id: g["ID"].as_u64()? as u32,
                        title: g["Title"].as_str().unwrap_or_default().to_string(),
                        hashes: g["Hashes"].as_array()?.iter().filter_map(|h| h.as_str().map(str::to_lowercase)).collect(),
                    })
                })
                .collect()
        })
        .unwrap_or_default())
}

pub fn game_progress(http: &dyn Http, user: &str, key: &str, game: u32) -> Result<GameProgress, String> {
    let url = format!("{SITE}/API/API_GetGameInfoAndUserProgress.php?z={0}&y={1}&u={0}&g={game}", enc(user), enc(key));
    let v = get_json(http, &url)?;
    let mut achievements: Vec<Achievement> = v["Achievements"]
        .as_object()
        .map(|m| {
            m.values()
                .filter_map(|a| {
                    Some(Achievement {
                        id: a["ID"].as_u64()? as u32,
                        title: a["Title"].as_str()?.to_string(),
                        description: a["Description"].as_str().unwrap_or_default().to_string(),
                        points: a["Points"].as_u64().unwrap_or(0) as u32,
                        badge_url: format!("https://media.retroachievements.org/Badge/{}.png", a["BadgeName"].as_str().unwrap_or_default()),
                        earned: a["DateEarned"].as_str().or_else(|| a["DateEarnedHardcore"].as_str()).map(String::from),
                        order: a["DisplayOrder"].as_u64().unwrap_or(0) as u32,
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    achievements.sort_by_key(|a| (a.order, a.id));
    Ok(GameProgress {
        ra_id: game,
        title: v["Title"].as_str().unwrap_or_default().to_string(),
        earned: achievements.iter().filter(|a| a.earned.is_some()).count() as u32,
        total: achievements.len() as u32,
        points_earned: achievements.iter().filter(|a| a.earned.is_some()).map(|a| a.points).sum(),
        points_total: achievements.iter().map(|a| a.points).sum(),
        achievements,
    })
}

/// `(ra game id, earned, total)` of the games the user started.
pub fn completion(http: &dyn Http, user: &str, key: &str) -> Result<Vec<(u32, u32, u32)>, String> {
    let url = format!("{SITE}/API/API_GetUserCompletionProgress.php?z={0}&y={1}&u={0}&c=500", enc(user), enc(key));
    let v = get_json(http, &url)?;
    Ok(v["Results"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|g| Some((g["GameID"].as_u64()? as u32, g["NumAwarded"].as_u64()? as u32, g["MaxPossible"].as_u64()? as u32)))
                .collect()
        })
        .unwrap_or_default())
}

/// The emulators' login: user name + password → token. The password goes in a POST body only.
pub fn login(http: &dyn Http, user: &str, password: &str) -> Result<String, String> {
    let r = http.post_form(&format!("{SITE}/dorequest.php"), &[("r", "login2"), ("u", user), ("p", password)])?;
    let v: serde_json::Value = serde_json::from_slice(&r.body).map_err(|e| e.to_string())?;
    if v["Success"].as_bool() == Some(true) {
        v["Token"].as_str().map(String::from).ok_or_else(|| "no token in the answer".into())
    } else {
        Err(v["Error"].as_str().unwrap_or("login failed").to_string())
    }
}
```

Check field names against the API docs pages (`GetGameInfoAndUserProgress`: `DateEarned`, `DateEarnedHardcore`; `GetUserCompletionProgress`: `Results`, `NumAwarded`, `MaxPossible`) and fix code and fixtures together. `gu-http`'s `ReqwestHttp` sends `User-Agent: GameUnite/<version>` (spec §8.1).

- [x] **Step 4: Run the tests**

Run: `~/.cargo/bin/cargo test -p gu-cheevos api`
Expected: PASS.

- [x] **Step 5: Commit**

```bash
git add crates/gu-cheevos
git commit -m "feat(cheevos): Web API client and login"
```

---

### Task 5: Caches

**Files:**
- Modify: `crates/gu-cheevos/src/cache.rs`

- [x] **Step 1: Failing tests**

```rust
//! Game lists per console (30 days), progress per game (10 minutes).

use crate::api::{game_list, game_progress, GameProgress, RaGame};
use gu_http::Http;
use std::path::{Path, PathBuf};
use std::time::Duration;

#[cfg(test)]
mod tests {
    use super::*;
    use gu_http::FakeHttp;

    #[test]
    fn hash_lookup_uses_the_cached_list() {
        let d = tempfile::tempdir().unwrap();
        let h = FakeHttp::new();
        h.on("API_GetGameList.php", 200, r#"[{"ID":228,"Title":"SMW","Hashes":["ABC"]}]"#);
        let c = Cache::new(d.path().to_path_buf());
        assert_eq!(c.game_for_hash(&h, "me", "k", 3, "abc").unwrap(), Some(228));
        assert_eq!(c.game_for_hash(&h, "me", "k", 3, "zzz").unwrap(), None);
        assert_eq!(h.calls().len(), 1, "second lookup from the cache");
    }

    #[test]
    fn progress_is_kept_ten_minutes_unless_forced() {
        let d = tempfile::tempdir().unwrap();
        let h = FakeHttp::new();
        h.on("API_GetGameInfoAndUserProgress.php", 200, r#"{"Title":"SMW","Achievements":{}}"#);
        let c = Cache::new(d.path().to_path_buf());
        c.progress(&h, "me", "k", 228, false).unwrap();
        c.progress(&h, "me", "k", 228, false).unwrap();
        assert_eq!(h.calls().len(), 1);
        c.progress(&h, "me", "k", 228, true).unwrap();
        assert_eq!(h.calls().len(), 2);
    }
}
```

- [x] **Step 2: Run them to see them fail**

Run: `~/.cargo/bin/cargo test -p gu-cheevos cache`
Expected: FAIL to compile.

- [x] **Step 3: Implement**

```rust
pub struct Cache {
    dir: PathBuf,
}

fn fresh(p: &Path, max: Duration) -> bool {
    std::fs::metadata(p)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.elapsed().ok())
        .is_some_and(|age| age < max)
}

impl Cache {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    fn list(&self, http: &dyn Http, user: &str, key: &str, console: u32) -> Result<Vec<RaGame>, String> {
        let p = self.dir.join(format!("games-{console}.json"));
        if fresh(&p, Duration::from_secs(30 * 86_400)) {
            if let Some(v) = std::fs::read_to_string(&p).ok().and_then(|s| serde_json::from_str::<Vec<(u32, String, Vec<String>)>>(&s).ok()) {
                return Ok(v.into_iter().map(|(id, title, hashes)| RaGame { id, title, hashes }).collect());
            }
        }
        let list = match game_list(http, user, key, console) {
            Ok(l) => l,
            Err(e) => {
                // An old copy is better than nothing.
                return std::fs::read_to_string(&p)
                    .ok()
                    .and_then(|s| serde_json::from_str::<Vec<(u32, String, Vec<String>)>>(&s).ok())
                    .map(|v| v.into_iter().map(|(id, title, hashes)| RaGame { id, title, hashes }).collect())
                    .ok_or(e);
            }
        };
        let raw: Vec<(u32, &str, &Vec<String>)> = list.iter().map(|g| (g.id, g.title.as_str(), &g.hashes)).collect();
        let _ = std::fs::create_dir_all(&self.dir);
        let _ = std::fs::write(&p, serde_json::to_string(&raw).unwrap_or_default());
        Ok(list)
    }

    pub fn game_for_hash(&self, http: &dyn Http, user: &str, key: &str, console: u32, hash: &str) -> Result<Option<u32>, String> {
        let hash = hash.to_lowercase();
        Ok(self.list(http, user, key, console)?.into_iter().find(|g| g.hashes.contains(&hash)).map(|g| g.id))
    }

    pub fn progress(&self, http: &dyn Http, user: &str, key: &str, game: u32, force: bool) -> Result<GameProgress, String> {
        let p = self.dir.join(format!("progress-{game}.json"));
        if !force && fresh(&p, Duration::from_secs(600)) {
            if let Some(g) = std::fs::read_to_string(&p).ok().and_then(|s| serde_json::from_str(&s).ok()) {
                return Ok(g);
            }
        }
        let g = game_progress(http, user, key, game)?;
        let _ = std::fs::create_dir_all(&self.dir);
        let _ = std::fs::write(&p, serde_json::to_string(&g).unwrap_or_default());
        Ok(g)
    }
}
```

- [x] **Step 4: Run the tests**

Run: `~/.cargo/bin/cargo test -p gu-cheevos cache`
Expected: PASS.

- [x] **Step 5: Commit**

```bash
git add crates/gu-cheevos
git commit -m "feat(cheevos): caches for game lists and progress"
```

---

### Task 6: Intents for the emulators

**Files:**
- Modify: `crates/gu-cheevos/src/emulators.rs`
- Modify: `crates/gu-emu/src/known.rs` (Dolphin role `cheevos` exists; PPSSPP `cheevos-token` exists — check both against real files)

- [x] **Step 1: Failing tests**

```rust
//! The account written into the emulators that support achievements (spec emulation §8.2).

use gu_emu::{Domain, Intent, KeyPath, Value};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    pub user: String,
    pub token: String,
    /// Unix seconds of the login (PCSX2 and DuckStation store it).
    pub login_at: i64,
    pub hardcore: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn acc() -> Account {
        Account { user: "me".into(), token: "tok".into(), login_at: 1, hardcore: false }
    }

    fn get(i: &[Intent], role: &str, path: &[&str]) -> Option<String> {
        i.iter().find(|x| x.role == role && x.key.0 == path).and_then(|x| x.value.text())
    }

    #[test]
    fn retroarch() {
        let i = intents("retroarch", &acc());
        assert_eq!(get(&i, "main", &["cheevos_enable"]).as_deref(), Some("true"));
        assert_eq!(get(&i, "main", &["cheevos_username"]).as_deref(), Some("me"));
        assert_eq!(get(&i, "main", &["cheevos_token"]).as_deref(), Some("tok"));
        assert_eq!(get(&i, "main", &["cheevos_hardcore_mode_enable"]).as_deref(), Some("false"));
    }

    #[test]
    fn pcsx2_duckstation_dolphin_ppsspp() {
        let a = acc();
        assert_eq!(get(&intents("pcsx2", &a), "main", &["Achievements", "Token"]).as_deref(), Some("tok"));
        assert_eq!(get(&intents("duckstation", &a), "main", &["Cheevos", "Token"]).as_deref(), Some("tok"));
        assert_eq!(get(&intents("dolphin", &a), "cheevos", &["Achievements", "ApiToken"]).as_deref(), Some("tok"));
        assert_eq!(get(&intents("ppsspp", &a), "cheevos-token", &[]).as_deref(), Some("tok"));
        assert!(intents("cemu", &a).is_empty());
    }
}
```

- [x] **Step 2: Run them to see them fail**

Run: `~/.cargo/bin/cargo test -p gu-cheevos emulators`
Expected: FAIL.

- [x] **Step 3: Implement**

```rust
fn s(role: &'static str, path: &[&str], v: Value) -> Intent {
    Intent::new(role, KeyPath::new(path), v, Domain::Cheevos, "compte RetroAchievements")
}

pub fn intents(emulator: &str, a: &Account) -> Vec<Intent> {
    let hc = a.hardcore;
    match emulator {
        "retroarch" => vec![
            s("main", &["cheevos_enable"], Value::str("true")),
            s("main", &["cheevos_username"], Value::Str(a.user.clone())),
            s("main", &["cheevos_token"], Value::Str(a.token.clone())),
            s("main", &["cheevos_password"], Value::str("")),
            s("main", &["cheevos_hardcore_mode_enable"], Value::str(if hc { "true" } else { "false" })),
        ],
        "pcsx2" => vec![
            s("main", &["Achievements", "Enabled"], Value::Bool(true)),
            s("main", &["Achievements", "Username"], Value::Str(a.user.clone())),
            s("main", &["Achievements", "Token"], Value::Str(a.token.clone())),
            s("main", &["Achievements", "LoginTimestamp"], Value::Str(a.login_at.to_string())),
            s("main", &["Achievements", "ChallengeMode"], Value::Bool(hc)),
        ],
        "duckstation" => vec![
            s("main", &["Cheevos", "Enabled"], Value::Bool(true)),
            s("main", &["Cheevos", "Username"], Value::Str(a.user.clone())),
            s("main", &["Cheevos", "Token"], Value::Str(a.token.clone())),
            s("main", &["Cheevos", "LoginTimestamp"], Value::Str(a.login_at.to_string())),
            s("main", &["Cheevos", "ChallengeMode"], Value::Bool(hc)),
        ],
        "dolphin" => vec![
            s("cheevos", &["Achievements", "Enabled"], Value::str("True")),
            s("cheevos", &["Achievements", "Username"], Value::Str(a.user.clone())),
            s("cheevos", &["Achievements", "ApiToken"], Value::Str(a.token.clone())),
            s("cheevos", &["Achievements", "HardcoreEnabled"], Value::str(if hc { "True" } else { "False" })),
        ],
        "ppsspp" => vec![
            s("main", &["Achievements", "AchievementsEnable"], Value::Bool(true)),
            s("main", &["Achievements", "AchievementsUserName"], Value::Str(a.user.clone())),
            s("main", &["Achievements", "AchievementsChallengeMode"], Value::Bool(hc)),
            s("cheevos-token", &[], Value::Str(a.token.clone())),
        ],
        _ => Vec::new(),
    }
}
```

Every key must be checked against a real file of each emulator after logging in once by hand (`ref-configs/pc/emulateurs/pcsx2.ini`, `dolphin-ra.ini` show the verified section names; DuckStation and PPSSPP from a fresh install): fix keys, sections and value spellings (`True`/`true`) to what each emulator writes, tests included. The `cheevos-token` role writes the whole file: check PPSSPP stores only the token in it.

- [x] **Step 4: Run the tests**

Run: `~/.cargo/bin/cargo test -p gu-cheevos`
Expected: PASS.

- [x] **Step 5: Commit**

```bash
git add crates/gu-cheevos crates/gu-emu
git commit -m "feat(cheevos): account written into RetroArch, PCSX2, DuckStation, Dolphin, PPSSPP"
```

---

### Task 7: Library table, credentials, `CheevosSource`, CLI

**Files:**
- Create: `crates/gu-library/migrations/0007_cheevos.sql`, `crates/gu-library/src/cheevos.rs`, `crates/gu-app/src/cheevos.rs`
- Modify: `crates/gu-library/src/lib.rs`, `crates/gu-app/src/credentials.rs`, `crates/gu-app/src/settings.rs`, `crates/gu-app/src/prepare.rs`, `crates/gu-app/src/cli.rs`

- [x] **Step 1: Migration and library access (failing test first)**

`0007_cheevos.sql`:

```sql
CREATE TABLE ra_hash (
  game_id INTEGER PRIMARY KEY REFERENCES games(id) ON DELETE CASCADE,
  size INTEGER NOT NULL,
  mtime INTEGER NOT NULL,
  hash TEXT,
  ra_game_id INTEGER
);
```

`gu-library/src/cheevos.rs` with a test:

```rust
    #[test]
    fn stored_hashes_are_reused_until_the_file_changes() {
        let (lib, id) = lib_with_one_game();
        assert_eq!(lib.ra_hash(id, 10, 100).unwrap(), None);
        lib.set_ra_hash(id, 10, 100, Some("abc"), Some(228)).unwrap();
        assert_eq!(lib.ra_hash(id, 10, 100).unwrap(), Some((Some("abc".into()), Some(228))));
        assert_eq!(lib.ra_hash(id, 11, 100).unwrap(), None, "size changed");
    }
```

```rust
impl Library {
    /// `Some((hash, ra game))` when stored for this size and modification time.
    pub fn ra_hash(&self, id: GameId, size: i64, mtime: i64) -> Result<Option<(Option<String>, Option<u32>)>, LibraryError> {
        let mut st = self.conn.prepare("SELECT hash, ra_game_id FROM ra_hash WHERE game_id = ?1 AND size = ?2 AND mtime = ?3")?;
        let mut rows = st.query(rusqlite::params![id, size, mtime])?;
        Ok(match rows.next()? {
            Some(r) => Some((r.get(0)?, r.get::<_, Option<i64>>(1)?.map(|v| v as u32))),
            None => None,
        })
    }

    pub fn set_ra_hash(&self, id: GameId, size: i64, mtime: i64, hash: Option<&str>, ra: Option<u32>) -> Result<(), LibraryError> {
        self.conn.execute(
            "INSERT INTO ra_hash (game_id, size, mtime, hash, ra_game_id) VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(game_id) DO UPDATE SET size = ?2, mtime = ?3, hash = ?4, ra_game_id = ?5",
            rusqlite::params![id, size, mtime, hash, ra.map(i64::from)],
        )?;
        Ok(())
    }
}
```

(adapt names of the connection field and error type.)

- [x] **Step 2: Credentials and settings**

`credentials.rs`: entries `retroachievements` (`user\nweb API key`) and `retroachievements-token` (`user\ntoken\nlogin_at`), with `get_ra_account`, `set_ra_account`, `get_ra_token`, `set_ra_token`, `clear_ra` following the existing ScreenScraper functions (and `MemSecrets` tests). `settings.rs`: `pub struct CheevosSettings { pub hardcore: bool }` (default false) in `Settings.cheevos`.

- [x] **Step 3: Application layer (failing test first)**

`crates/gu-app/src/cheevos.rs`:

```rust
//! Achievements in the application: account, the source run before launches, the data of a
//! game's sheet and of the home row.

use crate::credentials::Secrets;
use crate::prepare::{IntentSource, PrepareCtx};
use gu_cheevos::api::GameProgress;
use gu_cheevos::cache::Cache;
use gu_cheevos::emulators::{intents, Account};
use gu_emu::{Domain, Intent};
use std::path::Path;
use std::sync::Arc;

pub struct CheevosSource {
    pub secrets: Arc<dyn Secrets>,
    pub hardcore: bool,
}

impl IntentSource for CheevosSource {
    fn domain(&self) -> Domain {
        Domain::Cheevos
    }

    fn intents(&self, ctx: &PrepareCtx) -> anyhow::Result<Vec<Intent>> {
        let Some((user, token, at)) = crate::credentials::get_ra_token(self.secrets.as_ref()) else {
            return Ok(Vec::new());
        };
        Ok(intents(ctx.emulator.def.id, &Account { user, token, login_at: at, hardcore: self.hardcore }))
    }
}

/// Logs in with the password (never stored), keeps the token.
pub fn login(secrets: &dyn Secrets, http: &dyn gu_http::Http, user: &str, key: &str, password: &str) -> anyhow::Result<()> {
    let token = gu_cheevos::api::login(http, user, password).map_err(|e| anyhow::anyhow!(e))?;
    crate::credentials::set_ra_account(secrets, user, key)?;
    crate::credentials::set_ra_token(secrets, user, &token, chrono::Utc::now().timestamp())?;
    Ok(())
}

/// Achievements of a library game: hash (cached in the library), RA game, progress.
pub fn game_cheevos(
    lib: &gu_library::Library,
    secrets: &dyn Secrets,
    http: &dyn gu_http::Http,
    cache: &Cache,
    id: gu_core::GameId,
    system: &str,
    file: &Path,
    force: bool,
) -> anyhow::Result<Option<GameProgress>> {
    let Some((user, key)) = crate::credentials::get_ra_account(secrets) else {
        return Ok(None);
    };
    let Some(console) = gu_cheevos::consoles::console_of(system) else {
        return Ok(None);
    };
    let meta = std::fs::metadata(file)?;
    let (size, mtime) = (meta.len() as i64, meta.modified()?.duration_since(std::time::UNIX_EPOCH)?.as_secs() as i64);
    let ra = match lib.ra_hash(id, size, mtime)? {
        Some((_, ra)) => ra,
        None => {
            let hash = gu_cheevos::hash::hash(console, file);
            let ra = match &hash {
                Some(h) => cache.game_for_hash(http, &user, &key, console, h).map_err(|e| anyhow::anyhow!(e))?,
                None => None,
            };
            lib.set_ra_hash(id, size, mtime, hash.as_deref(), ra)?;
            ra
        }
    };
    let Some(ra) = ra else { return Ok(None) };
    let p = cache.progress(http, &user, &key, ra, force).map_err(|e| anyhow::anyhow!(e))?;
    Ok((p.total > 0).then_some(p))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::credentials::MemSecrets;
    use gu_http::FakeHttp;

    #[test]
    fn login_stores_the_token_not_the_password() {
        let s = MemSecrets::default();
        let h = FakeHttp::new();
        h.on("dorequest.php", 200, r#"{"Success":true,"Token":"tok"}"#);
        login(&s, &h, "me", "key", "secret").unwrap();
        let (u, t, _) = crate::credentials::get_ra_token(&s).unwrap();
        assert_eq!((u.as_str(), t.as_str()), ("me", "tok"));
        assert!(!format!("{:?}", s.get("retroachievements")).contains("secret"));
        assert!(!format!("{:?}", s.get("retroachievements-token")).contains("secret"));
    }
}
```

Register `CheevosSource { secrets: Arc::new(KeyringSecrets), hardcore: settings.cheevos.hardcore }` in `prepare::sources`. For a folder game (PS3, Wii U) or a `.m3u`, `game_cheevos` passes the path rcheevos expects (`.m3u`: the first disc; folders: none of the managed consoles use folders).

- [x] **Step 4: CLI**

`--cheevos-login` reads three lines on stdin (user name, web API key, password), calls `cheevos::login`, prints « compte enregistré ». `--cheevos-logout` clears both entries. `--cheevos-status` prints the user name (never the key or token) and, for each emulator found, whether its file holds a token (`Report` of a dry run of `CheevosSource`: "à jour" if 0 written).

- [x] **Step 5: Run all tests**

Run: `~/.cargo/bin/cargo test --workspace`
Expected: PASS.

- [x] **Step 6: Commit**

```bash
git add -A crates
git commit -m "feat(app): RetroAchievements account, emulators' login, game achievements"
```

---

### Task 8: Home row « Succès en cours »

**Files:**
- Modify: `crates/gu-library/src/home.rs` (row type list), `crates/gu-app/src/home.rs` (filling), `crates/gu-app/src/home_default.json` (not added by default: offered in the home editor)

- [x] **Step 1: Failing test**

In `gu-app/src/home.rs` tests (follow the existing tests' fixture helpers):

```rust
    #[test]
    fn cheevos_in_progress_lists_started_games_known_locally() {
        // Library games with an ra_hash row: game A (ra 228, 5/10), game B (ra 300, 10/10: done, left out).
        let rows = cheevos_rows(&[(228, 5, 10), (300, 10, 10), (999, 1, 3)], &[(1, 228), (2, 300)]);
        assert_eq!(rows, vec![1]);
    }
```

- [x] **Step 2: Implement**

```rust
/// Library game ids of the started, unfinished RA games, in the API's order (latest first).
pub fn cheevos_rows(progress: &[(u32, u32, u32)], local: &[(gu_core::GameId, u32)]) -> Vec<gu_core::GameId> {
    progress
        .iter()
        .filter(|(_, earned, total)| *earned > 0 && earned < total)
        .filter_map(|(ra, _, _)| local.iter().find(|(_, r)| r == ra).map(|(id, _)| *id))
        .collect()
}
```

Add `"cheevos_in_progress"` to the row types of `gu-library/src/home.rs` (the list at line ~62 and the `match` that builds rows: it returns an empty row there, `gu-app` fills it), and in `gu-app` the filling: `completion()` (cached 10 min in `Cache`, add a `completion` method like `progress`) + `SELECT game_id, ra_game_id FROM ra_hash WHERE ra_game_id IS NOT NULL` (add `Library::ra_games()`), then `cheevos_rows`, then the summaries. Without an account the row is hidden. Add the type to the home editor's list of row types (UI, `homeedit.ts`) with the label « Succès en cours ».

- [x] **Step 3: Run the tests**

Run: `~/.cargo/bin/cargo test --workspace && npx vitest run`
Expected: PASS.

- [x] **Step 4: Commit**

```bash
git add -A crates ui
git commit -m "feat(home): achievements in progress row"
```

---

### Task 9: UI — Réglages › Succès and the game's achievements

**Files:**
- Create: `ui/src/components/Achievements.svelte`, `ui/src/lib/cheevos.ts` (+ test)
- Modify: `src-tauri/src/commands.rs` (`cheevos_account`, `cheevos_login`, `cheevos_logout`, `game_cheevos`), `ui/src/lib/api.ts`, `ui/src/views/Game.svelte`, `ui/src/lib/settings/items.ts` (`"cheevos"` section), `sections.ts`, i18n

- [x] **Step 1: Commands**

```rust
#[tauri::command]
pub fn cheevos_account() -> Option<String> {
    gu_app::credentials::get_ra_account(&gu_app::credentials::KeyringSecrets).map(|(u, _)| u)
}

#[tauri::command]
pub async fn cheevos_login(user: String, key: String, password: String) -> CmdResult<()> {
    let http = gu_http::ReqwestHttp::new()?;
    gu_app::cheevos::login(&gu_app::credentials::KeyringSecrets, &http, &user, &key, &password).map_err(|e| format!("{e:#}"))
}

#[tauri::command]
pub fn cheevos_logout() -> CmdResult<()> {
    gu_app::credentials::clear_ra(&gu_app::credentials::KeyringSecrets).map_err(err)
}

/// Runs on a worker thread (hashing a disc can take a second).
#[tauri::command]
pub async fn game_cheevos(app: AppHandle, id: i64, force: bool) -> CmdResult<Option<gu_cheevos::api::GameProgress>> {
    let state = app.state::<AppState>();
    state.game_cheevos(id, force).map_err(err)
}
```

`AppState::game_cheevos` finds the game's system and absolute file, then calls `gu_app::cheevos::game_cheevos` with the cache in `cache_dir\cheevos`. After a game ends (`game_ended`), the UI refetches with `force = true` (spec §8.3: refreshed on return).

- [x] **Step 2: Failing test of the view model**

`ui/src/lib/cheevos.test.ts`:

```ts
import { describe, expect, it } from "vitest";
import { summary, ordered } from "./cheevos";

const a = (id: number, earned: string | null, order: number) => ({ id, title: `A${id}`, description: "", points: 5, badgeUrl: "", earned, order });

describe("achievements block", () => {
  it("summary", () => {
    expect(summary({ raId: 1, title: "", earned: 3, total: 10, pointsEarned: 15, pointsTotal: 50, achievements: [] })).toBe("3 / 10 · 15 / 50 points");
  });
  it("earned first, most recent first, then locked in display order", () => {
    const list = ordered([a(1, null, 1), a(2, "2026-11-01 10:00:00", 2), a(3, "2026-11-05 10:00:00", 3), a(4, null, 0)]);
    expect(list.map((x) => x.id)).toEqual([3, 2, 4, 1]);
  });
});
```

- [x] **Step 3: Implement**

`ui/src/lib/cheevos.ts`:

```ts
import type { Achievement } from "./bindings/Achievement";
import type { GameProgress } from "./bindings/GameProgress";
import { t } from "./i18n";

export function summary(p: GameProgress): string {
  return t("cheevos.summary", { earned: p.earned, total: p.total, points: p.pointsEarned, max: p.pointsTotal });
}

export function ordered(list: Achievement[]): Achievement[] {
  const earned = list.filter((a) => a.earned).sort((x, y) => (y.earned ?? "").localeCompare(x.earned ?? ""));
  const locked = list.filter((a) => !a.earned).sort((x, y) => x.order - y.order);
  return [...earned, ...locked];
}
```

(`"cheevos.summary": "{earned} / {total} · {points} / {max} points"`.)

`Achievements.svelte`: a section of the game sheet under `GameMeta`, shown when `api.gameCheevos(id, false)` returns a value: title « Succès », the summary, a progress bar, then a horizontal row of badges (`ordered`), locked ones in grey (`filter: grayscale(1); opacity: .45`), each focusable with its title, description and date in a tooltip area below the row. Badges are remote images: they must go through the media protocol, never as remote URLs in the WebView (spec v1 §12): add a command `cheevos_badge(url)` that downloads into `cache_dir\cheevos\badges\<name>.png` (only `https://media.retroachievements.org/Badge/` URLs) and returns the local path served by `gu://media` (extend the protocol's allowed folders with that badges folder).

Réglages › Succès section (`sections.ts`): info line « Compte » (user name or « aucun »); action « Se connecter » → three successive on-screen keyboard modals (user name, web API key with the hint `t("cheevos.key_hint")` and a QR code of `https://retroachievements.org/settings` drawn with an inline QR generator already in the UI if any, else the URL as text; password with masked input) then `api.cheevosLogin`; action « Se déconnecter »; toggle `cheevos.hardcore` with detail `t("cheevos.hardcore.detail")`.

Strings (`fr.json`):

```json
  "set.section.cheevos": "Succès",
  "cheevos.title": "Succès",
  "cheevos.account": "Compte RetroAchievements",
  "cheevos.none": "aucun",
  "cheevos.login": "Se connecter",
  "cheevos.logout": "Se déconnecter",
  "cheevos.user": "Nom d'utilisateur",
  "cheevos.key": "Clé d'API web",
  "cheevos.key_hint": "Sur retroachievements.org, Paramètres › Clés : la clé d'API web complète.",
  "cheevos.password": "Mot de passe (utilisé une fois, jamais enregistré)",
  "cheevos.hardcore": "Mode hardcore",
  "cheevos.hardcore.detail": "Pas de sauvegarde d'état ni de rembobinage ; succès comptés à part.",
  "cheevos.summary": "{earned} / {total} · {points} / {max} points",
  "home.row.cheevos_in_progress": "Succès en cours"
```

- [x] **Step 4: Run the UI tests**

Run: `npx vitest run && npm run check`
Expected: PASS.

- [x] **Step 5: Commit**

```bash
git add -A ui src-tauri crates
git commit -m "feat(ui): achievements settings, game block, badges through the media protocol"
```

---

### Task 10: e2e, manual checks, decisions

**Files:**
- Create: `e2e/tests/cheevos.spec.ts`, `docs/manual-tests/emulation-e4.md`
- Modify: spec (decisions), `THIRD-PARTY.md`

- [x] **Step 1: e2e**

In debug builds, `GU_TEST_RA_SITE=http://127.0.0.1:<port>` replaces `SITE` and the badge host (read once in `gu-cheevos::api`). The test serves `API_GetGameList.php`, `API_GetGameInfoAndUserProgress.php` and a badge PNG from a Node server, logs in through the settings screen with a fake token answer, opens a game of the generated library whose ROM hash is listed, and checks « 1 / 2 » and two badges in the sheet.

- [x] **Step 2: Manual checks**

```markdown
# Vérifications manuelles — émulation E4 (succès)

- [ ] Réglages › Succès : connexion avec le compte `wabfall` (clé d'API web + mot de passe) ; le mot de passe n'apparaît nulle part (gestionnaire d'identifiants : seulement le jeton).
- [ ] RetroArch, PCSX2, Dolphin : connectés au premier lancement d'un jeu, sans rien saisir dans l'émulateur.
- [ ] Débloquer un succès dans RetroArch puis dans PCSX2 : visible sur la fiche au retour.
- [ ] Rangée « Succès en cours » ajoutée dans l'éditeur d'accueil : jeux commencés.
- [ ] Jeu en CHD (PS1, PS2) et jeu au nom accentué : empreinte trouvée.
- [ ] Traduction FR ou romhack : pas de bloc Succès (empreinte inconnue), pas d'erreur.
- [ ] Hardcore activé : écrit dans chaque émulateur ; désactivé par défaut.
- [ ] Rendre la main (Succès) : clés d'avant.
```

- [x] **Step 3: Decisions and notices**

Spec, `## 19. Décisions prises pendant E4`: tag de rcheevos retenu et API de hachage utilisée ; lecteur CHD ; champs de l'API vérifiés ; réponse de l'équipe RetroAchievements sur le jeton (ou « à demander avant publication »). `THIRD-PARTY.md`: rcheevos (MIT, compilé dans GameUnite), chd (BSD-3-Clause).

- [x] **Step 4: Full checks and commit**

Run: `~/.cargo/bin/cargo fmt --all && ~/.cargo/bin/cargo clippy --workspace --all-targets -- -D warnings && ~/.cargo/bin/cargo test --workspace && npx vitest run && npm run check && npm run e2e`
Expected: all green.

```bash
git add -A
git commit -m "test(e2e): achievements block; E4 docs"
```
