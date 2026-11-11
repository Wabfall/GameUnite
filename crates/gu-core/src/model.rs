use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Row id of a game in the library.
pub type GameId = i64;

/// Kinds of media, named like ES-DE's `downloaded_media` folders.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub enum MediaKind {
    #[serde(rename = "cover")]
    Cover,
    #[serde(rename = "back")]
    Back,
    #[serde(rename = "fanart")]
    Fanart,
    #[serde(rename = "screenshot")]
    Screenshot,
    #[serde(rename = "titlescreen")]
    Titlescreen,
    #[serde(rename = "marquee")]
    Marquee,
    #[serde(rename = "3dbox")]
    Box3d,
    #[serde(rename = "physical")]
    Physical,
    #[serde(rename = "video")]
    Video,
    #[serde(rename = "manual")]
    Manual,
    #[serde(rename = "miximage")]
    Miximage,
}

impl MediaKind {
    pub const ALL: [MediaKind; 11] = [
        MediaKind::Cover,
        MediaKind::Back,
        MediaKind::Fanart,
        MediaKind::Screenshot,
        MediaKind::Titlescreen,
        MediaKind::Marquee,
        MediaKind::Box3d,
        MediaKind::Physical,
        MediaKind::Video,
        MediaKind::Manual,
        MediaKind::Miximage,
    ];

    /// Name stored in the database.
    pub fn as_str(self) -> &'static str {
        match self {
            MediaKind::Cover => "cover",
            MediaKind::Back => "back",
            MediaKind::Fanart => "fanart",
            MediaKind::Screenshot => "screenshot",
            MediaKind::Titlescreen => "titlescreen",
            MediaKind::Marquee => "marquee",
            MediaKind::Box3d => "3dbox",
            MediaKind::Physical => "physical",
            MediaKind::Video => "video",
            MediaKind::Manual => "manual",
            MediaKind::Miximage => "miximage",
        }
    }

    /// Folder name under `downloaded_media/<system>/`.
    pub fn esde_dir(self) -> &'static str {
        match self {
            MediaKind::Cover => "covers",
            MediaKind::Back => "backcovers",
            MediaKind::Fanart => "fanart",
            MediaKind::Screenshot => "screenshots",
            MediaKind::Titlescreen => "titlescreens",
            MediaKind::Marquee => "marquees",
            MediaKind::Box3d => "3dboxes",
            MediaKind::Physical => "physicalmedia",
            MediaKind::Video => "videos",
            MediaKind::Manual => "manuals",
            MediaKind::Miximage => "miximages",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        MediaKind::ALL.into_iter().find(|k| k.as_str() == s)
    }
}

/// Descriptive fields of a game (what an import or the scraper fills).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct GameMeta {
    pub name: String,
    pub description: Option<String>,
    /// `YYYY-MM-DD`
    pub release_date: Option<String>,
    pub developer: Option<String>,
    pub publisher: Option<String>,
    pub genre: Option<String>,
    pub players_min: Option<u8>,
    pub players_max: Option<u8>,
    /// 0.0 to 1.0, like ES-DE.
    pub rating: Option<f32>,
    pub kid_friendly: bool,
    pub hidden: bool,
}

impl GameMeta {
    pub fn named(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            ..Self::default()
        }
    }
}

/// A system (console) as shown by GameUnite.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SystemInfo {
    /// ES-DE system name, e.g. `snes`; `pc` for PC games.
    pub id: String,
    pub name: String,
    pub full_name: String,
    pub manufacturer: Option<String>,
    pub year: Option<u16>,
    pub rom_dir: PathBuf,
    /// Lower-case, with the dot: `.zip`.
    pub extensions: Vec<String>,
    pub platform_ids: Vec<String>,
    pub sort_order: i64,
    pub hidden: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn media_kind_names_round_trip() {
        for kind in MediaKind::ALL {
            assert_eq!(MediaKind::parse(kind.as_str()), Some(kind));
        }
        assert_eq!(MediaKind::Box3d.as_str(), "3dbox");
        assert_eq!(MediaKind::Box3d.esde_dir(), "3dboxes");
        assert_eq!(MediaKind::Back.esde_dir(), "backcovers");
        assert_eq!(MediaKind::parse("nope"), None);
    }

    #[test]
    fn game_meta_default_is_empty() {
        let m = GameMeta::named("Zelda");
        assert_eq!(m.name, "Zelda");
        assert!(m.description.is_none());
        assert!(!m.hidden);
    }

    #[test]
    fn serde_names_match_as_str() {
        for k in MediaKind::ALL {
            assert_eq!(
                serde_json::to_string(&k).unwrap(),
                format!("\"{}\"", k.as_str())
            );
        }
    }
}
