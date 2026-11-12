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
    let text = std::fs::read_to_string(&src)
        .map_err(|e| anyhow::anyhow!("{}: {e}", src.display()))?;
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
        assert!(tools_need_refresh(tmp.path(), 1001), "a sign-in refreshes now");
    }
}
