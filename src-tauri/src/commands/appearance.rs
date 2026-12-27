//! The rows of the home, the themes and the screensaver.

use super::{err, CmdResult};
use crate::events::Screensaver;
use crate::state::AppState;
use gu_app::themes::{ThemeEntry, ThemeView};
use gu_library::HomeSpec;
use tauri::{AppHandle, Manager};

#[tauri::command(async)]
pub fn screensaver(app: AppHandle) -> CmdResult<Screensaver> {
    app.state::<AppState>().screensaver().map_err(err)
}

/// Runs the screensaver scripts; the interface does not wait for them.
#[tauri::command(async)]
pub fn screensaver_event(app: AppHandle, start: bool) {
    app.state::<AppState>().screensaver_event(start);
}

#[tauri::command(async)]
pub fn home_spec(app: AppHandle) -> HomeSpec {
    app.state::<AppState>().home_spec()
}

#[tauri::command(async)]
pub fn set_home_spec(app: AppHandle, spec: HomeSpec) -> CmdResult<()> {
    app.state::<AppState>().set_home_spec(&spec).map_err(err)
}

#[tauri::command(async)]
pub fn reset_home(app: AppHandle) -> CmdResult<()> {
    app.state::<AppState>().reset_home().map_err(err)
}

#[tauri::command(async)]
pub fn themes(app: AppHandle) -> Vec<ThemeEntry> {
    app.state::<AppState>().themes()
}

#[tauri::command(async)]
pub fn theme(app: AppHandle) -> ThemeView {
    app.state::<AppState>().theme_view()
}

#[tauri::command(async)]
pub fn duplicate_theme(app: AppHandle, from: String, name: String) -> CmdResult<String> {
    app.state::<AppState>()
        .duplicate_theme(&from, &name)
        .map_err(err)
}

#[tauri::command(async)]
pub fn set_theme_value(
    app: AppHandle,
    id: String,
    path: String,
    value: serde_json::Value,
) -> CmdResult<ThemeView> {
    app.state::<AppState>()
        .set_theme_value(&id, &path, value)
        .map_err(err)
}

#[tauri::command(async)]
pub fn delete_theme(app: AppHandle, id: String) -> CmdResult<()> {
    app.state::<AppState>().delete_theme(&id).map_err(err)
}
