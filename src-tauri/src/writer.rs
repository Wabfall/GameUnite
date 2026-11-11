//! ES-DE write-back thread: 0.5 s after a change, every minute while ES-DE blocks it.

use crate::state::AppState;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::Duration;
use tauri::{AppHandle, Manager};

pub fn start(app: AppHandle) {
    let (tx, rx) = mpsc::channel::<()>();
    app.state::<AppState>().set_esde_waker(tx);
    let spawned = std::thread::Builder::new()
        .name("esde-writer".into())
        .spawn(move || loop {
            if let Err(RecvTimeoutError::Disconnected) = rx.recv_timeout(Duration::from_secs(60)) {
                break;
            }
            // Group close changes (favorite, then session end…).
            std::thread::sleep(Duration::from_millis(500));
            while rx.try_recv().is_ok() {}
            match app.state::<AppState>().flush_esde() {
                Ok(r) if r.files > 0 => tracing::info!(
                    "ES-DE: {} game(s) written to {} gamelist(s)",
                    r.games,
                    r.files
                ),
                Ok(r) => {
                    for e in r.errors {
                        tracing::warn!("ES-DE write: {e}");
                    }
                }
                Err(e) => tracing::warn!("ES-DE write: {e:#}"),
            }
        });
    if let Err(e) = spawned {
        tracing::warn!("ES-DE writer not started: {e}");
    }
}
