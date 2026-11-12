//! Installed and owned PC games: Steam, Epic Games, Ubisoft Connect, GOG, EA app,
//! Battle.net and the Xbox app.

pub mod battlenet;
pub mod ea;
pub mod epic;
pub mod gog;
pub mod platform;
pub mod steam;
pub mod ubisoft;
pub mod uninstall;
pub mod vdf;
pub mod xbox;

use gu_core::MediaKind;
use std::path::{Path, PathBuf};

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

impl PcGame {
    /// Identity in the library: `steam:<appid>`, `epic:<app>`, `gog:<id>`…
    pub fn key(&self) -> String {
        format!("{}:{}", self.store.prefix(), self.id)
    }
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

/// Same folder, whatever the case and the separators.
pub(crate) fn same_dir(a: &Path, b: &Path) -> bool {
    let norm = |p: &Path| {
        p.to_string_lossy()
            .replace('/', "\\")
            .trim_end_matches('\\')
            .to_lowercase()
    };
    norm(a) == norm(b)
}

/// Which stores to read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PcSources {
    pub steam: bool,
    pub epic: bool,
    pub ubisoft: bool,
}

pub fn detect_all(sources: PcSources) -> Vec<PcGame> {
    let mut out = Vec::new();
    if sources.steam {
        if let Some(dir) = platform::steam_dir() {
            out.extend(steam::steam_games(&dir));
        }
    }
    if sources.epic {
        out.extend(epic::epic_games(&platform::epic_manifests_dir()));
    }
    if sources.ubisoft {
        out.extend(ubisoft::ubisoft_games(&platform::ubisoft_installs()));
    }
    out.sort_by_key(|g| g.name.to_lowercase());
    out
}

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
