//! One game at a time: its thread and the interface events.

use crate::foreground;
use crate::state::AppState;
#[cfg(target_os = "android")]
use gu_app::android::ClientMemory;
#[cfg(desktop)]
use gu_app::cli::parse_flags;
use gu_app::cli::CliCommand;
#[cfg(not(target_os = "android"))]
use gu_app::moonlight::{self, Screen};
#[cfg(not(target_os = "android"))]
use gu_app::moonlight_settings;
use gu_app::network::Networks;
use gu_app::play::{Ended, FailureKind, LaunchFailure, Started};
use gu_app::remote_client;
use gu_app::remote_play::{
    self, Clock, RemoteFailure, RemoteLink, RemoteProblem, RemoteTrouble, Step, Waker,
};
#[cfg(not(target_os = "android"))]
use gu_app::remote_play::{MoonlightStream, StartError, Streamer};
use gu_app::resolve::Plan;
use gu_app::save_state::LaunchMode;
use gu_link::client::LinkClient;
use gu_link::Status;
use serde::Serialize;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};
use ts_rs::TS;

/// Starts a game, then follows it in its own thread until `game_ended`.
pub fn launch(
    app: &AppHandle,
    id: i64,
    emulator: Option<String>,
    mode: LaunchMode,
) -> Result<(), LaunchFailure> {
    let state = app.state::<AppState>();
    let (running, started) = state.begin(id, emulator.as_deref(), mode)?;
    tracing::info!(
        "game started: {} ({})",
        started.name,
        started.emulator.as_deref().unwrap_or("store")
    );
    #[cfg(desktop)]
    if !started.background && state.settings().launch.minimize_on_launch {
        if let Some(w) = app.get_webview_window("main") {
            let _ = w.minimize();
        }
    }
    let _ = app.emit("game_started", &started);
    let sleeps = !started.background && state.settings().launch.pause_interface;
    if sleeps {
        crate::sleep::enter(app);
    }
    let handle = app.clone();
    let name = started.name.clone();
    let thread_name = name.clone();
    std::thread::Builder::new()
        .name("game".into())
        .spawn(move || {
            let state = handle.state::<AppState>();
            let ended =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| state.finish(running)));
            // Awake before the window shows and before the interface hears of the end.
            crate::sleep::leave(&handle);
            if state.settings().launch.return_to_front {
                foreground::bring_to_front(&handle);
            } else {
                foreground::show_main(&handle);
            }
            match ended {
                Ok(ended) => {
                    tracing::info!(
                        "game ended: {} after {} s, exit code {:?}",
                        ended.name,
                        ended.duration_s,
                        ended.exit_code
                    );
                    #[cfg(target_os = "android")]
                    let closed_right_away = ended.quick_exit;
                    #[cfg(not(target_os = "android"))]
                    let closed_right_away = false;
                    if closed_right_away {
                        // The emulator refused the intent and came back at once (§7.2).
                        let _ = handle.emit(
                            "launch_failed",
                            gu_app::android::closed_right_away(ended.id, &ended.name),
                        );
                    } else {
                        let _ = handle.emit("game_ended", &ended);
                    }
                }
                Err(_) => {
                    // A panic must not leave the game slot occupied until a restart.
                    state.abandon_active();
                    tracing::error!("the game thread panicked: {}", thread_name);
                    let _ = handle.emit("game_abandoned", thread_name);
                }
            }
            state.wake_scraper();
            // The scan on the way back was skipped: the game was still counted as running.
            #[cfg(target_os = "android")]
            crate::commands::library::rescan(handle.clone());
        })
        .map_err(|e| LaunchFailure::new(id, &name, FailureKind::Failed, e.to_string()))?;
    Ok(())
}

