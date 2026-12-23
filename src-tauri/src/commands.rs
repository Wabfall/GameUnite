//! Tauri commands: thin wrappers over `AppState`, run off the main thread.

#[cfg(desktop)]
use crate::events::UpdateInfo;
use crate::events::{
    About, EventScripts, InputMap, LibraryChanged, ModeChange, ModeView, PadChanged, ScrapeStatus,
    Screensaver, ScriptReport, SettingsChanged, UiSettings,
};
use crate::state::{AppState, InstallJob, InstallProgress};
use gu_app::play::LaunchFailure;
use gu_app::resolve::EmulatorChoice;
use gu_app::settings::{Settings, UiMode};
use gu_app::themes::{ThemeEntry, ThemeView};
use gu_core::MediaKind;
use gu_events::Event;
use gu_library::{
    CollectionRow, EditField, EditValue, GameDetail, GameFields, GameFilter, GameQuery,
    GameSummary, GenreCount, HomeRow, HomeSpec, ScrapeScope, SortBy, SystemEntry, SystemRow,
};
use tauri::{AppHandle, Emitter, Manager};

type CmdResult<T> = Result<T, String>;

fn err(e: anyhow::Error) -> String {
    tracing::warn!("{e:#}");
    format!("{e:#}")
}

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

#[tauri::command(async)]
pub fn ui_settings(app: AppHandle) -> UiSettings {
    app.state::<AppState>().ui_settings()
}

#[tauri::command(async)]
pub fn pad_state(app: AppHandle) -> Option<PadChanged> {
    app.state::<AppState>().pad_state()
}

/// Menu › Quit and B on the home tabs: ends GameUnite through `RunEvent::Exit`, which closes
/// the running session and the remote server. Closing the window from the interface needed a
/// window permission the main window never had, and the button did nothing on every desktop.
#[tauri::command]
pub fn quit_app(app: AppHandle) {
    app.exit(0);
}

/// The interface is ready: shows the window, in full screen when the settings ask for it.
#[tauri::command]
pub fn show_main_window(app: AppHandle) {
    crate::foreground::show_main(&app);
}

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
pub fn mode_state(app: AppHandle) -> ModeView {
    app.state::<AppState>().mode_view()
}

#[tauri::command(async)]
pub fn set_mode(app: AppHandle, mode: String, code: Option<Vec<String>>) -> CmdResult<ModeChange> {
    let mode = UiMode::parse(&mode).ok_or_else(|| format!("unknown mode {mode}"))?;
    app.state::<AppState>().set_mode(mode, code).map_err(err)
}

#[tauri::command(async)]
pub fn set_code(app: AppHandle, code: Vec<String>) -> CmdResult<()> {
    app.state::<AppState>().set_code(code).map_err(err)
}

#[tauri::command(async)]
pub fn screensaver(app: AppHandle) -> CmdResult<Screensaver> {
    app.state::<AppState>().screensaver().map_err(err)
}

