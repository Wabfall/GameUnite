//! Tauri commands of the installs lane (D1/D2): the queue, install and uninstall.

use crate::downloads::InstallTarget;
use crate::state::AppState;
use gu_downloads::Queue;
use tauri::{AppHandle, Emitter, Manager};

type CmdResult<T> = Result<T, String>;

fn err(e: anyhow::Error) -> String {
    tracing::warn!("{e:#}");
    format!("{e:#}")
}

fn changed(app: &AppHandle, q: Queue) {
    let _ = app.emit("downloads-changed", q);
}

#[tauri::command(async)]
pub fn downloads(app: AppHandle) -> Queue {
    app.state::<AppState>().downloads()
}

/// Queues the install and opens the store's window; gives the queue back.
#[tauri::command(async)]
pub fn install_game(app: AppHandle, id: i64) -> CmdResult<Queue> {
    app.state::<AppState>().install_game(id).map_err(err)?;
    let q = app.state::<AppState>().downloads();
    changed(&app, q.clone());
    Ok(q)
}

/// Queues the update of an Epic / GOG game installed by the tools (D2).
#[tauri::command(async)]
pub fn update_game(app: AppHandle, id: i64) -> CmdResult<Queue> {
    app.state::<AppState>().update_game(id).map_err(err)?;
    let q = app.state::<AppState>().downloads();
    changed(&app, q.clone());
    Ok(q)
}

#[tauri::command(async)]
pub fn download_move_to_front(app: AppHandle, key: String) -> CmdResult<Queue> {
    app.state::<AppState>().move_download_to_front(&key);
    let q = app.state::<AppState>().downloads();
    changed(&app, q.clone());
    Ok(q)
}

/// D1: only the line goes; Steam keeps downloading.
#[tauri::command(async)]
pub fn download_remove(app: AppHandle, key: String) -> CmdResult<Queue> {
    app.state::<AppState>().remove_download(&key);
    let q = app.state::<AppState>().downloads();
    changed(&app, q.clone());
    Ok(q)
}

#[tauri::command(async)]
pub fn download_pause(app: AppHandle, key: String) -> CmdResult<Queue> {
    app.state::<AppState>().pause_download(&key);
    let q = app.state::<AppState>().downloads();
    changed(&app, q.clone());
    Ok(q)
}

#[tauri::command(async)]
pub fn download_resume(app: AppHandle, key: String) -> CmdResult<Queue> {
    app.state::<AppState>().resume_download(&key);
    let q = app.state::<AppState>().downloads();
    changed(&app, q.clone());
    Ok(q)
}

/// "Manage in Steam": opens its downloads page.
#[tauri::command(async)]
pub fn manage_download(app: AppHandle, key: String) -> CmdResult<()> {
    app.state::<AppState>().manage_download(&key).map_err(err)
}

#[tauri::command(async)]
pub fn install_target(app: AppHandle, id: i64) -> CmdResult<InstallTarget> {
    app.state::<AppState>().install_target(id).map_err(err)
}

#[tauri::command(async)]
pub fn uninstall_game(app: AppHandle, id: i64) -> CmdResult<()> {
    app.state::<AppState>().uninstall_game(id).map_err(err)
}

/// The install panel's "change folder" (Y): next installs of this store go there.
#[tauri::command(async)]
pub fn set_library_dir(app: AppHandle, store: String, folder: String) -> CmdResult<()> {
    let store = match store.as_str() {
        "epic" => gu_pcgames::Store::Epic,
        "gog" => gu_pcgames::Store::Gog,
        other => return Err(format!("unknown store {other}")),
    };
    app.state::<AppState>()
        .set_library_dir(store, &folder)
        .map_err(err)
}
