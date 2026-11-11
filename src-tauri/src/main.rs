#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod events;
mod input;
mod protocol;
mod state;

use gu_core::AppPaths;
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
    let (writer, guard) = tracing_appender::non_blocking(appender);
    tracing_subscriber::fmt()
        .with_writer(writer)
        .with_ansi(false)
        .with_max_level(tracing::Level::INFO)
        .init();
    Some(guard)
}

fn main() {
    let paths = AppPaths::detect();
    let _ = paths.ensure_dirs();
    let _log = init_logging(&paths.log_dir);
    tracing::info!("GameUnite {} starting", env!("CARGO_PKG_VERSION"));
    let state = match state::AppState::load(paths) {
        Ok(s) => s,
        Err(e) => {
            tracing::error!("cannot start: {e:#}");
            eprintln!("GameUnite cannot start: {e:#}");
            std::process::exit(1);
        }
    };
    tauri::Builder::default()
        .manage(state)
        .register_asynchronous_uri_scheme_protocol("gu", protocol::handler)
        .invoke_handler(tauri::generate_handler![
            commands::ui_settings,
            commands::home_rows,
            commands::list_games,
            commands::count_games,
            commands::game,
            commands::similar,
            commands::systems,
            commands::collections,
            commands::search,
            commands::toggle_favorite,
            commands::launch,
            commands::reimport,
        ])
        .setup(|app| {
            commands::start_import(app.handle().clone());
            input::start(app.handle().clone());
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running GameUnite");
}
