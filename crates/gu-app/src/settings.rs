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
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct LibrarySettings {
    /// A game missing from its folder is deleted, with its data, after this many days.
    pub purge_missing_after_days: u32,
}

impl Default for LibrarySettings {
    fn default() -> Self {
        Self {
            purge_missing_after_days: 30,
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
        assert!(s.esde.write_back);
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
