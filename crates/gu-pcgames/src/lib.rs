//! Installed PC games: Steam, Epic Games, Ubisoft Connect.

pub mod epic;
pub mod platform;
pub mod steam;
pub mod ubisoft;
pub mod vdf;

use gu_core::{GameMeta, MediaKind};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Store {
    Steam,
    Epic,
    Ubisoft,
}

impl Store {
    pub fn prefix(self) -> &'static str {
        match self {
            Store::Steam => "steam",
            Store::Epic => "epic",
            Store::Ubisoft => "ubisoft",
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
    /// Local images (Steam's library cache); empty for Epic and Ubisoft.
    pub images: Vec<(MediaKind, PathBuf)>,
    /// Description and facts from the store (Steam `appdetails`), when known.
    pub meta: Option<GameMeta>,
}

impl PcGame {
    /// Identity in the library: `steam:<appid>`, `epic:<app>`, `ubisoft:<id>`.
    pub fn key(&self) -> String {
        format!("{}:{}", self.store.prefix(), self.id)
    }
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
