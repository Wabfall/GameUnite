//! Remote-play client commands (R2): hosts on the network, pairing, paired hosts.

use super::CmdResult;
use crate::state::AppState;
use gu_app::remote_client::{self, HostState, PairedHost};
use serde::Serialize;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};
use ts_rs::TS;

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
    pub state: HostState,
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
    fn new(host: &PairedHost, state: &AppState) -> Self {
        Self {
            id: host.id.clone(),
            name: host.name.clone(),
            addr: host.addr.clone(),
            state: remote_client::probe(host, state.secrets(), &state.networks()),
            macs: host.macs.clone(),
        }
    }
}

fn remote_dir(app: &AppHandle) -> std::path::PathBuf {
    app.state::<AppState>().paths.config_dir.join("remote")
}

/// Hosts announced on the LAN that this client has not paired with yet.
pub(crate) fn discovered(app: &AppHandle) -> Vec<FoundHostView> {
    let paired = remote_client::load_hosts(&remote_dir(app));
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

#[tauri::command]
pub async fn remote_discovered(app: AppHandle) -> CmdResult<Vec<FoundHostView>> {
    super::blocking(move || Ok(discovered(&app))).await
}

/// Paired hosts with a two-second liveness probe, all asked at once.
pub(crate) fn paired(app: &AppHandle) -> Vec<ClientHostView> {
    let state = app.state::<AppState>();
    let state: &AppState = &state;
    let hosts = remote_client::load_hosts(&remote_dir(app));
    std::thread::scope(|s| {
        let asked: Vec<_> = hosts
            .iter()
            .map(|h| s.spawn(move || ClientHostView::new(h, state)))
            .collect();
        asked.into_iter().filter_map(|t| t.join().ok()).collect()
    })
}

#[tauri::command]
pub async fn remote_hosts(app: AppHandle) -> CmdResult<Vec<ClientHostView>> {
    super::blocking(move || Ok(paired(&app))).await
}

/// The certificate fingerprint of a host given by address (networks without multicast).
#[tauri::command]
pub async fn remote_fingerprint(addr: String) -> CmdResult<String> {
    super::blocking(move || {
        let addr = addr
            .parse()
            .map_err(|_| format!("invalid address {addr}"))?;
        gu_link::client::fetch_fingerprint(addr, Duration::from_secs(5))
            .map_err(|e| format!("{e:#}"))
    })
    .await
}

/// The name a host lists this device under.
fn device_name(app: &AppHandle) -> String {
    #[cfg(target_os = "android")]
    {
        use gu_android::GuAndroidExt;
        match app.gu_android().device_name() {
            Ok(name) => return name,
            Err(e) => tracing::warn!("device name: {e}"),
        }
    }
    let _ = app;
    crate::remote::computer_name()
}

/// Asks a host to show a pairing code.
#[tauri::command]
pub async fn remote_pair_start(app: AppHandle, addr: String, fingerprint: String) -> CmdResult<()> {
    super::blocking(move || {
        let addr = addr
            .parse()
            .map_err(|_| format!("invalid address {addr}"))?;
        let client =
            remote_client::pairing_client(addr, &fingerprint).map_err(|e| format!("{e:#}"))?;
        client
            .start_pairing(&device_name(&app))
            .map_err(|e| format!("{e:#}"))
    })
    .await
}

/// Ends pairing with the code shown on the host and stores the host and its token.
#[tauri::command]
pub async fn remote_pair_finish(
    app: AppHandle,
    addr: String,
    fingerprint: String,
    code: String,
) -> CmdResult<ClientHostView> {
    super::blocking(move || {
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
        let _ = app.emit("remote_hosts_changed", ());
        sync_in_background(&app)?;
        Ok(ClientHostView::new(&host, &state))
    })
    .await
}

/// Reads the hosts' libraries without keeping the caller: their images take as long as the
/// network does, and on Android the web view drops an answer that takes more than 30 seconds
/// (the pairing code stayed on screen, though the PC was paired).
fn sync_in_background(app: &AppHandle) -> CmdResult<()> {
    let app = app.clone();
    std::thread::Builder::new()
        .name("remote-sync".into())
        .spawn(move || {
            app.state::<AppState>().sync_remote_hosts();
            let _ = app.emit(
                "library_changed",
                crate::events::LibraryChanged::refreshed(),
            );
        })
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub fn remote_forget(app: AppHandle, id: String) -> CmdResult<()> {
    let state = app.state::<AppState>();
    remote_client::forget(&remote_dir(&app), state.secrets(), &id).map_err(|e| {
        tracing::warn!("forgetting a host: {e:#}");
        format!("{e:#}")
    })?;
    state.drop_unpaired_games();
    let _ = app.emit("remote_hosts_changed", ());
    let _ = app.emit(
        "library_changed",
        crate::events::LibraryChanged::refreshed(),
    );
    Ok(())
}

/// The download queues of the paired hosts, with an empty queue for an offline one.
#[tauri::command]
pub async fn remote_downloads(app: AppHandle) -> CmdResult<Vec<HostDownloadsView>> {
    super::blocking(move || {
        Ok({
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
        })
    })
    .await
}

/// Asks a paired host to install one of its shared games.
#[tauri::command]
pub async fn remote_install(app: AppHandle, host: String, game: String) -> CmdResult<()> {
    super::blocking(move || {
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
    })
    .await
}

/// Fetches the paired hosts' libraries again.
#[tauri::command(async)]
pub fn remote_resync(app: AppHandle) -> CmdResult<()> {
    sync_in_background(&app)
}

/// The client step's last checks (RemoteClient): Moonlight found or installed, then paired
/// with the host's streamer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MoonlightSetupView {
    /// GameUnite installed Moonlight just now (else it was already here).
    pub installed_now: bool,
    pub paired: bool,
    pub error: Option<String>,
}

/// Sent while pairing Moonlight when the host asks its player (a streamer GameUnite did not
/// install): the client says to answer on the host.
#[cfg(desktop)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MoonlightWaiting {
    pub host: String,
}

