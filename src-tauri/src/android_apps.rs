//! Android: the launchable apps behind the `androidgames` system, and their exported icons.

#[cfg(target_os = "android")]
use gu_app::android_apps::AppEntry;
#[cfg(target_os = "android")]
use std::path::Path;
#[cfg(target_os = "android")]
use tauri::AppHandle;

/// The icon file must be (re)written: missing, or older than the app's last update.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
fn needs_export(file_mtime: Option<i64>, updated_at: i64) -> bool {
    file_mtime.is_none_or(|m| m < updated_at)
}

#[cfg(target_os = "android")]
fn mtime(path: &Path) -> Option<i64> {
    let modified = std::fs::metadata(path).ok()?.modified().ok()?;
    let secs = modified
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_secs();
    i64::try_from(secs).ok()
}

/// The installed launchable apps with their icon and banner files under `<media>/android`.
/// Never fails: an error is logged and the app is listed without art (or not at all).
#[cfg(target_os = "android")]
pub fn collect(app: &AppHandle, media_dir: &Path) -> Vec<AppEntry> {
    use gu_android::GuAndroidExt;
    let apps = match app.gu_android().apps() {
        Ok(a) => a,
        Err(e) => {
            tracing::warn!("android apps: {e}");
            return Vec::new();
        }
    };
    let dir = media_dir.join("android");
    if let Err(e) = std::fs::create_dir_all(&dir) {
        tracing::warn!("android icons folder: {e}");
    }
    apps.into_iter()
        .map(|a| {
            let icon = dir.join(format!("{}.png", a.package));
            let banner = dir.join(format!("{}-banner.png", a.package));
            if needs_export(mtime(&icon), a.updated_at) {
                let (i, b) = (icon.to_string_lossy(), banner.to_string_lossy());
                if let Err(e) = app.gu_android().app_icon(&a.package, &i, &b) {
                    tracing::warn!("icon of {}: {e}", a.package);
                }
            }
            AppEntry {
                icon: icon.is_file().then_some(icon),
                banner: banner.is_file().then_some(banner),
                package: a.package,
                activity: a.activity,
                label: a.label,
                is_game: a.is_game,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::needs_export;

    #[test]
    fn exports_when_missing_or_older_than_the_update() {
        assert!(needs_export(None, 100));
        assert!(needs_export(Some(99), 100));
        assert!(!needs_export(Some(100), 100));
        assert!(!needs_export(Some(200), 100));
    }
}
