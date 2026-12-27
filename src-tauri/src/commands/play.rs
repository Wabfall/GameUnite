//! Starting a game, and what it is started with.

use super::{err, CmdResult};
use crate::state::AppState;
use gu_app::play::LaunchFailure;
use gu_app::resolve::EmulatorChoice;
use tauri::{AppHandle, Manager};

#[tauri::command(async)]
pub fn launch(
    app: AppHandle,
    id: i64,
    emulator: Option<String>,
    mode: Option<gu_app::save_state::LaunchMode>,
    location: Option<gu_app::resolve::PlayLocation>,
) -> Result<(), LaunchFailure> {
    let place = location.unwrap_or_else(|| {
        let state = app.state::<AppState>();
        let prefer = state.settings().remote.prefer;
        match state.game(id).ok().flatten() {
            Some(d) => gu_app::resolve::play_from(
                d.play_from.as_deref(),
                prefer,
                d.remote.map(|r| r.alt),
                d.local_runner.is_some(),
            ),
            None => prefer,
        }
    });
    if place == gu_app::resolve::PlayLocation::Remote {
        return crate::session::launch_remote(&app, id);
    }
    crate::session::launch(&app, id, emulator, mode.unwrap_or_default())
}

/// Plays a game on its paired host through Moonlight.
#[tauri::command(async)]
pub fn launch_remote(app: AppHandle, id: i64) -> Result<(), LaunchFailure> {
    crate::session::launch_remote(&app, id)
}

/// Closes the running game, as the exit combo does. False when no game runs.
#[tauri::command(async)]
pub fn stop_game(app: AppHandle) -> bool {
    let ok = app.state::<AppState>().request_stop();
    if ok {
        tracing::info!("closing the game (asked by the interface)");
    }
    ok
}

#[tauri::command(async)]
pub fn emulator_choice(app: AppHandle, id: i64) -> CmdResult<Option<EmulatorChoice>> {
    app.state::<AppState>().emulator_choice(id).map_err(err)
}

#[tauri::command(async)]
pub fn set_game_emulator(app: AppHandle, id: i64, label: Option<String>) -> CmdResult<()> {
    app.state::<AppState>()
        .set_game_emulator(id, label.as_deref())
        .map_err(err)
}

#[tauri::command(async)]
pub fn system_emulator_choice(app: AppHandle, system: String) -> CmdResult<Option<EmulatorChoice>> {
    app.state::<AppState>()
        .system_emulator_choice(&system)
        .map_err(err)
}

#[tauri::command(async)]
pub fn set_system_emulator(app: AppHandle, system: String, label: Option<String>) -> CmdResult<()> {
    app.state::<AppState>()
        .set_system_emulator(&system, label.as_deref())
        .map_err(err)
}

#[tauri::command(async)]
pub fn quality_info(app: AppHandle) -> CmdResult<gu_app::quality::QualityInfo> {
    let state = app.state::<AppState>();
    Ok(gu_app::quality::quality_info(
        &gu_quality::hardware::Probe,
        &state.paths.cache_dir.join("display-target.json"),
        &state.settings().quality,
        0,
    ))
}

#[tauri::command(async)]
pub fn game_quality(app: AppHandle, id: i64) -> CmdResult<gu_library::GameQuality> {
    app.state::<AppState>().game_quality(id).map_err(err)
}

#[tauri::command(async)]
pub fn set_game_quality(app: AppHandle, id: i64, q: gu_library::GameQuality) -> CmdResult<()> {
    app.state::<AppState>()
        .set_game_quality(id, &q)
        .map_err(err)
}

#[tauri::command(async)]
pub fn game_quality_options(
    app: AppHandle,
    id: i64,
) -> CmdResult<gu_app::quality::GameQualityOptions> {
    app.state::<AppState>()
        .game_quality_options(id)
        .map_err(err)
}

#[tauri::command(async)]
pub fn discs(app: AppHandle, id: i64) -> CmdResult<Vec<String>> {
    app.state::<AppState>().discs(id).map_err(err)
}

#[tauri::command(async)]
pub fn set_disc(app: AppHandle, id: i64, disc: Option<String>) -> CmdResult<()> {
    app.state::<AppState>()
        .set_disc(id, disc.as_deref())
        .map_err(err)
}

/// "Play from" on a game's page: kept for this game.
#[tauri::command(async)]
pub fn set_play_from(
    app: AppHandle,
    id: i64,
    location: Option<gu_app::resolve::PlayLocation>,
) -> CmdResult<()> {
    app.state::<AppState>()
        .set_play_from(id, location)
        .map_err(err)
}
