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
