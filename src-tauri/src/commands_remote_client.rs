//! Remote-play client commands (R2): hosts on the network, pairing, paired hosts.

use crate::state::AppState;
use gu_app::remote_client::{self, HostState, PairedHost};
use serde::Serialize;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};
use ts_rs::TS;

type CmdResult<T> = Result<T, String>;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FoundHostView {
    pub id: String,
    pub name: String,
    pub addr: String,
    pub fingerprint: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ClientHostView {
    pub id: String,
    pub name: String,
    pub addr: String,
    pub online: bool,
    pub macs: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct HostDownloadsView {
    pub host: String,
    pub name: String,
    pub online: bool,
    pub downloads: gu_link::DownloadsView,
}

impl ClientHostView {
    fn new(host: &PairedHost, secrets: &dyn gu_app::credentials::Secrets) -> Self {
        Self {
            id: host.id.clone(),
            name: host.name.clone(),
            addr: host.addr.clone(),
            online: remote_client::probe(host, secrets) == HostState::Online,
            macs: host.macs.clone(),
        }
    }
}

fn remote_dir(app: &AppHandle) -> std::path::PathBuf {
    app.state::<AppState>().paths.config_dir.join("remote")
}

/// Hosts announced on the LAN that this client has not paired with yet.
#[tauri::command(async)]
pub fn remote_discovered(app: AppHandle) -> Vec<FoundHostView> {
    let paired = remote_client::load_hosts(&remote_dir(&app));
    let found = gu_link::mdns::Mdns::new()
        .ok()
        .and_then(|mdns| mdns.browse(Duration::from_secs(2)).ok())
        .unwrap_or_default();
    remote_client::unpaired(&found, &paired)
        .into_iter()
        .map(|h| {
            let addr = h
                .addresses
                .first()
                .map(|ip| format!("{ip}:{}", h.port))
                .unwrap_or_else(|| format!("{}:{}", h.host_name, h.port));
            FoundHostView {
                id: h.id,
                name: h.name,
                addr,
                fingerprint: h.fingerprint,
            }
        })
        .collect()
}

/// Paired hosts with a two-second liveness probe.
#[tauri::command(async)]
pub fn remote_hosts(app: AppHandle) -> Vec<ClientHostView> {
    let state = app.state::<AppState>();
    let secrets = state.secrets();
    remote_client::load_hosts(&remote_dir(&app))
        .iter()
        .map(|h| ClientHostView::new(h, secrets))
        .collect()
}

/// The certificate fingerprint of a host given by address (networks without multicast).
#[tauri::command(async)]
pub fn remote_fingerprint(addr: String) -> CmdResult<String> {
    let addr = addr
        .parse()
        .map_err(|_| format!("invalid address {addr}"))?;
    gu_link::client::fetch_fingerprint(addr, Duration::from_secs(5)).map_err(|e| format!("{e:#}"))
}

/// Asks a host to show a pairing code.
#[tauri::command(async)]
pub fn remote_pair_start(addr: String, fingerprint: String) -> CmdResult<()> {
    let addr = addr
        .parse()
        .map_err(|_| format!("invalid address {addr}"))?;
    let client = remote_client::pairing_client(addr, &fingerprint).map_err(|e| format!("{e:#}"))?;
    client
        .start_pairing(&crate::remote::computer_name())
        .map_err(|e| format!("{e:#}"))
}

/// Ends pairing with the code shown on the host and stores the host and its token.
#[tauri::command(async)]
pub fn remote_pair_finish(
    app: AppHandle,
    addr: String,
    fingerprint: String,
    code: String,
) -> CmdResult<ClientHostView> {
    let state = app.state::<AppState>();
    let socket = addr
        .parse()
        .map_err(|_| format!("invalid address {addr}"))?;
    let client =
        remote_client::pairing_client(socket, &fingerprint).map_err(|e| format!("{e:#}"))?;
    let host = remote_client::finish_pairing(
        &remote_dir(&app),
        state.secrets(),
        &client,
        socket,
        &fingerprint,
        &code,
    )
    .map_err(|e| {
        tracing::warn!("pairing with a host: {e:#}");
        format!("{e:#}")
    })?;
    state.sync_remote_hosts();
    let _ = app.emit(
        "library_changed",
        crate::events::LibraryChanged::refreshed(),
    );
    let _ = app.emit("remote_hosts_changed", ());
    Ok(ClientHostView::new(&host, state.secrets()))
}

#[tauri::command(async)]
pub fn remote_forget(app: AppHandle, id: String) -> CmdResult<()> {
    let state = app.state::<AppState>();
    remote_client::forget(&remote_dir(&app), state.secrets(), &id).map_err(|e| {
        tracing::warn!("forgetting a host: {e:#}");
        format!("{e:#}")
    })?;
    let _ = app.emit("remote_hosts_changed", ());
    Ok(())
}

/// The download queues of the paired hosts, with an empty queue for an offline one.
#[tauri::command(async)]
pub fn remote_downloads(app: AppHandle) -> Vec<HostDownloadsView> {
    let state = app.state::<AppState>();
    remote_client::downloads(
        &remote_client::load_hosts(&remote_dir(&app)),
        state.secrets(),
    )
    .into_iter()
    .map(|out| HostDownloadsView {
        host: out.host.id,
        name: out.host.name,
        online: out.downloads.is_some(),
        downloads: out.downloads.unwrap_or_default(),
    })
    .collect()
}

/// Asks a paired host to install one of its shared games.
#[tauri::command(async)]
pub fn remote_install(app: AppHandle, host: String, game: String) -> CmdResult<()> {
    let state = app.state::<AppState>();
    let hosts = remote_client::load_hosts(&remote_dir(&app));
    let paired = hosts
        .iter()
        .find(|h| h.id == host)
        .ok_or_else(|| format!("unknown host {host}"))?;
    remote_client::install(paired, state.secrets(), &game).map_err(|e| {
        tracing::warn!("remote install on {host}: {e:#}");
        format!("{e:#}")
    })
}

/// Fetches the paired hosts' libraries again.
#[tauri::command(async)]
pub fn remote_resync(app: AppHandle) -> CmdResult<()> {
    app.state::<AppState>().sync_remote_hosts();
    let _ = app.emit(
        "library_changed",
        crate::events::LibraryChanged::refreshed(),
    );
    Ok(())
}
