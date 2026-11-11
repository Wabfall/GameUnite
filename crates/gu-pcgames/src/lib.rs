//! Installed PC games: Steam, Epic Games, Ubisoft Connect.

pub mod epic;
pub mod platform;
pub mod steam;
pub mod ubisoft;
pub mod vdf;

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
}

impl PcGame {
    /// Identity in the library: `steam:<appid>`, `epic:<app>`, `ubisoft:<id>`.
    pub fn key(&self) -> String {
        format!("{}:{}", self.store.prefix(), self.id)
    }
}
