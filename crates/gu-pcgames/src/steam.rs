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
            meta: None,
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
                    if !dirs.iter().any(|d| crate::same_dir(d, &p)) {
                        dirs.push(p);
                    }
                }
            }
        }
    }
    dirs
}

/// Images of a game on Steam's CDN (`library_600x900`, `library_hero`, `logo`).
pub const CDN: &str = "https://cdn.cloudflare.steamstatic.com/steam/apps/";
pub const IMAGE_FILES: [(&str, MediaKind); 3] = [
    ("library_600x900.jpg", MediaKind::Cover),
    ("library_hero.jpg", MediaKind::Fanart),
    ("logo.png", MediaKind::Marquee),
];

pub fn cdn_image_url(appid: &str, file: &str) -> String {
    format!("{CDN}{appid}/{file}")
}

/// Steam images already downloaded into GameUnite's cache.
pub fn cached_images(cache_root: &Path, appid: &str) -> Vec<(MediaKind, PathBuf)> {
    let dir = cache_root.join(appid);
    IMAGE_FILES
        .iter()
        .filter_map(|(file, kind)| {
            let p = dir.join(file);
            p.is_file().then_some((*kind, p))
        })
        .collect()
}

/// Local files first; a cached download only fills the missing kinds.
pub fn merge_images(
    local: impl IntoIterator<Item = (MediaKind, PathBuf)>,
    cached: impl IntoIterator<Item = (MediaKind, PathBuf)>,
) -> Vec<(MediaKind, PathBuf)> {
    let mut out: Vec<(MediaKind, PathBuf)> = Vec::new();
    for (kind, path) in local.into_iter().chain(cached) {
        if !out.iter().any(|(k, _)| *k == kind) {
            out.push((kind, path));
        }
    }
    out
}

/// What the Steam store says about a game (spec �5.5).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SteamDetails {
    pub name: String,
    pub description: Option<String>,
    /// `YYYY-MM-DD`
    pub release_date: Option<String>,
    pub developer: Option<String>,
    pub publisher: Option<String>,
    pub genre: Option<String>,
    /// 0.0 to 1.0 (Metacritic score / 100).
    pub rating: Option<f32>,
    /// Sold as a program, not a game (`SOFTWARE_GENRES` only).
    pub software: bool,
}

/// Ids of the store's software genres: Animation & Modeling, Audio Production, Design &
/// Illustration, Education, Photo Editing, Software Training, Utilities, Video Production, Web
/// Publishing, Game Development. The ids are the same in every language; the answer's own `type`
/// says `game` for a program too.
const SOFTWARE_GENRES: std::ops::RangeInclusive<u32> = 51..=60;

fn only_software(details: &serde_json::Value) -> bool {
    let Some(genres) = details.get("genres").and_then(|v| v.as_array()) else {
        return false;
    };
    !genres.is_empty()
        && genres.iter().all(|g| {
            g.get("id")
                .and_then(|v| v.as_str())
                .and_then(|id| id.parse().ok())
                .is_some_and(|id: u32| SOFTWARE_GENRES.contains(&id))
        })
}

impl SteamDetails {
    pub fn into_meta(self, fallback_name: &str) -> gu_core::GameMeta {
        gu_core::GameMeta {
            name: if self.name.is_empty() {
                fallback_name.to_string()
            } else {
                self.name
            },
            description: self.description,
            release_date: self.release_date,
            developer: self.developer,
            publisher: self.publisher,
            genre: self.genre,
            rating: self.rating,
            ..gu_core::GameMeta::default()
        }
    }
}

/// `appdetails` answer of one appid; `None` when the store did not answer for it.
pub fn parse_appdetails(body: &[u8], appid: &str) -> Option<SteamDetails> {
    let json: serde_json::Value = serde_json::from_slice(body).ok()?;
    let entry = json.get(appid)?;
    if !entry.get("success")?.as_bool()? {
        return None;
    }
    let d = entry.get("data")?;
    let text = |key: &str| d.get(key).and_then(|v| v.as_str()).map(plain);
    let join = |key: &str| {
        d.get(key)
            .and_then(|v| v.as_array())
            .map(|a| {
                a.iter()
                    .filter_map(|x| x.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .filter(|s| !s.is_empty())
    };
    Some(SteamDetails {
        name: d.get("name")?.as_str()?.to_string(),
        description: text("detailed_description")
            .or_else(|| text("about_the_game"))
            .or_else(|| text("short_description")),
        release_date: d
            .get("release_date")
            .and_then(|r| r.get("date"))
            .and_then(|v| v.as_str())
            .and_then(iso_date),
        developer: join("developers"),
        publisher: join("publishers"),
        genre: d
            .get("genres")
            .and_then(|v| v.as_array())
            .map(|a| {
                a.iter()
                    .filter_map(|g| g.get("description").and_then(|v| v.as_str()))
                    .take(3)
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .filter(|s| !s.is_empty()),
        rating: d
            .get("metacritic")
            .and_then(|m| m.get("score"))
            .and_then(|v| v.as_f64())
            .map(|s| (s / 100.0).clamp(0.0, 1.0) as f32),
        software: only_software(d),
    })
}

/// `17 Sep, 2020` or `Sep 17, 2020` ? `2020-09-17`; `2020` and odd forms are dropped.
fn iso_date(s: &str) -> Option<String> {
    const MONTHS: [&str; 12] = [
        "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
    ];
    let parts: Vec<&str> = s
        .split(|c: char| c == ',' || c.is_whitespace())
        .filter(|p| !p.is_empty())
        .collect();
    let month_number = |p: &str| {
        let p = p.to_lowercase();
        MONTHS.iter().position(|m| p.starts_with(m)).map(|i| i + 1)
    };
    let (day, month, year) = match parts.as_slice() {
        [day, month, year] if year.len() == 4 => (
            day.parse::<u32>().ok()?,
            month_number(month)?,
            year.parse::<u32>().ok()?,
        ),
        [month, day, year] if year.len() == 4 => (
            day.parse::<u32>().ok()?,
            month_number(month)?,
            year.parse::<u32>().ok()?,
        ),
        _ => return None,
    };
    (1..=31)
        .contains(&day)
        .then(|| format!("{year:04}-{month:02}-{day:02}"))
}

/// HTML of a store description, as text (the interface shows plain text).
fn plain(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut tag = false;
    for c in html.chars() {
        match c {
            '<' => tag = true,
            '>' => {
                tag = false;
                out.push(' ');
            }
            _ if !tag => out.push(c),
            _ => {}
        }
    }
    let out = out
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&nbsp;", " ");
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}
/// Images Steam keeps for its library view: `appcache/librarycache/<appid>/<file>`,
/// sometimes one folder deeper (`<appid>/<hash>/<file>`).
pub fn library_images(steam_dir: &Path, appid: &str) -> Vec<(MediaKind, PathBuf)> {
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
    IMAGE_FILES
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
        meta: None,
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
        assert_eq!(
            hades.install_uri.as_deref(),
            Some("steam://install/1145360")
        );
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
