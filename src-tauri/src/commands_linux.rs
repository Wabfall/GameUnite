//! Linux-only commands (L3): adding GameUnite to Steam as a non-Steam game.

use std::path::PathBuf;
use tauri::{AppHandle, Manager};

/// The AppImage path when there is one: the mounted executable changes on every start.
fn current_exe() -> PathBuf {
    std::env::var_os("APPIMAGE")
        .filter(|p| !p.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::current_exe().ok())
        .unwrap_or_default()
}

fn artwork_dir(app: &AppHandle) -> PathBuf {
    app.path()
        .resource_dir()
        .map(|d| d.join("steam-artwork"))
        .unwrap_or_default()
}

/// Adds the shortcut for every Steam account; returns how many accounts got it.
#[tauri::command]
pub fn steam_add_shortcut(app: AppHandle) -> Result<u32, String> {
    let steam = gu_app::steam_shortcut::steam_dir().ok_or("Steam is not installed")?;
    let artwork = gu_app::steam_shortcut::Artwork::from_dir(&artwork_dir(&app));
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S").to_string();
    gu_app::steam_shortcut::install(&steam, &current_exe(), &artwork, &stamp)
        .map(|r| r.added as u32)
        .map_err(|e| e.to_string())
}
