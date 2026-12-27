//! The window, the folders, the updates of GameUnite and what this device can do.

use super::{err, CmdResult};
#[cfg(desktop)]
use crate::events::UpdateInfo;
use crate::events::{About, EventScripts, ScriptReport};
use crate::state::AppState;
use tauri::{AppHandle, Manager};

/// Menu › Quit and B on the home tabs: ends GameUnite through `RunEvent::Exit`, which closes
/// the running session and the remote server. Closing the window from the interface needed a
/// window permission the main window never had, and the button did nothing on every desktop.
#[tauri::command]
pub fn quit_app(app: AppHandle) {
    app.exit(0);
}

/// The interface is ready: shows the window, in full screen when the settings ask for it.
#[tauri::command]
pub fn show_main_window(app: AppHandle) {
    crate::foreground::show_main(&app);
}

/// Opens the log shown on the launch error screen (only that file).
#[tauri::command(async)]
pub fn open_log(app: AppHandle) -> CmdResult<()> {
    let path = app
        .state::<AppState>()
        .last_log()
        .ok_or_else(|| "no log".to_string())?;
    gu_launcher::open_uri(&path.to_string_lossy())
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub fn event_scripts(app: AppHandle) -> Vec<EventScripts> {
    app.state::<AppState>().event_scripts()
}

#[tauri::command(async)]
pub fn test_event(app: AppHandle, event: String) -> CmdResult<Vec<ScriptReport>> {
    app.state::<AppState>().test_event(&event).map_err(err)
}

#[tauri::command(async)]
pub fn about(app: AppHandle) -> About {
    app.state::<AppState>().about()
}

/// What the interface may show on this platform (spec macOS/Android section 4.4).
#[tauri::command(async)]
pub fn capabilities() -> gu_app::capabilities::Capabilities {
    gu_app::capabilities::Capabilities::of(gu_core::platform::current())
}

#[tauri::command(async)]
pub fn open_folder(app: AppHandle, which: String) -> CmdResult<()> {
    let p = app.state::<AppState>().folder(&which).map_err(err)?;
    gu_launcher::open_uri(&p.to_string_lossy())
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[cfg(desktop)]
#[tauri::command]
pub async fn check_update(app: AppHandle) -> CmdResult<Option<UpdateInfo>> {
    crate::updates::check(&app).await
}

#[cfg(desktop)]
#[tauri::command]
pub async fn install_update(app: AppHandle) -> CmdResult<()> {
    crate::updates::install(&app).await
}

#[tauri::command(async)]
pub fn open_path(app: AppHandle, path: String) -> CmdResult<()> {
    app.state::<AppState>().open_path(&path).map_err(err)
}
