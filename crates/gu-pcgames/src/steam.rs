//! Steam: `libraryfolders.vdf` and `appmanifest_<appid>.acf`.

use crate::vdf::{self, Vdf};
use crate::{PcGame, Store};
use gu_core::MediaKind;
use serde::Deserialize;
use std::path::{Path, PathBuf};

/// Runtimes, redistributables and tools that are not games.
const EXCLUDED_APPIDS: &[&str] = &[
    "228980", "1070560", "1391110", "1628350", "1493710", "2180100", "2348590", "250820", "1826330",
];
const EXCLUDED_PREFIXES: &[&str] = &["Proton", "Steam Linux Runtime", "Steamworks"];
const STATE_FULLY_INSTALLED: u32 = 4;

pub(crate) fn is_excluded(appid: &str, name: &str) -> bool {
    EXCLUDED_APPIDS.contains(&appid) || EXCLUDED_PREFIXES.iter().any(|p| name.starts_with(p))
}

/// SteamID64 of the account last signed in to the Steam client (`config/loginusers.vdf`).
pub fn logged_in_user(steam_dir: &Path) -> Option<String> {
    let text = std::fs::read_to_string(steam_dir.join("config/loginusers.vdf")).ok()?;
    let root = vdf::parse(&text).ok()?;
    let users = root.get("users")?.entries();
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

pub fn library_dirs(steam_dir: &Path) -> Vec<PathBuf> {
    let mut dirs = vec![steam_dir.to_path_buf()];
    let file = steam_dir.join("steamapps").join("libraryfolders.vdf");
    if let Some(root) = std::fs::read_to_string(file)
        .ok()
        .and_then(|s| vdf::parse(&s).ok())
    {
        if let Some(lf) = root.get("libraryfolders") {
            for (_, lib) in lf.entries() {
                if let Some(p) = lib.get("path").and_then(Vdf::str) {
                    let p = PathBuf::from(p);
                    if !dirs.iter().any(|d| same_dir(d, &p)) {
                        dirs.push(p);
                    }
                }
            }
        }
    }
    dirs
}

/// Images Steam keeps for its library view: `appcache/librarycache/<appid>/<file>`,
/// sometimes one folder deeper (`<appid>/<hash>/<file>`).
pub fn library_images(steam_dir: &Path, appid: &str) -> Vec<(MediaKind, PathBuf)> {
    const FILES: [(&str, MediaKind); 3] = [
        ("library_600x900.jpg", MediaKind::Cover),
        ("library_hero.jpg", MediaKind::Fanart),
        ("logo.png", MediaKind::Marquee),
    ];
    let dir = steam_dir.join("appcache/librarycache").join(appid);
    if !dir.is_dir() {
        return Vec::new();
    }
    let mut subdirs: Vec<PathBuf> = std::fs::read_dir(&dir)
        .map(|rd| {
            rd.flatten()
                .map(|e| e.path())
                .filter(|p| p.is_dir())
                .collect()
        })
        .unwrap_or_default();
    subdirs.sort();
    FILES
        .iter()
        .filter_map(|(file, kind)| {
            std::iter::once(dir.clone())
                .chain(subdirs.iter().cloned())
                .map(|d| d.join(file))
                .find(|p| p.is_file())
                .map(|p| (*kind, p))
        })
        .collect()
}

fn same_dir(a: &Path, b: &Path) -> bool {
    let norm = |p: &Path| {
        p.to_string_lossy()
            .replace('/', "\\")
            .trim_end_matches('\\')
            .to_lowercase()
    };
    norm(a) == norm(b)
}

pub fn steam_games(steam_dir: &Path) -> Vec<PcGame> {
    let mut out: Vec<PcGame> = Vec::new();
    for lib in library_dirs(steam_dir) {
        let apps = lib.join("steamapps");
        let Ok(rd) = std::fs::read_dir(&apps) else {
            continue;
        };
        for entry in rd.flatten() {
            let file = entry.file_name().to_string_lossy().into_owned();
            if !(file.starts_with("appmanifest_") && file.ends_with(".acf")) {
                continue;
            }
            let Some(game) = read_manifest(&entry.path(), &apps) else {
                continue;
            };
            if !out.iter().any(|g| g.id == game.id) {
                let mut game = game;
                game.images = library_images(steam_dir, &game.id);
                out.push(game);
            }
        }
    }
    out
}

fn read_manifest(path: &Path, apps: &Path) -> Option<PcGame> {
    let root = vdf::parse(&std::fs::read_to_string(path).ok()?).ok()?;
    let app = root.get("AppState")?;
    let appid = app.get("appid")?.str()?.to_string();
    let name = app.get("name")?.str()?.to_string();
    let flags: u32 = app
        .get("StateFlags")
        .and_then(Vdf::str)
        .and_then(|f| f.parse().ok())
        .unwrap_or(0);
    if flags & STATE_FULLY_INSTALLED == 0 || is_excluded(&appid, &name) {
        return None;
    }
    // Orphan manifests outlive deleted game folders.
    let install_dir = apps
        .join("common")
        .join(app.get("installdir").and_then(Vdf::str)?);
    if !install_dir.is_dir() {
        return None;
    }
    let install_uri = Some(format!("steam://install/{appid}"));
    Some(PcGame {
        store: Store::Steam,
        launch_uri: format!("steam://rungameid/{appid}"),
        install_uri,
        id: appid,
        name,
        install_dir: Some(install_dir),
        installed: true,
        playtime_s: None,
        last_played: None,
        images: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn manifest(dir: &Path, appid: &str, name: &str, flags: u32) {
        fs::write(
            dir.join(format!("appmanifest_{appid}.acf")),
            format!(
                "\"AppState\"\n{{\n\t\"appid\"\t\t\"{appid}\"\n\t\"name\"\t\t\"{name}\"\n\t\"StateFlags\"\t\t\"{flags}\"\n\t\"installdir\"\t\t\"{name}\"\n}}\n"
            ),
        )
        .unwrap();
    }

    #[test]
    fn finds_library_images_also_in_subfolders() {
        let tmp = tempfile::tempdir().unwrap();
        let cache = tmp.path().join("appcache/librarycache/42");
        fs::create_dir_all(cache.join("4b6cf07")).unwrap();
        fs::write(cache.join("library_600x900.jpg"), b"x").unwrap();
        fs::write(cache.join("4b6cf07/logo.png"), b"x").unwrap();
        fs::write(cache.join("header.jpg"), b"x").unwrap();
        let imgs = library_images(tmp.path(), "42");
        assert_eq!(
            imgs,
            vec![
                (MediaKind::Cover, cache.join("library_600x900.jpg")),
                (MediaKind::Marquee, cache.join("4b6cf07/logo.png")),
            ]
        );
        assert!(library_images(tmp.path(), "43").is_empty());
    }

    #[test]
    fn lists_installed_games_of_every_library() {
        let tmp = tempfile::tempdir().unwrap();
        let steam = tmp.path().join("Steam");
        let lib2 = tmp.path().join("SteamLibrary");
        fs::create_dir_all(steam.join("steamapps")).unwrap();
        fs::create_dir_all(lib2.join("steamapps")).unwrap();
        let lib2_vdf = lib2.to_string_lossy().replace('\\', "\\\\");
        fs::write(
            steam.join("steamapps/libraryfolders.vdf"),
            format!("\"libraryfolders\" {{ \"0\" {{ \"path\" \"{}\" }} \"1\" {{ \"path\" \"{lib2_vdf}\" }} }}",
                steam.to_string_lossy().replace('\\', "\\\\")),
        )
        .unwrap();
        for (lib, name) in [
            (&steam, "Hades"),
            (&lib2, "Borderlands 3"),
            (&lib2, "Not finished"),
            (&steam, "Steamworks Common Redistributables"),
            (&steam, "Proton Experimental"),
        ] {
            fs::create_dir_all(lib.join("steamapps/common").join(name)).unwrap();
        }
        manifest(&lib2.join("steamapps"), "555", "No folder", 4);
        manifest(&steam.join("steamapps"), "1145360", "Hades", 4);
        manifest(&lib2.join("steamapps"), "397540", "Borderlands 3", 1030);
        manifest(&lib2.join("steamapps"), "999", "Not finished", 1026 & !4);
        manifest(
            &steam.join("steamapps"),
            "228980",
            "Steamworks Common Redistributables",
            4,
        );
        manifest(
            &steam.join("steamapps"),
            "1493710",
            "Proton Experimental",
            4,
        );

        let mut games = steam_games(&steam);
        games.sort_by(|a, b| a.name.cmp(&b.name));
        let names: Vec<_> = games.iter().map(|g| g.name.as_str()).collect();
        assert_eq!(names, vec!["Borderlands 3", "Hades"]);
        assert_eq!(games[1].launch_uri, "steam://rungameid/1145360");
        assert_eq!(
            games[1].install_dir,
            Some(steam.join("steamapps/common/Hades"))
        );
        assert_eq!(games[1].key(), "steam:1145360");
    }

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
        assert_eq!(
            logged_in_user(tmp.path()).as_deref(),
            Some("76561190000000002")
        );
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
}
