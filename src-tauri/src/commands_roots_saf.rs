//! Library roots on Android: the Storage Access Framework folder picker (spec §7.3).
//!
//! Kept apart from `commands_roots.rs` so adding the Android-only commands touches no hotspot.

use crate::state::AppState;
use serde::Serialize;
use std::path::PathBuf;
use tauri::{AppHandle, Manager};
use ts_rs::TS;

fn err(e: anyhow::Error) -> String {
    tracing::warn!("{e:#}");
    format!("{e:#}")
}

/// A folder chosen in the system picker: its tree URI and a readable path.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PickedFolder {
    pub path: String,
    pub tree: String,
}

/// Opens Android's folder picker and keeps the permission (persisted by the plugin).
#[tauri::command(async)]
pub fn pick_rom_folder(app: AppHandle) -> Result<PickedFolder, String> {
    #[cfg(target_os = "android")]
    {
        use gu_android::GuAndroidExt;
        let folder = app.gu_android().pick_folder()?;
        Ok(PickedFolder {
            path: folder.path,
            tree: folder.tree,
        })
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = app;
        Err("the folder picker is Android only".into())
    }
}

/// Adds a root whose games are read through its SAF tree.
#[tauri::command(async)]
pub fn root_add_saf(
    app: AppHandle,
    path: String,
    tree: String,
    system: Option<String>,
) -> Result<String, String> {
    let mut id = String::new();
    app.state::<AppState>()
        .change_settings(|s| {
            id = gu_app::roots::add_saf_root(&mut s.library, PathBuf::from(&path), tree, system);
        })
        .map_err(err)?;
    crate::rom_watch::restart(&app);
    crate::commands::start_import(app);
    Ok(id)
}
