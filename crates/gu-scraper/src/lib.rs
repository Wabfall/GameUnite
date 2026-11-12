//! Scraper (spec §9): identifies a game, asks ScreenScraper, the LaunchBox base and libretro
//! thumbnails, and merges what they know. Writing into the library is `gu-library`'s job.

pub mod engine;
pub use gu_http as http;
pub mod identity;
pub mod launchbox;
pub mod libretro;
pub mod names;
pub mod platforms;
pub mod screenscraper;
pub mod titledb;

use gu_core::MediaKind;
pub use gu_library::{ScrapeField, ScrapedFields};

/// What identifies a game for the sources.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Identity {
    /// ES-DE system id (`snes`, `pcgames`…).
    pub system: String,
    /// ES-DE platform ids of the system.
    pub platforms: Vec<String>,
    /// Last path component: `Super Metroid (Europe).zip`.
    pub file_name: String,
    /// Without the extension (a folder game keeps its full name).
    pub stem: String,
    /// Name in the library.
    pub name: String,
    pub size: Option<u64>,
    /// Upper-case hexadecimal.
    pub crc32: Option<String>,
    /// Lower-case hexadecimal.
    pub md5: Option<String>,
    pub sha1: Option<String>,
    /// The single file inside a `.zip` (No-Intro name), whose size and sums are given.
    pub inner_name: Option<String>,
    /// Internal id: GameCube/Wii disc id, NDS code, PS2 serial.
    pub serial: Option<String>,
    /// Title found for `serial` (GameTDB, PCSX2).
    pub id_title: Option<String>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum MatchedBy {
    Checksum,
    Id,
    FileName,
    #[default]
    Name,
}

impl MatchedBy {
    pub fn as_str(self) -> &'static str {
        match self {
            MatchedBy::Checksum => "checksum",
            MatchedBy::Id => "id",
            MatchedBy::FileName => "file_name",
            MatchedBy::Name => "name",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MediaRef {
    pub kind: MediaKind,
    pub url: String,
    /// Lower case, without the dot.
    pub ext: String,
}

/// What a source knows about a game.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Found {
    pub fields: ScrapedFields,
    pub media: Vec<MediaRef>,
    pub matched_by: MatchedBy,
}

impl Found {
    /// `fields, cover, video`: for the Scraper screen and `scrape_state.detail`.
    pub fn describe(&self) -> String {
        let mut parts: Vec<&str> = Vec::new();
        if !self.fields.is_empty() {
            parts.push("fields");
        }
        parts.extend(self.media.iter().map(|m| m.kind.as_str()));
        parts.join(", ")
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Lookup {
    Found(Box<Found>),
    NotFound,
    /// The source has nothing for this platform: nothing is recorded.
    Unsupported,
    /// Daily quota used up; `until` when the source says it.
    Quota {
        until: Option<i64>,
    },
    /// Network, credentials, closed service…: nothing is recorded.
    Unavailable(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Prefs {
    /// `fr`, `eu`, `us`, `wor`, `jp`, in order of preference.
    pub regions: Vec<String>,
    /// `fr`, `en`…
    pub languages: Vec<String>,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            regions: ["fr", "eu", "us", "wor", "jp"].map(String::from).to_vec(),
            languages: ["fr", "en"].map(String::from).to_vec(),
        }
    }
}

pub trait Source: Send {
    /// `screenscraper`, `launchbox`, `libretro`.
    fn id(&self) -> &'static str;
    fn lookup(&mut self, game: &Identity, prefs: &Prefs) -> Lookup;
    /// `(used, max)` of the day, for sources with a quota.
    fn quota(&self) -> Option<(u32, u32)> {
        None
    }
}

/// Extension of a media URL, `png` when it cannot be told.
pub fn url_ext(url: &str) -> String {
    let path = url.split(['?', '#']).next().unwrap_or(url);
    let last = path.rsplit('/').next().unwrap_or(path);
    match last.rfind('.') {
        Some(i) if last.len() - i <= 5 && i + 1 < last.len() => {
            let ext = last[i + 1..].to_lowercase();
            if matches!(ext.as_str(), "php" | "cgi" | "asp" | "aspx" | "jsp" | "pl") {
                "png".into()
            } else {
                ext
            }
        }
        _ => "png".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extensions_and_descriptions() {
        assert_eq!(url_ext("https://x/a/Box%20-%20Front.JPG"), "jpg");
        assert_eq!(url_ext("https://x/media.php?media=box-2D"), "png");
        let f = Found {
            fields: ScrapedFields {
                genre: Some("RPG".into()),
                ..ScrapedFields::default()
            },
            media: vec![MediaRef {
                kind: MediaKind::Cover,
                url: "u".into(),
                ext: "png".into(),
            }],
            matched_by: MatchedBy::Checksum,
        };
        assert_eq!(f.describe(), "fields, cover");
        assert_eq!(MatchedBy::FileName.as_str(), "file_name");
    }
}
