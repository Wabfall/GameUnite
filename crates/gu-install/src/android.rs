//! Installing Android emulators through the official channels (spec §7.5): the Play Store,
//! F-Droid, or the author's APK whose SHA-256 is checked before Android's system installer
//! takes over. Android never installs silently: the system asks the user to confirm.

use crate::catalog::Entry;
use crate::download::{fetch, DownloadError};
use gu_http::Http;
use std::path::Path;

/// What `install_apk` did: the system installer is showing its confirmation, or GameUnite may
/// not install unknown apps yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AndroidInstallStart {
    Started,
    NeedsPermission,
}

/// What the user or Android answered to an install.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InstallEnd {
    Installed,
    /// The user closed the confirmation: not an error.
    Declined,
    Failed(String),
}

#[derive(Debug, thiserror::Error)]
pub enum AndroidInstallError {
    #[error("{0} has no install channel called {1}")]
    UnknownChannel(String, String),
    #[error("{0} has no Android build in the catalogue")]
    NotAndroid(String),
    #[error("{0} has no official APK in the catalogue")]
    NoApk(String),
    #[error("{0} is not on the Play Store")]
    NoPlayStore(String),
    #[error("{0} is not on F-Droid")]
    NoFdroid(String),
    #[error(transparent)]
    Download(#[from] DownloadError),
    #[error("{0}")]
    Host(String),
}

/// What only Android can do for an install. The Tauri plugin implements it; tests use a fake.
pub trait AndroidInstallHost: Send + Sync {
    /// Android lets GameUnite install apps ("install unknown apps").
    fn can_install(&self) -> bool;

    /// GameUnite is the app on screen. Behind another one, Android cuts its network and does
    /// not show the installer's confirmation.
    fn in_front(&self) -> bool;

    /// Hands the checked APK to the system installer. Android asks the user to confirm; the
    /// answer is in `install_result`.
    fn install_apk(&self, path: &Path) -> Result<AndroidInstallStart, String>;

    /// How the last `install_apk` of this package ended; `None` while Android asks.
    fn install_result(&self, package: &str) -> Option<InstallEnd>;

    /// Between two looks at the state above.
    fn pause(&self) {
        std::thread::sleep(std::time::Duration::from_millis(500));
    }

    /// Opens `market://details?id=<package>`, falling back to its https Play page.
    fn open_play_store(&self, package: &str) -> Result<(), String>;

    /// Opens `fdroid.app://details?id=<package>`, falling back to its F-Droid web page.
    fn open_fdroid(&self, package: &str) -> Result<(), String>;
}

/// The app URI first, the https page when no app handles it.
pub fn play_store_uris(package: &str) -> (String, String) {
    (
        format!("market://details?id={package}"),
        format!("https://play.google.com/store/apps/details?id={package}"),
    )
}

/// The F-Droid app URI first, the F-Droid web page when no app handles it.
pub fn fdroid_uris(package: &str) -> (String, String) {
    (
        format!("fdroid.app://details?id={package}"),
        format!("https://f-droid.org/packages/{package}/"),
    )
}

/// The file name of an APK download: no version can escape the downloads folder.
pub fn apk_file_name(id: &str, version: &str) -> String {
    let version: String = version
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect();
    format!("{id}-{version}.apk")
}

/// The channel used when nobody chose one: the Play Store keeps the app up to date and needs
/// no permission, then the author's APK, then F-Droid. The interface ranks them the same way.
pub fn best_channel(entry: &Entry) -> Option<&'static str> {
    let android = entry.android_arm64.as_ref()?;
    if android.play_store {
        Some("playStore")
    } else if android.apk.is_some() {
        Some("apk")
    } else {
        android.fdroid.is_some().then_some("fdroid")
    }
}

/// Looks (one per `pause`) before giving up on the user: about ten minutes.
const PATIENCE: u32 = 1200;
/// Downloads cut by Android because GameUnite was not on screen.
const DOWNLOAD_TRIES: u32 = 5;

fn wait_until(host: &dyn AndroidInstallHost, looks: u32, done: impl Fn() -> bool) -> bool {
    for _ in 0..looks {
        if done() {
            return true;
        }
        host.pause();
    }
    done()
}

