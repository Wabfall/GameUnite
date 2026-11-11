//! `settings.json` (milestone 1a subset).

use serde::{Deserialize, Serialize};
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
}
