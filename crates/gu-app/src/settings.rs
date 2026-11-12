//! `settings.json` (milestone 1a subset).

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub esde_data_dir: Option<PathBuf>,
    pub esde_install_dir: Option<PathBuf>,
    pub rom_dir: Option<PathBuf>,
    pub pc_games: PcGamesSettings,
    /// `fr` or `en`; `None` follows the system language.
    pub language: Option<String>,
    pub input: InputSettings,
    pub library: LibrarySettings,
    pub esde: EsdeCompat,
    pub launch: LaunchSettings,
    pub events: EventSettings,
    pub interface: InterfaceSettings,
    pub kid: KidSettings,
    pub screensaver: ScreensaverSettings,
    pub scraper: ScraperSettings,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct LibrarySettings {
    /// A game missing from its folder is deleted, with its data, after this many days.
    pub purge_missing_after_days: u32,
    /// Hidden games come back in lists, greyed (Full mode only).
    pub show_hidden_games: bool,
}

impl Default for LibrarySettings {
    fn default() -> Self {
        Self {
            purge_missing_after_days: 30,
            show_hidden_games: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct EsdeCompat {
    /// Write favorites, play counts, play time and emulator choices back to ES-DE gamelists.
    pub write_back: bool,
}

impl Default for EsdeCompat {
    fn default() -> Self {
        Self { write_back: true }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct InputSettings {
    /// Nintendo pads: the right button (A) confirms and the bottom one (B) goes back.
    pub nintendo_confirm_east: bool,
}

impl Default for InputSettings {
    fn default() -> Self {
        Self {
            nintendo_confirm_east: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PcGamesSettings {
    pub steam: bool,
    pub epic: bool,
    pub ubisoft: bool,
    /// Keys like `steam:1145360`.
    pub exclude: Vec<String>,
    /// Skip ES-DE `windows` entries that launch a detected store game.
    pub hide_esde_duplicates: bool,
}

impl Default for PcGamesSettings {
    fn default() -> Self {
        Self {
            steam: true,
            epic: true,
            ubisoft: true,
            exclude: Vec::new(),
            hide_esde_duplicates: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct LaunchSettings {
    pub minimize_on_launch: bool,
    /// Videos stopped and gamepads ignored by the interface during a game.
    pub pause_interface: bool,
    pub return_to_front: bool,
    pub track_playtime: bool,
    /// Select + Start twice closes the game.
    pub exit_combo: bool,
    /// Seconds between the close request and the forced stop.
    pub kill_after_s: u64,
    pub pc_kill_after_s: u64,
    /// Executable names (start, lower case) of emulators that handle the exit themselves.
    pub self_exit_emulators: Vec<String>,
    /// Added to the built-in emulator log table (key: start of the executable name).
    pub emulator_logs: BTreeMap<String, Vec<String>>,
}

impl Default for LaunchSettings {
    fn default() -> Self {
        Self {
            minimize_on_launch: false,
            pause_interface: true,
            return_to_front: true,
            track_playtime: true,
            exit_combo: true,
            kill_after_s: 6,
            pc_kill_after_s: 12,
            self_exit_emulators: vec!["retroarch".into()],
            emulator_logs: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct EventSettings {
    /// A script still running after this many seconds is stopped.
    pub timeout_s: u64,
}

impl Default for EventSettings {
    fn default() -> Self {
        Self { timeout_s: 10 }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum UiMode {
    #[default]
    Full,
    Kiosk,
    Kid,
}

impl UiMode {
    pub fn as_str(self) -> &'static str {
        match self {
            UiMode::Full => "full",
            UiMode::Kiosk => "kiosk",
            UiMode::Kid => "kid",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        [UiMode::Full, UiMode::Kiosk, UiMode::Kid]
            .into_iter()
            .find(|m| m.as_str() == s)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct InterfaceSettings {
    pub mode: UiMode,
    /// Four of `up`, `down`, `left`, `right`, `accept`, `favorite`, `sound`, `tab_prev`, `tab_next`.
    pub code: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct KidSettings {
    /// Games rated for this age or less are allowed too (when the scraper filled the rating).
    pub max_age: Option<u8>,
    /// Collections shown in Kid mode, by name; empty: all.
    pub collections: Vec<String>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ScreensaverKind {
    #[default]
    Video,
    Slideshow,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ScreensaverSettings {
    /// Minutes without any action; 0: never.
    pub delay_min: u32,
    pub kind: ScreensaverKind,
    /// `all`, `favorites` or `collection:<name>`.
    pub source: String,
}

impl Default for ScreensaverSettings {
    fn default() -> Self {
        Self {
            delay_min: 10,
            kind: ScreensaverKind::Video,
            source: "all".into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ScraperSettings {
    /// `screenscraper`, `launchbox`, `libretro`, asked in this order.
    pub sources: Vec<String>,
    /// `fr`, `eu`, `us`, `wor`, `jp`: names, dates and images.
    pub regions: Vec<String>,
    /// Descriptions and genres.
    pub languages: Vec<String>,
    pub media: Vec<gu_core::MediaKind>,
    pub fields: Vec<gu_library::ScrapeField>,
    /// Replace values already there (never locked ones).
    pub overwrite: bool,
    /// Also work while a game runs.
    pub during_game: bool,
    /// A source that did not find a game is asked again after this many days.
    pub retry_days: u32,
}

impl Default for ScraperSettings {
    fn default() -> Self {
        use gu_core::MediaKind as K;
        Self {
            sources: ["screenscraper", "launchbox", "libretro"]
                .map(String::from)
                .to_vec(),
            regions: ["fr", "eu", "us", "wor", "jp"].map(String::from).to_vec(),
            languages: ["fr", "en"].map(String::from).to_vec(),
            media: vec![
                K::Cover,
                K::Screenshot,
                K::Titlescreen,
                K::Marquee,
                K::Fanart,
                K::Box3d,
                K::Video,
                K::Manual,
            ],
            fields: gu_library::ScrapeField::ALL.to_vec(),
            overwrite: false,
            during_game: false,
            retry_days: 30,
        }
    }
}

pub fn load_settings(path: &Path) -> anyhow::Result<Settings> {
    match std::fs::read_to_string(path) {
        Ok(s) => Ok(serde_json::from_str(&s)?),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Settings::default()),
        Err(e) => Err(e.into()),
    }
}

pub fn save_settings(path: &Path, settings: &Settings) -> anyhow::Result<()> {
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_string_pretty(settings)?)?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interface_settings_defaults() {
        let s: Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(s.language, None);
        assert!(s.input.nintendo_confirm_east);
        let s: Settings =
            serde_json::from_str(r#"{"language":"en","input":{"nintendoConfirmEast":false}}"#)
                .unwrap();
        assert_eq!(s.language.as_deref(), Some("en"));
        assert!(!s.input.nintendo_confirm_east);
    }

    #[test]
    fn missing_file_gives_defaults_and_round_trips() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("settings.json");
        let s = load_settings(&p).unwrap();
        assert!(s.pc_games.steam);
        let s = Settings {
            rom_dir: Some(PathBuf::from(r"D:\Games\roms")),
            ..s
        };
        save_settings(&p, &s).unwrap();
        assert_eq!(load_settings(&p).unwrap(), s);
        assert!(std::fs::read_to_string(&p).unwrap().contains("\"romDir\""));
    }

    #[test]
    fn partial_file_keeps_defaults() {
        let s: Settings = serde_json::from_str(r#"{"pcGames":{"epic":false}}"#).unwrap();
        assert!(s.pc_games.steam && !s.pc_games.epic);
        assert!(s.pc_games.hide_esde_duplicates);
    }

    #[test]
    fn library_defaults() {
        let s: Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(s.library.purge_missing_after_days, 30);
        assert!(!s.library.show_hidden_games);
        assert!(s.esde.write_back);
    }

    #[test]
    fn scraper_defaults() {
        use gu_core::MediaKind;
        let s: Settings =
            serde_json::from_str(r#"{"scraper":{"overwrite":true,"fields":["genre"]}}"#).unwrap();
        assert_eq!(
            s.scraper.sources,
            vec!["screenscraper", "launchbox", "libretro"]
        );
        assert_eq!(s.scraper.regions[0], "fr");
        assert_eq!(s.scraper.languages, vec!["fr", "en"]);
        assert!(s.scraper.media.contains(&MediaKind::Video));
        assert!(!s.scraper.media.contains(&MediaKind::Miximage));
        assert_eq!(s.scraper.fields, vec![gu_library::ScrapeField::Genre]);
        assert!(s.scraper.overwrite && !s.scraper.during_game);
        assert_eq!(s.scraper.retry_days, 30);
    }

    #[test]
    fn modes_kid_and_screensaver_defaults() {
        let s: Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(s.interface.mode, UiMode::Full);
        assert!(s.interface.code.is_empty());
        assert_eq!(s.kid, KidSettings::default());
        assert_eq!(
            (
                s.screensaver.delay_min,
                s.screensaver.kind,
                s.screensaver.source.as_str()
            ),
            (10, ScreensaverKind::Video, "all")
        );
        let s: Settings = serde_json::from_str(
            r#"{"interface":{"mode":"kid","code":["up","up","down","accept"]},
                "kid":{"maxAge":7},"screensaver":{"kind":"slideshow","source":"favorites"}}"#,
        )
        .unwrap();
        assert_eq!(s.interface.mode, UiMode::Kid);
        assert_eq!(s.kid.max_age, Some(7));
        assert_eq!(s.screensaver.delay_min, 10);
        assert_eq!(s.screensaver.kind, ScreensaverKind::Slideshow);
        assert_eq!(UiMode::parse("kiosk"), Some(UiMode::Kiosk));
        assert_eq!(UiMode::Kid.as_str(), "kid");
        assert_eq!(UiMode::parse("x"), None);
    }

    #[test]
    fn launch_defaults_and_partial_json() {
        let s: Settings =
            serde_json::from_str(r#"{"launch":{"killAfterS":3},"events":{"timeoutS":5}}"#).unwrap();
        assert_eq!(s.launch.kill_after_s, 3);
        assert_eq!(s.launch.pc_kill_after_s, 12);
        assert!(s.launch.exit_combo && s.launch.return_to_front && !s.launch.minimize_on_launch);
        assert_eq!(s.launch.self_exit_emulators, vec!["retroarch"]);
        assert_eq!(s.events.timeout_s, 5);
    }
}