/// One install from start to end, so that several follow each other instead of piling up their
/// store pages and confirmations: the page opened and GameUnite back in front, or the APK
/// downloaded (again when Android cut it), handed over and answered.
pub fn run(
    http: &dyn Http,
    host: &dyn AndroidInstallHost,
    entry: &Entry,
    channel: &str,
    dir: &Path,
) -> Result<AndroidInstallStart, AndroidInstallError> {
    let back = || {
        // The page takes a moment to cover GameUnite; an install without a store never does.
        if wait_until(host, 10, || !host.in_front()) {
            wait_until(host, PATIENCE, || host.in_front());
        }
    };
    match channel {
        "playStore" => {
            open_play_store(host, entry)?;
            back();
        }
        "fdroid" => {
            open_fdroid(host, entry)?;
            back();
        }
        "apk" => {
            // Asked before a download of several hundred MB, not after.
            if !host.can_install() {
                return Ok(AndroidInstallStart::NeedsPermission);
            }
            let mut tries = 0;
            let start = loop {
                tries += 1;
                match install_apk(http, host, entry, dir) {
                    Err(AndroidInstallError::Download(e))
                        if tries < DOWNLOAD_TRIES && e != DownloadError::Hash =>
                    {
                        tracing::info!("{}: {e}, again", entry.id);
                        host.pause();
                        wait_until(host, PATIENCE, || host.in_front());
                    }
                    other => break other?,
                }
            };
            if start == AndroidInstallStart::NeedsPermission {
                return Ok(start);
            }
            let package = entry.android_arm64.as_ref().map_or("", |a| &a.package);
            let answered = || host.install_result(package).is_some();
            wait_until(host, PATIENCE, answered);
            if let Some(InstallEnd::Failed(e)) = host.install_result(package) {
                return Err(AndroidInstallError::Host(e));
            }
        }
        other => {
            return Err(AndroidInstallError::UnknownChannel(
                entry.name.clone(),
                other.to_string(),
            ))
        }
    }
    Ok(AndroidInstallStart::Started)
}

/// Downloads the entry's APK with its SHA-256 checked, then hands it to the system installer.
/// A wrong hash is deleted by `fetch` and the host is never called.
pub fn install_apk(
    http: &dyn Http,
    host: &dyn AndroidInstallHost,
    entry: &Entry,
    dir: &Path,
) -> Result<AndroidInstallStart, AndroidInstallError> {
    let android = entry
        .android_arm64
        .as_ref()
        .ok_or_else(|| AndroidInstallError::NotAndroid(entry.name.clone()))?;
    let apk = android
        .apk
        .as_ref()
        .ok_or_else(|| AndroidInstallError::NoApk(entry.name.clone()))?;
    let path = fetch(
        http,
        &apk.url,
        &apk.sha256,
        dir,
        &apk_file_name(&entry.id, &apk.version),
    )?;
    wait_until(host, PATIENCE, || host.in_front());
    host.install_apk(&path).map_err(AndroidInstallError::Host)
}

/// Opens the entry's Play Store page.
pub fn open_play_store(
    host: &dyn AndroidInstallHost,
    entry: &Entry,
) -> Result<(), AndroidInstallError> {
    let android = entry
        .android_arm64
        .as_ref()
        .ok_or_else(|| AndroidInstallError::NotAndroid(entry.name.clone()))?;
    if !android.play_store {
        return Err(AndroidInstallError::NoPlayStore(entry.name.clone()));
    }
    host.open_play_store(&android.package)
        .map_err(AndroidInstallError::Host)
}

