//! Tauri commands: thin wrappers over `AppState`, run off the main thread.

use crate::events::{LibraryChanged, UiSettings};
use crate::state::AppState;
use gu_app::play::LaunchFailure;
use gu_app::resolve::EmulatorChoice;
use gu_events::Event;
use gu_library::{CollectionRow, GameDetail, GameQuery, GameSummary, HomeRow, SystemRow};
use tauri::{AppHandle, Emitter, Manager};

type CmdResult<T> = Result<T, String>;

fn err(e: anyhow::Error) -> String {
    tracing::warn!("{e:#}");
    format!("{e:#}")
}

#[tauri::command(async)]
pub fn ui_settings(app: AppHandle) -> UiSettings {
    app.state::<AppState>().ui_settings()
}

#[tauri::command(async)]
pub fn home_rows(app: AppHandle) -> CmdResult<Vec<HomeRow>> {
    app.state::<AppState>().home_rows().map_err(err)
}

#[tauri::command(async)]
pub fn list_games(app: AppHandle, query: GameQuery) -> CmdResult<Vec<GameSummary>> {
    app.state::<AppState>().list_games(&query).map_err(err)
}

#[tauri::command(async)]
pub fn count_games(app: AppHandle, query: GameQuery) -> CmdResult<i64> {
    app.state::<AppState>().count_games(&query).map_err(err)
}

#[tauri::command(async)]
pub fn game(app: AppHandle, id: i64) -> CmdResult<Option<GameDetail>> {
    app.state::<AppState>().game(id).map_err(err)
}

#[tauri::command(async)]
pub fn similar(app: AppHandle, id: i64) -> CmdResult<Vec<GameSummary>> {
    app.state::<AppState>().similar(id).map_err(err)
}

#[tauri::command(async)]
pub fn systems(app: AppHandle) -> CmdResult<Vec<SystemRow>> {
    app.state::<AppState>().systems().map_err(err)
}

#[tauri::command(async)]
pub fn collections(app: AppHandle) -> CmdResult<Vec<CollectionRow>> {
    app.state::<AppState>().collections().map_err(err)
}

#[tauri::command(async)]
pub fn search(
    app: AppHandle,
    text: String,
    offset: u32,
    limit: u32,
) -> CmdResult<Vec<GameSummary>> {
    app.state::<AppState>()
        .search(&text, offset, limit)
        .map_err(err)
}

#[tauri::command(async)]
pub fn toggle_favorite(app: AppHandle, id: i64) -> CmdResult<bool> {
    app.state::<AppState>().toggle_favorite(id).map_err(err)
}

#[tauri::command(async)]
pub fn launch(app: AppHandle, id: i64, emulator: Option<String>) -> Result<(), LaunchFailure> {
    crate::session::launch(&app, id, emulator)
}

#[tauri::command(async)]
pub fn emulator_choice(app: AppHandle, id: i64) -> CmdResult<Option<EmulatorChoice>> {
    app.state::<AppState>().emulator_choice(id).map_err(err)
}

#[tauri::command(async)]
pub fn set_game_emulator(app: AppHandle, id: i64, label: Option<String>) -> CmdResult<()> {
    app.state::<AppState>()
        .set_game_emulator(id, label.as_deref())
        .map_err(err)
}

#[tauri::command(async)]
pub fn system_emulator_choice(app: AppHandle, system: String) -> CmdResult<Option<EmulatorChoice>> {
    app.state::<AppState>()
        .system_emulator_choice(&system)
        .map_err(err)
}

#[tauri::command(async)]
pub fn set_system_emulator(app: AppHandle, system: String, label: Option<String>) -> CmdResult<()> {
    app.state::<AppState>()
        .set_system_emulator(&system, label.as_deref())
        .map_err(err)
}

#[tauri::command(async)]
pub fn discs(app: AppHandle, id: i64) -> CmdResult<Vec<String>> {
    app.state::<AppState>().discs(id).map_err(err)
}

#[tauri::command(async)]
pub fn set_disc(app: AppHandle, id: i64, disc: Option<String>) -> CmdResult<()> {
    app.state::<AppState>()
        .set_disc(id, disc.as_deref())
        .map_err(err)
}

/// Opens the log shown on the launch error screen (only that file).
#[tauri::command(async)]
pub fn open_log(app: AppHandle) -> CmdResult<()> {
    let path = app
        .state::<AppState>()
        .last_log()
        .ok_or_else(|| "no log".to_string())?;
    gu_launcher::open_uri(&path.to_string_lossy())
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub fn reimport(app: AppHandle) {
    start_import(app);
}

/// Imports in a background thread, then tells the interface.
pub fn start_import(app: AppHandle) {
    std::thread::spawn(move || {
        let started = std::time::Instant::now();
        let payload = match app.state::<AppState>().import_now() {
            Ok(None) => return,
            Ok(Some(r)) => {
                tracing::info!(
                    "import: +{} ~{} -{} in {:.1} s",
                    r.added,
                    r.updated,
                    r.removed,
                    started.elapsed().as_secs_f32()
                );
                LibraryChanged {
                    ok: true,
                    added: r.added,
                    updated: r.updated,
                    removed: r.removed,
                    error: None,
                }
            }
            Err(e) => {
                tracing::error!("import failed: {e:#}");
                LibraryChanged {
                    ok: false,
                    added: 0,
                    updated: 0,
                    removed: 0,
                    error: Some(format!("{e:#}")),
                }
            }
        };
        if payload.ok {
            let scripts = app.state::<AppState>().run_event(Event::LibraryUpdated);
            for t in scripts.toasts() {
                let _ = app.emit("toast", t);
            }
        }
        let _ = app.emit("library_changed", payload);
    });
}
