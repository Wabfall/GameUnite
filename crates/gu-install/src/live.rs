//! Updates of the installed emulators, looked up at their authors' (GitHub releases or the
//! official download page) rather than waiting for a GameUnite release with a newer
//! catalogue. Only installed emulators are checked; the result is cached in
//! `cache\catalog\live.json` and laid over the catalogue (`overlay`).
//!
//! The SHA-256 is the one GitHub publishes for the asset; when it publishes none, the file
//! is downloaded once here to hash it, as `catalog-refresh` does for the catalogue.

use crate::catalog::{Asset, Catalog, Policy, Target};
use crate::installs::Installs;
use crate::refresh::{fill, latest_with_digest, spec_of, spec_of_macos, Source, Sources};
use gu_http::Http;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::path::Path;

/// `catalog/sources.toml`, built in.
const SOURCES: &str = include_str!("../../../catalog/sources.toml");

/// How long a check stays fresh.
pub const TTL_S: i64 = 24 * 3600;

pub fn sources() -> Sources {
    toml::from_str(SOURCES).unwrap_or_default()
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Live {
    pub checked_at: i64,
    /// The GameUnite version that made the check: a new build has a newer catalogue, so an
    /// older check is not laid over it.
    #[serde(default)]
    pub app_version: String,
    /// Newer downloads than the installed version, by emulator id.
    #[serde(default)]
    pub updates: BTreeMap<String, Asset>,
    /// Emulators whose check failed (`id: reason`).
    #[serde(default)]
    pub errors: Vec<String>,
}

impl Live {
    pub fn path(cache_dir: &Path) -> std::path::PathBuf {
        cache_dir.join("catalog").join("live.json")
    }

    pub fn load(cache_dir: &Path) -> Self {
        std::fs::read_to_string(Self::path(cache_dir))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, cache_dir: &Path) -> std::io::Result<()> {
        let p = Self::path(cache_dir);
        if let Some(d) = p.parent() {
            std::fs::create_dir_all(d)?;
        }
        let text = serde_json::to_string_pretty(self).map_err(std::io::Error::other)?;
        gu_emu::apply::write_atomic(&p, &text)
    }

    pub fn is_fresh(&self, now: i64, app_version: &str) -> bool {
        self.app_version == app_version && now - self.checked_at < TTL_S && now >= self.checked_at
    }
}

/// The latest download of `src` for `target`: `None` when the source has none for it.
fn latest_asset(src: &Source, target: Target, http: &dyn Http) -> Result<Option<Asset>, String> {
    let (spec, archive, root, exe, app, portable) = match target {
        Target::WindowsX64 => {
            if src.policy != Policy::Direct {
                return Ok(None);
            }
            (
                spec_of(src),
                src.archive,
                src.root.as_str(),
                src.exe.clone(),
                None,
                src.portable.clone(),
            )
        }
        Target::MacArm64 | Target::MacX64 => {
            let Some(m) = &src.macos else {
                return Ok(None);
            };
            (
                spec_of_macos(m, target == Target::MacX64),
                m.archive,
                m.root.as_str(),
                Some(m.exe.clone().unwrap_or_default()),
                m.app.clone(),
                Vec::new(),
            )
        }
        Target::LinuxX64 | Target::AndroidArm64 => return Ok(None),
    };
    let (version, url, digest) = latest_with_digest(&spec, http)?;
    Ok(Some(Asset {
        sha256: digest.unwrap_or_default(),
        size: 0,
        archive: archive.ok_or("archive missing")?,
        root: fill(root, &version),
        exe: exe.ok_or("exe missing")?,
        app: app.map(|a| fill(&a, &version)),
        portable,
        url,
        version,
    }))
}

/// Downloads `asset` to hash it when no SHA-256 was published.
fn hash_if_needed(asset: &mut Asset, http: &dyn Http) -> Result<(), String> {
    if !asset.sha256.is_empty() {
        return Ok(());
    }
    let r = http.get(&asset.url)?;
    if r.status != 200 {
        return Err(format!("{}: HTTP {}", asset.url, r.status));
    }
    asset.sha256 = hex::encode(Sha256::digest(&r.body));
    asset.size = r.body.len() as u64;
    Ok(())
}

/// Checks every installed emulator against its author's latest release.
pub fn check(
    sources: &Sources,
    installs: &Installs,
    http: &dyn Http,
    target: Target,
    now: i64,
    app_version: &str,
) -> Live {
    let mut live = Live {
        checked_at: now,
        app_version: app_version.to_string(),
        ..Live::default()
    };
    for (id, installed) in &installs.emulators {
        // Flatpak / AppImage installs and guided ones update elsewhere.
        if installed.linux.is_some() || installed.version == "guided" {
            continue;
        }
        let Some(src) = sources.get(id) else {
            continue;
        };
        match latest_asset(src, target, http) {
            Ok(Some(mut a)) if a.version != installed.version => {
                match hash_if_needed(&mut a, http) {
                    Ok(()) => {
                        live.updates.insert(id.clone(), a);
                    }
                    Err(e) => live.errors.push(format!("{id}: {e}")),
                }
            }
            Ok(_) => {}
            Err(e) => live.errors.push(format!("{id}: {e}")),
        }
    }
    live
}

/// `cat` with the checked downloads in place of the built-in ones (same build only).
pub fn overlay(cat: &mut Catalog, live: &Live, target: Target, app_version: &str) {
    if live.app_version != app_version {
        return;
    }
    for (id, asset) in &live.updates {
        let Some(e) = cat.emulators.iter_mut().find(|e| &e.id == id) else {
            continue;
        };
        let slot = match target {
            Target::WindowsX64 => &mut e.windows_x64,
            Target::MacArm64 => &mut e.macos_arm64,
            Target::MacX64 => &mut e.macos_x64,
            Target::LinuxX64 | Target::AndroidArm64 => continue,
        };
        *slot = Some(asset.clone());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::installs::Installed;
    use gu_http::FakeHttp;

    const SRC: &str = r#"
[rpcs3]
name = "RPCS3"
systems = ["ps3"]
license = "GPL-2.0-only"
license_url = "https://l"
homepage = "https://h"
policy = "direct"
github = "RPCS3/rpcs3-binaries-win"
asset = '^rpcs3-v[\d.]+-\d+-[0-9a-f]+_win64(_msvc)?\.7z$'
archive = "7z"
exe = "rpcs3.exe"

[dolphin]
name = "Dolphin"
systems = ["gc"]
license = "GPL-2.0-or-later"
license_url = "https://l"
homepage = "https://h"
policy = "direct"
page = "https://dolphin-emu.org/download/"
version = 'releases/(\d{4})/dolphin'
url = "https://dl.dolphin-emu.org/releases/{version}/dolphin-{version}-x64.7z"
archive = "7z"
root = "Dolphin-x64"
exe = "Dolphin.exe"
"#;

    fn installs(v: &[(&str, &str)]) -> Installs {
        let mut i = Installs::default();
        for (id, version) in v {
            i.emulators.insert(
                id.to_string(),
                Installed {
                    version: version.to_string(),
                    files: vec![],
                    exe: "x.exe".into(),
                    at: 0,
                    linux: None,
                },
            );
        }
        i
    }

    fn github(h: &FakeHttp, digest: &str) {
        h.on(
            "api.github.com/repos/RPCS3/rpcs3-binaries-win/releases",
            200,
            format!(
                r#"[{{"tag_name":"build-old","prerelease":false,"published_at":"2021-09-01T00:00:00Z",
                     "assets":[{{"name":"rpcs3-v0.0.18-12817-fff0c96b_win64.7z","browser_download_url":"https://g/old.7z"}}]}},
                    {{"tag_name":"build-new","prerelease":false,"published_at":"2026-11-01T00:00:00Z",
                     "assets":[{{"name":"rpcs3-v0.0.43-20372-abc_win64_msvc.7z","browser_download_url":"https://g/new.7z"{digest}}}]}}]"#
            ),
        );
    }

    #[test]
    fn finds_a_newer_github_release_with_its_published_digest() {
        let sources: Sources = toml::from_str(SRC).unwrap();
        let h = FakeHttp::new();
        github(&h, &format!(r#","digest":"sha256:{}""#, "A".repeat(64)));
        let live = check(
            &sources,
            &installs(&[("rpcs3", "build-old")]),
            &h,
            Target::WindowsX64,
            5,
            "0.3.0",
        );
        let a = &live.updates["rpcs3"];
        assert_eq!(a.version, "build-new");
        assert_eq!(a.url, "https://g/new.7z");
        assert_eq!(a.sha256, "a".repeat(64));
        assert!(
            !h.calls().iter().any(|c| c.contains("new.7z")),
            "no download: {:?}",
            h.calls()
        );
        assert!(live.errors.is_empty());
    }

    #[test]
    fn hashes_the_file_when_no_digest_is_published() {
        let sources: Sources = toml::from_str(SRC).unwrap();
        let h = FakeHttp::new();
        github(&h, "");
        h.on("https://g/new.7z", 200, b"abc".to_vec());
        let live = check(
            &sources,
            &installs(&[("rpcs3", "build-old")]),
            &h,
            Target::WindowsX64,
            5,
            "0.3.0",
        );
        assert_eq!(
            live.updates["rpcs3"].sha256,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn up_to_date_and_unknown_emulators_give_nothing() {
        let sources: Sources = toml::from_str(SRC).unwrap();
        let h = FakeHttp::new();
        github(&h, "");
        let live = check(
            &sources,
            &installs(&[("rpcs3", "build-new"), ("mystery", "1")]),
            &h,
            Target::WindowsX64,
            5,
            "0.3.0",
        );
        assert!(
            live.updates.is_empty() && live.errors.is_empty(),
            "{live:?}"
        );
    }

    #[test]
    fn a_page_source_fills_its_version_in_root() {
        let sources: Sources = toml::from_str(SRC).unwrap();
        let h = FakeHttp::new();
        h.on(
            "dolphin-emu.org/download",
            200,
            b"releases/2506/dolphin releases/2412/dolphin".to_vec(),
        );
        h.on("dolphin-2506-x64.7z", 200, b"abc".to_vec());
        let live = check(
            &sources,
            &installs(&[("dolphin", "2412")]),
            &h,
            Target::WindowsX64,
            5,
            "0.3.0",
        );
        let a = &live.updates["dolphin"];
        assert_eq!(a.version, "2506");
        assert_eq!(a.root, "Dolphin-x64");
        assert_eq!(a.size, 3);
    }

    #[test]
    fn a_failing_source_is_reported() {
        let sources: Sources = toml::from_str(SRC).unwrap();
        let h = FakeHttp::new();
        h.on("api.github.com", 403, b"rate limit".to_vec());
        let live = check(
            &sources,
            &installs(&[("rpcs3", "build-old")]),
            &h,
            Target::WindowsX64,
            5,
            "0.3.0",
        );
        assert!(live.updates.is_empty());
        assert!(live.errors[0].starts_with("rpcs3: "), "{:?}", live.errors);
    }

    #[test]
    fn overlay_replaces_the_download_for_the_same_build_only() {
        let mut cat = Catalog::embedded();
        let mut live = Live {
            checked_at: 1,
            app_version: "0.3.0".into(),
            ..Live::default()
        };
        let mut a = cat.entry("rpcs3").unwrap().windows_x64.clone().unwrap();
        a.version = "build-live".into();
        live.updates.insert("rpcs3".into(), a);
        overlay(&mut cat, &live, Target::WindowsX64, "0.4.0");
        assert_ne!(
            cat.entry("rpcs3")
                .unwrap()
                .windows_x64
                .as_ref()
                .unwrap()
                .version,
            "build-live"
        );
        overlay(&mut cat, &live, Target::WindowsX64, "0.3.0");
        assert_eq!(
            cat.entry("rpcs3")
                .unwrap()
                .windows_x64
                .as_ref()
                .unwrap()
                .version,
            "build-live"
        );
    }

    #[test]
    fn freshness_follows_the_build_and_the_day() {
        let l = Live {
            checked_at: 1000,
            app_version: "0.3.0".into(),
            ..Live::default()
        };
        assert!(l.is_fresh(1000 + 3600, "0.3.0"));
        assert!(!l.is_fresh(1000 + TTL_S, "0.3.0"));
        assert!(!l.is_fresh(1001, "0.4.0"));
    }

    #[test]
    fn the_built_in_sources_parse() {
        assert!(sources().contains_key("rpcs3"));
    }
}
