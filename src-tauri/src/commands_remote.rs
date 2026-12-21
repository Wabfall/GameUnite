//! Remote play commands (R1): paired devices and the host server state.

use crate::remote;
use crate::state::AppState;
use serde::Serialize;
use tauri::{AppHandle, Manager};
use ts_rs::TS;

type CmdResult<T> = Result<T, String>;

/// One device paired with this host, for Settings › Remote play.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DeviceView {
    pub id: String,
    pub name: String,
    #[ts(type = "number")]
    pub paired_at: i64,
    #[ts(type = "number | null")]
    pub last_seen: Option<i64>,
}

impl From<gu_link::pairing::Device> for DeviceView {
    fn from(d: gu_link::pairing::Device) -> Self {
        Self {
            id: d.id,
            name: d.name,
            paired_at: d.paired_at,
            last_seen: d.last_seen,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RemoteStatus {
    /// The HTTPS server is listening.
    pub running: bool,
    /// Certificate fingerprint clients pin.
    pub fingerprint: Option<String>,
}

#[tauri::command(async)]
pub fn remote_status(app: AppHandle) -> RemoteStatus {
    RemoteStatus {
        running: remote::fingerprint(&app).is_some(),
        fingerprint: remote::fingerprint(&app),
    }
}

/// The pairing code waiting on this host, if any: the interface asks once it listens, since a
/// request that came while it loaded had nobody to show its code.
#[tauri::command(async)]
pub fn remote_pairing_pending(app: AppHandle) -> Option<remote::PairingCode> {
    remote::pending_code(&app)
}

#[tauri::command(async)]
pub fn remote_devices(app: AppHandle) -> Vec<DeviceView> {
    remote::devices(&app)
        .into_iter()
        .map(DeviceView::from)
        .collect()
}

#[tauri::command(async)]
pub fn remote_revoke(app: AppHandle, id: String) -> CmdResult<()> {
    remote::revoke(&app, &id).map_err(|e| {
        tracing::warn!("revoking a remote device: {e:#}");
        format!("{e:#}")
    })
}

#[tauri::command(async)]
pub fn remote_apollo_status() -> gu_app::apollo::ApolloStatus {
    gu_app::apollo::status()
}

/// Prepares this PC for remote play: firewall, the "GameUnite" app in Apollo/Sunshine and
/// Wake-on-LAN, with one administrator prompt on Windows.
#[tauri::command(async)]
pub fn remote_add_apollo(app: AppHandle) -> CmdResult<gu_app::apollo::ApolloStatus> {
    let state = app.state::<AppState>();
    let icon = gu_app::host_prep::icon_in(&state.paths.config_dir);
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    gu_app::host_prep::prepare(&exe, icon.as_deref(), true).map_err(|e| {
        tracing::warn!("preparing this PC for remote play: {e:#}");
        format!("{e:#}")
    })
}
