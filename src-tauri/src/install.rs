//! Install thread: one job at a time, never during a game; progress every half second.

use crate::events::LibraryChanged;
use crate::state::{AppState, InstallJob};
use gu_install::catalog::Target;
use gu_install::{macos, Archive};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

/// An install that did not work, whatever screen asked for it.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct InstallFailure {
    pub name: String,
    pub message: String,
}

pub fn start(app: AppHandle) {
    let (tx, rx) = mpsc::channel::<()>();
    app.state::<AppState>().set_install_waker(tx);
    let spawned = std::thread::Builder::new()
        .name("install".into())
        .spawn(move || loop {
            let state = app.state::<AppState>();
            let Some(job) = state.next_install_job() else {
                if let Some(names) = state.installs_to_allow() {
                    let _ = app.emit("install-permission", names);
                }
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
                let failure = InstallFailure {
                    name: job.name(),
                    message: format!("{e:#}"),
                };
                let _ = app.emit("install-failed", failure);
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
    let catalog = gu_app::emulators::catalog();
    let (name, size) = match job {
        InstallJob::Install { id } => {
            let asset = catalog.entry(id)?.download_for(Target::current())?;
            let ext = match asset.archive {
                Archive::Zip => "zip",
                Archive::SevenZ => "7z",
                Archive::Sfx => "exe",
                Archive::Exe => "exe",
                Archive::Dmg => "dmg",
                Archive::TarXz => "tar.xz",
                Archive::AppImage => "AppImage",
            };
            (format!("{id}-{}.{ext}", asset.version), asset.size)
        }
        InstallJob::Android { id, channel } if channel == "apk" => {
            let apk = catalog.entry(id)?.android_arm64.as_ref()?.apk.as_ref()?;
            (
                gu_install::android::apk_file_name(id, &apk.version),
                apk.size,
            )
        }
        _ => return None,
    };
    let part = app
        .state::<AppState>()
        .paths
        .emulators_dir()
        .join("_telechargements")
        .join(format!("{name}.part"));
    Some((part, size))
}

/// Gatekeeper's verdict on an emulator GameUnite installed, for Réglages › Émulateurs.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GatekeeperView {
    pub id: String,
    pub name: String,
    pub bundle: String,
    /// `accepted`, `needsApproval` or `unknown`.
    pub status: String,
}

/// The `.app` bundle of an emulator GameUnite installed (macOS records its full path).
fn installed_bundle(app: &AppHandle, id: &str) -> Option<PathBuf> {
    let state = app.state::<AppState>();
    let ins = gu_app::emulators::installed(&state.paths);
    let exe = PathBuf::from(&ins.emulators.get(id)?.exe);
    if !exe.is_absolute() {
        return None;
    }
    exe.ancestors()
        .find(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("app")))
        .map(Path::to_path_buf)
}

/// `spctl --assess --type execute -vv` on the bundle GameUnite installed.
#[tauri::command(async)]
pub fn emulator_gatekeeper(app: AppHandle, id: String) -> Option<GatekeeperView> {
    let bundle = installed_bundle(&app, &id)?;
    let status = macos::gatekeeper_status(&bundle);
    let name = gu_app::emulators::catalog()
        .entry(&id)
        .map(|e| e.name.clone())
        .or_else(|| gu_emu::by_id(&id).map(|d| d.name.to_string()))
        .unwrap_or_else(|| id.clone());
    Some(GatekeeperView {
        id,
        name,
        bundle: bundle.to_string_lossy().into_owned(),
        status: status.as_str().to_string(),
    })
}

/// System Settings › Privacy & Security, where the user allows a non-notarized app once.
#[tauri::command(async)]
pub fn open_privacy_settings() -> Result<(), String> {
    macos::open_privacy_settings().map_err(|e| e.to_string())
}

/// "Try again": launches the emulator once, as the Privacy & Security step asks.
#[tauri::command(async)]
pub fn try_launch_emulator(app: AppHandle, id: String) -> Result<(), String> {
    let bundle = installed_bundle(&app, &id)
        .ok_or_else(|| "this emulator was not installed by GameUnite".to_string())?;
    macos::launch_once(&bundle).map_err(|e| e.to_string())
}

/// A launch that failed the way Gatekeeper blocks a quarantined app: the interface shows the
/// same step-by-step screen as after the install. Recognises `open`'s status and log line.
pub fn is_gatekeeper_launch_failure(exit_code: Option<i32>, log: &[String]) -> bool {
    let text = log.join("\n").to_lowercase();
    let damaged = text.contains("damaged")
        || text.contains("cannot be opened")
        || text.contains("can’t be opened")
        || text.contains("can't be opened")
        || text.contains("apple cannot check it for malicious software")
        || text.contains("unidentified developer");
    let open_failed = text.contains("lsopenurlswithrole") || text.contains("error -10810");
    damaged || (exit_code.is_some_and(|c| c != 0) && open_failed)
}

/// Lets the launch error screen ask the same question as the installer.
#[tauri::command(async)]
pub fn gatekeeper_launch_failure(exit_code: Option<i32>, log: Vec<String>) -> bool {
    is_gatekeeper_launch_failure(exit_code, &log)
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

#[cfg(test)]
mod tests {
    use super::*;

    // Text shown by macOS after `open` on a quarantined, non-notarized app.
    #[test]
    fn recognizes_gatekeeper_blocking_a_launch() {
        assert!(is_gatekeeper_launch_failure(
            Some(1),
            &["The application “RetroArch” can’t be opened.".to_string()]
        ));
        assert!(is_gatekeeper_launch_failure(
            None,
            &[
                "“Dolphin” is damaged and can’t be opened. You should move it to the Trash."
                    .to_string()
            ]
        ));
        assert!(is_gatekeeper_launch_failure(
            Some(1),
            &["LSOpenURLsWithRole() failed with error -10810 for the file /Applications/Test.app.".to_string()]
        ));
    }

    #[test]
    fn a_normal_launch_log_is_not_gatekeeper() {
        assert!(!is_gatekeeper_launch_failure(
            Some(0),
            &["Emulator started".to_string()]
        ));
        assert!(!is_gatekeeper_launch_failure(None, &[]));
        assert!(!is_gatekeeper_launch_failure(
            Some(3),
            &["segmentation fault".to_string()]
        ));
    }
}