/// Starts a game for a Moonlight stream and blocks until it ends (host side of R1).
pub fn launch_blocking(app: &AppHandle, id: i64) -> Result<gu_app::play::Ended, LaunchFailure> {
    let state = app.state::<AppState>();
    let (running, started) = state
        .begin(id, None, gu_app::save_state::LaunchMode::Play)
        .inspect_err(|f| tracing::warn!("streamed launch of {}: {}", f.name, f.message))?;
    tracing::info!("streamed game started: {}", started.name);
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.hide();
    }
    let _ = app.emit("game_started", &started);
    let ended = state.finish(running);
    tracing::info!(
        "streamed game ended: {} after {} s, exit code {:?}",
        ended.name,
        ended.duration_s,
        ended.exit_code
    );
    let _ = app.emit("game_ended", &ended);
    Ok(ended)
}

/// `--launch` / `--continue`, at startup or from a second instance.
pub fn launch_from_cli(app: &AppHandle, cmd: CliCommand) {
    let id = match app.state::<AppState>().launch_id_for(&cmd) {
        Ok(id) => id,
        Err(e) => {
            tracing::warn!("{e:#}");
            foreground::bring_to_front(app);
            let _ = app.emit("toast", format!("{e:#}"));
            return;
        }
    };
    let mode = match cmd {
        CliCommand::Continue => LaunchMode::Continue,
        _ => LaunchMode::Play,
    };
    if let Err(f) = launch(app, id, None, mode) {
        tracing::warn!("launch of {} failed: {}", f.name, f.message);
        foreground::bring_to_front(app);
        let _ = app.emit("launch_failed", &f);
    }
}

/// One step of the connecting card on the client.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RemoteLaunchEvent {
    #[ts(type = "number")]
    pub id: i64,
    pub name: String,
    pub host: String,
    pub state: Step,
}

struct LinkAdapter {
    client: LinkClient,
    networks: Networks,
    /// The host's id, and its address.
    id: String,
    ip: std::net::IpAddr,
    /// The network was remembered: once is enough for a launch.
    noted: std::cell::Cell<bool>,
}

impl RemoteLink for LinkAdapter {
    fn is_up(&self) -> bool {
        let up = self.client.info().is_ok();
        if up && !self.noted.replace(true) {
            self.networks.answered(&self.id, self.ip);
        }
        up
    }

    fn play(&self, game: &str) -> Result<(), String> {
        self.client.play(game).map_err(|e| format!("{e:#}"))
    }

    fn status(&self) -> Option<Status> {
        self.client.status().ok()
    }

    fn elsewhere(&self) -> bool {
        self.networks.elsewhere(&self.id, self.ip)
    }

    fn quit(&self) {
        if let Err(e) = self.client.quit() {
            tracing::info!("closing the game on the host: {e:#}");
        }
    }
}

struct WakeAdapter {
    macs: Vec<String>,
    ip: std::net::IpAddr,
}

impl Waker for WakeAdapter {
    fn wake(&self) -> Result<(), String> {
        if self.macs.is_empty() {
            return Err("the host has no MAC address: Wake-on-LAN is impossible".into());
        }
        let targets = gu_link::wake::targets(self.ip);
        for mac in &self.macs {
            gu_link::wake::send(mac, &targets).map_err(|e| e.to_string())?;
        }
        Ok(())
    }
}

#[cfg(not(target_os = "android"))]
struct MoonlightAdapter {
    moonlight: moonlight::Moonlight,
    /// The host's address, as Moonlight is given it.
    host: String,
    screen: Option<Screen>,
    pass_resolution: bool,
}

#[cfg(not(target_os = "android"))]
impl Streamer for MoonlightAdapter {
    fn start(&self) -> Result<Box<dyn MoonlightStream>, StartError> {
        let settings = moonlight_settings::Installed(&self.moonlight.kind);
        let (program, args) = self.moonlight.command(
            &self.host,
            gu_app::remote_host::MOONLIGHT_APP,
            moonlight_settings::stream_mode(&settings, self.screen),
            self.pass_resolution,
            moonlight_settings::bitrate(&settings),
        );
        tracing::info!("stream: moonlight {}", args.join(" "));
        let child = std::process::Command::new(&program)
            .args(&args)
            .spawn()
            .map_err(|e| format!("starting {}: {e}", program.display()))?;
        Ok(Box::new(MoonlightProcess { child }))
    }

    fn answers(&self) -> bool {
        self.host.parse().is_ok_and(remote_client::streamer_answers)
    }

