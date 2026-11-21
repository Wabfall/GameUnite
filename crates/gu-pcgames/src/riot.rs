//! Riot Games: League of Legends, VALORANT, Legends of Runeterra… installed by the Riot Client.
//!
//! The client keeps, in its data folder (`C:\ProgramData\Riot Games` on Windows,
//! `/Users/Shared/Riot Games` on macOS):
//! - `RiotClientInstalls.json`: `{"rc_default": "C:/Riot Games/Riot Client/RiotClientServices.exe", …}`;
//! - `Metadata/<product>.<patchline>/<product>.<patchline>.product_settings.yaml`, whose
//!   `product_install_full_path` is the game folder.
//!
//! A game starts with `RiotClientServices --launch-product=<product> --launch-patchline=<patchline>`
//! (the command of the client's own desktop shortcuts), given as an `exec:` launch URI.

use crate::{exec_uri, PcGame, Store};
use std::path::{Path, PathBuf};

/// Product id → name shown. Unknown products keep a name built from their id.
const NAMES: &[(&str, &str)] = &[
    ("league_of_legends", "League of Legends"),
    ("valorant", "VALORANT"),
    ("bacon", "Legends of Runeterra"),
    ("lion", "2XKO"),
];

/// The Riot Client itself, never a game.
const NOT_GAMES: &[&str] = &["riot_client"];

/// Client executable named by `RiotClientInstalls.json` (`rc_default`, else `rc_live`).
pub fn client_exe(installs_json: &str) -> Option<PathBuf> {
    let v: serde_json::Value = serde_json::from_str(installs_json).ok()?;
    ["rc_default", "rc_live"]
        .iter()
        .find_map(|k| v.get(*k)?.as_str().map(PathBuf::from))
}

/// `product_install_full_path` of a `product_settings.yaml` (a flat YAML file).
fn install_path(yaml: &str) -> Option<PathBuf> {
    yaml.lines().find_map(|l| {
        let v = l.trim().strip_prefix("product_install_full_path:")?.trim();
        let v = v.trim_matches(|c| c == '"' || c == '\'');
        (!v.is_empty()).then(|| PathBuf::from(v))
    })
}

fn display_name(product: &str) -> String {
    if let Some((_, n)) = NAMES.iter().find(|(id, _)| *id == product) {
        return n.to_string();
    }
    product
        .split('_')
        .map(|w| {
            let mut c = w.chars();
            c.next()
                .map(|f| f.to_uppercase().chain(c).collect::<String>())
                .unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Installed Riot games under the client's data folder.
pub fn riot_games(data_dir: &Path) -> Vec<PcGame> {
    let Some(client) = std::fs::read_to_string(data_dir.join("RiotClientInstalls.json"))
        .ok()
        .and_then(|j| client_exe(&j))
    else {
        return Vec::new();
    };
    let Ok(entries) = std::fs::read_dir(data_dir.join("Metadata")) else {
        return Vec::new();
    };
    let mut out: Vec<PcGame> = entries
        .flatten()
        .filter_map(|e| {
            let folder = e.file_name().to_string_lossy().into_owned();
            let (product, patchline) = folder.split_once('.')?;
            if NOT_GAMES.contains(&product) {
                return None;
            }
            let yaml =
                std::fs::read_to_string(e.path().join(format!("{folder}.product_settings.yaml")))
                    .ok()?;
            let dir = install_path(&yaml)?;
            let installed = dir.is_dir();
            Some(PcGame {
                store: Store::Riot,
                id: folder.clone(),
                name: display_name(product),
                install_dir: installed.then_some(dir),
                launch_uri: exec_uri(
                    &client,
                    &[
                        format!("--launch-product={product}"),
                        format!("--launch-patchline={patchline}"),
                    ],
                ),
                install_uri: None,
                installed,
                playtime_s: None,
                last_played: None,
                images: Vec::new(),
                meta: None,
            })
        })
        .collect();
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn product(root: &Path, folder: &str, install: &Path) {
        let d = root.join("Metadata").join(folder);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(
            d.join(format!("{folder}.product_settings.yaml")),
            format!(
                "product_install_full_path: \"{}\"\nproduct_install_root: \"C:/\"\n",
                install.display()
            ),
        )
        .unwrap();
    }

    #[test]
    fn lists_the_installed_products_with_their_launch_command() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        std::fs::write(
            root.join("RiotClientInstalls.json"),
            r#"{"associated_client":{},"rc_default":"C:/Riot Games/Riot Client/RiotClientServices.exe"}"#,
        )
        .unwrap();
        let lol = root.join("League of Legends");
        std::fs::create_dir(&lol).unwrap();
        product(root, "league_of_legends.live", &lol);
        product(root, "valorant.live", &root.join("gone"));
        product(root, "riot_client", &lol);
        product(root, "new_game.pbe", &lol);

        let games = riot_games(root);
        let names: Vec<_> = games.iter().map(|g| g.name.as_str()).collect();
        assert_eq!(names, ["League of Legends", "New Game", "VALORANT"]);
        let g = &games[0];
        assert_eq!(g.key(), "riot:league_of_legends.live");
        assert!(g.installed && g.install_dir.as_deref() == Some(lol.as_path()));
        let e = crate::parse_exec_uri(&g.launch_uri).unwrap();
        assert_eq!(
            e.program,
            PathBuf::from("C:/Riot Games/Riot Client/RiotClientServices.exe")
        );
        assert_eq!(
            e.args,
            [
                "--launch-product=league_of_legends",
                "--launch-patchline=live"
            ]
        );
        assert!(
            !games[2].installed,
            "a folder that is gone is not installed"
        );
    }

    #[test]
    fn nothing_without_the_client() {
        let tmp = tempfile::tempdir().unwrap();
        assert!(riot_games(tmp.path()).is_empty());
        assert_eq!(client_exe("{}"), None);
        assert_eq!(
            client_exe(r#"{"rc_live":"/Applications/Riot Client.app"}"#),
            Some(PathBuf::from("/Applications/Riot Client.app"))
        );
    }
}
