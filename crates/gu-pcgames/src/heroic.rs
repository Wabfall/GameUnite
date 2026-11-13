//! Games installed by Heroic on Linux (Epic through Legendary, GOG through gogdl).
//!
//! Heroic's current launch protocol is `heroic://launch?appName=<id>&runner=<legendary|gog>`
//! (the older `heroic://launch/<runner>/<id>` still works; the query form is the one Heroic
//! documents and uses in its shortcuts).

use crate::{PcGame, Store};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

fn epic_uri(app: &str) -> String {
    format!("heroic://launch?appName={app}&runner=legendary")
}

fn gog_uri(app: &str) -> String {
    format!("heroic://launch?appName={app}&runner=gog")
}

#[derive(Deserialize)]
struct LegendaryInstalled {
    #[serde(default)]
    app_name: Option<String>,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    install_path: Option<String>,
    #[serde(default)]
    is_dlc: bool,
}

/// `legendaryConfig/legendary/installed.json`: a map keyed by Epic app name.
pub fn epic_installed(json: &str) -> Vec<PcGame> {
    let Ok(games) = serde_json::from_str::<BTreeMap<String, LegendaryInstalled>>(json) else {
        return Vec::new();
    };
    games
        .into_iter()
        .filter(|(_, g)| !g.is_dlc)
        .filter_map(|(key, g)| {
            let id = g.app_name.filter(|s| !s.is_empty()).unwrap_or(key);
            let dir = PathBuf::from(g.install_path?);
            if !dir.is_dir() {
                return None;
            }
            Some(PcGame {
                store: Store::Epic,
                name: g.title.unwrap_or_else(|| id.clone()),
                launch_uri: epic_uri(&id),
                id,
                install_uri: None,
                installed: true,
                install_dir: Some(dir),
                playtime_s: None,
                last_played: None,
                images: Vec::new(),
                meta: None,
            })
        })
        .collect()
}

#[derive(Deserialize)]
struct GogInstall {
    #[serde(default, alias = "appName")]
    app_name: Option<String>,
    #[serde(default)]
    install_path: Option<PathBuf>,
    #[serde(default)]
    is_dlc: bool,
}

#[derive(Deserialize)]
struct GogInstalledFile {
    #[serde(default)]
    installed: Vec<GogInstall>,
}

#[derive(Deserialize)]
struct GogLibrary {
    #[serde(default)]
    games: Vec<GogLibraryGame>,
}

#[derive(Deserialize)]
struct GogLibraryGame {
    #[serde(default)]
    app_name: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    is_installed: bool,
}

fn gog_names(json: Option<&str>) -> BTreeMap<String, String> {
    let Some(json) = json else {
        return BTreeMap::new();
    };
    let Ok(lib) = serde_json::from_str::<GogLibrary>(json) else {
        return BTreeMap::new();
    };
    lib.games
        .into_iter()
        .filter(|g| !g.app_name.is_empty())
        .map(|g| (g.app_name.clone(), g.title))
        .collect()
}

/// `gog_store/installed.json`; titles come from the GOG library when it is there.
pub fn gog_installed(json: &str, names: &BTreeMap<String, String>) -> Vec<PcGame> {
    let Ok(file) = serde_json::from_str::<GogInstalledFile>(json) else {
        return Vec::new();
    };
    file.installed
        .into_iter()
        .filter(|g| !g.is_dlc)
        .filter_map(|g| {
            let id = g.app_name.filter(|s| !s.is_empty())?;
            let dir = g.install_path?;
            if !dir.is_dir() {
                return None;
            }
            Some(PcGame {
                store: Store::Gog,
                name: names.get(&id).cloned().unwrap_or_else(|| id.clone()),
                launch_uri: gog_uri(&id),
                id,
                install_uri: None,
                installed: true,
                install_dir: Some(dir),
                playtime_s: None,
                last_played: None,
                images: Vec::new(),
                meta: None,
            })
        })
        .collect()
}

/// Owned GOG games (`store_cache/gog_library.json`, older `gog_store/library.json`).
pub fn gog_owned(json: &str) -> Vec<PcGame> {
    let Ok(lib) = serde_json::from_str::<GogLibrary>(json) else {
        return Vec::new();
    };
    lib.games
        .into_iter()
        .filter(|g| !g.app_name.is_empty())
        .map(|g| PcGame {
            store: Store::Gog,
            name: if g.title.is_empty() {
                g.app_name.clone()
            } else {
                g.title
            },
            launch_uri: gog_uri(&g.app_name),
            id: g.app_name,
            install_uri: None,
            installed: g.is_installed,
            install_dir: None,
            playtime_s: None,
            last_played: None,
            images: Vec::new(),
            meta: None,
        })
        .collect()
}

fn read(path: &Path) -> Option<String> {
    std::fs::read_to_string(path).ok()
}

fn gog_library_file(config_dir: &Path) -> Option<String> {
    read(&config_dir.join("store_cache/gog_library.json"))
        .or_else(|| read(&config_dir.join("gog_store/library.json")))
}

