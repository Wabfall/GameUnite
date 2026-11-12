//! Tauri commands of the stores lane (D2): Epic and GOG sign-in for installs.

use crate::auth_window;
use crate::state::AppState;
use gu_pcgames::Store;
use tauri::{AppHandle, Manager as _};

type CmdResult<T> = Result<T, String>;

fn err(e: anyhow::Error) -> String {
    tracing::warn!("{e:#}");
    format!("{e:#}")
}

/// Opens the store's sign-in window and returns once signed in (or cancelled).
#[tauri::command(async)]
pub async fn store_connect(app: AppHandle, store: String) -> CmdResult<()> {
    let store = auth_window::store_of(&store)?;
    tauri::async_runtime::spawn_blocking(move || auth_window::connect(&app, store))
        .await
        .map_err(|e| e.to_string())?
}

/// The phone fallback: a code typed on the on-screen keyboard.
#[tauri::command(async)]
pub async fn store_connect_code(app: AppHandle, store: String, code: String) -> CmdResult<()> {
    let store = auth_window::store_of(&store)?;
    let app2 = app.clone();
    let r = tauri::async_runtime::spawn_blocking(move || {
        app2.state::<AppState>()
            .store_connect_code(store, &code)
            .map_err(err)
    })
    .await
    .map_err(|e| e.to_string())?;
    r?;
    crate::commands::start_import(app);
    Ok(())
}

#[tauri::command(async)]
pub async fn store_disconnect(app: AppHandle, store: String) -> CmdResult<()> {
    let store: Store = auth_window::store_of(&store)?;
    let app2 = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        app2.state::<AppState>()
            .store_disconnect(store)
            .map_err(err)
    })
    .await
    .map_err(|e| e.to_string())?
}