/// Runs the screensaver scripts; the interface does not wait for them.
#[tauri::command(async)]
pub fn screensaver_event(app: AppHandle, start: bool) {
    app.state::<AppState>().screensaver_event(start);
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
pub fn launch(
    app: AppHandle,
    id: i64,
    emulator: Option<String>,
    mode: Option<gu_app::save_state::LaunchMode>,
    location: Option<gu_app::resolve::PlayLocation>,
) -> Result<(), LaunchFailure> {
    let place = location.unwrap_or_else(|| {
        let state = app.state::<AppState>();
        let prefer = state.settings().remote.prefer;
        match state.game(id).ok().flatten() {
            Some(d) => gu_app::resolve::play_from(
                d.play_from.as_deref(),
                prefer,
                d.remote.map(|r| r.alt),
                d.local_runner.is_some(),
            ),
            None => prefer,
        }
    });
    if place == gu_app::resolve::PlayLocation::Remote {
        return crate::session::launch_remote(&app, id);
    }
    crate::session::launch(&app, id, emulator, mode.unwrap_or_default())
}

/// Plays a game on its paired host through Moonlight.
#[tauri::command(async)]
pub fn launch_remote(app: AppHandle, id: i64) -> Result<(), LaunchFailure> {
    crate::session::launch_remote(&app, id)
}

/// Closes the running game, as the exit combo does. False when no game runs.
#[tauri::command(async)]
pub fn stop_game(app: AppHandle) -> bool {
    let ok = app.state::<AppState>().request_stop();
    if ok {
        tracing::info!("closing the game (asked by the interface)");
    }
    ok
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
pub fn quality_info(app: AppHandle) -> CmdResult<gu_app::quality::QualityInfo> {
    let state = app.state::<AppState>();
    Ok(gu_app::quality::quality_info(
        &gu_quality::hardware::Probe,
        &state.paths.cache_dir.join("display-target.json"),
        &state.settings().quality,
        0,
    ))
}

#[tauri::command(async)]
pub fn game_quality(app: AppHandle, id: i64) -> CmdResult<gu_library::GameQuality> {
    app.state::<AppState>().game_quality(id).map_err(err)
}

#[tauri::command(async)]
pub fn set_game_quality(app: AppHandle, id: i64, q: gu_library::GameQuality) -> CmdResult<()> {
    app.state::<AppState>()
        .set_game_quality(id, &q)
        .map_err(err)
}

#[tauri::command(async)]
pub fn game_quality_options(
    app: AppHandle,
    id: i64,
) -> CmdResult<gu_app::quality::GameQualityOptions> {
    app.state::<AppState>()
        .game_quality_options(id)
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

/// "Play from" on a game's page: kept for this game.
#[tauri::command(async)]
pub fn set_play_from(
    app: AppHandle,
    id: i64,
    location: Option<gu_app::resolve::PlayLocation>,
) -> CmdResult<()> {
    app.state::<AppState>()
        .set_play_from(id, location)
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
pub fn settings_get(app: AppHandle) -> Settings {
    app.state::<AppState>().settings()
}

/// One setting by its path; starts an import when the sources or consoles changed.
#[tauri::command(async)]
pub fn settings_set(
    app: AppHandle,
    path: String,
    value: serde_json::Value,
) -> CmdResult<SettingsChanged> {
    let r = app
        .state::<AppState>()
        .settings_set(&path, value)
        .map_err(err)?;
    crate::remote::sync(&app);
    if r.reimport {
        start_import(app.clone());
    }
    Ok(r)
}

#[tauri::command(async)]
pub fn settings_reset(app: AppHandle) -> CmdResult<SettingsChanged> {
    let r = app.state::<AppState>().settings_reset().map_err(err)?;
    crate::remote::sync(&app);
    if r.reimport {
        start_import(app.clone());
    }
    Ok(r)
}

#[tauri::command(async)]
pub fn input_map(app: AppHandle) -> InputMap {
    app.state::<AppState>().input_map()
}

#[tauri::command(async)]
pub fn input_capture(app: AppHandle, on: bool) {
    app.state::<AppState>().set_capture(on);
}

#[tauri::command(async)]
pub fn remap_pad(app: AppHandle, kind: String, action: String, btn: String) -> CmdResult<InputMap> {
    app.state::<AppState>()
        .remap_pad(&kind, &action, &btn)
        .map_err(err)
}

#[tauri::command(async)]
pub fn reset_pad(app: AppHandle, kind: String) -> CmdResult<InputMap> {
    app.state::<AppState>().reset_pad(&kind).map_err(err)
}

#[tauri::command(async)]
pub fn system_list(app: AppHandle) -> CmdResult<Vec<SystemEntry>> {
    app.state::<AppState>().system_list().map_err(err)
}

#[tauri::command(async)]
pub fn home_spec(app: AppHandle) -> HomeSpec {
    app.state::<AppState>().home_spec()
}

#[tauri::command(async)]
pub fn set_home_spec(app: AppHandle, spec: HomeSpec) -> CmdResult<()> {
    app.state::<AppState>().set_home_spec(&spec).map_err(err)
}

#[tauri::command(async)]
pub fn reset_home(app: AppHandle) -> CmdResult<()> {
    app.state::<AppState>().reset_home().map_err(err)
}

#[tauri::command(async)]
pub fn themes(app: AppHandle) -> Vec<ThemeEntry> {
    app.state::<AppState>().themes()
}

#[tauri::command(async)]
pub fn theme(app: AppHandle) -> ThemeView {
    app.state::<AppState>().theme_view()
}

#[tauri::command(async)]
pub fn duplicate_theme(app: AppHandle, from: String, name: String) -> CmdResult<String> {
    app.state::<AppState>()
        .duplicate_theme(&from, &name)
        .map_err(err)
}

#[tauri::command(async)]
pub fn set_theme_value(
    app: AppHandle,
    id: String,
    path: String,
    value: serde_json::Value,
) -> CmdResult<ThemeView> {
    app.state::<AppState>()
        .set_theme_value(&id, &path, value)
        .map_err(err)
}

#[tauri::command(async)]
pub fn delete_theme(app: AppHandle, id: String) -> CmdResult<()> {
    app.state::<AppState>().delete_theme(&id).map_err(err)
}

#[tauri::command(async)]
pub fn event_scripts(app: AppHandle) -> Vec<EventScripts> {
    app.state::<AppState>().event_scripts()
}

#[tauri::command(async)]
pub fn test_event(app: AppHandle, event: String) -> CmdResult<Vec<ScriptReport>> {
    app.state::<AppState>().test_event(&event).map_err(err)
}

#[tauri::command(async)]
pub fn about(app: AppHandle) -> About {
    app.state::<AppState>().about()
}

/// What the interface may show on this platform (spec macOS/Android section 4.4).
#[tauri::command(async)]
pub fn capabilities() -> gu_app::capabilities::Capabilities {
    gu_app::capabilities::Capabilities::of(gu_core::platform::current())
}

#[tauri::command(async)]
pub fn cheevos_account(app: AppHandle) -> Option<String> {
    app.state::<AppState>().cheevos_account()
}

#[tauri::command]
pub async fn cheevos_login(
    app: AppHandle,
    user: String,
    key: String,
    password: String,
) -> CmdResult<()> {
    blocking(move || {
        app.state::<AppState>()
            .cheevos_login(&user, &key, &password)
            .map_err(err)
    })
    .await
}

#[tauri::command(async)]
pub fn cheevos_logout(app: AppHandle) -> CmdResult<()> {
    app.state::<AppState>().cheevos_logout().map_err(err)
}

#[derive(serde::Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct StoresStatus {
    pub steam_connected: bool,
    pub steam_id: Option<String>,
    /// Unix seconds of the last successful Steam refresh.
    #[ts(type = "number | null")]
    pub steam_refreshed_at: Option<i64>,
    pub steam_owned: usize,
    pub gog_galaxy: bool,
    pub legendary: bool,
    /// D2: signed in through Legendary / gogdl (installs inside GameUnite).
    pub epic_connected: bool,
    pub gog_connected: bool,
}

#[tauri::command(async)]
pub fn stores_status(app: AppHandle) -> StoresStatus {
    app.state::<AppState>().stores_status()
}

/// Saves the key, asks Steam once (so a wrong key or a private profile is reported now),
/// then starts an import.
#[tauri::command]
pub async fn steam_connect(
    app: AppHandle,
    key: String,
    account: Option<String>,
) -> CmdResult<usize> {
    let state_app = app.clone();
    let n = blocking(move || {
        state_app
            .state::<AppState>()
            .steam_connect(&key, account.as_deref())
            .map_err(err)
    })
    .await?;
    start_import(app);
    Ok(n)
}

#[tauri::command]
pub async fn steam_disconnect(app: AppHandle) -> CmdResult<()> {
    let state_app = app.clone();
    blocking(move || {
        state_app
            .state::<AppState>()
            .steam_disconnect()
            .map_err(err)
    })
    .await?;
    start_import(app);
    Ok(())
}

#[tauri::command(async)]
pub fn install_store_game(app: AppHandle, id: i64) -> CmdResult<()> {
    app.state::<AppState>().install_store_game(id).map_err(err)
}

#[tauri::command]
pub async fn game_cheevos(
    app: AppHandle,
    id: i64,
    force: bool,
) -> CmdResult<Option<gu_cheevos::api::GameProgress>> {
    blocking(move || app.state::<AppState>().game_cheevos(id, force).map_err(err)).await
}

#[tauri::command]
pub async fn cheevos_badge(app: AppHandle, url: String) -> CmdResult<String> {
    blocking(move || app.state::<AppState>().cheevos_badge(&url).map_err(err)).await
}

#[tauri::command(async)]
pub fn open_folder(app: AppHandle, which: String) -> CmdResult<()> {
    let p = app.state::<AppState>().folder(&which).map_err(err)?;
    gu_launcher::open_uri(&p.to_string_lossy())
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub fn import_warnings(app: AppHandle) -> Vec<String> {
    app.state::<AppState>().import_warnings()
}

#[cfg(desktop)]
#[tauri::command]
pub async fn check_update(app: AppHandle) -> CmdResult<Option<UpdateInfo>> {
    crate::updates::check(&app).await
}

#[cfg(desktop)]
#[tauri::command]
pub async fn install_update(app: AppHandle) -> CmdResult<()> {
    crate::updates::install(&app).await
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

#[tauri::command(async)]
pub fn scrape(
    app: AppHandle,
    scope: ScrapeScope,
    overwrite: Option<bool>,
    kinds: Option<Vec<MediaKind>>,
) -> CmdResult<usize> {
    app.state::<AppState>()
        .scrape(scope, overwrite, kinds)
        .map_err(err)
}

#[tauri::command(async)]
pub fn scraper_status(app: AppHandle) -> ScrapeStatus {
    app.state::<AppState>().scrape_status()
}

#[tauri::command(async)]
pub fn scraper_pause(app: AppHandle, paused: bool) {
    app.state::<AppState>().set_scrape_paused(paused)
}

#[tauri::command(async)]
pub fn scraper_clear(app: AppHandle) -> CmdResult<usize> {
    app.state::<AppState>().clear_scrape().map_err(err)
}

#[tauri::command(async)]
pub fn scraper_set_account(app: AppHandle, login: String, password: String) -> CmdResult<()> {
    app.state::<AppState>()
        .set_scraper_account(&login, &password)
        .map_err(err)
}

#[tauri::command(async)]
pub fn scraper_set_overwrite(app: AppHandle, on: bool) -> CmdResult<()> {
    app.state::<AppState>()
        .set_scrape_overwrite(on)
        .map_err(err)
}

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
        since: chrono::Utc::now().timestamp() - 5,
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

#[tauri::command(async)]
pub fn open_path(app: AppHandle, path: String) -> CmdResult<()> {
    app.state::<AppState>().open_path(&path).map_err(err)
}

#[tauri::command(async)]
pub fn pads(app: AppHandle) -> Vec<gu_pads::Player> {
    app.state::<AppState>().players()
}

#[tauri::command(async)]
pub fn set_player_one(app: AppHandle, key: String) -> CmdResult<Vec<gu_pads::Player>> {
    app.state::<AppState>().set_player_one(&key).map_err(err)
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

/// Imports in a background thread, then tells the interface.
pub fn start_import(app: AppHandle) {
    import_in_background(app, false);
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
            crate::commands_android::complete_cores(app.clone());
        }
        if !quiet || !payload.ok || payload.added + payload.removed > 0 {
            let _ = app.emit("library_changed", payload);
        }
    });
}
