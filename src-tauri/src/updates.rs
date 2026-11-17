//! Updates (spec §13): `tauri-plugin-updater`, on by default (`updates.enabled`), reading the
//! `latest.json` of the GitHub release unless `updates.endpoint` names another one. Signature
//! checked with the public key of `tauri.conf.json`.

use crate::events::UpdateInfo;
use crate::state::AppState;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_updater::{Update, UpdaterExt};

async fn find(app: &AppHandle) -> Result<Option<Update>, String> {
    let u = app.state::<AppState>().settings().updates;
    if !u.enabled {
        return Err("updates_off".into());
    }
    let url = tauri::Url::parse(u.effective_endpoint())
        .map_err(|_| "setting_invalid:updates.endpoint".to_string())?;
    let updater = app
        .updater_builder()
        .endpoints(vec![url])
        .map_err(|e| e.to_string())?
        .build()
        .map_err(|e| e.to_string())?;
    updater.check().await.map_err(|e| e.to_string())
}

pub async fn check(app: &AppHandle) -> Result<Option<UpdateInfo>, String> {
    Ok(find(app).await?.map(|u| UpdateInfo {
        version: u.version.clone(),
        notes: u.body.clone(),
    }))
}

/// Downloads, installs (NSIS, passive) and restarts.
pub async fn install(app: &AppHandle) -> Result<(), String> {
    let Some(u) = find(app).await? else {
        return Err("update_none".into());
    };
    u.download_and_install(|_, _| {}, || {})
        .await
        .map_err(|e| e.to_string())?;
    tracing::info!("update {} installed, restarting", u.version);
    app.restart()
}

/// At startup, when switched on: `update_available` if a version is waiting.
pub fn check_at_startup(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        match check(&app).await {
            Ok(Some(info)) => {
                let _ = app.emit("update_available", info);
            }
            Ok(None) => {}
            Err(e) if e == "updates_off" => {}
            Err(e) => tracing::warn!("update check: {e}"),
        }
    });
}
