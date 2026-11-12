//! Epic and GOG games seen through Legendary and gogdl (D2).
//!
//! Legendary answers `list --json` and `list-installed --json`; gogdl has no library command
//! (checked in its `args.py`), so GOG installs are read from Heroic's installed file and from
//! the `goggame-<id>.info` each install folder carries.

use crate::{PcGame, Store};
use serde::Deserialize;
use std::path::{Path, PathBuf};

#[derive(Deserialize)]
struct LegendaryGame {
    app_name: String,
    #[serde(default)]
    app_title: Option<String>,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    install_path: Option<String>,
    #[serde(default)]
    executable: Option<String>,
    #[serde(default)]
    is_dlc: bool,
}

fn legendary_name(g: &LegendaryGame) -> String {
    g.title
        .clone()
        .or_else(|| g.app_title.clone())
        .unwrap_or_else(|| g.app_name.clone())
}

/// `legendary list --json`: owned Epic games, not installed (installs start from GameUnite).
pub fn epic_owned_list(json: &str) -> Vec<PcGame> {
    let Ok(games) = serde_json::from_str::<Vec<LegendaryGame>>(json) else {
        return Vec::new();
    };
    games
        .into_iter()
        .filter(|g| !g.is_dlc && !g.app_name.is_empty())
        .map(|g| PcGame {
            store: Store::Epic,
            name: legendary_name(&g),
            launch_uri: format!("legendary:{}", g.app_name),
            id: g.app_name,
            install_uri: None,
            installed: false,
            install_dir: None,
            playtime_s: None,
            last_played: None,
            images: Vec::new(),
            meta: None,
        })
        .collect()
}

/// `legendary list-installed --json`: installed by Legendary, launched through it.
pub fn epic_installed_list(json: &str) -> Vec<PcGame> {
    let Ok(games) = serde_json::from_str::<Vec<LegendaryGame>>(json) else {
        return Vec::new();
    };
    games
        .into_iter()
        .filter(|g| !g.is_dlc && !g.app_name.is_empty())
        .filter_map(|g| {
            let dir = PathBuf::from(g.install_path.clone()?);
            dir.is_dir().then(|| PcGame {
                store: Store::Epic,
                name: legendary_name(&g),
                launch_uri: format!("legendary:{}", g.app_name),
                id: g.app_name,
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
struct GogRecord {
    #[serde(default, alias = "appName")]
    app_name: Option<String>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    install_path: Option<PathBuf>,
    #[serde(default)]
    executable: Option<String>,
    #[serde(default)]
    is_dlc: bool,
}

#[derive(Deserialize)]
struct GogInstalledFile {
    #[serde(default)]
    installed: Vec<GogRecord>,
}

/// Heroic's `gog_store/installed.json` (or GameUnite's own record, same shape).
pub fn gog_installed_list(json: &str) -> Vec<PcGame> {
    let Ok(file) = serde_json::from_str::<GogInstalledFile>(json) else {
        return Vec::new();
    };
    file.installed
        .into_iter()
        .filter(|r| !r.is_dlc)
        .filter_map(|r| {
            let dir = r.install_path?;
            let info = gog_info(&dir);
            let id = r
                .app_name
                .filter(|s| !s.is_empty())
                .or_else(|| info.as_ref().map(|i| i.id.clone()))?;
            let exe = r
                .executable
                .or_else(|| info.as_ref().and_then(|i| i.exe.clone()));
            let name = r
                .name
                .or_else(|| info.as_ref().map(|i| i.name.clone()))
                .unwrap_or_else(|| id.clone());
            let launch_uri = match exe.filter(|e| !e.is_empty()) {
                Some(e) => dir.join(e).to_string_lossy().into_owned(),
                None => String::new(),
            };
            Some(PcGame {
                store: Store::Gog,
                id,
                name,
                install_dir: Some(dir),
                launch_uri,
                install_uri: None,
                installed: true,
                playtime_s: None,
                last_played: None,
                images: Vec::new(),
                meta: None,
            })
        })
        .collect()
}

struct GogInfo {
    id: String,
    name: String,
    exe: Option<String>,
}

/// `goggame-<id>.info` in an install folder (GOG's own file, written by Galaxy and Heroic).
fn gog_info(dir: &Path) -> Option<GogInfo> {
    let entry = std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .find(|e| {
            let n = e.file_name().to_string_lossy().to_lowercase();
            n.starts_with("goggame-") && n.ends_with(".info")
        })?;
    let file = entry.file_name().to_string_lossy().into_owned();
    let id = file
        .strip_prefix("goggame-")
        .and_then(|s| s.strip_suffix(".info"))
        .unwrap_or_default()
        .to_string();
    let text = std::fs::read_to_string(entry.path()).ok()?;
    let v: serde_json::Value = serde_json::from_str(&text).ok()?;
    let name = v
        .get("name")
        .and_then(|n| n.as_str())
        .unwrap_or(&id)
        .to_string();
    let exe = v
        .get("executable")
        .and_then(|e| e.as_str())
        .map(String::from);
    Some(GogInfo { id, name, exe })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn owned_epic_games_from_legendary() {
        let games = epic_owned_list(include_str!("../tests/fixtures/legendary/list.json"));
        assert_eq!(games.len(), 2, "the DLC is not a game");
        let hades = games.iter().find(|g| g.id == "Min").unwrap();
        assert_eq!(hades.key(), "epic:Min");
        assert_eq!(hades.name, "Hades");
        assert!(!hades.installed);
        assert_eq!(hades.install_uri, None, "installs go through the manager");
        assert_eq!(hades.launch_uri, "legendary:Min");
    }

    #[test]
    fn installed_epic_games_from_legendary() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("Hades");
        std::fs::create_dir_all(&dir).unwrap();
        let json = include_str!("../tests/fixtures/legendary/list-installed.json")
            .replace("D:/Games/Epic/Hades", &dir.to_string_lossy().replace('\\', "/"));
        let games = epic_installed_list(&json);
        assert_eq!(games.len(), 1);
        assert_eq!(games[0].key(), "epic:Min");
        assert!(games[0].installed);
        assert_eq!(games[0].install_dir.as_deref(), Some(dir.as_path()));
        assert_eq!(games[0].launch_uri, "legendary:Min");
    }

    #[test]
    fn gog_installs_from_heroics_file_and_the_info_file() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("The Witcher 3");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("goggame-1207664663.info"),
            r#"{"gameId":"1207664663","name":"The Witcher 3","executable":"witcher3.exe"}"#,
        )
        .unwrap();
        let json = r#"{"installed":[{"install_path":"PATH","is_dlc":false},
                       {"install_path":"PATH","is_dlc":true}]}"#
            .replace("PATH", &dir.to_string_lossy().replace('\\', "\\\\"));
        let games = gog_installed_list(&json);
        assert_eq!(games.len(), 1);
        assert_eq!(games[0].key(), "gog:1207664663");
        assert_eq!(games[0].name, "The Witcher 3");
        assert_eq!(
            games[0].launch_uri,
            dir.join("witcher3.exe").to_string_lossy()
        );
    }
}
