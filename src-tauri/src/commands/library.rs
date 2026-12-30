//! Lists, collections, a game's fields and the reading of the folders.

use super::{blocking, err, CmdResult};
use crate::events::LibraryChanged;
use crate::state::AppState;
use gu_core::MediaKind;
use gu_events::Event;
use gu_library::{
    CollectionRow, EditField, EditValue, GameDetail, GameFields, GameFilter, GameQuery,
    GameSummary, GenreCount, HomeRow, SortBy, SystemEntry, SystemRow,
};
use tauri::{AppHandle, Emitter, Manager};

#[tauri::command]
pub async fn home_rows(app: AppHandle) -> CmdResult<Vec<HomeRow>> {
    blocking(move || app.state::<AppState>().home_rows().map_err(err)).await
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
pub fn collections(app: AppHandle, include_hidden: bool) -> CmdResult<Vec<CollectionRow>> {
    app.state::<AppState>()
        .collections(include_hidden)
        .map_err(err)
}

#[tauri::command(async)]
pub fn genres(app: AppHandle, query: GameQuery) -> CmdResult<Vec<GenreCount>> {
    app.state::<AppState>().genres(&query).map_err(err)
}

#[tauri::command(async)]
pub fn create_collection(app: AppHandle, name: String) -> CmdResult<i64> {
    app.state::<AppState>()
        .create_collection(&name)
        .map_err(err)
}

#[tauri::command(async)]
pub fn rename_collection(app: AppHandle, id: i64, name: String) -> CmdResult<()> {
    app.state::<AppState>()
        .rename_collection(id, &name)
        .map_err(err)
}

#[tauri::command(async)]
pub fn delete_collection(app: AppHandle, id: i64) -> CmdResult<()> {
    app.state::<AppState>().delete_collection(id).map_err(err)
}

#[tauri::command(async)]
pub fn set_in_collection(app: AppHandle, collection: i64, game: i64, on: bool) -> CmdResult<()> {
    app.state::<AppState>()
        .set_in_collection(collection, game, on)
        .map_err(err)
}

#[tauri::command(async)]
pub fn move_collection(app: AppHandle, id: i64, delta: i32) -> CmdResult<()> {
    app.state::<AppState>()
        .move_collection(id, delta)
        .map_err(err)
}

#[tauri::command(async)]
pub fn set_collection_group(app: AppHandle, id: i64, group: Option<String>) -> CmdResult<()> {
    app.state::<AppState>()
        .set_collection_group(id, group.as_deref())
        .map_err(err)
}

#[tauri::command(async)]
pub fn set_collection_hidden(app: AppHandle, id: i64, hidden: bool) -> CmdResult<()> {
    app.state::<AppState>()
        .set_collection_hidden(id, hidden)
        .map_err(err)
}

#[tauri::command(async)]
pub fn collection_groups(app: AppHandle) -> CmdResult<Vec<String>> {
    app.state::<AppState>().collection_groups().map_err(err)
}

#[tauri::command(async)]
pub fn save_filter(
    app: AppHandle,
    name: String,
    filter: GameFilter,
    sort: SortBy,
) -> CmdResult<i64> {
    app.state::<AppState>()
        .save_filter(&name, &filter, sort)
        .map_err(err)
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
pub fn system_list(app: AppHandle) -> CmdResult<Vec<SystemEntry>> {
    app.state::<AppState>().system_list().map_err(err)
}

#[tauri::command(async)]
pub fn system_names(app: AppHandle) -> CmdResult<std::collections::BTreeMap<String, String>> {
    app.state::<AppState>().system_names().map_err(err)
}

#[tauri::command(async)]
pub fn import_warnings(app: AppHandle) -> Vec<String> {
    app.state::<AppState>().import_warnings()
}

#[tauri::command(async)]
pub fn reimport(app: AppHandle) {
    start_import(app);
}

#[tauri::command(async)]
pub fn game_fields(app: AppHandle, id: i64) -> CmdResult<Option<GameFields>> {
    app.state::<AppState>().game_fields(id).map_err(err)
}

#[tauri::command(async)]
pub fn edit_game(app: AppHandle, id: i64, field: EditField, value: EditValue) -> CmdResult<()> {
    app.state::<AppState>()
        .edit_game(id, field, value)
        .map_err(err)
}

#[tauri::command(async)]
pub fn reset_field(app: AppHandle, id: i64, field: EditField) -> CmdResult<()> {
    app.state::<AppState>().reset_field(id, field).map_err(err)
}

#[tauri::command(async)]
pub fn set_game_hidden(app: AppHandle, id: i64, hidden: bool) -> CmdResult<()> {
    app.state::<AppState>()
        .set_game_hidden(id, hidden)
        .map_err(err)
}

#[tauri::command(async)]
pub fn set_show_hidden_games(app: AppHandle, on: bool) -> CmdResult<()> {
    app.state::<AppState>()
        .set_show_hidden_games(on)
        .map_err(err)
}

#[tauri::command(async)]
pub fn cover_from(app: AppHandle, id: i64, kind: MediaKind) -> CmdResult<()> {
    app.state::<AppState>().cover_from(id, kind).map_err(err)
}

/// Imports in a background thread, then tells the interface.
pub fn start_import(app: AppHandle) {
    import_in_background(app, false);
}

/// The import of a start. An empty library first gets the games of its folders; the rest waits for
/// the page: on Windows, looking for the PC games keeps the disk busy while the web view opens.
pub fn first_import(app: AppHandle, page: std::sync::mpsc::Receiver<()>) {
    std::thread::spawn(move || {
        match app.state::<AppState>().import_folders_first() {
            Ok(Some(r)) if r.added > 0 => {
                tracing::info!("import: +{} from the folders", r.added);
                let _ = app.emit(
                    "library_changed",
                    LibraryChanged {
                        ok: true,
                        added: r.added,
                        updated: 0,
                        removed: 0,
                        error: None,
                    },
                );
            }
            Ok(_) => {}
            Err(e) => tracing::warn!("first import: {e:#}"),
        }
        let _ = page.recv_timeout(std::time::Duration::from_secs(20));
        import_in_background(app, false);
    });
}

/// Android, back in front: the ROM folders may have changed. The interface only hears of it
/// when they did.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub fn rescan(app: AppHandle) {
    if app.state::<AppState>().rescan_due() {
        import_in_background(app, true);
    }
}

/// For a page that opened after the end of the first import, whose event it missed.
#[tauri::command]
pub fn import_running(app: AppHandle) -> bool {
    app.state::<AppState>().import_running()
}

fn import_in_background(app: AppHandle, quiet: bool) {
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
        if payload.ok && payload.added > 0 {
            let state = app.state::<AppState>();
            if state.settings().scraper.auto {
                // Complete games need no request and sources that missed a game wait
                // `retry_days`, so asking for everything is cheap.
                if let Err(e) = state.scrape(gu_library::ScrapeScope::All, Some(false), None) {
                    tracing::warn!("automatic scrape: {e:#}");
                }
            }
        }
        if payload.ok {
            let scripts = app.state::<AppState>().run_event(Event::LibraryUpdated);
            for t in scripts.toasts() {
                let _ = app.emit("toast", t);
            }
        }
        #[cfg(target_os = "android")]
        if payload.ok {
            crate::commands::android::complete_cores(app.clone());
        }
        if !quiet || !payload.ok || payload.added + payload.removed > 0 {
            let _ = app.emit("library_changed", payload);
        }
    });
}
