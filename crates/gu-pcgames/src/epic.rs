//! Epic Games Launcher manifests (`*.item`, JSON).

use crate::{PcGame, Store};
use serde::Deserialize;
use std::path::{Path, PathBuf};

#[derive(Deserialize)]
struct EpicItem {
    #[serde(rename = "DisplayName")]
    display_name: String,
    #[serde(rename = "AppName")]
    app_name: String,
    #[serde(rename = "InstallLocation")]
    install_location: Option<String>,
    #[serde(rename = "AppCategories", default)]
    app_categories: Vec<String>,
    #[serde(rename = "bIsIncompleteInstall", default)]
    incomplete: bool,
    #[serde(rename = "MainGameAppName")]
    main_game_app_name: Option<String>,
}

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

pub fn epic_games(manifests_dir: &Path) -> Vec<PcGame> {
    let Ok(rd) = std::fs::read_dir(manifests_dir) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in rd.flatten() {
        if entry.path().extension().and_then(|e| e.to_str()) != Some("item") {
            continue;
        }
        let Some(item) = std::fs::read_to_string(entry.path())
            .ok()
            .and_then(|s| serde_json::from_str::<EpicItem>(&s).ok())
        else {
            continue;
        };
        let is_game =
            item.app_categories.is_empty() || item.app_categories.iter().any(|c| c == "games");
        // Base games carry an empty `MainGameAppName`; only add-ons point to another app.
        let is_main = item
            .main_game_app_name
            .as_deref()
            .is_none_or(|m| m.is_empty() || m == item.app_name);
        if item.incomplete || !is_game || !is_main {
            continue;
        }
        // Stale manifests outlive uninstalled or moved games.
        let install_dir = item.install_location.map(PathBuf::from);
        if !install_dir.as_ref().is_some_and(|d| d.is_dir()) {
            continue;
        }
        let install_uri = Some(epic_uri(&item.app_name, "install"));
        out.push(PcGame {
            store: Store::Epic,
            launch_uri: format!("{}&silent=true", epic_uri(&item.app_name, "launch")),
            install_uri,
            install_dir,
            name: item.display_name,
            id: item.app_name,
            installed: true,
            playtime_s: None,
            last_played: None,
            images: Vec::new(),
            meta: None,
        });
    }
    out
}

/// Owned Epic games from Legendary's metadata cache (Legendary itself or Heroic). Several
/// folders may exist; the first one that lists a game wins.
pub fn epic_owned(metadata_dirs: &[PathBuf]) -> Vec<PcGame> {
    let mut out: Vec<PcGame> = Vec::new();
    for dir in metadata_dirs {
        let Ok(rd) = std::fs::read_dir(dir) else {
            continue;
        };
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
                meta: None,
                name: m.app_title,
                id: m.app_name,
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn reads_complete_game_manifests_only() {
        let tmp = tempfile::tempdir().unwrap();
        let d = tmp.path();
        let hades = d.join("Hades");
        fs::create_dir_all(&hades).unwrap();
        let loc = |p: &Path| p.to_string_lossy().replace('\\', "\\\\");
        fs::write(
            d.join("a.item"),
            format!(
                r#"{{"DisplayName":"Hades","AppName":"Min","InstallLocation":"{}","AppCategories":["public","games","applications"],"MainGameAppName":""}}"#,
                loc(&hades)
            ),
        )
        .unwrap();
        fs::write(
            d.join("e.item"),
            format!(
                r#"{{"DisplayName":"Gone","AppName":"Gone","InstallLocation":"{}","AppCategories":["games"],"MainGameAppName":""}}"#,
                loc(&d.join("missing"))
            ),
        )
        .unwrap();
        fs::write(d.join("b.item"), r#"{"DisplayName":"DLC","AppName":"Dlc1","AppCategories":["addons"],"MainGameAppName":"Min"}"#).unwrap();
        fs::write(
            d.join("c.item"),
            r#"{"DisplayName":"Half","AppName":"Half","bIsIncompleteInstall":true}"#,
        )
        .unwrap();
        fs::write(d.join("d.item"), "not json").unwrap();
        let games = epic_games(d);
        assert_eq!(games.len(), 1);
        assert_eq!(games[0].key(), "epic:Min");
        assert_eq!(
            games[0].launch_uri,
            "com.epicgames.launcher://apps/Min?action=launch&silent=true"
        );
    }

    #[test]
    fn owned_games_from_legendary_metadata() {
        let tmp = tempfile::tempdir().unwrap();
        let d = tmp.path();
        fs::write(
            d.join("Min.json"),
            r#"{"app_name":"Min","app_title":"Hades",
            "metadata":{"categories":[{"path":"games"},{"path":"applications"}]}}"#,
        )
        .unwrap();
        fs::write(
            d.join("Dlc1.json"),
            r#"{"app_name":"Dlc1","app_title":"Hades DLC",
            "metadata":{"categories":[{"path":"addons"}],"mainGameItem":{"id":"x"}}}"#,
        )
        .unwrap();
        fs::write(
            d.join("Tool.json"),
            r#"{"app_name":"Tool","app_title":"Unreal Engine",
            "metadata":{"categories":[{"path":"engines"}]}}"#,
        )
        .unwrap();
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
}
