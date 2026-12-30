//! GameUnite's app crate: the desktop entry point (`main.rs`) and, on mobile, Tauri's
//! `mobile_entry_point` both run [`run`].

mod android_apps;
// The Android release check; kept in the test build so its `FakeHttp` tests run on desktop.
#[cfg(any(target_os = "android", test))]
mod android_update;
mod auth_window;
mod commands;
#[cfg(desktop)]
mod console;
#[cfg(target_os = "android")]
mod credentials_android;
mod downloads;
#[cfg(all(desktop, feature = "e2e-bridge"))]
mod e2e_bridge;
mod events;
mod foreground;
#[cfg(desktop)]
mod input;
mod install;
#[cfg(target_os = "android")]
mod logcat;
mod panic_log;
mod protocol;
mod releases;
mod remote;
mod remote_wake;
mod rom_watch;
mod scraper;
mod session;
mod sleep;
mod state;
#[cfg(desktop)]
mod stream_session;
#[cfg(desktop)]
mod updates;
mod watch;
mod writer;

use gu_core::AppPaths;
use gu_events::Event;
use state::AppState;
use tauri::{Emitter, Manager};
use tracing_appender::rolling::{RollingFileAppender, Rotation};

/// Daily log in the log folder, 14 days kept (spec §4.3).
fn init_logging(dir: &std::path::Path) -> Option<tracing_appender::non_blocking::WorkerGuard> {
    let appender = RollingFileAppender::builder()
        .rotation(Rotation::DAILY)
        .filename_prefix("gameunite")
        .filename_suffix("log")
        .max_log_files(14)
        .build(dir)
        .ok()?;
    use tracing_subscriber::layer::SubscriberExt;
    use tracing_subscriber::util::SubscriberInitExt;
    let (writer, guard) = tracing_appender::non_blocking(appender);
    // gilrs warns "No mapping found" for every XInput pad at each start: errors only.
    let filter = tracing_subscriber::filter::Targets::new()
        .with_default(tracing::Level::INFO)
        .with_target("gilrs", tracing::Level::ERROR);
    let file = tracing_subscriber::fmt::layer()
        .with_writer(writer)
        .with_ansi(false);
    // Android: logcat too (a release build's files folder cannot be read from outside).
    #[cfg(target_os = "android")]
    tracing_subscriber::registry()
        .with(file)
        .with(
            tracing_subscriber::fmt::layer()
                .with_writer(logcat::Line::default)
                .with_ansi(false)
                .without_time(),
        )
        .with(filter)
        .init();
    #[cfg(not(target_os = "android"))]
    tracing_subscriber::registry()
        .with(file)
        .with(filter)
        .init();
    panic_log::install();
    Some(guard)
}

#[cfg(target_os = "android")]
static LOG_GUARD: std::sync::OnceLock<tracing_appender::non_blocking::WorkerGuard> =
    std::sync::OnceLock::new();

