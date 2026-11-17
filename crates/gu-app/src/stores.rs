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
    let key =
        credentials::steam_key(secrets).ok_or_else(|| anyhow::anyhow!("no Steam Web API key"))?;
    let url = format!(
        "https://api.steampowered.com/IPlayerService/GetOwnedGames/v1/?key={key}&steamid={steam_id}\
         &include_appinfo=1&include_played_free_games=1&format=json"
    );
    let r = http.get(&url).map_err(|e| anyhow::anyhow!(e))?;
    if r.status != 200 {
        anyhow::bail!("Steam answered {}", r.status);
    }
    let body = String::from_utf8_lossy(&r.body).into_owned();
    let games =
        gu_pcgames::steam::owned_from_api(&body, Path::new("")).map_err(|e| anyhow::anyhow!(e))?;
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

/// Unix seconds of the last successful Steam refresh.
pub fn refreshed_at(cache_dir: &Path) -> Option<i64> {
    std::fs::read_to_string(stamp_file(cache_dir))
        .ok()
        .and_then(|s| s.trim().parse().ok())
}

/// The SteamID64 to ask for: the setting, else the account signed in to the Steam client.
pub fn steam_id(setting: Option<&str>) -> Option<String> {
    setting
        .map(str::to_string)
        .filter(|s| !s.trim().is_empty())
        .or_else(|| {
            gu_pcgames::platform::steam_dir().and_then(|d| gu_pcgames::steam::logged_in_user(&d))
        })
}

/// A Steam account as a person types it: a SteamID64, a profile link, or the custom name of
/// `steamcommunity.com/id/<name>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SteamAccount {
    Id(String),
    Vanity(String),
}

/// `None` when the text cannot be a Steam account.
pub fn parse_steam_account(input: &str) -> Option<SteamAccount> {
    let s = input.trim().trim_end_matches('/');
    let is_id =
        |x: &str| x.len() == 17 && x.starts_with("7656") && x.bytes().all(|b| b.is_ascii_digit());
    let is_name = |x: &str| {
        (2..=32).contains(&x.len())
            && x.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    };
    if is_id(s) {
        return Some(SteamAccount::Id(s.to_string()));
    }
    if let Some((_, rest)) = s.split_once("steamcommunity.com/") {
        let mut parts = rest.split(['/', '?', '#']);
        return match (parts.next(), parts.next()) {
            (Some("profiles"), Some(id)) if is_id(id) => Some(SteamAccount::Id(id.to_string())),
            (Some("id"), Some(name)) if is_name(name) => {
                Some(SteamAccount::Vanity(name.to_string()))
            }
            _ => None,
        };
    }
    is_name(s).then(|| SteamAccount::Vanity(s.to_string()))
}

/// The SteamID64 of what was typed; a custom name is asked to Steam with the key.
pub fn resolve_steam_account(http: &dyn Http, key: &str, input: &str) -> anyhow::Result<String> {
    match parse_steam_account(input) {
        Some(SteamAccount::Id(id)) => Ok(id),
        Some(SteamAccount::Vanity(name)) => {
            let url = format!(
                "https://api.steampowered.com/ISteamUser/ResolveVanityURL/v1/?key={key}&vanityurl={name}"
            );
            let r = http.get(&url).map_err(|e| anyhow::anyhow!(e))?;
            if r.status != 200 {
                anyhow::bail!("Steam answered {}", r.status);
            }
            let v: serde_json::Value = serde_json::from_slice(&r.body)?;
            match (
                v["response"]["success"].as_i64(),
                v["response"]["steamid"].as_str(),
            ) {
                (Some(1), Some(id)) => Ok(id.to_string()),
                _ => anyhow::bail!("no Steam profile is called {name}"),
            }
        }
        None => {
            anyhow::bail!("not a Steam profile: give its link, its SteamID64 or its custom name")
        }
    }
}

/// "Disconnect": forgets the key and the cached list.
pub fn disconnect_steam(cache_dir: &Path, secrets: &dyn Secrets) -> anyhow::Result<()> {
    credentials::set_steam_key(secrets, "")?;
    let _ = std::fs::remove_file(cache_file(cache_dir));
    let _ = std::fs::remove_file(stamp_file(cache_dir));
    Ok(())
}