/// Opens the entry's F-Droid page (its F-Droid id can differ from its Android package).
pub fn open_fdroid(
    host: &dyn AndroidInstallHost,
    entry: &Entry,
) -> Result<(), AndroidInstallError> {
    let android = entry
        .android_arm64
        .as_ref()
        .ok_or_else(|| AndroidInstallError::NotAndroid(entry.name.clone()))?;
    let package = android
        .fdroid
        .as_deref()
        .ok_or_else(|| AndroidInstallError::NoFdroid(entry.name.clone()))?;
    host.open_fdroid(package).map_err(AndroidInstallError::Host)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::{AndroidApk, AndroidEntry, Archive, Asset, Kind, Policy};
    use gu_http::FakeHttp;
    use sha2::{Digest, Sha256};
    use std::path::{Path, PathBuf};
    use std::sync::Mutex;

    const BODY: &[u8] = b"an apk";

    fn entry(sha256: String, play_store: bool, fdroid: Option<&str>) -> Entry {
        Entry {
            id: "flycast".into(),
            name: "Flycast".into(),
            kind: Kind::Emulator,
            systems: vec!["dreamcast".into()],
            license: "GPL-2.0-or-later".into(),
            license_url: "https://l".into(),
            homepage: "https://h".into(),
            donate_url: None,
            policy: Policy::Direct,
            policy_note: String::new(),
            download_page: None,
            asset_pattern: None,
            windows_x64: Some(Asset {
                version: "1".into(),
                url: "https://s/w.zip".into(),
                sha256: "a".repeat(64),
                size: 1,
                archive: Archive::Zip,
                root: String::new(),
                exe: "x.exe".into(),
                app: None,
                portable: Vec::new(),
            }),
            macos_arm64: None,
            macos_x64: None,
            linux_x64: None,
            android_arm64: Some(AndroidEntry {
                package: "com.flycast.emulator".into(),
                play_store,
                fdroid: fdroid.map(str::to_string),
                apk: Some(AndroidApk {
                    version: "2.7".into(),
                    url: "https://s/flycast-2.7.apk".into(),
                    sha256,
                    size: BODY.len() as u64,
                }),
            }),
        }
    }

    fn good_entry() -> Entry {
        entry(hex::encode(Sha256::digest(BODY)), true, Some("com.flycast"))
    }

    #[derive(Default)]
    struct FakeHost {
        installed: Mutex<Vec<PathBuf>>,
        stores: Mutex<Vec<String>>,
        fdroid: Mutex<Vec<String>>,
        permission: bool,
        end: Option<InstallEnd>,
        /// Looks left before GameUnite is back in front.
        away: Mutex<u32>,
    }

    impl AndroidInstallHost for FakeHost {
        fn can_install(&self) -> bool {
            self.permission
        }

        fn in_front(&self) -> bool {
            *self.away.lock().unwrap() == 0
        }

        fn install_result(&self, _package: &str) -> Option<InstallEnd> {
            self.end.clone()
        }

        fn pause(&self) {
            let mut away = self.away.lock().unwrap();
            *away = away.saturating_sub(1);
        }

        fn install_apk(&self, path: &Path) -> Result<AndroidInstallStart, String> {
            self.installed
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .push(path.to_path_buf());
            if self.permission {
                Ok(AndroidInstallStart::Started)
            } else {
                Ok(AndroidInstallStart::NeedsPermission)
            }
        }

        fn open_play_store(&self, package: &str) -> Result<(), String> {
            self.stores
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .push(package.to_string());
            Ok(())
        }

        fn open_fdroid(&self, package: &str) -> Result<(), String> {
            self.fdroid
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .push(package.to_string());
            Ok(())
        }
    }

    fn with_permission() -> FakeHost {
        FakeHost {
            permission: true,
            end: Some(InstallEnd::Installed),
            ..FakeHost::default()
        }
    }

    #[test]
    fn an_apk_downloads_checks_its_hash_then_calls_the_system_installer() {
        let d = tempfile::tempdir().unwrap();
        let http = FakeHttp::new();
        http.on("flycast-2.7.apk", 200, BODY.to_vec());
        let host = with_permission();
        let start = install_apk(&http, &host, &good_entry(), d.path()).expect("the APK installs");
        assert_eq!(start, AndroidInstallStart::Started);
        let installed = host.installed.lock().unwrap();
        assert_eq!(installed.len(), 1);
        let path = &installed[0];
        assert_eq!(path.file_name().unwrap(), "flycast-2.7.apk");
        assert_eq!(std::fs::read(path).unwrap(), BODY);
    }

    #[test]
    fn an_install_asks_the_permission_before_it_downloads() {
        let d = tempfile::tempdir().unwrap();
        let http = FakeHttp::new();
        http.on("flycast-2.7.apk", 200, BODY.to_vec());
        let host = FakeHost::default();
        let start = run(&http, &host, &good_entry(), "apk", d.path()).unwrap();
        assert_eq!(start, AndroidInstallStart::NeedsPermission);
        assert_eq!(std::fs::read_dir(d.path()).unwrap().count(), 0);
        assert!(host.installed.lock().unwrap().is_empty());
    }

    #[test]
    fn an_install_reports_what_android_answered() {
        let d = tempfile::tempdir().unwrap();
        let http = FakeHttp::new();
        http.on("flycast-2.7.apk", 200, BODY.to_vec());
        let ends = |end: InstallEnd| {
            let host = FakeHost {
                permission: true,
                end: Some(end),
                // Away when the download ends: the confirmation waits for the user.
                away: Mutex::new(3),
                ..FakeHost::default()
            };
            run(&http, &host, &good_entry(), "apk", d.path())
        };
        assert!(ends(InstallEnd::Installed).is_ok());
        assert!(ends(InstallEnd::Declined).is_ok(), "closing it is a choice");
        let error = ends(InstallEnd::Failed("another signature".into())).unwrap_err();
        assert_eq!(error.to_string(), "another signature");
    }

    #[test]
    fn a_download_that_cannot_finish_says_so() {
        let d = tempfile::tempdir().unwrap();
        let http = FakeHttp::new();
        http.on("flycast-2.7.apk", 503, Vec::new());
        let error = run(&http, &with_permission(), &good_entry(), "apk", d.path()).unwrap_err();
        assert!(matches!(
            error,
            AndroidInstallError::Download(DownloadError::Status(503))
        ));
    }

    #[test]
    fn without_a_choice_the_play_store_comes_first() {
        let mut e = good_entry();
        assert_eq!(best_channel(&e), Some("playStore"));
        e.android_arm64.as_mut().unwrap().play_store = false;
        assert_eq!(best_channel(&e), Some("apk"));
        e.android_arm64.as_mut().unwrap().apk = None;
        assert_eq!(best_channel(&e), Some("fdroid"));
        e.android_arm64 = None;
        assert_eq!(best_channel(&e), None);
    }

    #[test]
    fn a_wrong_hash_never_calls_the_host() {
        let d = tempfile::tempdir().unwrap();
        let http = FakeHttp::new();
        http.on("flycast-2.7.apk", 200, b"evil".to_vec());
        let host = with_permission();
        let wrong = entry("b".repeat(64), true, None);
        let error = install_apk(&http, &host, &wrong, d.path()).unwrap_err();
        assert!(matches!(
            error,
            AndroidInstallError::Download(DownloadError::Hash)
        ));
        assert!(
            host.installed.lock().unwrap().is_empty(),
            "nothing unchecked reaches the installer"
        );
    }

    #[test]
    fn a_missing_permission_is_a_distinct_outcome() {
        let d = tempfile::tempdir().unwrap();
        let http = FakeHttp::new();
        http.on("flycast-2.7.apk", 200, BODY.to_vec());
        let host = FakeHost::default();
        let start = install_apk(&http, &host, &good_entry(), d.path()).unwrap();
        assert_eq!(start, AndroidInstallStart::NeedsPermission);
        assert_eq!(
            host.installed.lock().unwrap().len(),
            1,
            "the host was asked"
        );
    }

    #[test]
    fn the_store_and_fdroid_pages_use_the_app_uri_with_a_web_fallback() {
        assert_eq!(
            play_store_uris("com.flycast.emulator"),
            (
                "market://details?id=com.flycast.emulator".to_string(),
                "https://play.google.com/store/apps/details?id=com.flycast.emulator".to_string(),
            )
        );
        assert_eq!(
            fdroid_uris("org.flycast"),
            (
                "fdroid.app://details?id=org.flycast".to_string(),
                "https://f-droid.org/packages/org.flycast/".to_string(),
            )
        );
    }

    #[test]
    fn opening_a_channel_calls_the_host_with_the_right_package() {
        let host = FakeHost::default();
        open_play_store(&host, &good_entry()).unwrap();
        open_fdroid(&host, &good_entry()).unwrap();
        assert_eq!(
            *host.stores.lock().unwrap(),
            vec!["com.flycast.emulator".to_string()]
        );
        assert_eq!(
            *host.fdroid.lock().unwrap(),
            vec!["com.flycast".to_string()],
            "the F-Droid id, not necessarily the Android package"
        );
    }

    #[test]
    fn channels_the_catalogue_does_not_list_are_refused() {
        let host = FakeHost::default();
        let mut e = good_entry();
        e.android_arm64.as_mut().unwrap().play_store = false;
        assert!(matches!(
            open_play_store(&host, &e),
            Err(AndroidInstallError::NoPlayStore(_))
        ));
        e.android_arm64.as_mut().unwrap().fdroid = None;
        assert!(matches!(
            open_fdroid(&host, &e),
            Err(AndroidInstallError::NoFdroid(_))
        ));
        e.android_arm64 = None;
        assert!(matches!(
            open_play_store(&host, &e),
            Err(AndroidInstallError::NotAndroid(_))
        ));
        let no_apk = {
            let mut e = good_entry();
            e.android_arm64.as_mut().unwrap().apk = None;
            e
        };
        let d = tempfile::tempdir().unwrap();
        assert!(matches!(
            install_apk(&FakeHttp::new(), &host, &no_apk, d.path()),
            Err(AndroidInstallError::NoApk(_))
        ));
    }

    #[test]
    fn apk_file_names_cannot_escape_the_download_folder() {
        assert_eq!(apk_file_name("flycast", "2.7"), "flycast-2.7.apk");
        assert_eq!(
            apk_file_name("flycast", "../2.7 beta"),
            "flycast-.._2.7_beta.apk"
        );
    }
}
