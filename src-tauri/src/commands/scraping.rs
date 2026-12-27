//! Texts and images to look for.

use super::{err, CmdResult};
use crate::events::ScrapeStatus;
use crate::state::AppState;
use gu_core::MediaKind;
use gu_library::ScrapeScope;
use tauri::{AppHandle, Manager};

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
