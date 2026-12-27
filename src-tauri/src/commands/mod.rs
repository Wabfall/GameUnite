//! Tauri commands: thin wrappers over `AppState`, run off the main thread. One file for each part
//! of GameUnite, the same as in `state/`; `lib.rs` lists them all.

pub(crate) mod android;
pub(crate) mod app;
pub(crate) mod appearance;
pub(crate) mod cheevos;
pub(crate) mod downloads;
pub(crate) mod emulators;
pub(crate) mod frontends;
pub(crate) mod library;
pub(crate) mod licenses;
pub(crate) mod linux;
pub(crate) mod phone;
pub(crate) mod play;
pub(crate) mod remote;
pub(crate) mod remote_client;
pub(crate) mod roots;
pub(crate) mod roots_saf;
pub(crate) mod saves;
pub(crate) mod scraping;
pub(crate) mod settings;
pub(crate) mod setup;
pub(crate) mod stores;
#[cfg(target_os = "android")]
pub(crate) mod update_android;

pub(crate) type CmdResult<T> = Result<T, String>;

pub(crate) fn err(e: anyhow::Error) -> String {
    tracing::warn!("{e:#}");
    format!("{e:#}")
}

/// Blocking HTTP on a plain thread: reqwest's blocking client must not run inside Tauri's
/// asynchronous runtime.
pub(crate) async fn blocking<T: Send + 'static>(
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