/// Cached answers of Legendary and gogdl for the import; the processes run here, never in
/// `gu-pcgames`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ToolLists {
    pub legendary_owned: Option<String>,
    pub legendary_installed: Option<String>,
    pub gog_installed: Option<String>,
}

impl ToolLists {
    pub fn outputs(&self) -> gu_pcgames::ToolOutputs<'_> {
        gu_pcgames::ToolOutputs {
            legendary_owned: self.legendary_owned.as_deref(),
            legendary_installed: self.legendary_installed.as_deref(),
            gog_installed: self.gog_installed.as_deref(),
        }
    }
}

fn tool_file(cache_dir: &Path, name: &str) -> PathBuf {
    cache_dir.join("stores").join(name)
}

pub fn legendary_owned_file(cache_dir: &Path) -> PathBuf {
    tool_file(cache_dir, "legendary-owned.json")
}

pub fn legendary_installed_file(cache_dir: &Path) -> PathBuf {
    tool_file(cache_dir, "legendary-installed.json")
}

pub fn gog_installed_file(cache_dir: &Path) -> PathBuf {
    tool_file(cache_dir, "gog-installed.json")
}

fn tools_stamp(cache_dir: &Path) -> PathBuf {
    tool_file(cache_dir, "tools.at")
}

/// Same lifetime as the Steam list.
pub fn tools_need_refresh(cache_dir: &Path, now: i64) -> bool {
    std::fs::read_to_string(tools_stamp(cache_dir))
        .ok()
        .and_then(|s| s.trim().parse::<i64>().ok())
        .is_none_or(|at| now - at >= STEAM_TTL_S)
}

pub fn stamp_tools(cache_dir: &Path, now: i64) -> std::io::Result<()> {
    std::fs::create_dir_all(cache_dir.join("stores"))?;
    std::fs::write(tools_stamp(cache_dir), now.to_string())
}

/// A fresh sign-in should show the library now, not six hours later.
pub fn forget_tools(cache_dir: &Path) {
    let _ = std::fs::remove_file(tools_stamp(cache_dir));
}

