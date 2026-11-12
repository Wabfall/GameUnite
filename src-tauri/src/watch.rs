//! `home.json` edited by hand is read again without a restart (spec §10.1): its date is
//! checked every 2 s and `home_changed` tells the interface.

use crate::state::AppState;
use std::path::Path;
use std::time::{Duration, SystemTime};
use tauri::{AppHandle, Emitter, Manager};

fn stamp(p: &Path) -> Option<SystemTime> {
    std::fs::metadata(p).and_then(|m| m.modified()).ok()
}

pub fn start(app: AppHandle) {
    let path = app.state::<AppState>().paths.home_path();
    let spawned = std::thread::Builder::new()
        .name("home-watch".into())
        .spawn(move || {
            let mut last = stamp(&path);
            loop {
                std::thread::sleep(Duration::from_secs(2));
                let now = stamp(&path);
                if now != last {
                    last = now;
                    let _ = app.emit("home_changed", ());
                }
            }
        });
    if let Err(e) = spawned {
        tracing::warn!("home.json watch: {e}");
    }
}