    fn refresh_app(&self, expected: Option<i64>) -> bool {
        moonlight_settings::refresh_app(
            &self.moonlight,
            &self.host,
            gu_app::remote_host::MOONLIGHT_APP,
            expected,
        )
    }
}

#[cfg(not(target_os = "android"))]
struct MoonlightProcess {
    child: std::process::Child,
}

#[cfg(not(target_os = "android"))]
impl MoonlightStream for MoonlightProcess {
    fn exited(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(Some(_)) | Err(_))
    }

    fn stop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// The Moonlight host behind a paired GameUnite host: its UUID and name, from `/serverinfo`.
#[cfg(target_os = "android")]
fn moonlight_host(addr: std::net::SocketAddr) -> Result<gu_app::android::MoonlightHost, String> {
    let url = format!(
        "http://{}:{}/serverinfo",
        addr.ip(),
        remote_client::GAMESTREAM_HTTP_PORT
    );
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(3))
        .build()
        .map_err(|e| e.to_string())?;
    let body = client
        .get(&url)
        .send()
        .and_then(|r| r.error_for_status())
        .and_then(|r| r.text())
        .map_err(|e| format!("{url}: {e}"))?;
    gu_app::android::parse_serverinfo(&body).ok_or_else(|| format!("{url} has no uniqueid"))
}

struct RealClock(Instant);

impl Clock for RealClock {
    fn sleep(&self, d: Duration) {
        std::thread::sleep(d);
    }

    fn now_ms(&self) -> u64 {
        self.0.elapsed().as_millis() as u64
    }
}

/// Plays `id` on its paired host through Moonlight, following the stream here.
pub fn launch_remote(app: &AppHandle, id: i64) -> Result<(), LaunchFailure> {
    start_remote(app, id).map_err(|f| {
        f.on_host(RemoteProblem {
            trouble: RemoteTrouble::Other,
            host: String::new(),
            client: STREAM_CLIENT.into(),
            next: None,
        })
    })
}

/// The application that streams here, unless this device has another.
const STREAM_CLIENT: &str = "Moonlight";

/// A game asked of its host did not start: the launch screen closes, the error one opens.
fn remote_failed(app: &AppHandle, id: i64, name: &str, problem: RemoteProblem, f: RemoteFailure) {
    let _ = app.emit(
        "remote_launch_step",
        RemoteLaunchEvent {
            id,
            name: name.to_string(),
            host: problem.host.clone(),
            state: Step::Failed {
                reason: f.reason.clone(),
                fix: f.fix.clone(),
            },
        },
    );
    // The host's own words complete a sentence of the interface; the rest stands alone.
    let message = if matches!(f.trouble, RemoteTrouble::Refused | RemoteTrouble::Busy) {
        f.fix
    } else {
        format!("{}. {}", f.reason, f.fix)
    };
    let _ = app.emit(
        "launch_failed",
        LaunchFailure::new(id, name, FailureKind::Failed, message).on_host(problem),
    );
}

