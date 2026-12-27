//! Tauri commands of the stores lane (D2): Epic and GOG sign-in for installs.

use super::blocking;
use super::{err, CmdResult};
use crate::auth_window;
use crate::state::AppState;
use gu_pcgames::Store;
use tauri::{AppHandle, Manager as _};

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
    crate::commands::library::start_import(app);
    Ok(())
}

/// The page to open on a phone (the QR would encode this URL).
#[tauri::command]
pub fn store_login_url(store: String) -> CmdResult<String> {
    match auth_window::store_of(&store)? {
        Store::Epic => Ok(gu_app::store_auth::epic_login_url()),
        Store::Gog => Ok(gu_app::store_auth::gog_login_url()),
        _ => Err("sign-in is for Epic and GOG only".into()),
    }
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

#[derive(serde::Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct StoresStatus {
    pub steam_connected: bool,
    pub steam_id: Option<String>,
    /// Unix seconds of the last successful Steam refresh.
    #[ts(type = "number | null")]
    pub steam_refreshed_at: Option<i64>,
    pub steam_owned: usize,
    pub gog_galaxy: bool,
    pub legendary: bool,
    /// D2: signed in through Legendary / gogdl (installs inside GameUnite).
    pub epic_connected: bool,
    pub gog_connected: bool,
}

#[tauri::command(async)]
pub fn stores_status(app: AppHandle) -> StoresStatus {
    app.state::<AppState>().stores_status()
}

/// Saves the key, asks Steam once (so a wrong key or a private profile is reported now),
/// then starts an import.
#[tauri::command]
pub async fn steam_connect(
    app: AppHandle,
    key: String,
    account: Option<String>,
) -> CmdResult<usize> {
    let state_app = app.clone();
    let n = blocking(move || {
        state_app
            .state::<AppState>()
            .steam_connect(&key, account.as_deref())
            .map_err(err)
    })
    .await?;
    super::library::start_import(app);
    Ok(n)
}

#[tauri::command]
pub async fn steam_disconnect(app: AppHandle) -> CmdResult<()> {
    let state_app = app.clone();
    blocking(move || {
        state_app
            .state::<AppState>()
            .steam_disconnect()
            .map_err(err)
    })
    .await?;
    super::library::start_import(app);
    Ok(())
}

#[tauri::command(async)]
pub fn install_store_game(app: AppHandle, id: i64) -> CmdResult<()> {
    app.state::<AppState>().install_store_game(id).map_err(err)
}
