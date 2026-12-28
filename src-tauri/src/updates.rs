//! Updates (spec §13): `tauri-plugin-updater`, on by default (`updates.enabled`), reading the
//! `latest.json` of the GitHub release unless `updates.endpoint` names another one. A release
//! candidate reads the one of the newest version, candidates included (`releases`): GitHub's
//! "latest" address never leads to a pre-release. Signature checked with the public key of
//! `tauri.conf.json`.

use crate::events::UpdateInfo;
use crate::releases;
use crate::state::AppState;
use gu_http::{Http, ReqwestHttp};
use std::path::Path;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_updater::{Update, UpdaterExt};

const MANIFEST: &str = "latest.json";
/// Left in the cache by an update the player asked for, taken by the version it starts.
const SHOW_AFTER: &str = "show-after-update";

/// The `latest.json` a pre-release at version `current` reads; `None` when no published version
/// has one.
fn prerelease_manifest(http: &dyn Http, current: &str) -> Result<Option<String>, String> {
    let has_manifest = |r: &releases::Release| r.assets.iter().any(|a| a.name == MANIFEST);
    Ok(releases::fetch(http, current, has_manifest)?
        .and_then(|r| r.assets.into_iter().find(|a| a.name == MANIFEST))
        .map(|a| a.browser_download_url))
}

async fn find(app: &AppHandle) -> Result<Option<Update>, String> {
    let u = app.state::<AppState>().settings().updates;
    if !u.enabled {
        return Err("updates_off".into());
    }
    let current = env!("CARGO_PKG_VERSION");
    let endpoint = if u.endpoint.is_empty() && releases::is_prerelease(current) {
        let found = tauri::async_runtime::spawn_blocking(move || {
            prerelease_manifest(&ReqwestHttp::new()?, current)
        })
        .await
        .map_err(|e| e.to_string())??;
        match found {
            Some(url) => url,
            None => return Ok(None),
        }
    } else {
        u.effective_endpoint().to_string()
    };
    let url =
        tauri::Url::parse(&endpoint).map_err(|_| "setting_invalid:updates.endpoint".to_string())?;
    let updater = app
        .updater_builder()
        .endpoints(vec![url])
        .map_err(|e| e.to_string())?
        .build()
        .map_err(|e| e.to_string())?;
    updater.check().await.map_err(|e| e.to_string())
}

pub async fn check(app: &AppHandle) -> Result<Option<UpdateInfo>, String> {
    // The window only says to check the connection: the log keeps the reason.
    let found = find(app).await.inspect_err(|e| {
        if e != "updates_off" {
            tracing::warn!("update check: {e}");
        }
    })?;
    Ok(found.map(|u| UpdateInfo {
        version: u.version.clone(),
        notes: u.body.clone(),
    }))
}

/// The new version is started with the arguments of the one before. When that one had been started
/// hidden (with the computer, by a stream), `--hidden` came along and the player who had just
/// pressed Install saw nothing come back.
fn ask_to_show(cache: &Path) {
    if let Err(e) = std::fs::write(cache.join(SHOW_AFTER), "") {
        tracing::warn!("update: {e}");
    }
}

/// Whether this start follows an update the player asked for: its window shows whatever the
/// arguments say. True once.
pub fn takes_the_screen_after_update(cache: &Path) -> bool {
    std::fs::remove_file(cache.join(SHOW_AFTER)).is_ok()
}

/// Downloads, installs (NSIS, passive) and restarts.
pub async fn install(app: &AppHandle) -> Result<(), String> {
    let Some(u) = find(app).await? else {
        return Err("update_none".into());
    };
    let cache = app.state::<AppState>().paths.cache_dir.clone();
    // Before the installer: on Windows it ends this process itself.
    ask_to_show(&cache);
    if let Err(e) = u.download_and_install(|_, _| {}, || {}).await {
        takes_the_screen_after_update(&cache);
        return Err(e.to_string());
    }
    tracing::info!("update {} installed, restarting", u.version);
    app.restart()
}

/// At startup, when switched on: `update_available` if a version is waiting.
pub fn check_at_startup(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        if let Ok(Some(info)) = check(&app).await {
            let _ = app.emit("update_available", info);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use gu_http::FakeHttp;

    #[test]
    fn the_version_an_update_starts_shows_its_window_once() {
        let cache = tempfile::tempdir().unwrap();
        assert!(!takes_the_screen_after_update(cache.path()));
        ask_to_show(cache.path());
        assert!(takes_the_screen_after_update(cache.path()));
        assert!(!takes_the_screen_after_update(cache.path()));
    }

    #[test]
    fn a_pre_release_reads_the_manifest_of_the_newest_version() {
        let http = FakeHttp::new();
        http.on(
            "releases?per_page",
            200,
            r#"[{"tag_name":"v0.5.0-rc.5","assets":[
                    {"name":"GameUnite.app.tar.gz","browser_download_url":"https://example.invalid/5/app"},
                    {"name":"latest.json","browser_download_url":"https://example.invalid/5/latest.json"}]},
                {"tag_name":"v0.5.0-rc.4","assets":[
                    {"name":"latest.json","browser_download_url":"https://example.invalid/4/latest.json"}]}]"#,
        );
        assert_eq!(
            prerelease_manifest(&http, "0.5.0-rc.4").unwrap().as_deref(),
            Some("https://example.invalid/5/latest.json")
        );
    }
    /// `cargo test -p gameunite live_manifest -- --ignored --nocapture`: the real releases.
    #[test]
    #[ignore = "reads GitHub"]
    fn live_manifest() {
        let http = ReqwestHttp::new().unwrap();
        let url = prerelease_manifest(&http, "0.5.0-rc.1").unwrap().unwrap();
        println!("{url}");
        assert_eq!(http.get(&url).unwrap().status, 200);
    }
}
