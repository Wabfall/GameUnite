//! Scraper thread (spec §9): one game at a time, never during a game unless allowed, waits
//! for the quota; progress to the interface; views refreshed every 20 changed games.

use crate::events::LibraryChanged;
use crate::state::AppState;
use gu_app::scrape_run::JobResult;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

pub fn start(app: AppHandle) {
    let (tx, rx) = mpsc::channel::<()>();
    app.state::<AppState>().set_scrape_waker(tx);
    let spawned = std::thread::Builder::new()
        .name("scraper".into())
        .spawn(move || {
            let mut changed = 0u32;
            loop {
                let state = app.state::<AppState>();
                let now = chrono::Utc::now().timestamp();
                if !state.scrape_ready(now) {
                    if changed > 0 {
                        let _ = app.emit("library_changed", LibraryChanged::refreshed());
                        changed = 0;
                    }
                    let _ = app.emit("scrape_progress", state.scrape_status());
                    if let Err(RecvTimeoutError::Disconnected) =
                        rx.recv_timeout(Duration::from_secs(60))
                    {
                        break;
                    }
                    continue;
                }
                match state.scrape_step(now) {
                    Ok(JobResult::Done(line)) => {
                        if !line.fields.is_empty() || !line.media.is_empty() {
                            changed += 1;
                        }
                        if changed >= 20 {
                            let _ = app.emit("library_changed", LibraryChanged::refreshed());
                            changed = 0;
                        }
                    }
                    Ok(JobResult::Later { line, wait }) => {
                        if !line.fields.is_empty() || !line.media.is_empty() {
                            changed += 1;
                        }
                        tracing::info!("scraper: {} again in {wait} s at least", line.name);
                        if wait > 0 {
                            let _ = app.emit("scrape_progress", state.scrape_status());
                            // Back in the app, or a new request: tried at once.
                            if let Err(RecvTimeoutError::Disconnected) =
                                rx.recv_timeout(Duration::from_secs(wait))
                            {
                                break;
                            }
                        }
                    }
                    Ok(JobResult::Quota { until }) => {
                        tracing::info!("scraper: out of quota until {until}")
                    }
                    Ok(JobResult::Empty) => {}
                    Err(e) => {
                        tracing::warn!("scraper: {e:#}");
                        std::thread::sleep(Duration::from_secs(5));
                    }
                }
                let _ = app.emit("scrape_progress", state.scrape_status());
            }
        });
    if let Err(e) = spawned {
        tracing::warn!("scraper not started: {e}");
    }
}
