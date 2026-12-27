//! Settings, modes, controllers and keys.

use super::{err, CmdResult};
use crate::events::{InputMap, ModeChange, ModeView, PadChanged, SettingsChanged, UiSettings};
use crate::state::AppState;
use gu_app::settings::{Settings, UiMode};
use tauri::{AppHandle, Manager};

#[tauri::command(async)]
pub fn ui_settings(app: AppHandle) -> UiSettings {
    app.state::<AppState>().ui_settings()
}

#[tauri::command(async)]
pub fn pad_state(app: AppHandle) -> Option<PadChanged> {
    app.state::<AppState>().pad_state()
}

#[tauri::command(async)]
pub fn mode_state(app: AppHandle) -> ModeView {
    app.state::<AppState>().mode_view()
}

#[tauri::command(async)]
pub fn set_mode(app: AppHandle, mode: String, code: Option<Vec<String>>) -> CmdResult<ModeChange> {
    let mode = UiMode::parse(&mode).ok_or_else(|| format!("unknown mode {mode}"))?;
    app.state::<AppState>().set_mode(mode, code).map_err(err)
}

#[tauri::command(async)]
pub fn set_code(app: AppHandle, code: Vec<String>) -> CmdResult<()> {
    app.state::<AppState>().set_code(code).map_err(err)
}

#[tauri::command(async)]
pub fn settings_get(app: AppHandle) -> Settings {
    app.state::<AppState>().settings()
}

/// One setting by its path; starts an import when the sources or consoles changed.
#[tauri::command(async)]
pub fn settings_set(
    app: AppHandle,
    path: String,
    value: serde_json::Value,
) -> CmdResult<SettingsChanged> {
    let r = app
        .state::<AppState>()
        .settings_set(&path, value)
        .map_err(err)?;
    crate::remote::sync(&app);
    if r.reimport {
        super::library::start_import(app.clone());
    }
    Ok(r)
}

#[tauri::command(async)]
pub fn settings_reset(app: AppHandle) -> CmdResult<SettingsChanged> {
    let r = app.state::<AppState>().settings_reset().map_err(err)?;
    crate::remote::sync(&app);
    if r.reimport {
        super::library::start_import(app.clone());
    }
    Ok(r)
}

#[tauri::command(async)]
pub fn input_map(app: AppHandle) -> InputMap {
    app.state::<AppState>().input_map()
}

#[tauri::command(async)]
pub fn input_capture(app: AppHandle, on: bool) {
    app.state::<AppState>().set_capture(on);
}

#[tauri::command(async)]
pub fn remap_pad(app: AppHandle, kind: String, action: String, btn: String) -> CmdResult<InputMap> {
    app.state::<AppState>()
        .remap_pad(&kind, &action, &btn)
        .map_err(err)
}

#[tauri::command(async)]
pub fn reset_pad(app: AppHandle, kind: String) -> CmdResult<InputMap> {
    app.state::<AppState>().reset_pad(&kind).map_err(err)
}

#[tauri::command(async)]
pub fn pads(app: AppHandle) -> Vec<gu_pads::Player> {
    app.state::<AppState>().players()
}

#[tauri::command(async)]
pub fn set_player_one(app: AppHandle, key: String) -> CmdResult<Vec<gu_pads::Player>> {
    app.state::<AppState>().set_player_one(&key).map_err(err)
}
