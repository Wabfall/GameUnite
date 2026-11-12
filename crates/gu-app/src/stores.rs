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
}
