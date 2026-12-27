//! The emulators: found, installed, updated, and their system files.

use super::{err, CmdResult};
use crate::state::{AppState, InstallJob, InstallProgress};
#[cfg(desktop)]
use tauri::Emitter;
use tauri::{AppHandle, Manager};

#[tauri::command(async)]
pub fn emulators(app: AppHandle) -> CmdResult<Vec<gu_app::emulators::EmulatorRow>> {
    app.state::<AppState>().emulator_rows().map_err(err)
}

/// S2: searches the machine again, then reloads the emulator rows.
#[tauri::command(async)]
pub fn discover_now(app: AppHandle) -> CmdResult<usize> {
    app.state::<AppState>().run_discovery().map_err(err)
}

/// S2: the install the user chose for an emulator (`null`: the recommendation).
#[tauri::command(async)]
pub fn choose_emulator_path(app: AppHandle, id: String, path: Option<String>) -> CmdResult<()> {
    app.state::<AppState>()
        .choose_emulator_path(&id, path.as_deref().map(std::path::Path::new))
        .map_err(err)
}

/// S2: one more folder to search, then a new discovery.
#[tauri::command(async)]
pub fn add_emulator_dir(app: AppHandle, path: String) -> CmdResult<usize> {
    app.state::<AppState>()
        .add_emulator_dir(std::path::Path::new(&path))
        .map_err(err)
}

#[tauri::command(async)]
pub fn install_emulator(app: AppHandle, id: String) -> CmdResult<()> {
    app.state::<AppState>().install_emulator(id).map_err(err)
}

/// Asks the emulators' authors for newer releases now.
#[tauri::command(async)]
pub fn check_emulator_updates(app: AppHandle) -> CmdResult<Vec<gu_app::emulators::EmulatorUpdate>> {
    app.state::<AppState>()
        .check_emulator_updates(true)
        .map_err(err)
}

/// Queues every available emulator update; returns how many.
#[tauri::command(async)]
pub fn update_all_emulators(app: AppHandle) -> usize {
    app.state::<AppState>().update_all_emulators()
}

/// At start-up (desktop): `emulator_updates` when installed emulators have newer releases.
#[cfg(desktop)]
pub fn check_emulator_updates_at_startup(app: AppHandle) {
    std::thread::spawn(move || {
        // After the import and the discovery, which use the network too.
        std::thread::sleep(std::time::Duration::from_secs(20));
        match app.state::<AppState>().check_emulator_updates(false) {
            Ok(list) if !list.is_empty() => {
                tracing::info!(
                    "emulator updates: {}",
                    list.iter()
                        .map(|u| u.name.as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                );
                let _ = app.emit("emulator_updates", list);
            }
            Ok(_) => {}
            Err(e) => tracing::warn!("emulator update check: {e:#}"),
        }
    });
}

#[tauri::command(async)]
pub fn uninstall_emulator(app: AppHandle, id: String, keep_data: bool) {
    app.state::<AppState>()
        .queue_install(InstallJob::Uninstall { id, keep_data });
}

/// Opens the official page and waits for the user's download.
#[tauri::command(async)]
pub fn guided_install(app: AppHandle, id: String) -> CmdResult<()> {
    if cfg!(target_os = "android") {
        return install_emulator(app, id);
    }
    let page = gu_app::emulators::catalog()
        .entry(&id)
        .and_then(|e| e.download_page.clone())
        .ok_or("no download page")?;
    gu_launcher::open_uri(&page).map_err(|e| e.to_string())?;
    app.state::<AppState>().queue_install(InstallJob::Guided {
        id,
        since: gu_core::time::now() - 5,
    });
    Ok(())
}

#[tauri::command(async)]
pub fn install_core(app: AppHandle, core: String) {
    app.state::<AppState>()
        .queue_install(InstallJob::Core { core });
}

#[tauri::command(async)]
pub fn install_progress(app: AppHandle) -> InstallProgress {
    app.state::<AppState>().install_progress()
}

#[tauri::command(async)]
pub fn set_emulator_domain(app: AppHandle, id: String, domain: String, on: bool) -> CmdResult<()> {
    app.state::<AppState>()
        .set_emulator_domain(&id, &domain, on)
        .map_err(err)
}

#[tauri::command(async)]
pub fn release_emulator(app: AppHandle, id: String) -> CmdResult<String> {
    app.state::<AppState>().release_emulator(&id).map_err(err)
}

#[tauri::command(async)]
pub fn system_files(app: AppHandle) -> CmdResult<Vec<gu_app::emulators::BiosLine>> {
    app.state::<AppState>().system_files().map_err(err)
}

#[tauri::command(async)]
pub fn import_system_files(app: AppHandle, from: String) -> CmdResult<Vec<String>> {
    app.state::<AppState>()
        .import_system_files(std::path::Path::new(&from))
        .map_err(err)
}

/// S2: searches the machine at start-up when the cache is stale, then reloads the interface.
pub fn start_discovery(app: AppHandle) {
    // The end-to-end tests show a fake machine: never read the real one.
    if std::env::var_os(gu_core::paths::DATA_DIR_ENV).is_some_and(|d| !d.is_empty()) {
        return;
    }
    std::thread::spawn(move || {
        let started = std::time::Instant::now();
        match app.state::<AppState>().refresh_discovery_if_stale() {
            Ok(Some(n)) => tracing::info!(
                "emulator discovery: {n} candidate(s) in {:.1} s",
                started.elapsed().as_secs_f32()
            ),
            Ok(None) => {}
            Err(e) => tracing::warn!("emulator discovery: {e:#}"),
        }
    });
}
