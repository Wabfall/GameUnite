//! GameUnite link: the protocol shared by the host and its clients (R1 to R4).

pub mod cert;
pub mod client;
pub mod local;
pub mod mdns;
pub mod pairing;
pub mod phone;
pub mod proof;
pub mod server;
pub mod wake;

use serde::{Deserialize, Serialize};
use std::path::Path;
use ts_rs::TS;

/// Writes a file only its owner may read: the host's private key, the local secret.
pub(crate) fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(path)?;
    // The mode above only applies to a new file.
    restrict(path)?;
    file.write_all(bytes)
}

/// Owner-only access to an existing file. Outside Unix the file is already in the user's
/// own profile folder, which other users cannot read.
pub(crate) fn restrict(path: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
    }
    #[cfg(not(unix))]
    let _ = path;
    Ok(())
}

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
    /// False for an owned PC game the host has not installed.
    pub installed: bool,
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
    /// The host's streamer, "Apollo" or "Sunshine" (`None`: none found, or an older host).
    #[serde(default)]
    pub streamer: Option<String>,
    /// Whether the streamer has the "GameUnite" app Moonlight opens (`None`: unknown).
    #[serde(default)]
    pub stream_app: Option<bool>,
    /// The number the streamer gives that app; Moonlight must ask with the same one.
    #[serde(default)]
    #[ts(type = "number | null")]
    pub stream_app_id: Option<i64>,
    /// The same app's UUID (Apollo only): Artemis opens it without having listed the PC's apps.
    #[serde(default)]
    pub stream_app_uuid: Option<String>,
}

/// One download of the host, without its file paths.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RemoteDownload {
    pub key: String,
    pub name: String,
    pub backend: gu_downloads::Backend,
    pub state: gu_downloads::State,
    pub progress: gu_downloads::Progress,
    #[ts(type = "number")]
    pub added_at: i64,
    #[ts(type = "number | null")]
    pub finished_at: Option<i64>,
    pub update: bool,
    /// Host library row id when the download matches a game the host shares.
    pub game: Option<String>,
}

impl RemoteDownload {
    pub fn new(d: &gu_downloads::Download, game: Option<String>) -> Self {
        Self {
            key: d.key.clone(),
            name: d.name.clone(),
            backend: d.backend,
            state: d.state.clone(),
            progress: d.progress.clone(),
            added_at: d.added_at,
            finished_at: d.finished_at,
            update: d.update,
            game,
        }
    }
}

/// The host's downloads: running ones, then the latest finished.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DownloadsView {
    pub items: Vec<RemoteDownload>,
    pub completed: Vec<RemoteDownload>,
}

/// A paired device's Moonlight waits for this PIN (`moonlight pair <host> --pin`); the host
/// gives it to its streamer, so nobody types it (R1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MoonlightPinRequest {
    pub pin: String,
}

/// What the host did with a Moonlight PIN.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum PinAnswer {
    /// The streamer took it: Moonlight's pairing completes.
    Accepted,
    /// The streamer has no Moonlight waiting yet: send it again shortly.
    NotWaiting,
    /// The host has no login for its streamer (one the player installed): the host now asks
    /// the player, who gives the login once or types the PIN in the streamer's page.
    AskedOnHost,
}

/// A client asking the host to install a game.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct InstallRequest {
    pub game: String,
}
