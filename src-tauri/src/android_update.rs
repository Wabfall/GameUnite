//! Android updates (A3.3): Tauri's updater has no Android backend, so GameUnite reads its
//! GitHub releases (`releases`) and hands its arm64 APK to the system installer.
//!
//! The logic lives here, out of the Android-only command module, so that it runs on every
//! platform and its tests use `FakeHttp` like the other network code.

use crate::events::UpdateInfo;
use crate::releases::{self, is_newer, version_of, Asset, Release};
use gu_http::Http;
use std::path::{Path, PathBuf};

/// The APK the release job uploads: `GameUnite-<version>-arm64.apk`.
pub const APK_SUFFIX: &str = "-arm64.apk";

/// The arm64 APK among the release's assets, if the release has one.
pub fn apk_asset(release: &Release) -> Option<&Asset> {
    release
        .assets
        .iter()
        .find(|a| a.name.starts_with("GameUnite-") && a.name.ends_with(APK_SUFFIX))
}

/// The release to look at from version `current`, and its APK; `Ok(None)` without an APK.
pub fn fetch(http: &dyn Http, current: &str) -> Result<Option<(Release, Asset)>, String> {
    let release = releases::fetch(http, current, |r| apk_asset(r).is_some())?;
    Ok(release.and_then(|r| apk_asset(&r).cloned().map(|asset| (r, asset))))
}

/// The update to offer, if the latest release is newer than `current`.
pub fn check(http: &dyn Http, current: &str) -> Result<Option<UpdateInfo>, String> {
    match fetch(http, current)? {
        Some((release, _)) => {
            let latest = version_of(&release.tag_name);
            if !is_newer(latest, current) {
                return Ok(None);
            }
            Ok(Some(UpdateInfo {
                version: latest.to_string(),
                notes: release.body,
            }))
        }
        None => Ok(None),
    }
}

/// Downloads the APK into `dir`; returns the file the installer reads.
pub fn download(http: &dyn Http, asset: &Asset, dir: &Path) -> Result<PathBuf, String> {
    let name = Path::new(&asset.name)
        .file_name()
        .and_then(|n| n.to_str())
        .filter(|n| !n.is_empty())
        .ok_or("update_bad_name")?;
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let dest = dir.join(name);
    let status = http.download(&asset.browser_download_url, &dest)?;
    if status != 200 {
        return Err(format!("update_http_{status}"));
    }
    Ok(dest)
}

#[cfg(test)]
mod tests {
    use super::*;
    use gu_http::FakeHttp;

    fn release_json(tag: &str, assets: &[(&str, &str)]) -> String {
        let assets: Vec<String> = assets
            .iter()
            .map(|(name, url)| format!(r#"{{"name":"{name}","browser_download_url":"{url}"}}"#))
            .collect();
        format!(
            r#"{{"tag_name":"{tag}","body":"notes","assets":[{}]}}"#,
            assets.join(",")
        )
    }

    #[test]
    fn a_newer_release_is_offered() {
        let http = FakeHttp::new();
        http.on(
            "api.github.com",
            200,
            release_json(
                "v0.2.0",
                &[(
                    "GameUnite-0.2.0-arm64.apk",
                    "https://example.invalid/GameUnite-0.2.0-arm64.apk",
                )],
            ),
        );
        let info = check(&http, "0.1.0").unwrap().unwrap();
        assert_eq!(info.version, "0.2.0");
        assert_eq!(info.notes.as_deref(), Some("notes"));
        assert!(http.calls()[0].contains("releases/latest"));
    }

    #[test]
    fn a_release_candidate_is_offered_the_next_one() {
        let apk = [("GameUnite-x-arm64.apk", "https://example.invalid/x.apk")];
        let http = FakeHttp::new();
        http.on(
            "releases?per_page",
            200,
            format!(
                "[{},{}]",
                release_json("v0.5.0-rc.5", &apk),
                release_json("v0.5.0-rc.4", &apk)
            ),
        );
        let info = check(&http, "0.5.0-rc.4").unwrap().unwrap();
        assert_eq!(info.version, "0.5.0-rc.5");
        assert!(check(&http, "0.5.0-rc.5").unwrap().is_none());
    }

    #[test]
    fn the_same_or_an_older_release_is_not_an_update() {
        for tag in ["v0.1.0", "v0.0.9", "v1.0.0"] {
            let http = FakeHttp::new();
            http.on(
                "api.github.com",
                200,
                release_json(
                    tag,
                    &[("GameUnite-x-arm64.apk", "https://example.invalid/x.apk")],
                ),
            );
            let newer = check(&http, "1.0.0").unwrap();
            assert!(newer.is_none(), "{tag} must not be newer than 1.0.0");
        }
    }

    #[test]
    fn only_the_arm64_apk_is_picked() {
        let release = Release {
            tag_name: "v0.3.0".into(),
            body: None,
            draft: false,
            assets: vec![
                Asset {
                    name: "GameUnite-0.3.0-armv7.apk".into(),
                    browser_download_url: "https://example.invalid/armv7".into(),
                },
                Asset {
                    name: "GameUnite-0.3.0-arm64.apk.sha256".into(),
                    browser_download_url: "https://example.invalid/sha".into(),
                },
                Asset {
                    name: "GameUnite-0.3.0-arm64.apk".into(),
                    browser_download_url: "https://example.invalid/apk".into(),
                },
            ],
        };
        assert_eq!(
            apk_asset(&release).map(|a| a.browser_download_url.as_str()),
            Some("https://example.invalid/apk")
        );
    }

    #[test]
    fn a_release_without_an_apk_offers_nothing() {
        let http = FakeHttp::new();
        http.on(
            "api.github.com",
            200,
            release_json(
                "v0.2.0",
                &[("notes.txt", "https://example.invalid/notes.txt")],
            ),
        );
        assert!(check(&http, "0.1.0").unwrap().is_none());
    }

    #[test]
    fn an_unreachable_or_private_repository_is_an_error_not_up_to_date() {
        let http = FakeHttp::new();
        assert_eq!(check(&http, "0.1.0").unwrap_err(), "update_unavailable");
        http.on("api.github.com", 500, "");
        assert_eq!(check(&http, "0.1.0").unwrap_err(), "update_http_500");
        http.on("api.github.com", 200, "not json");
        assert!(check(&http, "0.1.0")
            .unwrap_err()
            .starts_with("update_invalid"));
    }

    #[test]
    fn the_apk_is_downloaded_under_its_own_name() {
        let dir = tempfile::tempdir().unwrap();
        let http = FakeHttp::new();
        http.on("example.invalid/apk", 200, b"apk bytes".to_vec());
        let asset = Asset {
            name: "GameUnite-0.2.0-arm64.apk".into(),
            browser_download_url: "https://example.invalid/apk".into(),
        };
        let path = download(&http, &asset, dir.path()).unwrap();
        assert_eq!(path, dir.path().join("GameUnite-0.2.0-arm64.apk"));
        assert_eq!(std::fs::read(&path).unwrap(), b"apk bytes");
    }
}
