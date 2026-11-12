//! Remote play commands (R1): paired devices and the host server state.

use crate::remote;
use serde::Serialize;
use tauri::AppHandle;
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