/// Android's folders only exist once the plugin knows the app's files dir: the state is built
/// and managed inside `.setup`, unlike desktop where it exists before the builder.
#[cfg(target_os = "android")]
fn android_boot(app: &tauri::App) -> anyhow::Result<()> {
    use gu_android::GuAndroidExt;
    let files = app.gu_android().files_dir().map_err(anyhow::Error::msg)?;
    let mut paths = AppPaths::in_dir(std::path::Path::new(&files));
    // The app's own files dir, not a portable install next to an executable (Settings >
    // About said "portable" on Android).
    paths.portable = false;
    paths.ensure_dirs()?;
    if let Some(guard) = init_logging(&paths.log_dir) {
        let _ = LOG_GUARD.set(guard);
    }
    tracing::info!("GameUnite {} starting", env!("CARGO_PKG_VERSION"));
    if std::env::var_os("GAMEUNITE_HOME").is_none() {
        std::env::set_var("GAMEUNITE_HOME", &files);
    }
    match app.gu_android().display() {
        Ok(d) => gu_quality::hardware::set_display(gu_quality::Display {
            width: d.width,
            height: d.height,
            hz: d.hz,
        }),
        Err(e) => tracing::warn!("screen size: {e}"),
    }
    let had_settings = paths.settings_path().is_file();
    let state = AppState::load(paths)?;
    commands::setup::ensure_state(&state, had_settings);
    state.set_secrets(credentials_android::secrets(app.handle()));
    state.set_host_env(commands::android::host_env(app.handle().clone()));
    state.set_intent_host(commands::android::intent_host(app.handle().clone()));
    state.set_android_install_host(commands::android::android_install_host(
        app.handle().clone(),
    ));
    state.set_storage(commands::android::storage(app.handle().clone()));
    state.set_android_apps_source(commands::android::apps_source(app.handle().clone()));
    state.set_network_look(commands::android::network_look(app.handle().clone()));
    app.manage(state);
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
// Most of it is the list of the commands the interface can call, which Tauri wants in one place.
#[allow(clippy::too_many_lines)]
pub fn run() {
    let started = std::time::Instant::now();
    let (page_loaded, page_is_loaded) = std::sync::mpsc::channel();
    #[cfg(desktop)]
    let args: Vec<String> = std::env::args().skip(1).collect();
    #[cfg(desktop)]
    let paths = AppPaths::detect();
    // Apollo/Sunshine starts this process first; GameUnite is usually already running.
    #[cfg(desktop)]
    if args.first().is_some_and(|a| a == "--stream-session") {
        // The streamer shows nothing of what it starts: only the log tells why a stream ended.
        let log = init_logging(&paths.log_dir);
        let code = stream_session::run(&paths);
        drop(log);
        std::process::exit(code);
    }
    #[cfg(desktop)]
    let cli = match gu_app::cli::parse_flags(&args) {
        Ok(c) => c,
        Err(e) => {
            console::attach();
            eprintln!("gameunite: {e:#}");
            std::process::exit(2);
        }
    };
    // A data folder of its own (end-to-end tests): no single instance with the usual GameUnite,
    // no Windows start entry, no update check, and a WebView2 profile of its own.
    #[cfg(desktop)]
    let isolated = std::env::var_os(gu_core::paths::DATA_DIR_ENV).is_some_and(|d| !d.is_empty());
    #[cfg(desktop)]
    let (desktop_state, _desktop_log) = {
        let opens_setup = matches!(&cli, Some(gu_app::cli::CliCommand::Setup));
        if opens_setup {
            let _ = std::fs::remove_file(paths.setup_path());
        }
        if isolated && std::env::var_os("WEBVIEW2_USER_DATA_FOLDER").is_none() {
            std::env::set_var("WEBVIEW2_USER_DATA_FOLDER", paths.cache_dir.join("webview"));
        }
        let _ = paths.ensure_dirs();
        // Before the console commands too: they install emulators.
        let moved = paths.migrate_emulators();
        if let Some(cmd) = cli.as_ref().filter(|c| c.is_console()) {
            console::attach();
            std::process::exit(console::run(cmd, &paths));
        }
        if let Err(e) =
            gu_quality::target::set_override(&paths.cache_dir.join("display-target.json"), None)
        {
            tracing::warn!("clearing display target: {e}");
        }
        let log = init_logging(&paths.log_dir);
        tracing::info!("GameUnite {} starting", env!("CARGO_PKG_VERSION"));
        match moved {
            Ok(Some(from)) => tracing::info!(
                "installed emulators moved from {} to {}",
                from.display(),
                paths.emulators_dir().display()
            ),
            Ok(None) => {}
            Err(e) => tracing::warn!("moving the installed emulators folder: {e}"),
        }
        let had_settings = paths.settings_path().is_file();
        let after_update = updates::takes_the_screen_after_update(&paths.cache_dir);
        let state = match AppState::load(paths) {
            Ok(s) => s,
            Err(e) => {
                tracing::error!("cannot start: {e:#}");
                eprintln!("GameUnite cannot start: {e:#}");
                // The log is written by a thread of its own: without this, no trace of why.
                drop(log);
                std::process::exit(1);
            }
        };
        if !opens_setup {
            commands::setup::ensure_state(&state, had_settings);
        }
        state.set_startup(cli);
        if args.iter().any(|a| a == "--hidden") && !after_update {
            state.set_start_hidden(true);
        }
        (Some(state), log)
    };
    #[allow(unused_mut)]
    let mut builder = tauri::Builder::default();
    #[cfg(desktop)]
    if !isolated {
        // First plugin: a second `gameunite` hands its arguments over and exits.
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
            session::on_second_instance(app, &argv)
        }));
    }
    #[cfg(desktop)]
    {
        builder = builder.plugin(tauri_plugin_updater::Builder::new().build());
    }
    #[cfg(target_os = "android")]
    {
        // Pads and TV remotes: the Kotlin plugin emits the same `nav` events as `gu-input`.
        builder = builder.plugin(gu_android::init());
    }
    #[allow(unused_mut)]
    let mut builder = builder.plugin(tauri_plugin_notification::init());
    #[cfg(desktop)]
    if let Some(state) = desktop_state {
        builder = builder.manage(state);
    }
    // Images, videos and theme files: `gu://localhost/…`, or `http://gu.localhost/…` on
    // Windows and Android (WebView2 and the Android WebView route custom schemes that way).
    builder = builder.register_asynchronous_uri_scheme_protocol("gu", protocol::handler);
    let app = builder
        .invoke_handler(tauri::generate_handler![
            commands::settings::ui_settings,
            commands::settings::pad_state,
            commands::library::home_rows,
            commands::library::list_games,
            commands::library::count_games,
            commands::library::game,
            commands::library::similar,
            commands::library::systems,
            commands::library::collections,
            commands::library::genres,
            commands::library::create_collection,
            commands::library::rename_collection,
            commands::library::delete_collection,
            commands::library::set_in_collection,
            commands::library::move_collection,
            commands::library::set_collection_group,
            commands::library::set_collection_hidden,
            commands::library::collection_groups,
            commands::library::save_filter,
            commands::settings::mode_state,
            commands::settings::set_mode,
            commands::settings::set_code,
            commands::appearance::screensaver,
            commands::appearance::screensaver_event,
            commands::library::search,
            commands::library::toggle_favorite,
            commands::play::launch,
            commands::play::launch_remote,
            commands::saves::resume_state,
            commands::play::stop_game,
            commands::library::reimport,
            commands::play::emulator_choice,
            commands::play::set_game_emulator,
            commands::play::system_emulator_choice,
            commands::play::set_system_emulator,
            commands::play::discs,
            commands::play::set_disc,
            commands::play::set_play_from,
            commands::app::open_log,
            commands::settings::settings_get,
            commands::settings::settings_set,
            commands::settings::settings_reset,
            commands::settings::input_map,
            commands::settings::input_capture,
            commands::settings::remap_pad,
            commands::settings::reset_pad,
            commands::library::system_list,
            commands::library::system_names,
            commands::roots::roots_list,
            commands::roots::root_add,
            commands::roots::root_remove,
            commands::roots::root_set_watch,
            commands::roots::unrecognised_list,
            commands::roots::unrecognised_fix,
            commands::roots::unrecognised_ignore,
            commands::roots::list_dirs,
            commands::roots::list_files,
            commands::roots::organise_plan,
            commands::roots::organise_apply,
            commands::roots::organise_undo,
            commands::roots_saf::pick_rom_folder,
            commands::roots_saf::root_add_saf,
            commands::frontends::frontends_detect,
            commands::frontends::frontend_import,
            commands::appearance::home_spec,
            commands::appearance::set_home_spec,
            commands::appearance::reset_home,
            commands::appearance::themes,
            commands::appearance::theme,
            commands::appearance::duplicate_theme,
            commands::appearance::set_theme_value,
            commands::appearance::delete_theme,
            commands::app::event_scripts,
            commands::app::test_event,
            commands::app::about,
            commands::licenses::third_party_licenses,
            commands::app::capabilities,
            commands::cheevos::cheevos_account,
            commands::cheevos::cheevos_login,
            commands::cheevos::cheevos_logout,
            commands::cheevos::game_cheevos,
            commands::cheevos::cheevos_badge,
            commands::stores::stores_status,
            commands::stores::steam_connect,
            commands::stores::steam_disconnect,
            commands::linux::steam_add_shortcut,
            commands::stores::install_store_game,
            commands::downloads::downloads,
            commands::downloads::install_game,
            commands::downloads::update_game,
            commands::downloads::download_move_to_front,
            commands::downloads::download_remove,
            commands::downloads::download_pause,
            commands::downloads::download_resume,
            commands::downloads::manage_download,
            commands::downloads::install_target,
            commands::downloads::uninstall_game,
            commands::downloads::set_library_dir,
            commands::phone::phone_form_start,
            commands::phone::phone_form_stop,
            commands::stores::store_connect,
            commands::stores::store_connect_code,
            commands::stores::store_login_url,
            commands::stores::store_disconnect,
            commands::app::open_folder,
            commands::library::import_warnings,
            #[cfg(desktop)]
            commands::app::check_update,
            #[cfg(desktop)]
            commands::app::install_update,
            commands::library::game_fields,
            commands::library::edit_game,
            commands::library::reset_field,
            commands::library::set_game_hidden,
            commands::library::set_show_hidden_games,
            commands::library::cover_from,
            commands::scraping::scrape,
            commands::scraping::scraper_status,
            commands::scraping::scraper_pause,
            commands::scraping::scraper_clear,
            commands::scraping::scraper_set_account,
            commands::scraping::scraper_set_overwrite,
            commands::emulators::emulators,
            commands::emulators::discover_now,
            commands::emulators::choose_emulator_path,
            commands::emulators::add_emulator_dir,
            commands::emulators::install_emulator,
            commands::emulators::check_emulator_updates,
            commands::emulators::update_all_emulators,
            commands::emulators::uninstall_emulator,
            commands::emulators::guided_install,
            commands::emulators::install_core,
            commands::emulators::install_progress,
            install::emulator_gatekeeper,
            install::open_privacy_settings,
            install::try_launch_emulator,
            install::gatekeeper_launch_failure,
            commands::emulators::set_emulator_domain,
            commands::play::quality_info,
            commands::play::game_quality,
            commands::play::set_game_quality,
            commands::play::game_quality_options,
            commands::emulators::release_emulator,
            commands::app::quit_app,
            commands::app::show_main_window,
            commands::emulators::system_files,
            commands::emulators::import_system_files,
            commands::app::open_path,
            commands::settings::pads,
            commands::settings::set_player_one,
            commands::setup::setup_state,
            commands::setup::setup_step_info,
            commands::setup::setup_step_apply,
            commands::setup::setup_step_skip,
            commands::setup::setup_reset,
            commands::remote::remote_status,
            commands::remote::remote_devices,
            commands::remote::remote_pairing_pending,
            commands::remote::remote_revoke,
            commands::remote::remote_apollo_status,
            commands::remote::remote_add_apollo,
            commands::remote::remote_streamer_login,
            commands::remote::remote_open_streamer_page,
            commands::remote_client::remote_discovered,
            commands::remote_client::remote_hosts,
            commands::remote_client::remote_fingerprint,
            commands::remote_client::remote_pair_start,
            commands::remote_client::remote_pair_finish,
            commands::remote_client::remote_moonlight_setup,
            commands::remote_client::remote_forget,
            commands::remote_client::remote_downloads,
            commands::remote_client::remote_install,
            commands::remote_client::remote_resync,
            commands::android::set_home_app,
            commands::android::set_immersive,
            commands::android::set_orientation,
            commands::android::android_resumed,
            commands::library::import_running,
            #[cfg(target_os = "android")]
            commands::update_android::check_update,
            #[cfg(target_os = "android")]
            commands::update_android::install_update,
            commands::android::android_install,
            commands::android::android_open_unknown_sources,
            commands::android::android_drop_waiting_installs,
            commands::android::android_open_retroarch,
            commands::android::local_network,
            commands::android::android_open_app_settings,
            commands::android::retroarch_core_ready,
            commands::android::retroarch_allowed,
            commands::android::retroarch_install_cores,
            commands::android::android_open_usage_access,
            commands::android::android_move_to_back,
        ])
        .on_page_load(move |_, page| {
            if page.event() == tauri::webview::PageLoadEvent::Finished {
                let _ = page_loaded.send(());
                tracing::info!("start: page in {} ms", started.elapsed().as_millis());
            }
        })
        .setup(move |app| {
            #[cfg(target_os = "android")]
            android_boot(app)
                .map_err(|e| -> Box<dyn std::error::Error> { format!("{e:#}").into() })?;
            let handle = app.handle().clone();
            // Before the window, whose web view takes seconds the very first time on Windows: the
            // games are read meanwhile.
            commands::library::first_import(handle.clone(), page_is_loaded);
            for window in &app.config().app.windows {
                tauri::WebviewWindowBuilder::from_config(app, window)?.build()?;
            }
            tracing::info!("start: window in {} ms", started.elapsed().as_millis());
            #[cfg(all(desktop, feature = "e2e-bridge"))]
            e2e_bridge::start_if_asked(app);
            rom_watch::restart(&handle);
            commands::emulators::start_discovery(handle.clone());
            #[cfg(desktop)]
            input::start(handle.clone());
            writer::start(handle.clone());
            watch::start(handle.clone());
            scraper::start(handle.clone());
            install::start(handle.clone());
            downloads::start(handle.clone());
            #[cfg(desktop)]
            let state = handle.state::<AppState>();
            #[cfg(desktop)]
            if !isolated {
                updates::check_at_startup(handle.clone());
                commands::emulators::check_emulator_updates_at_startup(handle.clone());
                state.sync_autostart();
            }
            #[cfg(target_os = "android")]
            commands::update_android::check_at_startup(handle.clone());
            remote::sync(&handle);
            remote::start_local(&handle);
            // "Start in full screen" is applied when the interface shows the window
            // (`show_main_window`): asked here, on the still hidden window, it was lost.
            let h = handle.clone();
            std::thread::spawn(move || {
                let out = h.state::<AppState>().run_event(Event::Startup);
                for t in out.toasts() {
                    tracing::info!("startup script: {t}");
                    let _ = h.emit("toast", t);
                }
            });
            if let Some(cmd) = handle.state::<AppState>().take_startup() {
                std::thread::spawn(move || session::launch_from_cli(&handle, cmd));
            }
            Ok(())
        })
        .build(with_env_browser_args(tauri::generate_context!()))
        .expect("error while building GameUnite");
    let mut restarting = false;
    app.run(move |handle, event| {
        if let tauri::RunEvent::ExitRequested {
            code: Some(tauri::RESTART_EXIT_CODE),
            ..
        } = event
        {
            restarting = true;
        } else if let tauri::RunEvent::WindowEvent {
            event: tauri::WindowEvent::Focused(focused),
            ..
        } = event
        {
            sleep::on_focus(handle, focused);
        } else if let tauri::RunEvent::Exit = event {
            // A clean-up step (remote server, ES-DE write, a pad or session thread) could hang
            // and leave the process running with no window: it ends after 3 s whatever happens.
            std::thread::spawn(|| {
                std::thread::sleep(std::time::Duration::from_secs(3));
                tracing::warn!("exit: clean-up took over 3 s, ending the process");
                std::process::exit(0);
            });
            let state = handle.state::<AppState>();
            remote::stop_local(handle);
            state.end_active_on_exit();
            state.run_event(Event::Quit);
            if let Err(e) = state.flush_esde() {
                tracing::warn!("ES-DE write at exit: {e:#}");
            }
            // After an update on macOS and Linux: Tauri frees the single-instance lock, then starts
            // the new version. Ending the process here left the player with nothing.
            if !restarting {
                std::process::exit(0);
            }
        }
    });
}

