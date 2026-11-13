//! GameUnite link: the protocol shared by the host and its clients (R1 to R4).

pub mod cert;
pub mod client;
pub mod local;
pub mod mdns;
pub mod pairing;
pub mod server;
pub mod wake;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// What a client needs to know about a host before pairing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Info {
    pub id: String,
    pub name: String,
    pub version: String,
    pub platform: String,
    /// Physical interface MAC addresses, for Wake-on-LAN.
    pub macs: Vec<String>,
    /// Apollo/Sunshine application a client starts with Moonlight.
    pub moonlight_app: String,
}

/// One game the host shares.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LibraryItem {
    /// Host library row id, stable across imports.
    pub id: String,
    pub system: String,
    pub name: String,
    /// Store key of a PC game (`steam:123`), used by a client to merge its local copy.
    pub key: Option<String>,
    /// `(media kind, path on the host)`.
    pub images: Vec<(String, String)>,
    #[ts(type = "number")]
    pub playtime_s: u64,
    #[ts(type = "number | null")]
    pub last_played: Option<i64>,
    pub players_max: Option<u8>,
    pub genre: Option<String>,
    pub year: Option<i32>,
    pub description: Option<String>,
}

/// A client asking the host to start a game.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PlayRequest {
    pub game: String,
    /// Host id of the paired device that asked (filled by the server).
    #[serde(default)]
    pub client_id: String,
}

/// What is running on the host.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Status {
    pub running: Option<String>,
    #[ts(type = "number | null")]
    pub session_started: Option<i64>,
    /// Last finished session: `(game id, played seconds)`.
    #[ts(type = "[string, number] | null")]
    pub last_session: Option<(String, u64)>,
}
