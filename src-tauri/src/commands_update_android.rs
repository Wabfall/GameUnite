//! Android updates (A3.3): Tauri's updater has no Android backend, so the commands read the
//! GitHub release and hand the downloaded APK to the system installer through the plugin.

use crate::android_update;
use crate::events::UpdateInfo;
use crate::state::AppState;
use gu_android::GuAndroidExt;
use gu_http::ReqwestHttp;
use tauri::{AppHandle, Emitter, Manager};

type CmdResult<T> = Result<T, String>;

/// Blocking HTTP on a plain thread: reqwest's blocking client must not run inside Tauri's
/// asynchronous runtime.
async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> CmdResult<T> + Send + 'static,
) -> CmdResult<T> {
    let (tx, mut rx) = tauri::async_runtime::channel(1);
    std::thread::spawn(move || {
        let _ = tx.blocking_send(f());
    });
    match rx.recv().await {
        Some(r) => r,
        None => Err("background task failed".into()),
    }
}

#[tauri::command]
pub async fn check_update() -> CmdResult<Option<UpdateInfo>> {
    blocking(|| {
        let http = ReqwestHttp::new()?;
        android_update::check(&http, env!("CARGO_PKG_VERSION"))
    })
    .await
}

#[tauri::command]
pub async fn install_update(app: AppHandle) -> CmdResult<()> {
    blocking(move || {
        let http = ReqwestHttp::new()?;
        let (_, asset) =
            android_update::fetch(&http, env!("CARGO_PKG_VERSION"))?.ok_or("update_none_apk")?;
        let dir = app.state::<AppState>().paths.cache_dir.join("updates");
        let apk = android_update::download(&http, &asset, &dir)?;
        tracing::info!("installing Android update {}", apk.display());
        app.gu_android().install_apk(&apk.to_string_lossy())
    })
    .await
}

/// At start-up: `update_available` when a newer release is on GitHub.
pub fn check_at_startup(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        match check_update().await {
            Ok(Some(info)) => {
                let _ = app.emit("update_available", info);
            }
            Ok(None) => {}
            Err(e) => tracing::warn!("update check: {e}"),
        }
    });
}