/// WebView2's own `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS`, added to the window's
/// `additionalBrowserArgs`. Tauri passes those explicitly and WebView2 then ignores the
/// variable: the end-to-end tests' `--remote-debugging-port` never reached the browser on
/// Windows (seen on GitHub's runners with WebView2 157, the browser's command line held only the
/// configured arguments).
fn with_env_browser_args<R: tauri::Runtime>(mut ctx: tauri::Context<R>) -> tauri::Context<R> {
    #[cfg_attr(not(windows), allow(unused_mut))]
    let mut extra = std::env::var("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS").unwrap_or_default();
    #[cfg(windows)]
    if screen_reader_runs() {
        extra.push_str(" --force-renderer-accessibility");
    }
    for w in &mut ctx.config_mut().app.windows {
        w.additional_browser_args =
            merge_browser_args(w.additional_browser_args.as_deref(), &extra);
    }
    ctx
}

/// What NVDA, JAWS and Narrator tell Windows while they run. WebView2 describes the page to them
/// only once asked, and NVDA asks as the window opens: about one first start in six, it took the
/// interface for a web page to read, and kept the arrows for itself. Described from the start, the
/// page is read as an application (48 starts out of 48). It costs time at each change of the
/// page, so only for them.
#[cfg(windows)]
fn screen_reader_runs() -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{
        SystemParametersInfoW, SPI_GETSCREENREADER, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
    };
    let mut on = windows::core::BOOL(0);
    // SAFETY: SPI_GETSCREENREADER writes one BOOL, to a variable that outlives the call.
    unsafe {
        SystemParametersInfoW(
            SPI_GETSCREENREADER,
            0,
            Some(std::ptr::from_mut(&mut on).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    }
    .is_ok()
        && on.as_bool()
}

/// The configured arguments followed by the extra ones, or the configured ones alone.
fn merge_browser_args(configured: Option<&str>, extra: &str) -> Option<String> {
    let extra = extra.trim();
    match (
        configured.map(str::trim).filter(|c| !c.is_empty()),
        extra.is_empty(),
    ) {
        (c, true) => c.map(str::to_string),
        (Some(c), false) => Some(format!("{c} {extra}")),
        (None, false) => Some(extra.to_string()),
    }
}

#[cfg(test)]
mod browser_args_tests {
    use super::merge_browser_args;

    #[test]
    fn the_variable_comes_after_the_configured_arguments() {
        let cfg = Some("--disable-features=msWebOOUI --autoplay-policy=no-user-gesture-required");
        assert_eq!(
            merge_browser_args(cfg, " --remote-debugging-port=9333 ").as_deref(),
            Some("--disable-features=msWebOOUI --autoplay-policy=no-user-gesture-required --remote-debugging-port=9333")
        );
        assert_eq!(merge_browser_args(cfg, "").as_deref(), cfg);
        assert_eq!(
            merge_browser_args(None, "--remote-debugging-port=1").as_deref(),
            Some("--remote-debugging-port=1")
        );
        assert_eq!(merge_browser_args(Some(" "), ""), None);
    }
}
