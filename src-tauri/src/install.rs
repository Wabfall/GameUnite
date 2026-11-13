//! Install thread: one job at a time, never during a game; progress every half second.

use crate::events::LibraryChanged;
use crate::state::{AppState, InstallJob};
use gu_install::Archive;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

pub fn start(app: AppHandle) {
    let (tx, rx) = mpsc::channel::<()>();
    app.state::<AppState>().set_install_waker(tx);
    let spawned = std::thread::Builder::new()
        .name("install".into())
        .spawn(move || loop {
            let state = app.state::<AppState>();
            let Some(job) = state.next_install_job() else {
                let _ = app.emit("install_progress", state.install_progress());
                if let Err(RecvTimeoutError::Disconnected) =
                    rx.recv_timeout(Duration::from_secs(60))
                {
                    break;
                }
                continue;
            };
            state.set_install_current(Some(job.clone()));
            let _ = app.emit("install_progress", state.install_progress());
            let ticker = progress_ticker(app.clone(), job.clone());
            let result = state.run_install_job(&job);
            ticker.stop();
            if let Err(e) = &result {
                tracing::warn!("install: {e:#}");
            }
            state.finish_install(result.err().map(|e| format!("{e:#}")));
            let _ = app.emit("install_progress", state.install_progress());
            let _ = app.emit("library_changed", LibraryChanged::refreshed());
        });
    if let Err(e) = spawned {
        tracing::warn!("install not started: {e}");
    }
}

/// The `.part` file of a direct download and the size it will have.
fn part_file(app: &AppHandle, job: &InstallJob) -> Option<(PathBuf, u64)> {
    let InstallJob::Install { id } = job else {
        return None;
    };
    let catalog = gu_app::emulators::catalog();
    let asset = catalog.entry(id)?.windows_x64.as_ref()?;
    let ext = match asset.archive {
        Archive::Zip => "zip",
        Archive::SevenZ => "7z",
        Archive::Sfx => "exe",
        Archive::Exe => "exe",
    };
    let part = app
        .state::<AppState>()
        .paths
        .emulators_dir()
        .join("_telechargements")
        .join(format!("{id}-{}.{ext}.part", asset.version));
    Some((part, asset.size))
}

struct Ticker {
    stop_flag: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

impl Ticker {
    fn stop(mut self) {
        self.stop_flag.store(true, Ordering::SeqCst);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

fn progress_ticker(app: AppHandle, job: InstallJob) -> Ticker {
    let stop_flag = Arc::new(AtomicBool::new(false));
    let flag = stop_flag.clone();
    let handle = std::thread::Builder::new()
        .name("install-progress".into())
        .spawn(move || {
            let target = part_file(&app, &job);
            while !flag.load(Ordering::SeqCst) {
                let state = app.state::<AppState>();
                if let Some((part, size)) = &target {
                    let done = std::fs::metadata(part).map(|m| m.len()).unwrap_or(0);
                    let fraction = if *size == 0 {
                        None
                    } else {
                        Some((done as f32 / *size as f32).clamp(0.0, 1.0))
                    };
                    state.set_install_fraction(fraction);
                }
                let _ = app.emit("install_progress", state.install_progress());
                // Five times 100 ms: `stop` waits at most this long.
                for _ in 0..5 {
                    if flag.load(Ordering::SeqCst) {
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(100));
                }
            }
        });
    Ticker {
        stop_flag,
        handle: handle.ok(),
    }
}
