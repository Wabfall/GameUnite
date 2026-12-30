//! The GameUnite link on this PC: server lifetime, paired devices, events (R1).

use crate::state::AppState;
use gu_app::remote_host::MOONLIGHT_APP;
use gu_core::locked;
use gu_link::cert::{self, CertPaths};
use gu_link::mdns::Mdns;
use gu_link::pairing::{Device, Pairing};
use gu_link::server::{self, ApiError, HostApi, ServerHandle};
use gu_link::{DownloadsView, Info, LibraryItem, PinAnswer, PlayRequest, RemoteDownload, Status};
use serde::Serialize;
use std::net::{Ipv4Addr, SocketAddr};
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager};
use ts_rs::TS;

/// Sent when a client starts pairing: the host shows the code.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PairingCode {
    pub code: String,
    pub client: String,
}

/// Sent when a device's Moonlight waits for a PIN and this PC has no login for its streamer
/// (one the player installed): the host asks the player once (RemoteSunshinePin).
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MoonlightPinAsk {
    pub pin: String,
    pub client: String,
    /// `Sunshine` or `Apollo`.
    pub streamer: String,
}

/// The host server, its announcement and what makes it restart.
pub struct RunningHost {
    server: ServerHandle,
    _mdns: Mdns,
    signature: (String, u16, Vec<String>),
    pairing: Arc<Mutex<Pairing>>,
    devices_path: PathBuf,
}

impl RunningHost {
    pub fn fingerprint(&self) -> &str {
        &self.server.fingerprint
    }

    fn matches(&self, signature: &(String, u16, Vec<String>)) -> bool {
        &self.signature == signature
    }
}

/// The computer name clients see by default.
pub fn computer_name() -> String {
    std::env::var("COMPUTERNAME")
        .ok()
        .filter(|n| !n.trim().is_empty())
        .unwrap_or_else(|| "GameUnite".to_string())
}

fn remote_dir(app: &AppHandle) -> PathBuf {
    app.state::<AppState>().paths.config_dir.join("remote")
}

fn devices_path(app: &AppHandle) -> PathBuf {
    remote_dir(app).join("devices.json")
}

/// Paired devices, from the running server or from `devices.json`.
pub fn devices(app: &AppHandle) -> Vec<Device> {
    let state = app.state::<AppState>();
    let running = locked(&state.hosting.server);
    if let Some(r) = running.as_ref() {
        return locked(&r.pairing).devices().to_vec();
    }
    drop(running);
    Pairing::load(&devices_path(app))
        .map(|p| p.devices().to_vec())
        .unwrap_or_default()
}

/// The pairing code still waiting, for an interface that was not listening when it was made.
pub fn pending_code(app: &AppHandle) -> Option<PairingCode> {
    let state = app.state::<AppState>();
    let running = locked(&state.hosting.server);
    let pairing = locked(&running.as_ref()?.pairing);
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or_default();
    pairing.pending(now).map(|(code, client)| PairingCode {
        code: code.to_string(),
        client: client.to_string(),
    })
}

pub fn revoke(app: &AppHandle, id: &str) -> anyhow::Result<()> {
    let state = app.state::<AppState>();
    let running = locked(&state.hosting.server);
    if let Some(r) = running.as_ref() {
        let mut pairing = locked(&r.pairing);
        pairing.revoke(id);
        return pairing.save(&r.devices_path);
    }
    drop(running);
    let path = devices_path(app);
    let mut pairing = Pairing::load(&path)?;
    pairing.revoke(id);
    pairing.save(&path)
}

pub fn fingerprint(app: &AppHandle) -> Option<String> {
    let state = app.state::<AppState>();
    let running = locked(&state.hosting.server);
    running.as_ref().map(|r| r.fingerprint().to_string())
}

