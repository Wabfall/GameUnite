//! RetroAchievements.

use super::{blocking, err, CmdResult};
use crate::state::AppState;
use tauri::{AppHandle, Manager};

#[tauri::command(async)]
pub fn cheevos_account(app: AppHandle) -> Option<String> {
    app.state::<AppState>().cheevos_account()
}

#[tauri::command]
pub async fn cheevos_login(
    app: AppHandle,
    user: String,
    key: String,
    password: String,
) -> CmdResult<()> {
    blocking(move || {
        app.state::<AppState>()
            .cheevos_login(&user, &key, &password)
            .map_err(err)
    })
    .await
}

#[tauri::command(async)]
pub fn cheevos_logout(app: AppHandle) -> CmdResult<()> {
    app.state::<AppState>().cheevos_logout().map_err(err)
}

#[tauri::command]
pub async fn game_cheevos(
    app: AppHandle,
    id: i64,
    force: bool,
) -> CmdResult<Option<gu_cheevos::api::GameProgress>> {
    blocking(move || app.state::<AppState>().game_cheevos(id, force).map_err(err)).await
}

#[tauri::command]
pub async fn cheevos_badge(app: AppHandle, url: String) -> CmdResult<String> {
    blocking(move || app.state::<AppState>().cheevos_badge(&url).map_err(err)).await
}
