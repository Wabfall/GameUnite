# Standalone S4: store accounts and owned games, implementation plan

> **Status:** done, merged into `main` in November 2026. Boxes still open are checks on real hardware or with real accounts (see `docs/manual-tests/`), not code left to write.

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [x]`) syntax for tracking.

**Goal:** GameUnite lists every PC game the user owns, not only the installed ones: installed games launch as today, owned but not installed games appear greyed out with "Install" (which opens the store client on that game), and GOG, EA app, Battle.net and Xbox app games are detected alongside Steam, Epic and Ubisoft.

**Architecture:** `gu-pcgames` stays a pure, offline crate: it reads local files (manifests, registry, client databases, other launchers' caches) and parses API answers handed to it. A new `gu-app::stores` module does the only network call (Steam Web API `GetOwnedGames`), caches the answer on disk, and feeds the import. The import stays offline: it reads the cache. The library gets two columns (`installed`, `install_uri`); the UI shows uninstalled games with an "Install" action and an "Installed only" filter. Spec: `docs/superpowers/specs/2026-11-12-standalone-design.md` section 8 (PR #24).

**Tech Stack:** Rust (rusqlite, winreg, quick-xml, serde_json, keyring), Svelte 5, Vitest, Playwright.

**Prerequisite:** E0 to E4 merged (done, #29). Branch `stores-s4` from `main`, worktree `..\GameUnite-stores`.

---

## Scope

In scope, in this order:

| Store | Installed | Owned, not installed | How |
|---|---|---|---|
| Steam | yes (today) | **yes** | Steam Web API `GetOwnedGames` with the user's own Web API key; SteamID64 read locally from `loginusers.vdf` |
| Epic | yes (today) | **yes, when Heroic or Legendary is set up** | their local metadata cache (`legendary/metadata/*.json`): no Epic API call from GameUnite |
| GOG | **new** | **yes, when GOG Galaxy is installed** | registry for installs; Galaxy's local database for the owned list |
| Ubisoft Connect | yes (today) | no | only unofficial endpoints: stays "installed only" (spec section 8) |
| EA app | **new** | no | uninstall registry + `__Installer\installerdata.xml` |
| Battle.net | **new** | no | uninstall registry (`--uid=`) + product code table |
| Xbox app (PC Game Pass) | **new** | no | `MicrosoftGame.config` in the Xbox games folders + AppX repository in the registry |

Out of scope, on purpose (spec section 8 says to check before relying on them):

- Direct Epic sign-in (Legendary's OAuth flow with the launcher's client id) and GOG OAuth: unofficial client credentials, possible conflict with the stores' terms. A later plan may add them, off by default, after a legal check.
- Ubisoft owned games.
- Steam OpenID: not needed, the SteamID64 is read from the Steam client's own files.

Rules from the spec that every task respects:

- no password ever goes through a GameUnite form; the only secret is the Steam Web API key, which is not a password;
- secrets live in the Windows Credential Manager (`credentials.rs`), never in `settings.json` nor in the log; "Disconnect" removes them;
- no store is required; every store toggle works on its own;
- the import never touches the network.

## File structure

```
crates/gu-pcgames/src/lib.rs         MODIFY  Store variants, PcGame fields, PcSources, merge_owned, detect_all
crates/gu-pcgames/src/steam.rs       MODIFY  is_excluded (shared), logged_in_user, owned_from_api
crates/gu-pcgames/src/epic.rs        MODIFY  epic_owned (Legendary / Heroic metadata)
crates/gu-pcgames/src/gog.rs         NEW     installs (registry) + owned (Galaxy database)
crates/gu-pcgames/src/ea.rs          NEW     EA app installs
crates/gu-pcgames/src/battlenet.rs   NEW     Battle.net installs
crates/gu-pcgames/src/xbox.rs        NEW     Xbox app installs
crates/gu-pcgames/src/uninstall.rs   NEW     UninstallEntry (data shared by ea.rs and battlenet.rs)
crates/gu-pcgames/src/platform.rs    MODIFY  registry readers for the new stores
crates/gu-pcgames/Cargo.toml         MODIFY  rusqlite, quick-xml
crates/gu-pcgames/tests/fixtures/    NEW     real files captured once (Task 0)
crates/gu-library/migrations/0008_owned.sql  NEW
crates/gu-library/src/import.rs      MODIFY  ImportGame.installed / install_uri, SQL
crates/gu-library/src/query.rs       MODIFY  GameSummary.installed, GameQuery.installed_only, GameFilter.installed_only
crates/gu-app/src/settings.rs        MODIFY  PcGamesSettings: new stores, show_owned, steam_id
crates/gu-app/src/credentials.rs     MODIFY  Steam Web API key entry
crates/gu-app/src/stores.rs          NEW     Steam refresh + cache, owned list for the import
crates/gu-app/src/pipeline.rs        MODIFY  run_import merges owned games; pc_system maps the new fields
crates/gu-app/src/resolve.rs         MODIFY  refuse to "launch" an uninstalled game
crates/gu-app/src/cli.rs             MODIFY  --steam-connect, --steam-disconnect, --stores-refresh
crates/gu-app/src/lib.rs             MODIFY  pub mod stores
src-tauri/src/commands.rs            MODIFY  stores_status, steam_connect, steam_disconnect, install_store_game
src-tauri/src/state.rs               MODIFY  refresh owned lists before the import
ui/src/lib/api.ts                    MODIFY
ui/src/lib/filters.ts                MODIFY  "Installed" chip
ui/src/lib/launch.ts                 MODIFY  Install instead of Play for an uninstalled game
ui/src/lib/settings/sections.ts      MODIFY  "Stores" section replaces the PC toggles of "Library"
ui/src/lib/i18n/en.json, fr.json     MODIFY
ui/src/components/Poster.svelte      MODIFY  greyed tile + "Not installed" badge (and Wide.svelte)
ui/src/views/Game.svelte             MODIFY  "Install on <store>" button
e2e/tests/stores.spec.ts             NEW
docs/manual-tests/standalone-s4.md   NEW
README.md                            MODIFY  supported stores
```

Before Tasks 11 and 12, open `ui/src/components/` and `ui/src/views/` and check that `Poster.svelte` and `Wide.svelte` are the game tiles (the home rows and lists use them) and that `Game.svelte` is the game sheet.

## Conventions

- `cargo test -p <crate>` for each Rust task, `npm --prefix ui run test` and `npm --prefix ui run check` for UI tasks, `cargo clippy --workspace --all-targets -- -D warnings` before each commit.
- Bindings: types with `#[derive(TS)]` regenerate with `cargo test -p gu-library export_bindings` (same as earlier milestones); commit the regenerated `ui/src/lib/bindings/*.ts`.
- Conventional Commits (`feat(pcgames): …`), one commit per task at least.
- Every parser takes data (a path, a string, a list of registry entries), never reads the registry itself: `platform.rs` is the only file that touches the registry, so tests run on any OS.

---

### Task 0: Capture real files as fixtures

Several formats below come from community documentation (Playnite, Legendary, GOG Galaxy). Pin them with real files before coding.

**Files:**
- Create: `crates/gu-pcgames/tests/fixtures/README.md`
- Create: the fixture files listed below

- [x] **Step 1: Steam.** Copy `<Steam>\config\loginusers.vdf` to `fixtures/steam/loginusers.vdf`, then replace every SteamID64 by `76561190000000001`, `76561190000000002` and every `AccountName`/`PersonaName` by `user1`, `user2`.
- [x] **Step 2: Steam Web API.** In a browser, open `https://api.steampowered.com/IPlayerService/GetOwnedGames/v1/?key=<your key>&steamid=<your id>&include_appinfo=1&include_played_free_games=1&format=json`. Save the answer, keep 5 games (one never played: `rtime_last_played` 0), save as `fixtures/steam/owned.json`.
- [x] **Step 3: Legendary / Heroic** (if Heroic is installed and logged in to Epic): copy 3 files of `%APPDATA%\heroic\legendaryConfig\legendary\metadata\` (one game, one DLC, one non-game app if any) to `fixtures/legendary/metadata/`.
- [x] **Step 4: GOG Galaxy** (if installed): copy `%ProgramData%\GOG.com\Galaxy\storage\galaxy-2.0.db` to a temporary folder, and with `sqlite3` keep only the tables `ProductPurchaseDates`, `GamePieces`, `GamePieceTypes`, `InstalledBaseProducts` and 3 games:
  ```sql
  .schema ProductPurchaseDates
  .schema GamePieces
  .schema GamePieceTypes
  SELECT gp.releaseKey, gp.value FROM GamePieces gp JOIN GamePieceTypes t ON t.id = gp.gamePieceTypeId WHERE t.type = 'title' LIMIT 3;
  ```
  Write the `.schema` output and the 3 rows in `fixtures/gog/schema.sql` (the test builds its database from this file; no binary fixture).
- [x] **Step 5: EA, Battle.net, Xbox** (whatever is installed): copy one `__Installer\installerdata.xml` to `fixtures/ea/`, one `MicrosoftGame.config` to `fixtures/xbox/`, and note one Battle.net uninstall string (`reg query HKLM\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall /s /f "Battle.net\Agent"`) in `fixtures/battlenet/uninstall.txt`.
- [x] **Step 6:** In `fixtures/README.md`, list each file, where it comes from, the date and what was anonymised. A store you could not capture: write "not captured" and keep the format documented in the task, marked as unverified in the PR.
- [x] **Step 7: Commit**

```bash
git add crates/gu-pcgames/tests/fixtures
git commit -m "test(pcgames): real store files as fixtures, anonymised"
```

---

### Task 1: Owned games in the PC game model

**Files:**
- Modify: `crates/gu-pcgames/src/lib.rs`
- Modify: `crates/gu-pcgames/src/steam.rs`, `epic.rs`, `ubisoft.rs` (new fields in their `PcGame { … }` literals)
- Modify: `crates/gu-app/src/pipeline.rs:612-625` (test helper `pc`)

- [x] **Step 1: Write the failing test** at the end of `lib.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    fn game(store: Store, id: &str, installed: bool) -> PcGame {
        PcGame {
            store,
            id: id.into(),
            name: format!("Game {id}"),
            install_dir: installed.then(|| PathBuf::from(format!("C:/g/{id}"))),
            launch_uri: format!("{}://run/{id}", store.prefix()),
            install_uri: None,
            installed,
            playtime_s: None,
            last_played: None,
            images: Vec::new(),
        }
    }

    #[test]
    fn installed_games_win_and_take_the_owned_play_data() {
        let installed = vec![game(Store::Steam, "1", true)];
        let mut owned_1 = game(Store::Steam, "1", false);
        owned_1.playtime_s = Some(3600);
        owned_1.last_played = Some(1_700_000_000);
        owned_1.install_uri = Some("steam://install/1".into());
        let owned_2 = game(Store::Steam, "2", false);
        let all = merge_owned(installed, vec![owned_1, owned_2]);
        assert_eq!(all.len(), 2);
        let one = all.iter().find(|g| g.id == "1").unwrap();
        assert!(one.installed);
        assert_eq!(one.install_dir, Some(PathBuf::from("C:/g/1")));
        assert_eq!(one.playtime_s, Some(3600));
        assert_eq!(one.last_played, Some(1_700_000_000));
        assert_eq!(one.install_uri.as_deref(), Some("steam://install/1"));
        let two = all.iter().find(|g| g.id == "2").unwrap();
        assert!(!two.installed);
    }

    #[test]
    fn new_store_prefixes() {
        assert_eq!(Store::Gog.prefix(), "gog");
        assert_eq!(Store::Ea.prefix(), "ea");
        assert_eq!(Store::Battlenet.prefix(), "battlenet");
        assert_eq!(Store::Xbox.prefix(), "xbox");
    }
}
```

- [x] **Step 2: Run it to verify it fails**

Run: `cargo test -p gu-pcgames`
Expected: compile errors (`Store::Gog`, `install_uri`, `merge_owned` not found).

- [x] **Step 3: Implement.** In `lib.rs`:

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Store {
    Steam,
    Epic,
    Ubisoft,
    Gog,
    Ea,
    Battlenet,
    Xbox,
}

impl Store {
    pub fn prefix(self) -> &'static str {
        match self {
            Store::Steam => "steam",
            Store::Epic => "epic",
            Store::Ubisoft => "ubisoft",
            Store::Gog => "gog",
            Store::Ea => "ea",
            Store::Battlenet => "battlenet",
            Store::Xbox => "xbox",
        }
    }

    /// Name shown in the interface ("Install on Steam").
    pub fn label(self) -> &'static str {
        match self {
            Store::Steam => "Steam",
            Store::Epic => "Epic Games",
            Store::Ubisoft => "Ubisoft Connect",
            Store::Gog => "GOG",
            Store::Ea => "EA app",
            Store::Battlenet => "Battle.net",
            Store::Xbox => "Xbox",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PcGame {
    pub store: Store,
    pub id: String,
    pub name: String,
    pub install_dir: Option<PathBuf>,
    pub launch_uri: String,
    /// Opens the store client on this game to install it (`steam://install/<appid>`…).
    pub install_uri: Option<String>,
    /// False for a game the user owns but has not installed.
    pub installed: bool,
    /// Play time and last session known by the store (seed for a new library entry).
    pub playtime_s: Option<u64>,
    pub last_played: Option<i64>,
    /// Local images (Steam's library cache); empty for the other stores.
    pub images: Vec<(MediaKind, PathBuf)>,
}

/// Installed games plus owned ones not installed. An installed game keeps its fields and
/// takes the owned entry's install URI and play data.
pub fn merge_owned(installed: Vec<PcGame>, owned: Vec<PcGame>) -> Vec<PcGame> {
    let mut out = installed;
    for o in owned {
        match out.iter_mut().find(|g| g.key() == o.key()) {
            Some(g) => {
                g.install_uri = g.install_uri.take().or(o.install_uri);
                g.playtime_s = g.playtime_s.or(o.playtime_s);
                g.last_played = g.last_played.or(o.last_played);
            }
            None => out.push(PcGame {
                installed: false,
                install_dir: None,
                ..o
            }),
        }
    }
    out.sort_by_key(|g| g.name.to_lowercase());
    out
}
```

In every existing `PcGame { … }` literal (steam.rs `read_manifest`, epic.rs, ubisoft.rs, pipeline.rs test helper), add:

```rust
            install_uri: None,
            installed: true,
            playtime_s: None,
            last_played: None,
```

and in `steam.rs` `read_manifest`, set `install_uri: Some(format!("steam://install/{appid}"))` (compute it before `id: appid` moves the string). In `epic.rs`, set `install_uri: Some(format!("com.epicgames.launcher://apps/{}?action=install", item.app_name))` before `id: item.app_name`.

- [x] **Step 4: Run the tests**

Run: `cargo test -p gu-pcgames && cargo test -p gu-app`
Expected: PASS.

- [x] **Step 5: Commit**

```bash
git add crates/gu-pcgames crates/gu-app/src/pipeline.rs
git commit -m "feat(pcgames): owned games, install URIs and new stores in the model"
```

---

### Task 2: Steam owned games

**Files:**
- Modify: `crates/gu-pcgames/src/steam.rs`
- Test: same file

- [x] **Step 1: Write the failing tests** in `steam.rs` `mod tests`:

```rust
    #[test]
    fn most_recent_steam_user() {
        let tmp = tempfile::tempdir().unwrap();
        fs::create_dir_all(tmp.path().join("config")).unwrap();
        fs::write(
            tmp.path().join("config/loginusers.vdf"),
            "\"users\" { \"76561190000000001\" { \"AccountName\" \"user1\" \"MostRecent\" \"0\" } \
             \"76561190000000002\" { \"AccountName\" \"user2\" \"MostRecent\" \"1\" } }",
        )
        .unwrap();
        assert_eq!(logged_in_user(tmp.path()).as_deref(), Some("76561190000000002"));
        assert_eq!(logged_in_user(&tmp.path().join("none")), None);
    }

    #[test]
    fn owned_games_from_the_web_api() {
        let json = r#"{"response":{"game_count":3,"games":[
            {"appid":1145360,"name":"Hades","playtime_forever":120,"rtime_last_played":1700000000},
            {"appid":42,"name":"Never played","playtime_forever":0,"rtime_last_played":0},
            {"appid":228980,"name":"Steamworks Common Redistributables","playtime_forever":0}
        ]}}"#;
        let tmp = tempfile::tempdir().unwrap();
        let games = owned_from_api(json, tmp.path()).unwrap();
        assert_eq!(games.len(), 2, "tools are excluded");
        let hades = games.iter().find(|g| g.id == "1145360").unwrap();
        assert!(!hades.installed);
        assert_eq!(hades.launch_uri, "steam://rungameid/1145360");
        assert_eq!(hades.install_uri.as_deref(), Some("steam://install/1145360"));
        assert_eq!(hades.playtime_s, Some(7200));
        assert_eq!(hades.last_played, Some(1_700_000_000));
        let never = games.iter().find(|g| g.id == "42").unwrap();
        assert_eq!((never.playtime_s, never.last_played), (None, None));
    }

    #[test]
    fn a_private_profile_is_an_error() {
        let tmp = tempfile::tempdir().unwrap();
        assert!(owned_from_api(r#"{"response":{}}"#, tmp.path()).is_err());
        assert!(owned_from_api("<html>", tmp.path()).is_err());
    }

    #[test]
    fn the_captured_answer_parses() {
        let json = include_str!("../tests/fixtures/steam/owned.json");
        let tmp = tempfile::tempdir().unwrap();
        assert!(!owned_from_api(json, tmp.path()).unwrap().is_empty());
    }
```

If Task 0 could not capture `owned.json`, drop `the_captured_answer_parses`.

- [x] **Step 2: Run them to verify they fail**

Run: `cargo test -p gu-pcgames steam`
Expected: FAIL (`logged_in_user`, `owned_from_api` not found).

- [x] **Step 3: Implement** in `steam.rs`:

```rust
use serde::Deserialize;

pub(crate) fn is_excluded(appid: &str, name: &str) -> bool {
    EXCLUDED_APPIDS.contains(&appid) || EXCLUDED_PREFIXES.iter().any(|p| name.starts_with(p))
}

/// SteamID64 of the account last signed in to the Steam client (`config/loginusers.vdf`).
pub fn logged_in_user(steam_dir: &Path) -> Option<String> {
    let text = std::fs::read_to_string(steam_dir.join("config/loginusers.vdf")).ok()?;
    let root = vdf::parse(&text).ok()?;
    let users: Vec<(&str, &Vdf)> = root.get("users")?.entries().collect();
    users
        .iter()
        .find(|(_, u)| u.get("MostRecent").and_then(Vdf::str) == Some("1"))
        .or_else(|| users.first())
        .map(|(id, _)| id.to_string())
}

#[derive(Deserialize)]
struct OwnedAnswer {
    response: OwnedResponse,
}

#[derive(Deserialize)]
struct OwnedResponse {
    games: Option<Vec<OwnedGame>>,
}

#[derive(Deserialize)]
struct OwnedGame {
    appid: u64,
    #[serde(default)]
    name: String,
    #[serde(default)]
    playtime_forever: u64,
    #[serde(default)]
    rtime_last_played: i64,
}

/// `IPlayerService/GetOwnedGames` answer (with `include_appinfo=1`) → owned games, not
/// installed. An answer without `games` means a private profile or a wrong key.
pub fn owned_from_api(json: &str, steam_dir: &Path) -> Result<Vec<PcGame>, String> {
    let answer: OwnedAnswer = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let games = answer
        .response
        .games
        .ok_or("no games in the answer: the profile's game details are private")?;
    Ok(games
        .into_iter()
        .filter(|g| !g.name.is_empty())
        .map(|g| (g.appid.to_string(), g))
        .filter(|(id, g)| !is_excluded(id, &g.name))
        .map(|(id, g)| PcGame {
            store: Store::Steam,
            launch_uri: format!("steam://rungameid/{id}"),
            install_uri: Some(format!("steam://install/{id}")),
            installed: false,
            install_dir: None,
            playtime_s: (g.playtime_forever > 0).then_some(g.playtime_forever * 60),
            last_played: (g.rtime_last_played > 0).then_some(g.rtime_last_played),
            images: library_images(steam_dir, &id),
            name: g.name,
            id,
        })
        .collect())
}
```

Replace the exclusion test in `read_manifest` by `|| is_excluded(&appid, &name)`. Check `Vdf::entries()` returns `(&str, &Vdf)` pairs (it is used that way in `library_dirs`); adapt the `collect` if it yields `(&String, &Vdf)`.

- [x] **Step 4: Run the tests**

Run: `cargo test -p gu-pcgames`
Expected: PASS.

- [x] **Step 5: Commit**

```bash
git add crates/gu-pcgames/src/steam.rs
git commit -m "feat(pcgames): Steam owned games from the Web API answer, SteamID from loginusers.vdf"
```

---

### Task 3: Epic owned games from Legendary / Heroic

**Files:**
- Modify: `crates/gu-pcgames/src/epic.rs`
- Modify: `crates/gu-pcgames/src/platform.rs`

- [x] **Step 1: Write the failing test** in `epic.rs` `mod tests`:

```rust
    #[test]
    fn owned_games_from_legendary_metadata() {
        let tmp = tempfile::tempdir().unwrap();
        let d = tmp.path();
        fs::write(d.join("Min.json"), r#"{"app_name":"Min","app_title":"Hades",
            "metadata":{"categories":[{"path":"games"},{"path":"applications"}]}}"#).unwrap();
        fs::write(d.join("Dlc1.json"), r#"{"app_name":"Dlc1","app_title":"Hades DLC",
            "metadata":{"categories":[{"path":"addons"}],"mainGameItem":{"id":"x"}}}"#).unwrap();
        fs::write(d.join("Tool.json"), r#"{"app_name":"Tool","app_title":"Unreal Engine",
            "metadata":{"categories":[{"path":"engines"}]}}"#).unwrap();
        fs::write(d.join("bad.json"), "{").unwrap();
        let games = epic_owned(&[d.to_path_buf(), d.join("missing")]);
        assert_eq!(games.len(), 1);
        assert_eq!(games[0].key(), "epic:Min");
        assert_eq!(games[0].name, "Hades");
        assert!(!games[0].installed);
        assert_eq!(
            games[0].install_uri.as_deref(),
            Some("com.epicgames.launcher://apps/Min?action=install")
        );
    }
```

If Task 0 captured real metadata files, add a second test that runs `epic_owned` on `tests/fixtures/legendary/metadata` and checks the game's `app_name`, and adjust the field names below to the captured files.

- [x] **Step 2: Run it to verify it fails**

Run: `cargo test -p gu-pcgames epic`
Expected: FAIL (`epic_owned` not found).

- [x] **Step 3: Implement** in `epic.rs`:

```rust
#[derive(Deserialize)]
struct LegendaryMeta {
    app_name: String,
    app_title: String,
    #[serde(default)]
    metadata: LegendaryInner,
}

#[derive(Deserialize, Default)]
struct LegendaryInner {
    #[serde(default)]
    categories: Vec<LegendaryCategory>,
    #[serde(rename = "mainGameItem")]
    main_game_item: Option<serde_json::Value>,
}

#[derive(Deserialize)]
struct LegendaryCategory {
    path: String,
}

fn epic_uri(app: &str, action: &str) -> String {
    format!("com.epicgames.launcher://apps/{app}?action={action}")
}

/// Owned Epic games from Legendary's metadata cache (Legendary itself or Heroic). Several
/// folders may exist; the first one that lists a game wins.
pub fn epic_owned(metadata_dirs: &[PathBuf]) -> Vec<PcGame> {
    let mut out: Vec<PcGame> = Vec::new();
    for dir in metadata_dirs {
        let Ok(rd) = std::fs::read_dir(dir) else { continue };
        for entry in rd.flatten() {
            if entry.path().extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }
            let Some(m) = std::fs::read_to_string(entry.path())
                .ok()
                .and_then(|s| serde_json::from_str::<LegendaryMeta>(&s).ok())
            else {
                continue;
            };
            let is_game = m.metadata.categories.iter().any(|c| c.path == "games");
            if !is_game || m.metadata.main_game_item.is_some() {
                continue;
            }
            if out.iter().any(|g| g.id == m.app_name) {
                continue;
            }
            out.push(PcGame {
                store: Store::Epic,
                launch_uri: format!("{}&silent=true", epic_uri(&m.app_name, "launch")),
                install_uri: Some(epic_uri(&m.app_name, "install")),
                installed: false,
                install_dir: None,
                playtime_s: None,
                last_played: None,
                images: Vec::new(),
                name: m.app_title,
                id: m.app_name,
            });
        }
    }
    out
}
```

Reuse `epic_uri` in `epic_games` for the launch and install URIs of installed games.

In `platform.rs` (not windows-only: Legendary also runs on Linux and macOS):

```rust
/// Legendary's metadata folders: Heroic's copy first, then a standalone Legendary.
pub fn legendary_metadata_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(appdata) = std::env::var_os("APPDATA") {
        dirs.push(PathBuf::from(appdata).join(r"heroic\legendaryConfig\legendary\metadata"));
    }
    if let Some(home) = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")) {
        dirs.push(PathBuf::from(home).join(".config/legendary/metadata"));
    }
    dirs
}
```

- [x] **Step 4: Run the tests**

Run: `cargo test -p gu-pcgames`
Expected: PASS.

- [x] **Step 5: Commit**

```bash
git add crates/gu-pcgames/src/epic.rs crates/gu-pcgames/src/platform.rs
git commit -m "feat(pcgames): Epic owned games from Heroic or Legendary's local metadata"
```

---

### Task 4: GOG installs and owned games

**Files:**
- Create: `crates/gu-pcgames/src/gog.rs`
- Modify: `crates/gu-pcgames/src/lib.rs` (`pub mod gog;`)
- Modify: `crates/gu-pcgames/src/platform.rs`
- Modify: `crates/gu-pcgames/Cargo.toml` (`rusqlite.workspace = true`)

GOG writes one registry key per installed game: `HKLM\SOFTWARE\WOW6432Node\GOG.com\Games\<productId>` with `gameName`, `path` and `exe`. GOG Galaxy 2.0 keeps the owned list in `%ProgramData%\GOG.com\Galaxy\storage\galaxy-2.0.db`: `ProductPurchaseDates.gameReleaseKey` (`gog_<productId>` for GOG games, other prefixes for games linked from other platforms) and the title in `GamePieces.value` (JSON `{"title": "…"}`) for the piece type `title`. Check both against Task 0's fixtures; if the column is `releaseKey` instead of `gameReleaseKey`, use what the schema says.

- [x] **Step 1: Write the failing tests** in `gog.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn installed_games_from_registry_values() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("Witcher 3");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("witcher3.exe"), "").unwrap();
        let games = gog_installed(&[
            GogInstall { id: "1207664663".into(), name: "The Witcher 3".into(), dir: dir.clone(), exe: dir.join("witcher3.exe") },
            GogInstall { id: "1".into(), name: "Gone".into(), dir: tmp.path().join("gone"), exe: tmp.path().join("gone/x.exe") },
        ]);
        assert_eq!(games.len(), 1);
        assert_eq!(games[0].key(), "gog:1207664663");
        assert!(games[0].installed);
        assert_eq!(games[0].launch_uri, dir.join("witcher3.exe").to_string_lossy());
        assert_eq!(games[0].install_uri.as_deref(), Some("goggalaxy://openGameView/1207664663"));
    }

    #[test]
    fn owned_games_from_the_galaxy_database() {
        let tmp = tempfile::tempdir().unwrap();
        let db = tmp.path().join("galaxy-2.0.db");
        let conn = rusqlite::Connection::open(&db).unwrap();
        conn.execute_batch(
            "CREATE TABLE ProductPurchaseDates (gameReleaseKey TEXT, purchaseDate TEXT);
             CREATE TABLE GamePieceTypes (id INTEGER, type TEXT);
             CREATE TABLE GamePieces (releaseKey TEXT, gamePieceTypeId INTEGER, value TEXT);
             INSERT INTO GamePieceTypes VALUES (1, 'title'), (2, 'meta');
             INSERT INTO ProductPurchaseDates VALUES ('gog_1207664663', 'x'), ('steam_42', 'x');
             INSERT INTO GamePieces VALUES ('gog_1207664663', 1, '{\"title\":\"The Witcher 3\"}'),
                                           ('gog_1207664663', 2, '{}'),
                                           ('steam_42', 1, '{\"title\":\"From Steam\"}');",
        )
        .unwrap();
        drop(conn);
        let games = gog_owned(&db);
        assert_eq!(games.len(), 1, "games linked from other stores are left to those stores");
        assert_eq!(games[0].name, "The Witcher 3");
        assert!(!games[0].installed);
        assert!(gog_owned(&tmp.path().join("missing.db")).is_empty());
    }
}
```

If Task 0 produced `fixtures/gog/schema.sql`, build the test database from it instead of the inline schema (`conn.execute_batch(include_str!("../tests/fixtures/gog/schema.sql"))`).

- [x] **Step 2: Run them to verify they fail**

Run: `cargo test -p gu-pcgames gog`
Expected: FAIL (module missing).

- [x] **Step 3: Implement** `gog.rs`:

```rust
//! GOG: installs from the registry, owned games from GOG Galaxy's local database.

use crate::{PcGame, Store};
use std::path::{Path, PathBuf};

/// One `HKLM\SOFTWARE\WOW6432Node\GOG.com\Games\<id>` key.
#[derive(Debug, Clone)]
pub struct GogInstall {
    pub id: String,
    pub name: String,
    pub dir: PathBuf,
    pub exe: PathBuf,
}

fn galaxy_view(id: &str) -> String {
    format!("goggalaxy://openGameView/{id}")
}

/// Installed games launch through their own executable: GOG games need no client.
pub fn gog_installed(installs: &[GogInstall]) -> Vec<PcGame> {
    installs
        .iter()
        .filter(|i| i.dir.is_dir() && i.exe.is_file())
        .map(|i| PcGame {
            store: Store::Gog,
            id: i.id.clone(),
            name: i.name.clone(),
            install_dir: Some(i.dir.clone()),
            launch_uri: i.exe.to_string_lossy().into_owned(),
            install_uri: Some(galaxy_view(&i.id)),
            installed: true,
            playtime_s: None,
            last_played: None,
            images: Vec::new(),
        })
        .collect()
}

/// Owned GOG games known to GOG Galaxy. The database is copied first: Galaxy keeps it open.
pub fn gog_owned(db: &Path) -> Vec<PcGame> {
    if !db.is_file() {
        return Vec::new();
    }
    let Ok(tmp) = tempfile_copy(db) else { return Vec::new() };
    let Ok(conn) = rusqlite::Connection::open_with_flags(
        &tmp,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    ) else {
        return Vec::new();
    };
    let sql = "SELECT DISTINCT p.gameReleaseKey, gp.value FROM ProductPurchaseDates p \
               JOIN GamePieces gp ON gp.releaseKey = p.gameReleaseKey \
               JOIN GamePieceTypes t ON t.id = gp.gamePieceTypeId \
               WHERE t.type = 'title' AND p.gameReleaseKey LIKE 'gog\\_%' ESCAPE '\\'";
    let rows: Vec<(String, String)> = conn
        .prepare(sql)
        .and_then(|mut st| {
            st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<Result<_, _>>()
        })
        .unwrap_or_default();
    let _ = std::fs::remove_file(&tmp);
    rows.into_iter()
        .filter_map(|(key, value)| {
            let id = key.strip_prefix("gog_")?.to_string();
            let title: serde_json::Value = serde_json::from_str(&value).ok()?;
            let name = title.get("title")?.as_str()?.to_string();
            Some(PcGame {
                store: Store::Gog,
                launch_uri: galaxy_view(&id),
                install_uri: Some(galaxy_view(&id)),
                installed: false,
                install_dir: None,
                playtime_s: None,
                last_played: None,
                images: Vec::new(),
                name,
                id,
            })
        })
        .collect()
}

fn tempfile_copy(db: &Path) -> std::io::Result<PathBuf> {
    let tmp = std::env::temp_dir().join(format!("gameunite-galaxy-{}.db", std::process::id()));
    std::fs::copy(db, &tmp)?;
    Ok(tmp)
}
```

In `platform.rs`:

```rust
#[cfg(windows)]
pub fn gog_installs() -> Vec<crate::gog::GogInstall> {
    use winreg::{enums::HKEY_LOCAL_MACHINE, RegKey};
    let Ok(key) = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(r"SOFTWARE\WOW6432Node\GOG.com\Games")
    else {
        return Vec::new();
    };
    key.enum_keys()
        .flatten()
        .filter_map(|id| {
            let k = key.open_subkey(&id).ok()?;
            let name: String = k.get_value("gameName").ok()?;
            let dir: String = k.get_value("path").ok()?;
            let exe: String = k.get_value("exe").ok()?;
            Some(crate::gog::GogInstall { id, name, dir: dir.into(), exe: exe.into() })
        })
        .collect()
}

#[cfg(not(windows))]
pub fn gog_installs() -> Vec<crate::gog::GogInstall> {
    Vec::new()
}

pub fn galaxy_db() -> PathBuf {
    let program_data = std::env::var_os("ProgramData")
        .map_or_else(|| PathBuf::from(r"C:\ProgramData"), PathBuf::from);
    program_data.join(r"GOG.com\Galaxy\storage\galaxy-2.0.db")
}
```

- [x] **Step 4: Run the tests**

Run: `cargo test -p gu-pcgames`
Expected: PASS.

- [x] **Step 5: Commit**

```bash
git add crates/gu-pcgames
git commit -m "feat(pcgames): GOG installs from the registry, owned games from GOG Galaxy"
```

---

### Task 5: EA app and Battle.net installs

Both stores register their games in the Windows uninstall list. EA app games have `__Installer\installerdata.xml` in their folder (content ids launch through `origin2://`); Battle.net games have an uninstall string `…Battle.net\Agent\Blizzard Uninstaller.exe … --uid=<uid> …` whose uid maps to a `battlenet://<code>` launch code.

**Files:**
- Create: `crates/gu-pcgames/src/uninstall.rs`, `ea.rs`, `battlenet.rs`
- Modify: `crates/gu-pcgames/src/lib.rs`, `platform.rs`, `Cargo.toml` (`quick-xml.workspace = true`)

- [x] **Step 1: Write the failing tests.** In `ea.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::uninstall::UninstallEntry;

    #[test]
    fn ea_games_have_an_installer_data_file() {
        let tmp = tempfile::tempdir().unwrap();
        let game = tmp.path().join("Mass Effect Legendary Edition");
        std::fs::create_dir_all(game.join("__Installer")).unwrap();
        std::fs::write(
            game.join("__Installer/installerdata.xml"),
            "<DiPManifest><contentIDs><contentID>Origin.OFR.50.0004284</contentID>\
             <contentID>71433</contentID></contentIDs></DiPManifest>",
        )
        .unwrap();
        let entries = vec![
            UninstallEntry { display_name: "Mass Effect Legendary Edition".into(), install_location: Some(game.clone()), uninstall_string: None },
            UninstallEntry { display_name: "Some tool".into(), install_location: Some(tmp.path().to_path_buf()), uninstall_string: None },
        ];
        let games = ea_games(&entries);
        assert_eq!(games.len(), 1);
        assert_eq!(games[0].key(), "ea:Origin.OFR.50.0004284");
        assert_eq!(games[0].launch_uri, "origin2://game/launch?offerIds=Origin.OFR.50.0004284");
    }
}
```

In `battlenet.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::uninstall::UninstallEntry;

    #[test]
    fn battlenet_games_from_the_uninstall_list() {
        let tmp = tempfile::tempdir().unwrap();
        let entry = |name: &str, uid: &str| UninstallEntry {
            display_name: name.into(),
            install_location: Some(tmp.path().to_path_buf()),
            uninstall_string: Some(format!(
                "\"C:\\ProgramData\\Battle.net\\Agent\\Blizzard Uninstaller.exe\" --lang=enUS --uid={uid} --displayname=\"{name}\""
            )),
        };
        let games = battlenet_games(&[
            entry("Diablo IV", "fenris"),
            entry("Overwatch", "prometheus"),
            entry("Unknown", "zzz"),
            UninstallEntry { display_name: "Other".into(), install_location: None, uninstall_string: Some("msiexec /x".into()) },
        ]);
        let keys: Vec<_> = games.iter().map(|g| g.key()).collect();
        assert_eq!(keys, vec!["battlenet:Fen", "battlenet:Pro"]);
        assert_eq!(games[0].launch_uri, "battlenet://Fen");
    }
}
```

- [x] **Step 2: Run them to verify they fail**

Run: `cargo test -p gu-pcgames`
Expected: FAIL (modules missing).

- [x] **Step 3: Implement.** `uninstall.rs`:

```rust
//! Entries of the Windows uninstall list (`…\CurrentVersion\Uninstall\*`, both registry views
//! and the user hive), read by `platform::uninstall_entries`.

use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct UninstallEntry {
    pub display_name: String,
    pub install_location: Option<PathBuf>,
    pub uninstall_string: Option<String>,
}
```

`ea.rs`:

```rust
//! EA app: games of the uninstall list whose folder has `__Installer\installerdata.xml`.

use crate::uninstall::UninstallEntry;
use crate::{PcGame, Store};
use std::path::Path;

fn first_content_id(xml: &str) -> Option<String> {
    let mut reader = quick_xml::Reader::from_str(xml);
    let mut inside = false;
    loop {
        match reader.read_event().ok()? {
            quick_xml::events::Event::Start(e) if e.name().as_ref() == b"contentID" => inside = true,
            quick_xml::events::Event::Text(t) if inside => {
                let id = t.unescape().ok()?.trim().to_string();
                return (!id.is_empty()).then_some(id);
            }
            quick_xml::events::Event::Eof => return None,
            _ => {}
        }
    }
}

fn content_id(dir: &Path) -> Option<String> {
    first_content_id(&std::fs::read_to_string(dir.join("__Installer/installerdata.xml")).ok()?)
}

pub fn ea_games(entries: &[UninstallEntry]) -> Vec<PcGame> {
    let mut out: Vec<PcGame> = Vec::new();
    for e in entries {
        let Some(dir) = e.install_location.as_ref().filter(|d| d.is_dir()) else { continue };
        let Some(id) = content_id(dir) else { continue };
        if out.iter().any(|g| g.id == id) {
            continue;
        }
        out.push(PcGame {
            store: Store::Ea,
            launch_uri: format!("origin2://game/launch?offerIds={id}"),
            install_uri: None,
            installed: true,
            install_dir: Some(dir.clone()),
            playtime_s: None,
            last_played: None,
            images: Vec::new(),
            name: e.display_name.clone(),
            id,
        });
    }
    out
}
```

`battlenet.rs`:

```rust
//! Battle.net: games of the uninstall list removed by Blizzard's agent (`--uid=<uid>`).

use crate::uninstall::UninstallEntry;
use crate::{PcGame, Store};

/// Uninstall uid (prefix) → launch code of `battlenet://<code>`. Verify a new row on a machine
/// with the game: open `battlenet://<code>` from the Run dialog, it must select that game.
const CODES: &[(&str, &str)] = &[
    ("wow", "WoW"),
    ("diablo3", "D3"),
    ("fenris", "Fen"),
    ("osi", "OSI"),
    ("prometheus", "Pro"),
    ("s2", "S2"),
    ("hs_beta", "WTCG"),
    ("heroes", "Hero"),
    ("w3", "W3"),
    ("odin", "ODIN"),
    ("viper", "VIPR"),
    ("lazarus", "LAZR"),
    ("auks", "AUKS"),
];

fn uid(uninstall: &str) -> Option<&str> {
    if !uninstall.contains(r"Battle.net\Agent") {
        return None;
    }
    let start = uninstall.find("--uid=")? + "--uid=".len();
    uninstall[start..].split_whitespace().next()
}

pub fn battlenet_games(entries: &[UninstallEntry]) -> Vec<PcGame> {
    let mut out: Vec<PcGame> = Vec::new();
    for e in entries {
        let Some(uid) = e.uninstall_string.as_deref().and_then(uid) else { continue };
        let Some((_, code)) = CODES.iter().find(|(prefix, _)| uid.starts_with(prefix)) else {
            continue;
        };
        if out.iter().any(|g| g.id == *code) {
            continue;
        }
        out.push(PcGame {
            store: Store::Battlenet,
            id: code.to_string(),
            name: e.display_name.clone(),
            install_dir: e.install_location.clone().filter(|d| d.is_dir()),
            launch_uri: format!("battlenet://{code}"),
            install_uri: None,
            installed: true,
            playtime_s: None,
            last_played: None,
            images: Vec::new(),
        });
    }
    out
}
```

Before committing, check every row of `CODES` against at least one public source (Playnite's BattleNetLibrary `BattleNetGames.cs` lists product ids and uninstall uids) and correct the codes that differ; write the source and date in a comment above the table.

`platform.rs`:

```rust
#[cfg(windows)]
pub fn uninstall_entries() -> Vec<crate::uninstall::UninstallEntry> {
    use winreg::{enums::*, RegKey};
    const PATH: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall";
    let mut out = Vec::new();
    let roots = [
        (HKEY_LOCAL_MACHINE, KEY_READ | KEY_WOW64_64KEY),
        (HKEY_LOCAL_MACHINE, KEY_READ | KEY_WOW64_32KEY),
        (HKEY_CURRENT_USER, KEY_READ),
    ];
    for (hive, flags) in roots {
        let Ok(key) = RegKey::predef(hive).open_subkey_with_flags(PATH, flags) else { continue };
        for name in key.enum_keys().flatten() {
            let Ok(k) = key.open_subkey_with_flags(&name, flags) else { continue };
            let Ok(display_name) = k.get_value::<String, _>("DisplayName") else { continue };
            out.push(crate::uninstall::UninstallEntry {
                display_name,
                install_location: k
                    .get_value::<String, _>("InstallLocation")
                    .ok()
                    .filter(|s| !s.trim().is_empty())
                    .map(|s| PathBuf::from(s.trim().trim_matches('"'))),
                uninstall_string: k.get_value("UninstallString").ok(),
            });
        }
    }
    out
}

#[cfg(not(windows))]
pub fn uninstall_entries() -> Vec<crate::uninstall::UninstallEntry> {
    Vec::new()
}
```

- [x] **Step 4: Run the tests**

Run: `cargo test -p gu-pcgames`
Expected: PASS.

- [x] **Step 5: Commit**

```bash
git add crates/gu-pcgames
git commit -m "feat(pcgames): EA app and Battle.net installs from the uninstall list"
```

---

### Task 6: Xbox app installs

PC Game Pass and Microsoft Store games installed by the Xbox app sit in `<drive>:\XboxGames\<Game>\Content\` with a `MicrosoftGame.config`. They launch through `shell:AppsFolder\<PackageFamilyName>!<AppId>`, where the package family name comes from the AppX repository in the registry (`HKCU\Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\Repository\Packages\<PackageFullName>`, value `PackageRootFolder`). A full name is `<Name>_<Version>_<Arch>__<PublisherId>`; the family name is `<Name>_<PublisherId>`.

**Files:**
- Create: `crates/gu-pcgames/src/xbox.rs`
- Modify: `crates/gu-pcgames/src/lib.rs`, `platform.rs`

- [x] **Step 1: Write the failing test** in `xbox.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xbox_games_are_matched_to_their_package() {
        let tmp = tempfile::tempdir().unwrap();
        let content = tmp.path().join("XboxGames/Forza Horizon 5/Content");
        std::fs::create_dir_all(&content).unwrap();
        std::fs::write(
            content.join("MicrosoftGame.config"),
            r#"<Game configVersion="1"><Identity Name="Microsoft.624F8B84B80" Publisher="CN=x" Version="1.0.0.0"/>
               <ExecutableList><Executable Name="ForzaHorizon5.exe" Id="Game"/></ExecutableList>
               <ShellVisuals DefaultDisplayName="Forza Horizon 5"/></Game>"#,
        )
        .unwrap();
        let packages = vec![(
            "Microsoft.624F8B84B80_3.0.0.0_x64__8wekyb3d8bbwe".to_string(),
            content.clone(),
        )];
        let games = xbox_games(&[tmp.path().join("XboxGames")], &packages);
        assert_eq!(games.len(), 1);
        assert_eq!(games[0].name, "Forza Horizon 5");
        assert_eq!(games[0].key(), "xbox:Microsoft.624F8B84B80_8wekyb3d8bbwe");
        assert_eq!(
            games[0].launch_uri,
            r"shell:AppsFolder\Microsoft.624F8B84B80_8wekyb3d8bbwe!Game"
        );
    }

    #[test]
    fn family_name_of_a_full_name() {
        assert_eq!(family_name("A.B_1.2.3.4_x64__pub").as_deref(), Some("A.B_pub"));
        assert_eq!(family_name("nonsense"), None);
    }
}
```

- [x] **Step 2: Run it to verify it fails**

Run: `cargo test -p gu-pcgames xbox`
Expected: FAIL (module missing).

- [x] **Step 3: Implement** `xbox.rs`:

```rust
//! Xbox app (PC Game Pass, Microsoft Store): `XboxGames\<Game>\Content\MicrosoftGame.config`.

use crate::{PcGame, Store};
use quick_xml::events::Event;
use std::path::{Path, PathBuf};

pub(crate) fn family_name(full: &str) -> Option<String> {
    let (left, publisher) = full.split_once("__")?;
    let name = left.split('_').next()?;
    (!name.is_empty() && !publisher.is_empty()).then(|| format!("{name}_{publisher}"))
}

struct Config {
    display_name: String,
    app_id: String,
}

fn read_config(file: &Path) -> Option<Config> {
    let xml = std::fs::read_to_string(file).ok()?;
    let mut reader = quick_xml::Reader::from_str(&xml);
    let (mut display_name, mut app_id) = (None, None);
    loop {
        match reader.read_event().ok()? {
            Event::Empty(e) | Event::Start(e) => {
                let attr = |key: &[u8]| {
                    e.attributes().flatten().find(|a| a.key.as_ref() == key).and_then(|a| {
                        a.unescape_value().ok().map(|v| v.into_owned())
                    })
                };
                match e.name().as_ref() {
                    b"ShellVisuals" => display_name = display_name.or(attr(b"DefaultDisplayName")),
                    b"Executable" => app_id = app_id.or(attr(b"Id")),
                    _ => {}
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    Some(Config { display_name: display_name?, app_id: app_id? })
}

fn same_dir(a: &Path, b: &Path) -> bool {
    let n = |p: &Path| p.to_string_lossy().replace('/', "\\").trim_end_matches('\\').to_lowercase();
    n(a) == n(b)
}

/// `roots`: the `XboxGames` folders; `packages`: (package full name, root folder) pairs.
pub fn xbox_games(roots: &[PathBuf], packages: &[(String, PathBuf)]) -> Vec<PcGame> {
    let mut out = Vec::new();
    for root in roots {
        let Ok(rd) = std::fs::read_dir(root) else { continue };
        for entry in rd.flatten() {
            let content = entry.path().join("Content");
            let Some(cfg) = read_config(&content.join("MicrosoftGame.config")) else { continue };
            let Some(family) = packages
                .iter()
                .find(|(_, dir)| same_dir(dir, &content))
                .and_then(|(full, _)| family_name(full))
            else {
                continue;
            };
            out.push(PcGame {
                store: Store::Xbox,
                launch_uri: format!(r"shell:AppsFolder\{family}!{}", cfg.app_id),
                install_uri: None,
                installed: true,
                install_dir: Some(content),
                playtime_s: None,
                last_played: None,
                images: Vec::new(),
                name: cfg.display_name,
                id: family,
            });
        }
    }
    out
}
```

`same_dir` duplicates the helper of `steam.rs`: move both into `lib.rs` as `pub(crate) fn same_dir` and use it from the two files.

`platform.rs`:

```rust
/// `<drive>:\XboxGames` on every fixed drive that has one.
pub fn xbox_roots() -> Vec<PathBuf> {
    ('C'..='Z')
        .map(|d| PathBuf::from(format!(r"{d}:\XboxGames")))
        .filter(|p| p.is_dir())
        .collect()
}

#[cfg(windows)]
pub fn appx_packages() -> Vec<(String, PathBuf)> {
    use winreg::{enums::HKEY_CURRENT_USER, RegKey};
    let Ok(key) = RegKey::predef(HKEY_CURRENT_USER).open_subkey(
        r"Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\Repository\Packages",
    ) else {
        return Vec::new();
    };
    key.enum_keys()
        .flatten()
        .filter_map(|full| {
            let root: String = key.open_subkey(&full).ok()?.get_value("PackageRootFolder").ok()?;
            Some((full, PathBuf::from(root)))
        })
        .collect()
}

#[cfg(not(windows))]
pub fn appx_packages() -> Vec<(String, PathBuf)> {
    Vec::new()
}
```

The Xbox app lets the user change the folder name (`.GamingRoot` file at the drive root); `XboxGames` is the default. Note it in the manual test (Task 13) and leave other names for later.

- [x] **Step 4: Run the tests**

Run: `cargo test -p gu-pcgames`
Expected: PASS.

- [x] **Step 5: Commit**

```bash
git add crates/gu-pcgames
git commit -m "feat(pcgames): Xbox app installs"
```

---

### Task 7: One entry point for every store

**Files:**
- Modify: `crates/gu-pcgames/src/lib.rs`

- [x] **Step 1: Write the failing test** in `lib.rs` `mod tests`:

```rust
    #[test]
    fn nothing_is_read_when_every_source_is_off() {
        let none = PcSources::default();
        assert!(detect_all(none, &[]).is_empty());
    }

    #[test]
    fn owned_lists_are_merged_and_sorted() {
        let owned = vec![game(Store::Steam, "2", false), game(Store::Steam, "1", false)];
        let all = detect_all(PcSources::default(), &owned);
        let ids: Vec<_> = all.iter().map(|g| g.id.as_str()).collect();
        assert_eq!(ids, vec!["1", "2"]);
    }
```

- [x] **Step 2: Run them to verify they fail**

Run: `cargo test -p gu-pcgames`
Expected: FAIL (`PcSources::default`, `detect_all` arity).

- [x] **Step 3: Implement.** Replace `PcSources` and `detect_all`:

```rust
/// Which stores to read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PcSources {
    pub steam: bool,
    pub epic: bool,
    pub ubisoft: bool,
    pub gog: bool,
    pub ea: bool,
    pub battlenet: bool,
    pub xbox: bool,
}

/// Installed games of the enabled stores, plus the owned lists the caller already has
/// (Steam Web API cache: the network stays in `gu-app`). Offline owned lists (Epic through
/// Legendary, GOG Galaxy) are read here.
pub fn detect_all(sources: PcSources, owned: &[PcGame]) -> Vec<PcGame> {
    let mut installed = Vec::new();
    let mut local_owned = Vec::new();
    if sources.steam {
        if let Some(dir) = platform::steam_dir() {
            installed.extend(steam::steam_games(&dir));
        }
    }
    if sources.epic {
        installed.extend(epic::epic_games(&platform::epic_manifests_dir()));
        local_owned.extend(epic::epic_owned(&platform::legendary_metadata_dirs()));
    }
    if sources.ubisoft {
        installed.extend(ubisoft::ubisoft_games(&platform::ubisoft_installs()));
    }
    if sources.gog {
        installed.extend(gog::gog_installed(&platform::gog_installs()));
        local_owned.extend(gog::gog_owned(&platform::galaxy_db()));
    }
    if sources.ea || sources.battlenet {
        let entries = platform::uninstall_entries();
        if sources.ea {
            installed.extend(ea::ea_games(&entries));
        }
        if sources.battlenet {
            installed.extend(battlenet::battlenet_games(&entries));
        }
    }
    if sources.xbox {
        installed.extend(xbox::xbox_games(&platform::xbox_roots(), &platform::appx_packages()));
    }
    local_owned.extend(owned.iter().cloned());
    merge_owned(installed, local_owned)
}
```

- [x] **Step 4: Run the tests**

Run: `cargo test -p gu-pcgames`
Expected: PASS. `cargo build -p gu-app` fails on the `detect_all` call: fixed in Task 9.

- [x] **Step 5: Commit**

```bash
git add crates/gu-pcgames/src/lib.rs
git commit -m "feat(pcgames): detect_all reads every store and merges owned lists"
```

---

### Task 8: Installed state in the library

**Files:**
- Create: `crates/gu-library/migrations/0008_owned.sql`
- Modify: `crates/gu-library/src/lib.rs` (migration list: add 0008 the way 0007 is registered)
- Modify: `crates/gu-library/src/import.rs`
- Modify: `crates/gu-library/src/query.rs`

- [x] **Step 1: Write the migration**

```sql
-- Owned but not installed PC games (standalone S4).
ALTER TABLE games ADD COLUMN installed INTEGER NOT NULL DEFAULT 1;
ALTER TABLE games ADD COLUMN install_uri TEXT;
CREATE INDEX games_installed ON games(installed);
```

- [x] **Step 2: Write the failing tests** in `query.rs` `mod tests` (reuse the module's existing helpers to open a library and import a batch; read the first test of the module to copy its setup):

```rust
    #[test]
    fn uninstalled_games_are_listed_and_filterable() {
        let mut lib = Library::open_in_memory().unwrap();
        let mut a = ImportGame::new("steam:1", "Installed", "steam");
        a.launch_uri = Some("steam://rungameid/1".into());
        let mut b = ImportGame::new("steam:2", "Owned", "steam");
        b.installed = false;
        b.install_uri = Some("steam://install/2".into());
        lib.apply_import(&batch_of("pcgames", vec![a, b]), 1).unwrap();
        let all = lib.games(&GameQuery::default(), Restriction::default()).unwrap();
        assert_eq!(all.len(), 2);
        let owned = all.iter().find(|g| g.name == "Owned").unwrap();
        assert!(!owned.installed);
        let only = lib
            .games(&GameQuery { installed_only: true, ..GameQuery::default() }, Restriction::default())
            .unwrap();
        assert_eq!(only.len(), 1);
        assert!(only[0].installed);
    }

    #[test]
    fn installing_a_game_updates_the_entry() {
        let mut lib = Library::open_in_memory().unwrap();
        let mut b = ImportGame::new("steam:2", "Owned", "steam");
        b.installed = false;
        lib.apply_import(&batch_of("pcgames", vec![b.clone()]), 1).unwrap();
        b.installed = true;
        lib.apply_import(&batch_of("pcgames", vec![b]), 2).unwrap();
        let all = lib.games(&GameQuery::default(), Restriction::default()).unwrap();
        assert!(all[0].installed);
    }
```

`Library::open_in_memory`, `batch_of` and `lib.games(…)` stand for the module's existing helpers and listing call: use their real names (search `fn ` in the test module and in `query.rs`), do not add new ones if equivalents exist.

- [x] **Step 3: Run them to verify they fail**

Run: `cargo test -p gu-library`
Expected: FAIL (`installed` field unknown).

- [x] **Step 4: Implement.**
  - `ImportGame`: add `pub installed: bool` (doc: "False for an owned PC game that is not installed") and `pub install_uri: Option<String>`; `ImportGame::new` sets `installed: true, install_uri: None`.
  - `INSERT_SQL`: add `installed, install_uri` to the column list and `?22, ?23` to the values; `insert_game` passes `g.installed, g.install_uri` as the 22nd and 23rd parameters.
  - `update_sql`: add `installed = ?21, install_uri = ?22` after `install_dir = ?20`; `update_game` appends `g.installed, g.install_uri` to its `params!` list (read the function: the order of the list is the order of the numbers).
  - `GameSummary`: add `pub installed: bool`; add `g.installed` to the summary's SELECT column list and read it in the row mapper at the matching index.
  - `GameQuery`: add `pub installed_only: bool` (default false); in the WHERE builder, next to `never_played`, `if self.installed_only { s.push_str(" AND g.installed = 1") }`.
  - `GameFilter`: add `pub installed_only: bool`; in `apply`, `q.installed_only |= self.installed_only;`.
  - `GameDetail`: add `pub install_uri: Option<String>` and select it.

- [x] **Step 5: Run the tests and regenerate the bindings**

Run: `cargo test -p gu-library`
Expected: PASS, and `ui/src/lib/bindings/GameSummary.ts`, `GameQuery.ts`, `GameFilter.ts`, `GameDetail.ts` updated.

- [x] **Step 6: Commit**

```bash
git add crates/gu-library ui/src/lib/bindings
git commit -m "feat(library): installed state and install URI of PC games"
```

---

### Task 9: Settings, Steam key and the owned-games cache

**Files:**
- Modify: `crates/gu-app/src/settings.rs`
- Modify: `crates/gu-app/src/credentials.rs`
- Create: `crates/gu-app/src/stores.rs`
- Modify: `crates/gu-app/src/lib.rs` (`pub mod stores;`)
- Modify: `crates/gu-app/src/pipeline.rs`

- [x] **Step 1: Write the failing tests.** In `credentials.rs` `mod tests`:

```rust
    #[test]
    fn steam_web_api_key() {
        let s = MemSecrets::default();
        assert!(steam_key(&s).is_none());
        set_steam_key(&s, " ABCDEF0123456789ABCDEF0123456789 ").unwrap();
        assert_eq!(steam_key(&s).as_deref(), Some("ABCDEF0123456789ABCDEF0123456789"));
        set_steam_key(&s, "").unwrap();
        assert!(steam_key(&s).is_none());
    }
```

In `stores.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::credentials::MemSecrets;
    use gu_http::{FakeHttp, Response};

    const ANSWER: &str = r#"{"response":{"game_count":1,"games":[{"appid":10,"name":"Counter-Strike","playtime_forever":60}]}}"#;

    #[test]
    fn refresh_writes_the_cache_and_the_import_reads_it() {
        let tmp = tempfile::tempdir().unwrap();
        let secrets = MemSecrets::default();
        crate::credentials::set_steam_key(&secrets, "KEY").unwrap();
        let http = FakeHttp::with(vec![Response { status: 200, body: ANSWER.into() }]);
        let n = refresh_steam(tmp.path(), &secrets, &http, "76561190000000001", 1000).unwrap();
        assert_eq!(n, 1);
        let games = owned_cached(tmp.path(), tmp.path());
        assert_eq!(games.len(), 1);
        assert_eq!(games[0].key(), "steam:10");
        assert_eq!(games[0].playtime_s, Some(3600));
    }

    #[test]
    fn a_recent_cache_is_not_refreshed() {
        let tmp = tempfile::tempdir().unwrap();
        let secrets = MemSecrets::default();
        crate::credentials::set_steam_key(&secrets, "KEY").unwrap();
        let http = FakeHttp::with(vec![Response { status: 200, body: ANSWER.into() }]);
        refresh_steam(tmp.path(), &secrets, &http, "1", 1000).unwrap();
        assert!(!needs_refresh(tmp.path(), 1000 + 3600));
        assert!(needs_refresh(tmp.path(), 1000 + 7 * 3600));
    }

    #[test]
    fn an_error_keeps_the_last_good_list() {
        let tmp = tempfile::tempdir().unwrap();
        let secrets = MemSecrets::default();
        crate::credentials::set_steam_key(&secrets, "KEY").unwrap();
        let ok = FakeHttp::with(vec![Response { status: 200, body: ANSWER.into() }]);
        refresh_steam(tmp.path(), &secrets, &ok, "1", 1000).unwrap();
        let bad = FakeHttp::with(vec![Response { status: 403, body: b"Forbidden".to_vec() }]);
        assert!(refresh_steam(tmp.path(), &secrets, &bad, "1", 99_999).is_err());
        assert_eq!(owned_cached(tmp.path(), tmp.path()).len(), 1);
    }

    #[test]
    fn no_key_no_call() {
        let tmp = tempfile::tempdir().unwrap();
        let http = FakeHttp::with(vec![]);
        assert!(refresh_steam(tmp.path(), &MemSecrets::default(), &http, "1", 0).is_err());
        assert!(owned_cached(tmp.path(), tmp.path()).is_empty());
    }
}
```

Check the name and constructor of the fake HTTP client in `crates/gu-http/src/lib.rs` (`FakeHttp`, mentioned in its header comment) and adapt `FakeHttp::with(…)` to its real API.

- [x] **Step 2: Run them to verify they fail**

Run: `cargo test -p gu-app stores credentials`
Expected: FAIL.

- [x] **Step 3: Implement.** `credentials.rs`:

```rust
/// Steam Web API key (https://steamcommunity.com/dev/apikey). Not a password: it only reads
/// public data, but it is personal, so it lives here and never in the settings or the log.
pub const STEAM_KEY_ENTRY: &str = "steam-webapi";

pub fn steam_key(s: &dyn Secrets) -> Option<String> {
    s.get(STEAM_KEY_ENTRY).filter(|k| !k.is_empty())
}

/// An empty key forgets it.
pub fn set_steam_key(s: &dyn Secrets, key: &str) -> anyhow::Result<()> {
    let key = key.trim();
    if key.is_empty() {
        s.delete(STEAM_KEY_ENTRY)
    } else {
        s.set(STEAM_KEY_ENTRY, key)
    }
}
```

`settings.rs`, `PcGamesSettings`: add fields and defaults (camelCase in JSON like the others):

```rust
    pub gog: bool,
    pub ea: bool,
    pub battlenet: bool,
    pub xbox: bool,
    /// List owned games that are not installed (Steam account, GOG Galaxy, Heroic).
    pub show_owned: bool,
    /// SteamID64 to use instead of the one read from the Steam client.
    pub steam_id: Option<String>,
```

Defaults: the four stores `true`, `show_owned: true`, `steam_id: None`. Add a `pc_sources()` method on `PcGamesSettings` that builds `gu_pcgames::PcSources` from the seven booleans, and use it in `run_import`.

`stores.rs`:

```rust
//! Owned games that need the network (Steam Web API), cached on disk so the import stays
//! offline. The other owned lists (GOG Galaxy, Heroic / Legendary) are local files read by
//! `gu-pcgames`.

use crate::credentials::{self, Secrets};
use gu_http::Http;
use gu_pcgames::PcGame;
use std::path::{Path, PathBuf};

/// Steam is asked again after this long (seconds).
pub const STEAM_TTL_S: i64 = 6 * 3600;

fn cache_file(cache_dir: &Path) -> PathBuf {
    cache_dir.join("stores").join("steam-owned.json")
}

fn stamp_file(cache_dir: &Path) -> PathBuf {
    cache_dir.join("stores").join("steam-owned.at")
}

pub fn needs_refresh(cache_dir: &Path, now: i64) -> bool {
    std::fs::read_to_string(stamp_file(cache_dir))
        .ok()
        .and_then(|s| s.trim().parse::<i64>().ok())
        .is_none_or(|at| now - at >= STEAM_TTL_S)
}

/// Asks Steam for the owned games and caches the answer. Returns the number of games.
/// The URL carries the key: never log it (`gu-http` does not).
pub fn refresh_steam(
    cache_dir: &Path,
    secrets: &dyn Secrets,
    http: &dyn Http,
    steam_id: &str,
    now: i64,
) -> anyhow::Result<usize> {
    let key = credentials::steam_key(secrets).ok_or_else(|| anyhow::anyhow!("no Steam Web API key"))?;
    let url = format!(
        "https://api.steampowered.com/IPlayerService/GetOwnedGames/v1/?key={key}&steamid={steam_id}\
         &include_appinfo=1&include_played_free_games=1&format=json"
    );
    let r = http.get(&url).map_err(|e| anyhow::anyhow!(e))?;
    if r.status != 200 {
        anyhow::bail!("Steam answered {}", r.status);
    }
    let body = String::from_utf8_lossy(&r.body).into_owned();
    let games = gu_pcgames::steam::owned_from_api(&body, Path::new("")).map_err(|e| anyhow::anyhow!(e))?;
    std::fs::create_dir_all(cache_dir.join("stores"))?;
    std::fs::write(cache_file(cache_dir), &body)?;
    std::fs::write(stamp_file(cache_dir), now.to_string())?;
    Ok(games.len())
}

/// The cached Steam list, with images from the local Steam client when there is one.
pub fn owned_cached(cache_dir: &Path, steam_dir: &Path) -> Vec<PcGame> {
    std::fs::read_to_string(cache_file(cache_dir))
        .ok()
        .and_then(|s| gu_pcgames::steam::owned_from_api(&s, steam_dir).ok())
        .unwrap_or_default()
}

/// The SteamID64 to ask for: the setting, else the account signed in to the Steam client.
pub fn steam_id(setting: Option<&str>) -> Option<String> {
    setting
        .map(str::to_string)
        .filter(|s| !s.trim().is_empty())
        .or_else(|| gu_pcgames::platform::steam_dir().and_then(|d| gu_pcgames::steam::logged_in_user(&d)))
}

/// "Disconnect": forgets the key and the cached list.
pub fn disconnect_steam(cache_dir: &Path, secrets: &dyn Secrets) -> anyhow::Result<()> {
    credentials::set_steam_key(secrets, "")?;
    let _ = std::fs::remove_file(cache_file(cache_dir));
    let _ = std::fs::remove_file(stamp_file(cache_dir));
    Ok(())
}
```

`AppPaths` has `cache_dir` as a field (see `scraper_cache_dir`); add `pub fn stores_cache_dir(&self) -> PathBuf { self.cache_dir.clone() }` only if the field is private, and use it from the callers.

`pipeline.rs`, `run_import`:

```rust
    let pc_settings = &settings.pc_games;
    let owned = if pc_settings.show_owned && pc_settings.steam {
        let steam_dir = gu_pcgames::platform::steam_dir().unwrap_or_default();
        crate::stores::owned_cached(&paths.stores_cache_dir(), &steam_dir)
    } else {
        Vec::new()
    };
    let pc: Vec<PcGame> = gu_pcgames::detect_all(pc_settings.pc_sources(), &owned)
        .into_iter()
        .filter(|g| pc_settings.show_owned || g.installed)
        .filter(|g| !pc_settings.exclude.contains(&g.key()))
        .collect();
```

`pc_system`: map the new fields and seed the play data of new entries:

```rust
                g.installed = p.installed;
                g.install_uri = p.install_uri.clone();
                if p.playtime_s.is_some() || p.last_played.is_some() {
                    g.seed_user = Some(SeedUser {
                        playtime_s: p.playtime_s.unwrap_or(0),
                        last_played: p.last_played,
                        ..SeedUser::default()
                    });
                }
```

Check `SeedUser`'s field types (`playtime_s` may be `u64` or `i64`, `last_played` an `Option<i64>` or a date) and derive `Default` on it if it does not have it. `seed_user` is applied with `INSERT OR IGNORE`, so a game already in the library keeps GameUnite's own play data: that is the intended "complement" of the spec.

Also extend `pipeline.rs`'s existing test that builds a PC system: an owned, uninstalled `PcGame` must give an `ImportGame` with `installed == false` and its `install_uri`.

- [x] **Step 4: Run the tests**

Run: `cargo test -p gu-app`
Expected: PASS.

- [x] **Step 5: Commit**

```bash
git add crates/gu-app crates/gu-core
git commit -m "feat(app): Steam owned games cache, new store settings, owned games in the import"
```

---

### Task 10: Launch guard, install command, CLI

**Files:**
- Modify: `crates/gu-app/src/resolve.rs`
- Modify: `crates/gu-app/src/cli.rs`
- Modify: `src-tauri/src/commands.rs`, `src-tauri/src/state.rs`, `src-tauri/src/lib.rs` (command registration, where the other commands are listed)

- [x] **Step 1: Write the failing test** in `resolve.rs` `mod tests` (copy the setup of the existing PC-game test of the module):

```rust
    #[test]
    fn an_uninstalled_store_game_is_not_launched() {
        // Library with one PC game imported with installed = false (same setup as the
        // module's PC-game test, plus `g.installed = false`).
        let err = prepare(&src, &lib, id, None, &env).unwrap_err();
        assert!(err.to_string().contains("not installed"));
    }
```

`LaunchPrefs` needs the installed flag: add `pub installed: bool` and select `g.installed` in `Library::launch_prefs` (gu-library), with a test there if the module tests `launch_prefs`.

- [x] **Step 2: Run it to verify it fails**

Run: `cargo test -p gu-app resolve`
Expected: FAIL (the game is "launched").

- [x] **Step 3: Implement.** In `prepare`, inside `if p.system_id == PC_SYSTEM {`, first line:

```rust
        if !p.installed {
            bail!("{} is not installed: install it from its store first", p.name);
        }
```

In `crates/gu-app/src/lib.rs` or a new function of `stores.rs`:

```rust
/// Opens the store client on an owned game so the user can install it.
pub fn open_install(lib: &gu_library::Library, id: gu_core::GameId) -> anyhow::Result<()> {
    let p = lib
        .launch_prefs(id)?
        .ok_or_else(|| anyhow::anyhow!("game {id} is not in the library"))?;
    let uri = p
        .install_uri
        .clone()
        .ok_or_else(|| anyhow::anyhow!("{} cannot be installed from GameUnite", p.name))?;
    gu_launcher::spawn::open_uri(&uri)?;
    Ok(())
}
```

(`LaunchPrefs` gets `install_uri` too, selected with `installed`.)

Tauri commands in `src-tauri/src/commands.rs`, following the `cheevos_login` pattern:

```rust
#[derive(serde::Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct StoresStatus {
    pub steam_connected: bool,
    pub steam_id: Option<String>,
    /// Unix seconds of the last successful Steam refresh.
    #[ts(type = "number | null")]
    pub steam_refreshed_at: Option<i64>,
    pub steam_owned: usize,
    pub gog_galaxy: bool,
    pub legendary: bool,
}

#[tauri::command(async)]
pub fn stores_status(app: AppHandle) -> CmdResult<StoresStatus> { … }

/// Saves the key, asks Steam once (so a wrong key or a private profile is reported now),
/// then starts an import.
#[tauri::command(async)]
pub fn steam_connect(app: AppHandle, key: String) -> CmdResult<usize> { … }

#[tauri::command(async)]
pub fn steam_disconnect(app: AppHandle) -> CmdResult<()> { … }

#[tauri::command(async)]
pub fn install_store_game(app: AppHandle, id: i64) -> CmdResult<()> { … }
```

Put the bodies in `AppState` methods (`state.rs`), like the other commands: `steam_connect` saves the key with `set_steam_key`, calls `stores::refresh_steam` with the state's `http` and `secrets`, deletes the key again if the call fails (so a wrong key is never kept), and calls `start_import` on success. `stores_status` reads `stamp_file` through a small public helper `stores::refreshed_at(cache_dir) -> Option<i64>`, `gog_galaxy` = `platform::galaxy_db().is_file()`, `legendary` = any of `legendary_metadata_dirs()` exists.

In `AppState::import_now`, before `run_import`: if Steam is connected and `stores::needs_refresh(...)`, call `refresh_steam` and only log a failure (`tracing::warn!("Steam owned games: {e}")`, without the URL). The import then reads whatever the cache has.

CLI in `cli.rs` (same style as `--cheevos-login`): `--steam-connect <key>`, `--steam-disconnect`, `--stores-refresh` (refresh + import, prints the counts per store).

- [x] **Step 4: Run the tests and the app build**

Run: `cargo test --workspace && cargo build -p gameunite`
Expected: PASS (use the real package name of `src-tauri` if it differs).

- [x] **Step 5: Commit**

```bash
git add crates src-tauri ui/src/lib/bindings
git commit -m "feat(app): install command for owned games, Steam connect and disconnect, CLI"
```

---

### Task 11: Interface

**Files:**
- Modify: `ui/src/lib/api.ts`, `ui/src/lib/filters.ts`, `ui/src/lib/launch.ts`, `ui/src/lib/settings/sections.ts`
- Modify: `ui/src/lib/i18n/en.json`, `ui/src/lib/i18n/fr.json`
- Modify: `ui/src/components/Poster.svelte`, `ui/src/components/Wide.svelte`, `ui/src/views/Game.svelte`
- Test: `ui/src/lib/filters.test.ts`, `ui/src/lib/launch.test.ts`, `ui/src/lib/settings/sections.test.ts`

- [x] **Step 1: Write the failing tests.** `filters.test.ts`:

```ts
it("has an Installed chip", () => {
  const chip = PRESETS.find((p) => p.id === "installed");
  expect(chip?.filter).toEqual({ installedOnly: true });
  expect(presetOf(withPreset({ installedOnly: true }))).toBe("installed");
});
```

`launch.test.ts` (read the file first and reuse its way of building a game; the function name below is the module's main action chooser, adapt to its real name):

```ts
it("offers Install for a game that is not installed", () => {
  const game = { ...pcGame(), installed: false };
  expect(primaryAction(game).kind).toBe("install");
  expect(primaryAction({ ...game, installed: true }).kind).toBe("play");
});
```

`sections.test.ts`:

```ts
it("lists every store in the Stores section", () => {
  const ids = itemsOf("stores").map((i) => i.id);
  expect(ids).toEqual(
    expect.arrayContaining(["steam", "steamAccount", "epic", "gog", "ubisoft", "ea", "battlenet", "xbox", "showOwned"]),
  );
});
```

- [x] **Step 2: Run them to verify they fail**

Run: `npm --prefix ui run test`
Expected: FAIL.

- [x] **Step 3: Implement.**
  - `api.ts`: `storesStatus`, `steamConnect(key)`, `steamDisconnect()`, `installStoreGame(id)` with `invoke`.
  - `filters.ts`: `emptyFilter` gets `installedOnly: false`; `PRESETS` gets `{ id: "installed", label: "filter.installed", filter: { installedOnly: true } }` after `never`.
  - `launch.ts`: a game with `installed === false` has the primary action `install` (calls `api.installStoreGame(id)`, then notifies `t("store.install.opened", { store })`); no play session is started.
  - `Poster.svelte` and `Wide.svelte`: `class:uninstalled={!game.installed}` with `opacity: 0.55` and a small "Not installed" badge (`t("store.notInstalled")`), in the theme's tokens like the existing badges.
  - `Game.svelte`: the main button reads `t("store.install", { store })` for an uninstalled game; the store label comes from the key prefix (`steam:` → "Steam"…), with a small map in `launch.ts` mirroring `Store::label`.
  - `sections.ts`: a new section `stores` (icon: the one used by the PC toggles today) placed right after `library`, which loses its Steam/Epic/Ubisoft toggles, the duplicates toggle and the exclusion list (they move here). Items: one toggle per store (`pcGames.steam`, `.epic`, `.gog`, `.ubisoft`, `.ea`, `.battlenet`, `.xbox`); `steamAccount`: when not connected, "Connect Steam" asks the key with `ui.askText(t("store.steam.key"), "", …, { hint: t("store.steam.key_hint"), secret: true })` then calls `api.steamConnect` and notifies `t("store.steam.connected", { n })`; when connected, shows the SteamID and the last refresh, and "Disconnect" (confirm, then `api.steamDisconnect`); `showOwned` toggle (`pcGames.showOwned`); a read-only line per local owned source ("GOG Galaxy found", "Heroic found", or "not found" with the hint to install it); then the existing duplicates toggle and exclusion list.
  - `en.json`:

```json
  "filter.installed": "Installed",
  "set.section.stores": "Stores",
  "store.notInstalled": "Not installed",
  "store.install": "Install on {store}",
  "store.install.opened": "{store} is open on this game: install it there, GameUnite will see it.",
  "store.showOwned": "Show games I own but have not installed",
  "store.steam.account": "Steam account",
  "store.steam.connect": "Connect Steam",
  "store.steam.key": "Steam Web API key",
  "store.steam.key_hint": "Get it on steamcommunity.com/dev/apikey (any domain name works). Your profile's game details must be public.",
  "store.steam.connected": "Steam connected: {n} games owned",
  "store.steam.disconnect": "Disconnect Steam",
  "store.steam.disconnected": "Steam disconnected",
  "store.steam.refreshed": "Updated {when}",
  "store.local.gog": "GOG Galaxy",
  "store.local.legendary": "Heroic / Legendary (Epic library)",
  "store.local.found": "Found: owned games are listed",
  "store.local.missing": "Not found: only installed games are listed"
```

  - `fr.json`: the same keys in French ("Installés", "Magasins", "Non installé", "Installer sur {store}", "{store} est ouvert sur ce jeu : installe-le là-bas, GameUnite le verra.", "Afficher les jeux possédés non installés", "Compte Steam", "Connecter Steam", "Clé Web API Steam", "Elle s'obtient sur steamcommunity.com/dev/apikey (n'importe quel nom de domaine convient). Les détails des jeux de ton profil doivent être publics.", "Steam connecté : {n} jeux possédés", "Déconnecter Steam", "Steam déconnecté", "Mis à jour {when}", "GOG Galaxy", "Heroic / Legendary (bibliothèque Epic)", "Trouvé : les jeux possédés sont listés", "Absent : seuls les jeux installés sont listés"). Keep the tone of the existing French strings (check whether they use "tu" or "vous" and follow it).
  - Remove the old `set.*` keys that moved, if no other item uses them.

- [x] **Step 4: Run the UI checks**

Run: `npm --prefix ui run test && npm --prefix ui run check`
Expected: PASS, no type errors.

- [x] **Step 5: Commit**

```bash
git add ui
git commit -m "feat(ui): Stores settings, Install action and Installed filter for owned games"
```

---

### Task 12: End-to-end test

**Files:**
- Create: `e2e/tests/stores.spec.ts`
- Modify: `e2e/fixture.ts` (if the fixture builds the library: add one uninstalled PC game)

- [x] **Step 1:** Read `e2e/fixture.ts` and one existing spec (`e2e/tests/*.spec.ts`) to see how the app is started with a test library and how assertions are written (French UI: the fixture sets `language: "fr"`).
- [x] **Step 2: Write the test**: the uninstalled game's tile has the "Non installé" badge; its sheet shows "Installer sur Steam"; the "Installés" chip hides it; Settings › Magasins lists the seven toggles. Opening the store is not tested (it would start Steam): stub `install_store_game` the way the existing specs stub side effects, or assert only that the button is there.
- [x] **Step 3: Run it**

Run: `npm run e2e -- stores` (use the e2e script name of the root `package.json`)
Expected: PASS.

- [x] **Step 4: Commit**

```bash
git add e2e
git commit -m "test(e2e): owned games, Install action and Stores settings"
```

---

### Task 13: Manual test and docs

**Files:**
- Create: `docs/manual-tests/standalone-s4.md`
- Modify: `README.md`

- [x] **Step 1: Write the manual test**, in the format of the other files of `docs/manual-tests/`:
  1. Steam: connect with a real key; the owned count matches the Steam client's library (minus tools); an uninstalled game is greyed; "Install on Steam" opens Steam's install dialog for that game; after the install, the next import shows it installed with its play time kept.
  2. Wrong key → error message, key not kept. Private profile → message pointing to the privacy setting.
  3. Disconnect: owned-only games disappear after the next import (they become missing and are purged after `purgeMissingAfterDays`); installed games stay.
  4. Offline start: the import uses the cached list, no error.
  5. GOG with Galaxy: owned games listed; an installed GOG game launches without Galaxy running.
  6. Epic with Heroic logged in: owned games listed; "Install" opens the Epic launcher on the game.
  7. EA app, Battle.net, Xbox app: one installed game of each is listed and launches (note any store you could not test).
  8. Every store toggle off: nothing is read (check the log).
  9. The Xbox app's games folder renamed: not found (known limit).
- [x] **Step 2: README**: in the features list, the PC stores line becomes "Steam, Epic Games, GOG, Ubisoft Connect, EA app, Battle.net and Xbox app games, installed or owned (Steam account, GOG Galaxy, Heroic)".
- [x] **Step 3: Run the whole check**

Run: `cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace && npm --prefix ui run test && npm --prefix ui run check`
Expected: PASS.

- [x] **Step 4: Commit and open the PR**

```bash
git add docs README.md
git commit -m "docs: S4 manual test and supported stores"
git push -u origin stores-s4
```

PR to `main`: "feat: store accounts and owned games (standalone S4)", body with the scope table, what was tested by hand and which fixtures are real or unverified.

---

## Self-review against the spec (section 8)

| Spec | Where |
|---|---|
| Local detection stays the base | Task 7 (`detect_all` keeps today's readers) |
| Steam owned games, user's own key, SteamID | Tasks 2, 9 (SteamID from `loginusers.vdf`, setting to override; no OpenID needed) |
| `steam://install`, `steam://rungameid` | Tasks 1, 2 |
| Steam play time complements GameUnite's | Task 9 (`seed_user`, insert-only) |
| GOG: Galaxy local database, `goggalaxy://` or the executable | Task 4 |
| GOG OAuth | out of scope, spec asks to check first |
| Epic owned list, optional, clearly labelled | Task 3 through Heroic / Legendary's local cache only; direct sign-in out of scope |
| Ubisoft: may stay installed only | unchanged (scope table) |
| EA app, Battle.net, Xbox: local detection, URI schemes | Tasks 5, 6 |
| Sign-in in the browser, never a password form | only a Web API key is typed; no password anywhere |
| Tokens in the Credential Manager, Disconnect removes them | Tasks 9, 10 |
| Uninstalled game greyed with Install | Tasks 8, 10, 11 |
| Filters "Installed only" / "Everything I own" | Task 11 (chip) and the `showOwned` setting |
| No store required, setup step skippable | every toggle independent; the setup step itself is S3 |