fn run_tool(exe: &Path, args: &[&str], config: &Path) -> anyhow::Result<String> {
    let mut c = std::process::Command::new(exe);
    c.args(args).env("LEGENDARY_CONFIG_PATH", config);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let out = c
        .output()
        .map_err(|e| anyhow::anyhow!("running {}: {e}", exe.display()))?;
    if !out.status.success() {
        let text = String::from_utf8_lossy(&out.stderr);
        let last = text.lines().rev().find(|l| !l.trim().is_empty());
        anyhow::bail!(
            "{} {}: {}",
            exe.display(),
            args.join(" "),
            last.unwrap_or("failed").trim()
        );
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Runs `legendary list --json` and `list-installed --json` and caches both. Returns the
/// number of owned games.
pub fn refresh_legendary(
    cache_dir: &Path,
    exe: &Path,
    config: &Path,
    now: i64,
) -> anyhow::Result<usize> {
    let owned = run_tool(exe, &["list", "--json"], config)?;
    let installed = run_tool(exe, &["list-installed", "--json"], config)?;
    let games: Vec<serde_json::Value> =
        serde_json::from_str(&owned).map_err(|e| anyhow::anyhow!("legendary list: {e}"))?;
    serde_json::from_str::<Vec<serde_json::Value>>(&installed)
        .map_err(|e| anyhow::anyhow!("legendary list-installed: {e}"))?;
    std::fs::create_dir_all(cache_dir.join("stores"))?;
    std::fs::write(legendary_owned_file(cache_dir), &owned)?;
    std::fs::write(legendary_installed_file(cache_dir), &installed)?;
    stamp_tools(cache_dir, now)?;
    Ok(games.len())
}

/// gogdl has no library command: Heroic's installed file (the tool's own record of installs)
/// is copied for the offline import. Returns the number of installed games.
pub fn cache_heroic_gog(cache_dir: &Path) -> anyhow::Result<usize> {
    let src = gu_pcgames::platform::heroic_gog_installed();
    let text =
        std::fs::read_to_string(&src).map_err(|e| anyhow::anyhow!("{}: {e}", src.display()))?;
    let v: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| anyhow::anyhow!("{}: {e}", src.display()))?;
    let n = v
        .get("installed")
        .and_then(|i| i.as_array())
        .map_or(0, Vec::len);
    std::fs::create_dir_all(cache_dir.join("stores"))?;
    std::fs::write(gog_installed_file(cache_dir), &text)?;
    Ok(n)
}

pub fn tool_lists(cache_dir: &Path) -> ToolLists {
    let read = |p: PathBuf| std::fs::read_to_string(p).ok();
    ToolLists {
        legendary_owned: read(legendary_owned_file(cache_dir)),
        legendary_installed: read(legendary_installed_file(cache_dir)),
        gog_installed: read(gog_installed_file(cache_dir)),
    }
}

/// How often the tools are asked for updates.
pub const UPDATES_TTL_S: i64 = 24 * 3600;

fn updates_file(cache_dir: &Path) -> PathBuf {
    tool_file(cache_dir, "updates.json")
}

fn updates_stamp(cache_dir: &Path) -> PathBuf {
    tool_file(cache_dir, "updates.at")
}

pub fn updates_need_refresh(cache_dir: &Path, now: i64) -> bool {
    std::fs::read_to_string(updates_stamp(cache_dir))
        .ok()
        .and_then(|s| s.trim().parse::<i64>().ok())
        .is_none_or(|at| now - at >= UPDATES_TTL_S)
}

/// Library keys (`epic:<app>`, `gog:<id>`) whose tool reports an update.
pub fn cached_updates(cache_dir: &Path) -> Vec<String> {
    std::fs::read_to_string(updates_file(cache_dir))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn write_updates(cache_dir: &Path, keys: &[String], now: i64) -> std::io::Result<()> {
    std::fs::create_dir_all(cache_dir.join("stores"))?;
    std::fs::write(updates_file(cache_dir), serde_json::to_string(keys)?)?;
    std::fs::write(updates_stamp(cache_dir), now.to_string())
}

/// One CSV line, fields unquoted (`"a, b"` is one field).
fn csv_line(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match (quoted, c) {
            (true, '"') => {
                if chars.peek() == Some(&'"') {
                    field.push('"');
                    chars.next();
                } else {
                    quoted = false;
                }
            }
            (false, '"') => quoted = true,
            (false, ',') => out.push(std::mem::take(&mut field)),
            (_, c) => field.push(c),
        }
    }
    out.push(field);
    out
}

/// `legendary list-installed --csv --check-updates`: the "Update available" column.
pub fn refresh_legendary_updates(
    cache_dir: &Path,
    exe: &Path,
    config: &Path,
    now: i64,
) -> anyhow::Result<usize> {
    let text = run_tool(exe, &["list-installed", "--csv", "--check-updates"], config)?;
    let mut lines = text.lines();
    let header = csv_line(lines.next().unwrap_or_default());
    let update_at = header
        .iter()
        .position(|h| h.trim() == "Update available")
        .ok_or_else(|| anyhow::anyhow!("legendary: no update column"))?;
    let keys: Vec<String> = lines
        .filter_map(|l| {
            let fields = csv_line(l);
            let app = fields.first()?.trim();
            let update = fields.get(update_at)?.trim().eq_ignore_ascii_case("true");
            (update && !app.is_empty()).then(|| format!("epic:{app}"))
        })
        .collect();
    write_updates(cache_dir, &keys, now)?;
    Ok(keys.len())
}

/// The GOG side: gogdl has no update check, so each installed build id is compared with the
/// one `gogdl info` reports.
pub fn refresh_gog_updates(
    cache_dir: &Path,
    exe: &Path,
    auth: &Path,
    now: i64,
) -> anyhow::Result<usize> {
    let text = std::fs::read_to_string(gog_installed_file(cache_dir)).unwrap_or_default();
    let v: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
    let mut keys = Vec::new();
    for r in v
        .get("installed")
        .and_then(|i| i.as_array())
        .cloned()
        .unwrap_or_default()
    {
        let id = r
            .get("app_name")
            .or_else(|| r.get("appName"))
            .and_then(|a| a.as_str())
            .unwrap_or_default()
            .to_string();
        let installed = r
            .get("buildId")
            .and_then(|b| b.as_str())
            .unwrap_or_default();
        if id.is_empty() || installed.is_empty() {
            continue;
        }
        if let Ok(info) = gu_app_info(exe, auth, &id) {
            if info.as_deref().is_some_and(|latest| latest != installed) {
                keys.push(format!("gog:{id}"));
            }
        }
    }
    write_updates(cache_dir, &keys, now)?;
    Ok(keys.len())
}

/// `buildId` of the latest build gogdl reports for a game.
fn gu_app_info(exe: &Path, auth: &Path, id: &str) -> anyhow::Result<Option<String>> {
    let auth_text = auth.to_string_lossy().into_owned();
    let out = std::process::Command::new(exe)
        .args([
            "--auth-config-path",
            &auth_text,
            "info",
            id,
            "--platform",
            "windows",
        ])
        .output()?;
    if !out.status.success() {
        anyhow::bail!("gogdl info {id} failed");
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let v: serde_json::Value = serde_json::from_str(text.trim()).unwrap_or_default();
    Ok(v.get("buildId").and_then(|b| b.as_str()).map(String::from))
}

pub fn forget_updates(cache_dir: &Path) {
    let _ = std::fs::remove_file(updates_stamp(cache_dir));
}

/// A game just updated: its "Update" pill goes without waiting for the next daily check.
pub fn mark_updated(cache_dir: &Path, key: &str) {
    let mut keys = cached_updates(cache_dir);
    let before = keys.len();
    keys.retain(|k| k != key);
    if keys.len() != before {
        let _ = std::fs::write(
            updates_file(cache_dir),
            serde_json::to_string(&keys).unwrap_or_default(),
        );
    }
}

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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::credentials::MemSecrets;
    use gu_http::FakeHttp;

    const ANSWER: &str = r#"{"response":{"game_count":1,"games":[{"appid":10,"name":"Counter-Strike","playtime_forever":60}]}}"#;

    #[test]
    fn a_steam_account_is_an_id_a_profile_link_or_a_custom_name() {
        let id = |x: &str| Some(SteamAccount::Id(x.to_string()));
        let name = |x: &str| Some(SteamAccount::Vanity(x.to_string()));
        assert_eq!(
            parse_steam_account(" 76561197960287930 "),
            id("76561197960287930")
        );
        assert_eq!(
            parse_steam_account("https://steamcommunity.com/profiles/76561197960287930/"),
            id("76561197960287930")
        );
        assert_eq!(
            parse_steam_account("steamcommunity.com/id/gabelogannewell?l=french"),
            name("gabelogannewell")
        );
        assert_eq!(
            parse_steam_account("gabelogannewell"),
            name("gabelogannewell")
        );
        assert_eq!(
            parse_steam_account("https://steamcommunity.com/groups/x"),
            None
        );
        assert_eq!(parse_steam_account("not a profile"), None);
        assert_eq!(parse_steam_account(""), None);
    }

    #[test]
    fn a_custom_name_is_asked_to_steam() {
        let http = FakeHttp::new();
        http.on(
            "vanityurl=gabe",
            200,
            r#"{"response":{"steamid":"76561197960287930","success":1}}"#,
        );
        http.on(
            "vanityurl=nobody",
            200,
            r#"{"response":{"success":42,"message":"No match"}}"#,
        );
        assert_eq!(
            resolve_steam_account(&http, "KEY", "gabe").unwrap(),
            "76561197960287930"
        );
        assert!(resolve_steam_account(&http, "KEY", "nobody").is_err());
        // An id needs no call.
        assert_eq!(
            resolve_steam_account(&http, "KEY", "76561197960287930").unwrap(),
            "76561197960287930"
        );
        assert!(resolve_steam_account(&http, "KEY", "not a profile").is_err());
    }

    #[test]
    fn refresh_writes_the_cache_and_the_import_reads_it() {
        let tmp = tempfile::tempdir().unwrap();
        let secrets = MemSecrets::default();
        crate::credentials::set_steam_key(&secrets, "KEY").unwrap();
        let http = FakeHttp::new();
        http.on("GetOwnedGames", 200, ANSWER);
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
        let http = FakeHttp::new();
        http.on("GetOwnedGames", 200, ANSWER);
        refresh_steam(tmp.path(), &secrets, &http, "1", 1000).unwrap();
        assert!(!needs_refresh(tmp.path(), 1000 + 3600));
        assert!(needs_refresh(tmp.path(), 1000 + 7 * 3600));
        assert_eq!(refreshed_at(tmp.path()), Some(1000));
    }

    #[test]
    fn an_error_keeps_the_last_good_list() {
        let tmp = tempfile::tempdir().unwrap();
        let secrets = MemSecrets::default();
        crate::credentials::set_steam_key(&secrets, "KEY").unwrap();
        let ok = FakeHttp::new();
        ok.on("GetOwnedGames", 200, ANSWER);
        refresh_steam(tmp.path(), &secrets, &ok, "1", 1000).unwrap();
        let bad = FakeHttp::new();
        bad.on("GetOwnedGames", 403, b"Forbidden".to_vec());
        assert!(refresh_steam(tmp.path(), &secrets, &bad, "1", 99_999).is_err());
        assert_eq!(owned_cached(tmp.path(), tmp.path()).len(), 1);
    }

    #[test]
    fn no_key_no_call() {
        let tmp = tempfile::tempdir().unwrap();
        let http = FakeHttp::new();
        assert!(refresh_steam(tmp.path(), &MemSecrets::default(), &http, "1", 0).is_err());
        assert!(owned_cached(tmp.path(), tmp.path()).is_empty());
        assert!(http.calls().is_empty());
    }

    #[test]
    fn disconnect_forgets_the_key_and_the_cache() {
        let tmp = tempfile::tempdir().unwrap();
        let secrets = MemSecrets::default();
        crate::credentials::set_steam_key(&secrets, "KEY").unwrap();
        let http = FakeHttp::new();
        http.on("GetOwnedGames", 200, ANSWER);
        refresh_steam(tmp.path(), &secrets, &http, "1", 1).unwrap();
        disconnect_steam(tmp.path(), &secrets).unwrap();
        assert!(crate::credentials::steam_key(&secrets).is_none());
        assert!(owned_cached(tmp.path(), tmp.path()).is_empty());
        assert!(refreshed_at(tmp.path()).is_none());
    }

    #[test]
    fn tool_lists_are_read_from_the_cache_and_expire() {
        let tmp = tempfile::tempdir().unwrap();
        assert!(tools_need_refresh(tmp.path(), 1000));
        std::fs::create_dir_all(tmp.path().join("stores")).unwrap();
        std::fs::write(legendary_owned_file(tmp.path()), r#"[{"app_name":"Min"}]"#).unwrap();
        std::fs::write(legendary_installed_file(tmp.path()), "[]").unwrap();
        std::fs::write(gog_installed_file(tmp.path()), r#"{"installed":[]}"#).unwrap();
        stamp_tools(tmp.path(), 1000).unwrap();
        let lists = tool_lists(tmp.path());
        assert_eq!(
            lists.outputs().legendary_owned,
            Some(r#"[{"app_name":"Min"}]"#)
        );
        assert_eq!(lists.outputs().legendary_installed, Some("[]"));
        assert_eq!(lists.outputs().gog_installed, Some(r#"{"installed":[]}"#));
        assert!(!tools_need_refresh(tmp.path(), 1000 + 3600));
        assert!(tools_need_refresh(tmp.path(), 1000 + 7 * 3600));
        forget_tools(tmp.path());
        assert!(
            tools_need_refresh(tmp.path(), 1001),
            "a sign-in refreshes now"
        );
    }

    #[test]
    fn csv_updates_are_parsed_with_quoted_titles() {
        assert_eq!(
            csv_line(r#"Min,"Hades, Deluxe",1.0,1.1,True,x"#),
            vec!["Min", "Hades, Deluxe", "1.0", "1.1", "True", "x"]
        );
        assert_eq!(csv_line(r#"A,"say ""hi""""#), vec!["A", "say \"hi\""]);
    }

    #[test]
    fn update_keys_are_read_from_the_cache() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(tmp.path().join("stores")).unwrap();
        assert!(cached_updates(tmp.path()).is_empty());
        std::fs::write(updates_file(tmp.path()), r#"["epic:Min","gog:9"]"#).unwrap();
        assert_eq!(
            cached_updates(tmp.path()),
            vec!["epic:Min".to_string(), "gog:9".to_string()]
        );
        assert!(updates_need_refresh(tmp.path(), 1000));
        std::fs::write(updates_stamp(tmp.path()), "1000").unwrap();
        assert!(!updates_need_refresh(tmp.path(), 1000 + 3600));
        assert!(updates_need_refresh(tmp.path(), 1000 + UPDATES_TTL_S));
        forget_updates(tmp.path());
        assert!(updates_need_refresh(tmp.path(), 1001));
    }
}