/// Starts, stops or restarts the server to follow the settings; cheap when nothing changed.
pub fn sync(app: &AppHandle) {
    let state = app.state::<AppState>();
    let settings = state.settings().remote;
    let signature = (
        state.remote_host_name(),
        settings.port,
        settings.shared_systems.clone(),
    );
    let mut running = locked(&state.hosting.server);
    if !settings.host_enabled {
        if running.is_some() {
            tracing::info!("remote host stopped");
        }
        *running = None;
        return;
    }
    if running.as_ref().is_some_and(|r| r.matches(&signature)) {
        return;
    }
    *running = None;
    match start(app, signature.clone()) {
        Ok(host) => {
            tracing::info!(
                "remote host listening on {} (fingerprint {})",
                host.server.addr,
                host.fingerprint()
            );
            *running = Some(host);
        }
        Err(e) => {
            tracing::warn!("remote host not started: {e:#}");
            if port_taken(&e) {
                try_again_later(app);
            }
        }
    }
}

/// Another program holds the port, often for a moment only: Linux keeps the port of a connection
/// a minute after its end, and a GameUnite that is closing still has its own.
fn port_taken(e: &anyhow::Error) -> bool {
    e.downcast_ref::<std::io::Error>()
        .is_some_and(|e| e.kind() == std::io::ErrorKind::AddrInUse)
}

/// Without this, the other devices would not find this PC until the next start.
fn try_again_later(app: &AppHandle) {
    const WAIT: std::time::Duration = std::time::Duration::from_secs(10);
    if app
        .state::<AppState>()
        .hosting
        .retrying
        .swap(true, Ordering::SeqCst)
    {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(WAIT);
        app.state::<AppState>()
            .hosting
            .retrying
            .store(false, Ordering::SeqCst);
        // The settings are read again: switched off meanwhile, it stays off.
        sync(&app);
    });
}

fn start(app: &AppHandle, signature: (String, u16, Vec<String>)) -> anyhow::Result<RunningHost> {
    let dir = remote_dir(app);
    let certificate = cert::ensure(&dir, &signature.0)?;
    let path = devices_path(app);
    let pairing = Pairing::load(&path).unwrap_or_else(|e| {
        tracing::warn!("remote devices ignored: {e:#}");
        Pairing::default()
    });
    let pairing = Arc::new(Mutex::new(pairing));
    let info = info_for(app, &certificate);
    let api = Arc::new(RemoteHost {
        app: app.clone(),
        host_id: certificate.fingerprint.clone(),
    });
    let server = server::start(
        SocketAddr::from((Ipv4Addr::UNSPECIFIED, signature.1)),
        &certificate,
        pairing.clone(),
        Some(path.clone()),
        api,
    )?;
    let mdns = Mdns::new()?;
    if let Err(e) = mdns.announce(&info, signature.1, &certificate.fingerprint) {
        tracing::warn!("mDNS announcement: {e:#}");
    }
    Ok(RunningHost {
        server,
        _mdns: mdns,
        signature,
        pairing,
        devices_path: path,
    })
}

