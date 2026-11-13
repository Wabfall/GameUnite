//! Installing Android emulators through the official channels (spec §7.5): the Play Store,
//! F-Droid, or the author's APK whose SHA-256 is checked before Android's system installer
//! takes over. Android never installs silently: the system asks the user to confirm.

use crate::catalog::Entry;
use crate::download::{fetch, DownloadError};
use gu_http::Http;
use std::path::Path;

/// The exact error text the install thread reports when Android forbids unknown sources; the
/// interface opens its settings screen and explains before the user retries.
pub const NEEDS_PERMISSION: &str = "needsPermission";

/// What `install_apk` did: the system installer is showing its confirmation, or GameUnite may
/// not install unknown apps yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AndroidInstallStart {
    Started,
    NeedsPermission,
}

#[derive(Debug, thiserror::Error)]
pub enum AndroidInstallError {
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
    /// Hands the checked APK to the system installer. Android asks the user to confirm; the
    /// final result arrives later as an `android-install-result` event.
    fn install_apk(&self, path: &Path) -> Result<AndroidInstallStart, String>;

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
        entry(
            format!("{:x}", Sha256::digest(BODY)),
            true,
            Some("com.flycast"),
        )
    }

    #[derive(Default)]
    struct FakeHost {
        installed: Mutex<Vec<PathBuf>>,
        stores: Mutex<Vec<String>>,
        fdroid: Mutex<Vec<String>>,
        permission: bool,
    }

    impl AndroidInstallHost for FakeHost {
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
