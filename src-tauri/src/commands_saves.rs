//! Continue / New game: the resume state shown on the game page (spec §7.1).

use crate::state::AppState;
use gu_app::save_state::ResumeInfo;
use tauri::Manager;

#[tauri::command(async)]
pub fn resume_state(app: tauri::AppHandle, id: i64) -> Result<Option<ResumeInfo>, String> {
    app.state::<AppState>()
        .resume_state(id)
        .map_err(|e| format!("{e:#}"))
}