fn info_for(app: &AppHandle, certificate: &CertPaths) -> Info {
    let state = app.state::<AppState>();
    Info {
        id: certificate.fingerprint.clone(),
        name: state.remote_host_name(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        platform: std::env::consts::OS.to_string(),
        macs: crate::remote_wake::macs(),
        moonlight_app: MOONLIGHT_APP.to_string(),
    }
}

/// The host side of the protocol.
struct RemoteHost {
    app: AppHandle,
    host_id: String,
}

impl HostApi for RemoteHost {
    fn info(&self) -> Info {
        let state = self.app.state::<AppState>();
        Info {
            id: self.host_id.clone(),
            name: state.remote_host_name(),
            version: env!("CARGO_PKG_VERSION").to_string(),
            platform: std::env::consts::OS.to_string(),
            macs: crate::remote_wake::macs(),
            moonlight_app: MOONLIGHT_APP.to_string(),
        }
    }

    fn library(&self) -> Vec<LibraryItem> {
        self.app.state::<AppState>().shared_items()
    }

    fn image(&self, game: &str, kind: &str) -> Option<PathBuf> {
        let id = game.parse().ok()?;
        self.app.state::<AppState>().shared_media(id, kind)
    }

    fn play(&self, req: PlayRequest) -> Result<(), ApiError> {
        let state = self.app.state::<AppState>();
        let running = state.running_game().map(|(id, n)| (id.to_string(), n));
        let running = running.as_ref().map(|(id, n)| (id.as_str(), n.as_str()));
        gu_app::remote_host::ensure_idle(running, &req.game).map_err(ApiError::conflict)?;
        state
            .request_remote_play(&req.game, gu_core::time::now())
            .map_err(ApiError::bad_request)
    }

    fn quit(&self) -> Result<(), ApiError> {
        let state = self.app.state::<AppState>();
        // Asked for and not started yet: the next stream must not start it.
        let forgotten = state.hosting.pending_plays.clear();
        if state.request_stop() || forgotten {
            Ok(())
        } else {
            Err(ApiError::conflict("no game is running"))
        }
    }

    fn status(&self) -> Status {
        let state = self.app.state::<AppState>();
        let (running, session_started) = state.running_info();
        let streamer = gu_app::apollo::status();
        Status {
            running,
            session_started,
            last_session: state.last_session(),
            stream_app: streamer.installed.then_some(streamer.app_present),
            stream_app_id: gu_app::apollo::stream_app_id(),
            stream_app_uuid: gu_app::apollo::stream_app_uuid(),
            streamer: streamer.name,
        }
    }

    fn downloads(&self) -> DownloadsView {
        let state = self.app.state::<AppState>();
        let queue = state.downloads();
        let items = state.shared_items();
        let game_for = |key: &str| {
            items
                .iter()
                .find(|item| item.key.as_deref() == Some(key))
                .map(|item| item.id.clone())
        };
        DownloadsView {
            items: queue
                .items
                .iter()
                .map(|d| RemoteDownload::new(d, game_for(&d.key)))
                .collect(),
            completed: queue
                .completed
                .iter()
                .map(|d| RemoteDownload::new(d, game_for(&d.key)))
                .collect(),
        }
    }

    fn install(&self, game: &str) -> Result<(), ApiError> {
        let id: gu_core::GameId = game
            .parse()
            .map_err(|_| ApiError::bad_request("unknown game"))?;
        let state = self.app.state::<AppState>();
        let items = state.shared_items();
        let item = items
            .iter()
            .find(|item| item.id.parse::<gu_core::GameId>().ok() == Some(id))
            .ok_or_else(|| ApiError::bad_request("this game is not shared"))?;
        if item.installed {
            return Err(ApiError::conflict("this game is already installed"));
        }
        state.install_game(id).map_err(|e| {
            tracing::warn!("remote install of {game}: {e:#}");
            ApiError::bad_request(format!("{e:#}"))
        })?;
        let _ = self.app.emit("downloads-changed", state.downloads());
        Ok(())
    }

    fn show_code(&self, code: &str, client: &str) {
        let _ = self.app.emit(
            "remote_pairing_code",
            PairingCode {
                code: code.to_string(),
                client: client.to_string(),
            },
        );
        // Hidden, minimised or behind another window (a game in full screen): the code would be
        // shown where nobody sees it, so a system notification carries it too.
        let unseen = self
            .app
            .get_webview_window("main")
            .map(|w| {
                !w.is_visible().unwrap_or(true)
                    || w.is_minimized().unwrap_or(false)
                    || !w.is_focused().unwrap_or(true)
            })
            .unwrap_or(false);
        // Under the end-to-end bridge the window is hidden on purpose: no system notification.
        if unseen && !crate::foreground::hidden() {
            use tauri_plugin_notification::NotificationExt;
            let _ = self
                .app
                .notification()
                .builder()
                .title("GameUnite")
                .body(format!("Pairing code for {client}: {code}"))
                .show();
        }
    }

    fn moonlight_pin(&self, pin: &str, client: &str) -> Result<PinAnswer, ApiError> {
        use gu_app::streamer_web::{self, PinResult};
        let ask = || {
            let streamer = gu_app::apollo::locate()
                .map(|l| l.name)
                .unwrap_or_else(|| "Sunshine".into());
            let _ = self.app.emit(
                "remote_moonlight_pin",
                MoonlightPinAsk {
                    pin: pin.to_string(),
                    client: client.to_string(),
                    streamer,
                },
            );
            Ok(PinAnswer::AskedOnHost)
        };
        let state = self.app.state::<AppState>();
        let Some(login) = streamer_web::load(state.secrets()) else {
            return ask();
        };
        match streamer_web::send_pin(streamer_web::LOCAL_URL, &login, pin, client) {
            Ok(PinResult::Accepted) => Ok(PinAnswer::Accepted),
            Ok(PinResult::NotWaiting) => Ok(PinAnswer::NotWaiting),
            Ok(PinResult::LoginRefused) => ask(),
            Err(e) => {
                tracing::warn!("sending a Moonlight PIN to the streamer: {e:#}");
                Err(ApiError::unavailable(format!(
                    "the streamer on this PC did not answer: {e:#}"
                )))
            }
        }
    }

    fn devices_changed(&self, _devices: &[Device]) {
        let _ = self.app.emit("remote_devices_changed", ());
    }
}

/// The local endpoint of the running instance (Task 4).
struct LocalSession {
    app: AppHandle,
}

impl gu_link::local::SessionApi for LocalSession {
    fn session(&self) -> gu_link::local::SessionReply {
        use gu_link::local::SessionReply;
        let state = self.app.state::<AppState>();
        if let Some(pending) = state
            .hosting
            .pending_plays
            .take_pending(gu_core::time::now())
        {
            let id = pending.game.parse::<i64>().ok();
            // Left running by a stream that stopped: this one goes back to it until it ends.
            let is_running = || id.is_some() && state.running_game().map(|(r, _)| r) == id;
            if is_running() {
                let since = std::time::Instant::now();
                while is_running() {
                    std::thread::sleep(std::time::Duration::from_millis(500));
                }
                let played_s = since.elapsed().as_secs();
                state.hosting.pending_plays.clear();
                return SessionReply::Played { played_s };
            }
            let played_s = id
                .and_then(|id| crate::session::launch_blocking(&self.app, id).ok())
                .map(|ended| ended.duration_s.max(0) as u64)
                .unwrap_or(0);
            // A device that came back to this game asked for it again: it has just ended, and
            // must not start by itself in the next stream.
            state.hosting.pending_plays.clear();
            return SessionReply::Played { played_s };
        }
        // No game asked: the stream shows the interface, which stays until the user quits it.
        if let Some(w) = self
            .app
            .get_webview_window("main")
            .filter(|_| !crate::foreground::hidden())
        {
            let _ = w.show();
            #[cfg(desktop)]
            let _ = w.set_fullscreen(true);
        }
        crate::foreground::bring_to_front(&self.app);
        SessionReply::Ui
    }

    fn waiting(&self) -> bool {
        self.app
            .state::<AppState>()
            .hosting
            .pending_plays
            .is_waiting(gu_core::time::now())
    }
}

/// Starts the local endpoint and writes `local.json` for `--stream-session`.
pub fn start_local(app: &AppHandle) {
    let state = app.state::<AppState>();
    let mut slot = locked(&state.hosting.local_session);
    if slot.is_some() {
        return;
    }
    let mut bytes = [0u8; 32];
    {
        use rand::Rng;
        rand::rng().fill_bytes(&mut bytes);
    }
    let secret = hex::encode(bytes);
    match gu_link::local::start(&secret, Arc::new(LocalSession { app: app.clone() })) {
        Ok(handle) => {
            let info = gu_link::local::LocalInfo {
                port: handle.port,
                secret,
            };
            if let Err(e) = gu_link::local::write_info(&remote_dir(app), &info) {
                tracing::warn!("local session: {e:#}");
            }
            tracing::info!("local session on 127.0.0.1:{}", handle.port);
            *slot = Some(handle);
        }
        Err(e) => tracing::warn!("local session not started: {e:#}"),
    }
}

pub fn stop_local(app: &AppHandle) {
    let state = app.state::<AppState>();
    let handle = locked(&state.hosting.local_session).take();
    drop(handle);
    gu_link::local::remove_info(&remote_dir(app));
}