/// Installed Epic and GOG games of Heroic's config folder.
pub fn heroic_games(config_dir: &Path) -> Vec<PcGame> {
    let mut out = Vec::new();
    if let Some(json) = read(&config_dir.join("legendaryConfig/legendary/installed.json")) {
        out.extend(epic_installed(&json));
    }
    if let Some(json) = read(&config_dir.join("gog_store/installed.json")) {
        let names = gog_names(gog_library_file(config_dir).as_deref());
        out.extend(gog_installed(&json, &names));
    }
    out
}

/// Owned GOG games of Heroic's GOG library (installed ones are in `heroic_games`).
pub fn heroic_owned(config_dir: &Path) -> Vec<PcGame> {
    gog_library_file(config_dir)
        .map(|json| gog_owned(&json))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> String {
        std::fs::read_to_string(format!("tests/fixtures/heroic/{name}")).unwrap()
    }

    #[test]
    fn epic_installs_from_legendary() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("DOOM 64");
        std::fs::create_dir_all(&dir).unwrap();
        let json = fixture("legendary-installed.json").replace(
            "/home/deck/Games/Heroic/DOOM 64",
            &dir.to_string_lossy().replace('\\', "\\\\"),
        );
        let games = epic_installed(&json);
        assert_eq!(games.len(), 1, "the DLC is not a game");
        let doom = &games[0];
        assert_eq!(doom.key(), "epic:5b60142e120c4f2d88027595c21d4a04");
        assert_eq!(doom.name, "DOOM 64");
        assert!(doom.installed);
        assert_eq!(doom.install_dir.as_deref(), Some(dir.as_path()));
        assert_eq!(
            doom.launch_uri,
            "heroic://launch?appName=5b60142e120c4f2d88027595c21d4a04&runner=legendary"
        );
    }

    #[test]
    fn gog_installs_take_their_title_from_the_library() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("The Witcher 3");
        std::fs::create_dir_all(&dir).unwrap();
        let names = gog_names(Some(&fixture("gog-library.json")));
        let json = fixture("gog-installed.json").replace(
            "/home/deck/Games/Heroic/The Witcher 3",
            &dir.to_string_lossy().replace('\\', "\\\\"),
        );
        let games = gog_installed(&json, &names);
        assert_eq!(games.len(), 1);
        assert_eq!(games[0].key(), "gog:1207664663");
        assert_eq!(games[0].name, "The Witcher 3");
        assert_eq!(
            games[0].launch_uri,
            "heroic://launch?appName=1207664663&runner=gog"
        );
    }

    #[test]
    fn the_gog_library_gives_owned_games() {
        let owned = gog_owned(&fixture("gog-library.json"));
        assert_eq!(owned.len(), 2);
        let witcher = owned.iter().find(|g| g.id == "1207664663").unwrap();
        assert_eq!(witcher.name, "The Witcher 3");
        assert!(witcher.installed);
        assert!(witcher.install_dir.is_none());
        assert_eq!(
            witcher.launch_uri,
            "heroic://launch?appName=1207664663&runner=gog"
        );
        let other = owned.iter().find(|g| g.id == "1207659013").unwrap();
        assert!(!other.installed);
    }

    #[test]
    fn a_heroic_folder_reads_both_stores() {
        let tmp = tempfile::tempdir().unwrap();
        let config = tmp.path().join("heroic");
        let epic_dir = tmp.path().join("EpicGame");
        let gog_dir = tmp.path().join("GogGame");
        std::fs::create_dir_all(&epic_dir).unwrap();
        std::fs::create_dir_all(&gog_dir).unwrap();
        std::fs::create_dir_all(config.join("legendaryConfig/legendary")).unwrap();
        std::fs::create_dir_all(config.join("gog_store")).unwrap();
        std::fs::write(
            config.join("legendaryConfig/legendary/installed.json"),
            fixture("legendary-installed.json").replace(
                "/home/deck/Games/Heroic/DOOM 64",
                &epic_dir.to_string_lossy().replace('\\', "\\\\"),
            ),
        )
        .unwrap();
        std::fs::write(
            config.join("gog_store/installed.json"),
            fixture("gog-installed.json").replace(
                "/home/deck/Games/Heroic/The Witcher 3",
                &gog_dir.to_string_lossy().replace('\\', "\\\\"),
            ),
        )
        .unwrap();
        std::fs::write(
            config.join("gog_store/library.json"),
            fixture("gog-library.json"),
        )
        .unwrap();
        let games = heroic_games(&config);
        assert_eq!(games.len(), 2);
        assert!(games.iter().any(|g| g.store == Store::Epic));
        assert!(games.iter().any(|g| g.store == Store::Gog));
        assert_eq!(heroic_owned(&config).len(), 2);
    }

    #[test]
    fn missing_or_broken_files_give_nothing() {
        assert!(epic_installed("{}").is_empty());
        assert!(epic_installed("<html>").is_empty());
        assert!(gog_installed("{}", &BTreeMap::new()).is_empty());
        assert!(gog_owned("<html>").is_empty());
        let tmp = tempfile::tempdir().unwrap();
        assert!(heroic_games(tmp.path()).is_empty());
        assert!(heroic_owned(tmp.path()).is_empty());
    }
}
