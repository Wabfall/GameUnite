//! Android updates (A3.3): Tauri's updater has no Android backend, so GameUnite reads the latest
//! GitHub release and hands its arm64 APK to the system installer.
//!
//! The logic lives here, out of the Android-only command module, so that it runs on every
//! platform and its tests use `FakeHttp` like the other network code.

use crate::events::UpdateInfo;
use gu_http::Http;
use serde::Deserialize;
use std::path::{Path, PathBuf};

/// The APK the release job uploads: `GameUnite-<version>-arm64.apk`.
pub const APK_SUFFIX: &str = "-arm64.apk";

#[derive(Debug, Clone, Deserialize)]
pub struct Release {
    pub tag_name: String,
    #[serde(default)]
    pub body: Option<String>,
    #[serde(default)]
    pub assets: Vec<Asset>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Asset {
    pub name: String,
    pub browser_download_url: String,
}

/// `https://api.github.com/repos/<owner>/<repo>/releases/latest`, from the workspace's
/// `repository` field: one place to change when the repository moves.
pub fn latest_url() -> String {
    let repo = env!("CARGO_PKG_REPOSITORY").trim_end_matches('/');
    let slug = repo.strip_prefix("https://github.com/").unwrap_or(repo);
    format!("https://api.github.com/repos/{slug}/releases/latest")
}

pub fn parse_release(body: &[u8]) -> Result<Release, String> {
    serde_json::from_slice(body).map_err(|e| format!("update_invalid: {e}"))
}

/// `v0.2.0` and `0.2.0` are the same version.
pub fn version_of(tag: &str) -> &str {
    tag.trim().trim_start_matches('v')
}

fn numbers(version: &str) -> Vec<u64> {
    version
        .split('.')
        .map(|part| {
            part.split(['-', '+'])
                .next()
                .unwrap_or("0")
                .parse()
                .unwrap_or(0)
        })
        .collect()
}

/// Strictly newer, compared number by number (`0.10.0` is newer than `0.9.0`).
pub fn is_newer(latest: &str, current: &str) -> bool {
    let (a, b) = (numbers(latest), numbers(current));
    for i in 0..a.len().max(b.len()) {
        match a
            .get(i)
            .copied()
            .unwrap_or(0)
            .cmp(&b.get(i).copied().unwrap_or(0))
        {
            std::cmp::Ordering::Greater => return true,
            std::cmp::Ordering::Less => return false,
            std::cmp::Ordering::Equal => {}
        }
    }
    false
}

/// The arm64 APK among the release's assets, if the release has one.
pub fn apk_asset(release: &Release) -> Option<&Asset> {
    release
        .assets
        .iter()
        .find(|a| a.name.starts_with("GameUnite-") && a.name.ends_with(APK_SUFFIX))
}

/// The latest release and its APK; `Ok(None)` when the release exists but carries no APK.
pub fn fetch(http: &dyn Http) -> Result<Option<(Release, Asset)>, String> {
    let r = http.get(&latest_url())?;
    if r.status == 404 {
        // Also what a private repository answers without a token.
        return Err("update_unavailable".into());
    }
    if r.status != 200 {
        return Err(format!("update_http_{}", r.status));
    }
    let release = parse_release(&r.body)?;
    Ok(apk_asset(&release).cloned().map(|asset| (release, asset)))
}

/// The update to offer, if the latest release is newer than `current`.
pub fn check(http: &dyn Http, current: &str) -> Result<Option<UpdateInfo>, String> {
    match fetch(http)? {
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
    fn versions_compare_number_by_number() {
        assert!(is_newer("0.10.0", "0.9.0"));
        assert!(is_newer("1.0.0", "0.99.99"));
        assert!(!is_newer("0.9.0", "0.10.0"));
        assert!(!is_newer("0.1.0", "0.1.0"));
        assert!(is_newer("v0.2.0", "0.1.0"));
    }

    #[test]
    fn only_the_arm64_apk_is_picked() {
        let release = Release {
            tag_name: "v0.3.0".into(),
            body: None,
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
