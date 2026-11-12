//! One game at a time: its thread and the interface events.

use crate::foreground;
use crate::state::AppState;
use gu_app::cli::{parse_flags, CliCommand};
use gu_app::play::{FailureKind, LaunchFailure};
use gu_app::save_state::LaunchMode;
use tauri::{AppHandle, Emitter, Manager};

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
            } else if let Some(w) = handle.get_webview_window("main") {
                let _ = w.show();
            }
            match ended {
                Ok(ended) => {
                    tracing::info!(
                        "game ended: {} after {} s, exit code {:?}",
                        ended.name,
                        ended.duration_s,
                        ended.exit_code
                    );
                    let _ = handle.emit("game_ended", &ended);
                }
                Err(_) => {
                    // A panic must not leave the game slot occupied until a restart.
                    state.abandon_active();
                    tracing::error!("the game thread panicked: {}", thread_name);
                    let _ = handle.emit("game_abandoned", thread_name);
                }
            }
            state.wake_scraper();
        })
        .map_err(|e| LaunchFailure::new(id, &name, FailureKind::Failed, e.to_string()))?;
    Ok(())
}

/// Starts a game for a Moonlight stream and blocks until it ends (host side of R1).
pub fn launch_blocking(app: &AppHandle, id: i64) -> Result<gu_app::play::Ended, LaunchFailure> {
    let state = app.state::<AppState>();
    let (running, started) = state.begin(id, None, gu_app::save_state::LaunchMode::Play)?;
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.hide();
    }
    let _ = app.emit("game_started", &started);
    let ended = state.finish(running);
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

/// A second `gameunite` started: its launch request comes here, anything else shows the window.
pub fn on_second_instance(app: &AppHandle, argv: &[String]) {
    match parse_flags(argv.get(1..).unwrap_or_default()) {
        Ok(Some(cmd)) if !cmd.is_console() => {
            let app = app.clone();
            std::thread::spawn(move || launch_from_cli(&app, cmd));
        }
        _ => foreground::bring_to_front(app),
    }
}
