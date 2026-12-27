//! Local game folders are watched after the first import; a change starts an import.

use crate::state::AppState;
use tauri::{AppHandle, Manager};

/// (Re)starts the folder watcher from the current settings and roots.
pub fn restart(app: &AppHandle) {
    let (roots, dirs, minutes) = app.state::<AppState>().folder_watch();
    let handle = app.clone();
    let watcher = gu_app::watch::start(&roots, dirs, minutes, move |_changed| {
        crate::commands::library::start_import(handle.clone());
    });
    app.state::<AppState>().replace_rom_watch(Some(watcher));
}