/// Finds or installs Moonlight, then pairs it with the host `id`: `moonlight pair --pin`
/// here, the PIN handed to the host's streamer over the paired link.
#[tauri::command]
pub async fn remote_moonlight_setup(app: AppHandle, id: String) -> CmdResult<MoonlightSetupView> {
    super::blocking(move || {
        #[cfg(target_os = "android")]
        {
            let _ = (app, id);
            Err("on Android, Moonlight pairs from its own app".into())
        }
        #[cfg(not(target_os = "android"))]
        {
            use gu_app::moonlight::{self, Origin};
            use gu_app::remote_client::MoonlightPairing;
            let state = app.state::<AppState>();
            let host = remote_client::load_hosts(&remote_dir(&app))
                .into_iter()
                .find(|h| h.id == id)
                .ok_or_else(|| format!("unknown host {id}"))?;
            let http = state.http().map_err(|e| format!("{e:#}"))?;
            let (moon, origin) = moonlight::ensure(&state.paths, http.as_ref()).map_err(|e| {
                tracing::warn!("installing Moonlight: {e:#}");
                format!("{e:#}")
            })?;
            let installed_now = origin == Origin::Installed;
            let client =
                remote_client::client_for(&host, state.secrets()).map_err(|e| format!("{e:#}"))?;
            let ip = host
                .socket_addr()
                .map(|a| a.ip().to_string())
                .unwrap_or_else(|_| host.addr.clone());
            let pin = moonlight::new_pin();
            let (program, args) = moon.pair_command(&ip, &pin);
            let mut child = std::process::Command::new(&program)
                .args(&args)
                .spawn()
                .map_err(|e| format!("starting Moonlight: {e}"))?;
            let result = remote_client::pair_moonlight(
                || child.try_wait().ok().flatten().map(|s| s.success()),
                || client.moonlight_pin(&pin),
                || {
                    let _ = app.emit(
                        "remote_moonlight_waiting",
                        MoonlightWaiting {
                            host: host.name.clone(),
                        },
                    );
                },
                Duration::from_millis(1500),
                Duration::from_secs(180),
            );
            if child.try_wait().ok().flatten().is_none() {
                let _ = child.kill();
                let _ = child.wait();
            }
            Ok(match result {
                MoonlightPairing::Paired => MoonlightSetupView {
                    installed_now,
                    paired: true,
                    error: None,
                },
                MoonlightPairing::Failed(reason) => {
                    tracing::warn!("pairing Moonlight with {}: {reason}", host.name);
                    MoonlightSetupView {
                        installed_now,
                        paired: false,
                        error: Some(reason),
                    }
                }
            })
        }
    })
    .await
}
