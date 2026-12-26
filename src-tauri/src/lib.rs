//! GameUnite's app crate: the desktop entry point (`main.rs`) and, on mobile, Tauri's
//! `mobile_entry_point` both run [`run`].

mod android_apps;
// The Android release check; kept in the test build so its `FakeHttp` tests run on desktop.
#[cfg(any(target_os = "android", test))]
mod android_update;
mod auth_window;
mod commands;
mod commands_android;
mod commands_downloads;
mod commands_frontends;
mod commands_licenses;
mod commands_linux;
mod commands_phone;
mod commands_remote;
mod commands_remote_client;
mod commands_roots;
mod commands_roots_saf;
mod commands_saves;
mod commands_setup;
mod commands_stores;
#[cfg(target_os = "android")]
mod commands_update_android;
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
    commands_setup::ensure_state(&state, had_settings);
    state.set_secrets(credentials_android::secrets(app.handle()));
    state.set_host_env(commands_android::host_env(app.handle().clone()));
    state.set_intent_host(commands_android::intent_host(app.handle().clone()));
    state.set_android_install_host(commands_android::android_install_host(app.handle().clone()));
    state.set_storage(commands_android::storage(app.handle().clone()));
    state.set_android_apps_source(commands_android::apps_source(app.handle().clone()));
    state.set_network_look(commands_android::network_look(app.handle().clone()));
    app.manage(state);
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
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
        let state = match AppState::load(paths) {
            Ok(s) => s,
            Err(e) => {
                tracing::error!("cannot start: {e:#}");
                eprintln!("GameUnite cannot start: {e:#}");
                std::process::exit(1);
            }
        };
        if !opens_setup {
            commands_setup::ensure_state(&state, had_settings);
        }
        state.set_startup(cli);
        if args.iter().any(|a| a == "--hidden") {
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
            commands::ui_settings,
            commands::pad_state,
            commands::home_rows,
            commands::list_games,
            commands::count_games,
            commands::game,
            commands::similar,
            commands::systems,
            commands::collections,
            commands::genres,
            commands::create_collection,
            commands::rename_collection,
            commands::delete_collection,
            commands::set_in_collection,
            commands::move_collection,
            commands::set_collection_group,
            commands::set_collection_hidden,
            commands::collection_groups,
            commands::save_filter,
            commands::mode_state,
            commands::set_mode,
            commands::set_code,
            commands::screensaver,
            commands::screensaver_event,
            commands::search,
            commands::toggle_favorite,
            commands::launch,
            commands::launch_remote,
            commands_saves::resume_state,
            commands::stop_game,
            commands::reimport,
            commands::emulator_choice,
            commands::set_game_emulator,
            commands::system_emulator_choice,
            commands::set_system_emulator,
            commands::discs,
            commands::set_disc,
            commands::set_play_from,
            commands::open_log,
            commands::settings_get,
            commands::settings_set,
            commands::settings_reset,
            commands::input_map,
            commands::input_capture,
            commands::remap_pad,
            commands::reset_pad,
            commands::system_list,
            commands_roots::roots_list,
            commands_roots::root_add,
            commands_roots::root_remove,
            commands_roots::root_set_watch,
            commands_roots::unrecognised_list,
            commands_roots::unrecognised_fix,
            commands_roots::unrecognised_ignore,
            commands_roots::list_dirs,
            commands_roots::list_files,
            commands_roots::organise_plan,
            commands_roots::organise_apply,
            commands_roots::organise_undo,
            commands_roots_saf::pick_rom_folder,
            commands_roots_saf::root_add_saf,
            commands_frontends::frontends_detect,
            commands_frontends::frontend_import,
            commands::home_spec,
            commands::set_home_spec,
            commands::reset_home,
            commands::themes,
            commands::theme,
            commands::duplicate_theme,
            commands::set_theme_value,
            commands::delete_theme,
            commands::event_scripts,
            commands::test_event,
            commands::about,
            commands_licenses::third_party_licenses,
            commands::capabilities,
            commands::cheevos_account,
            commands::cheevos_login,
            commands::cheevos_logout,
            commands::game_cheevos,
            commands::cheevos_badge,
            commands::stores_status,
            commands::steam_connect,
            commands::steam_disconnect,
            commands_linux::steam_add_shortcut,
            commands::install_store_game,
            commands_downloads::downloads,
            commands_downloads::install_game,
            commands_downloads::update_game,
            commands_downloads::download_move_to_front,
            commands_downloads::download_remove,
            commands_downloads::download_pause,
            commands_downloads::download_resume,
            commands_downloads::manage_download,
            commands_downloads::install_target,
            commands_downloads::uninstall_game,
            commands_downloads::set_library_dir,
            commands_phone::phone_form_start,
            commands_phone::phone_form_stop,
            commands_stores::store_connect,
            commands_stores::store_connect_code,
            commands_stores::store_login_url,
            commands_stores::store_disconnect,
            commands::open_folder,
            commands::import_warnings,
            #[cfg(desktop)]
            commands::check_update,
            #[cfg(desktop)]
            commands::install_update,
            commands::game_fields,
            commands::edit_game,
            commands::reset_field,
            commands::set_game_hidden,
            commands::set_show_hidden_games,
            commands::cover_from,
            commands::scrape,
            commands::scraper_status,
            commands::scraper_pause,
            commands::scraper_clear,
            commands::scraper_set_account,
            commands::scraper_set_overwrite,
            commands::emulators,
            commands::discover_now,
            commands::choose_emulator_path,
            commands::add_emulator_dir,
            commands::install_emulator,
            commands::check_emulator_updates,
            commands::update_all_emulators,
            commands::uninstall_emulator,
            commands::guided_install,
            commands::install_core,
            commands::install_progress,
            install::emulator_gatekeeper,
            install::open_privacy_settings,
            install::try_launch_emulator,
            install::gatekeeper_launch_failure,
            commands::set_emulator_domain,
            commands::quality_info,
            commands::game_quality,
            commands::set_game_quality,
            commands::game_quality_options,
            commands::release_emulator,
            commands::quit_app,
            commands::show_main_window,
            commands::system_files,
            commands::import_system_files,
            commands::open_path,
            commands::pads,
            commands::set_player_one,
            commands_setup::setup_state,
            commands_setup::setup_step_info,
            commands_setup::setup_step_apply,
            commands_setup::setup_step_skip,
            commands_setup::setup_reset,
            commands_remote::remote_status,
            commands_remote::remote_devices,
            commands_remote::remote_pairing_pending,
            commands_remote::remote_revoke,
            commands_remote::remote_apollo_status,
            commands_remote::remote_add_apollo,
            commands_remote::remote_streamer_login,
            commands_remote::remote_open_streamer_page,
            commands_remote_client::remote_discovered,
            commands_remote_client::remote_hosts,
            commands_remote_client::remote_fingerprint,
            commands_remote_client::remote_pair_start,
            commands_remote_client::remote_pair_finish,
            commands_remote_client::remote_moonlight_setup,
            commands_remote_client::remote_forget,
            commands_remote_client::remote_downloads,
            commands_remote_client::remote_install,
            commands_remote_client::remote_resync,
            commands_android::set_home_app,
            commands_android::set_immersive,
            commands_android::set_orientation,
            commands_android::android_resumed,
            commands::import_running,
            #[cfg(target_os = "android")]
            commands_update_android::check_update,
            #[cfg(target_os = "android")]
            commands_update_android::install_update,
            commands_android::android_install,
            commands_android::android_open_unknown_sources,
            commands_android::android_drop_waiting_installs,
            commands_android::android_open_retroarch,
            commands_android::local_network,
            commands_android::android_open_app_settings,
            commands_android::retroarch_core_ready,
            commands_android::retroarch_allowed,
            commands_android::retroarch_install_cores,
            commands_android::android_open_usage_access,
            commands_android::android_move_to_back,
        ])
        .setup(move |app| {
            #[cfg(target_os = "android")]
            android_boot(app)
                .map_err(|e| -> Box<dyn std::error::Error> { format!("{e:#}").into() })?;
            #[cfg(all(desktop, feature = "e2e-bridge"))]
            e2e_bridge::start_if_asked(app);
            let handle = app.handle().clone();
            commands::start_import(handle.clone());
            rom_watch::restart(&handle);
            commands::start_discovery(handle.clone());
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
                commands::check_emulator_updates_at_startup(handle.clone());
                state.sync_autostart();
            }
            #[cfg(target_os = "android")]
            commands_update_android::check_at_startup(handle.clone());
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
    app.run(|handle, event| {
        if let tauri::RunEvent::WindowEvent {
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
            std::process::exit(0);
        }
    });
}

/// WebView2's own `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS`, added to the window's
/// `additionalBrowserArgs`. Tauri passes those explicitly and WebView2 then ignores the
/// variable: the end-to-end tests' `--remote-debugging-port` never reached the browser on
/// Windows (seen on GitHub's runners with WebView2 157, the browser's command line held only the
/// configured arguments).
fn with_env_browser_args<R: tauri::Runtime>(mut ctx: tauri::Context<R>) -> tauri::Context<R> {
    let extra = std::env::var("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS").unwrap_or_default();
    for w in &mut ctx.config_mut().app.windows {
        w.additional_browser_args =
            merge_browser_args(w.additional_browser_args.as_deref(), &extra);
    }
    ctx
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