fn start_remote(app: &AppHandle, id: i64) -> Result<(), LaunchFailure> {
    let state = app.state::<AppState>();
    let (target, stop) = state.begin_remote(id)?;
    let Plan::Remote { host, game } = target.plan.clone() else {
        state.finish_remote();
        return Err(LaunchFailure::new(
            id,
            &target.name,
            FailureKind::Failed,
            "this game is not shared by a host",
        ));
    };
    let hosts = remote_client::load_hosts(&state.paths.config_dir.join("remote"));
    let Some(paired) = hosts.into_iter().find(|h| h.id == host) else {
        state.finish_remote();
        return Err(LaunchFailure::new(
            id,
            &target.name,
            FailureKind::Failed,
            "the host is not paired any more",
        ));
    };
    let started = Started {
        id,
        name: target.name.clone(),
        emulator: Some("Moonlight".into()),
        background: false,
        messages: Vec::new(),
    };
    // First, so that the interface goes straight to the launch screen.
    let _ = app.emit(
        "remote_launch_step",
        RemoteLaunchEvent {
            id,
            name: target.name.clone(),
            host: paired.name.clone(),
            state: Step::Connecting,
        },
    );
    let _ = app.emit("game_started", &started);
    tracing::info!("remote launch: {} on {}", target.name, paired.name);
    let handle = app.clone();
    let name = target.name.clone();
    let spawn_name = name.clone();
    let host_name = paired.name.clone();
    std::thread::Builder::new()
        .name("remote-game".into())
        .spawn(move || {
            let state = handle.state::<AppState>();
            let link =
                remote_client::client_for_timeout(&paired, state.secrets(), Duration::from_secs(2));
            // Every failure frees the slot first: the error screen's button may launch again.
            let fail = |f: RemoteFailure, client: &str, next: Option<&str>| {
                state.finish_remote();
                let problem = RemoteProblem {
                    trouble: f.trouble,
                    host: host_name.clone(),
                    client: client.into(),
                    next: next.map(str::to_string),
                };
                remote_failed(&handle, id, &name, problem, f);
            };
            let client = match link {
                Ok(c) => c,
                Err(e) => {
                    let f = RemoteFailure {
                        trouble: RemoteTrouble::Other,
                        reason: "The host refused the connection".into(),
                        fix: format!("{e:#}"),
                    };
                    return fail(f, STREAM_CLIENT, None);
                }
            };
            #[cfg(not(target_os = "android"))]
            let streamer = {
                let settings = state.settings();
                // The screen GameUnite is on, not its window: Moonlight fills the screen.
                let screen = handle
                    .get_webview_window("main")
                    .and_then(|w| w.current_monitor().ok().flatten())
                    .map(|m| *m.size())
                    .filter(|s| s.width > 0 && s.height > 0)
                    .map(|s| {
                        let (width, height) = moonlight::full_screen(
                            moonlight::Platform::current(),
                            s.width,
                            s.height,
                        );
                        Screen {
                            width,
                            height,
                            fps: 60,
                        }
                    });
                // The user's Moonlight, else GameUnite's copy, else installed now.
                let found = state
                    .http()
                    .and_then(|http| moonlight::ensure(&state.paths, http.as_ref()));
                let moon = match found {
                    Ok((m, _)) => m,
                    Err(e) => {
                        let f = RemoteFailure {
                            trouble: RemoteTrouble::NoClient,
                            reason: "Moonlight is not installed".into(),
                            fix: e
                                .downcast_ref::<moonlight::NotInstalled>()
                                .map(|n| n.hint.to_string())
                                .unwrap_or_else(|| {
                                    format!("GameUnite could not install it: {e:#}")
                                }),
                        };
                        return fail(f, STREAM_CLIENT, None);
                    }
                };
                let host_addr = paired
                    .socket_addr()
                    .map(|a| a.ip().to_string())
                    .unwrap_or_else(|_| paired.addr.clone());
                MoonlightAdapter {
                    moonlight: moon,
                    host: host_addr,
                    screen,
                    pass_resolution: settings.remote.pass_resolution,
                }
            };
            #[cfg(target_os = "android")]
            let remote_dir = state.paths.config_dir.join("remote");
            #[cfg(target_os = "android")]
            let installed = crate::commands::android::host_env(handle.clone()).installed_packages();
            #[cfg(target_os = "android")]
            let memory = ClientMemory::load(&remote_dir);
            #[cfg(target_os = "android")]
            let stream_client = memory.choose(&installed);
            #[cfg(target_os = "android")]
            let streamer = {
                let other = |reason: &str, fix: String| RemoteFailure {
                    trouble: RemoteTrouble::Other,
                    reason: reason.into(),
                    fix,
                };
                let Some(signal) = state.remote_signal() else {
                    let f = other(
                        "The stream cannot start",
                        "no remote session is active".into(),
                    );
                    return fail(f, STREAM_CLIENT, None);
                };
                let addr = match paired.socket_addr() {
                    Ok(addr) => addr,
                    Err(e) => {
                        let f = other("The host address is invalid", format!("{e:#}"));
                        return fail(f, STREAM_CLIENT, None);
                    }
                };
                tracing::info!(
                    "stream: {}",
                    stream_client.map_or("no application", |c| c.package)
                );
                gu_app::android::MoonlightStreamer::new(
                    crate::commands::android::intent_host(handle.clone()),
                    stream_client,
                    Box::new(move || moonlight_host(addr)),
                    gu_app::remote_host::MOONLIGHT_APP,
                    signal,
                )
                .remembering(&remote_dir, &paired.id)
            };
            let ip = paired
                .socket_addr()
                .map(|a| a.ip())
                .unwrap_or(std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST));
            let waker = WakeAdapter {
                macs: paired.macs.clone(),
                ip,
            };
            let link = LinkAdapter {
                client,
                networks: state.networks(),
                id: paired.id.clone(),
                ip,
                noted: std::cell::Cell::new(false),
            };
            let clock = RealClock(Instant::now());
            let cancel = Arc::clone(&stop);
            let mut on_step = |step: &Step| {
                let _ = handle.emit(
                    "remote_launch_step",
                    RemoteLaunchEvent {
                        id,
                        name: name.clone(),
                        host: host_name.clone(),
                        state: step.clone(),
                    },
                );
            };
            let outcome = remote_play::run(
                remote_play::RemoteRun {
                    link: &link,
                    waker: &waker,
                    streamer: &streamer,
                    clock: &clock,
                    host_name: &host_name,
                    game: &game,
                    game_name: &name,
                    cancel: cancel.as_ref(),
                },
                &mut on_step,
            );
            state.finish_remote();
            match &outcome {
                remote_play::Outcome::Played(s) => {
                    tracing::info!("remote game ended: {name} after {s} s");
                }
                remote_play::Outcome::Failed(f) => {
                    tracing::warn!("remote launch of {name}: {}. {}", f.reason, f.fix);
                }
                remote_play::Outcome::Cancelled => {
                    tracing::info!("remote launch of {name} cancelled");
                }
            }
            match outcome {
                remote_play::Outcome::Played(played) => {
                    #[cfg(target_os = "android")]
                    if let Some(c) = stream_client {
                        ClientMemory::worked(c).save(&remote_dir);
                    }
                    state.sync_remote_hosts();
                    let total = state
                        .game(id)
                        .ok()
                        .flatten()
                        .map(|d| d.summary.playtime_s)
                        .unwrap_or(played as i64)
                        .max(played as i64);
                    let ended = Ended {
                        id,
                        name: name.clone(),
                        emulator: Some("Moonlight".into()),
                        duration_s: played as i64,
                        playtime_s: total,
                        exit_code: None,
                        quick_exit: false,
                        log_tail: Vec::new(),
                        log_path: None,
                        messages: Vec::new(),
                        alternatives: Vec::new(),
                    };
                    let _ = handle.emit("game_ended", &ended);
                }
                remote_play::Outcome::Failed(f) => {
                    #[cfg(not(target_os = "android"))]
                    let (client, next) = (STREAM_CLIENT, None);
                    #[cfg(target_os = "android")]
                    let (client, next) = {
                        let next = stream_client
                            .filter(|_| f.trouble == RemoteTrouble::NotStarted)
                            .and_then(|c| memory.after_failure(c, &installed));
                        if let Some(next) = next {
                            ClientMemory::next(next).save(&remote_dir);
                        }
                        (
                            stream_client.map_or(STREAM_CLIENT, |c| c.name),
                            next.map(|c| c.name),
                        )
                    };
                    fail(f, client, next);
                }
                remote_play::Outcome::Cancelled => {}
            }
        })
        .map_err(|e| {
            state.finish_remote();
            LaunchFailure::new(id, &spawn_name, FailureKind::Failed, e.to_string())
        })?;
    Ok(())
}

/// A second `gameunite` started: its launch request comes here, anything else shows the window.
#[cfg(desktop)]
pub fn on_second_instance(app: &AppHandle, argv: &[String]) {
    match parse_flags(argv.get(1..).unwrap_or_default()) {
        Ok(Some(cmd)) if !cmd.is_console() => {
            let app = app.clone();
            std::thread::spawn(move || launch_from_cli(&app, cmd));
        }
        _ => foreground::bring_to_front(app),
    }
}
