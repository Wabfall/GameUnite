//! Updates (spec §13): switched on at task 11.

use crate::events::UpdateInfo;
use tauri::AppHandle;

pub async fn check(_app: &AppHandle) -> Result<Option<UpdateInfo>, String> {
    Err("updates_off".into())
}

pub async fn install(_app: &AppHandle) -> Result<(), String> {
    Err("updates_off".into())
}
