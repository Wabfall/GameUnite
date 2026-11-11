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
pub struct GameStarted {
    #[ts(type = "number")]
    pub id: i64,
    pub name: String,
}

#[allow(dead_code)]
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
}
