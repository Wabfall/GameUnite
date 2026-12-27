//! Payloads sent to the interface, exported to TypeScript.

use gu_input::PadKind;
use serde::Serialize;
use ts_rs::TS;

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LibraryChanged {
    pub ok: bool,
    pub added: usize,
    pub updated: usize,
    pub removed: usize,
    pub error: Option<String>,
}

impl LibraryChanged {
    /// The library changed outside an import (scraper): views reload, no message.
    pub fn refreshed() -> Self {
        Self {
            ok: true,
            added: 0,
            updated: 0,
            removed: 0,
            error: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PadChanged {
    pub kind: PadKind,
    pub name: String,
    pub connected: bool,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct UiSettings {
    /// `fr`, `en`, or `null` to follow the system.
    pub language: Option<String>,
    pub nintendo_confirm_east: bool,
    /// Started by `--launch` / `--continue`: the window shows when the game ends.
    pub start_hidden: bool,
    pub pause_interface: bool,
    /// `full`, `kiosk` or `kid`.
    pub mode: String,
    /// Minutes before the screensaver; 0: never.
    pub screensaver_delay_min: u32,
    /// Hidden games come back in lists, greyed (Full mode only).
    pub show_hidden_games: bool,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ModeView {
    /// `full`, `kiosk` or `kid`.
    pub mode: String,
    pub has_code: bool,
    /// Code entry blocked for this many seconds (0: free).
    #[ts(type = "number")]
    pub locked_s: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "result", rename_all = "snake_case")]
#[ts(export)]
pub enum ModeChange {
    Ok,
    /// No code yet: send the new one with the same call.
    NewCode,
    /// Leaving Kiosk or Kid mode needs the code.
    CodeRequired,
    Wrong {
        left: u32,
    },
    Locked {
        #[ts(type = "number")]
        seconds: u64,
    },
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Screensaver {
    /// Videos; otherwise a slideshow of illustrations.
    pub video: bool,
    pub games: Vec<gu_library::GameSummary>,
}

#[derive(Debug, Clone, Copy, Serialize, TS)]
#[ts(export)]
pub struct QuotaView {
    pub used: u32,
    pub max: u32,
}

/// The scraper, for its screen and the discreet indicator.
#[derive(Debug, Clone, Default, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ScrapeStatus {
    /// A game is being looked up.
    pub running: bool,
    pub paused: bool,
    #[ts(type = "number")]
    pub queued: i64,
    /// Games done since the queue was last empty.
    pub done: u32,
    pub current: Option<String>,
    /// Out of quota until then (Unix seconds).
    #[ts(type = "number | null")]
    pub waiting_until: Option<i64>,
    pub quota: Option<QuotaView>,
    /// Last games done, newest first.
    pub recent: Vec<gu_app::scrape_run::ScrapeLine>,
    pub warnings: Vec<String>,
    /// ScreenScraper login of the user.
    pub account: Option<String>,
    /// GameUnite's developer credentials are there.
    pub has_dev: bool,
    pub overwrite: bool,
    pub sources: Vec<String>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SettingsChanged {
    pub settings: gu_app::settings::Settings,
    /// An import was started (sources or consoles changed).
    pub reimport: bool,
}

/// Pad kind → action → button, for the glyphs and the Controls section.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct InputMap {
    pub profiles: std::collections::BTreeMap<String, std::collections::BTreeMap<String, String>>,
    /// Kinds with a profile of their own.
    pub customized: Vec<String>,
}

/// Capture mode: a button pressed.
#[cfg(desktop)]
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PadButton {
    pub btn: gu_input::Btn,
    pub kind: PadKind,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct EventScripts {
    /// Folder name: `game-start`…
    pub event: String,
    pub scripts: Vec<String>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ScriptReport {
    pub script: String,
    pub exit_code: Option<i32>,
    pub timed_out: bool,
    pub error: Option<String>,
    pub toasts: Vec<String>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct About {
    pub version: String,
    pub config_dir: String,
    pub log_dir: String,
    pub portable: bool,
    /// Updates switched on with an endpoint (always true on Android: the GitHub release).
    pub updates_ready: bool,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct UpdateInfo {
    pub version: String,
    pub notes: Option<String>,
}
