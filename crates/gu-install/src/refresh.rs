//! `catalog/sources.toml` → `Catalog`: finds the latest release of each emulator, downloads
//! it, and writes its SHA-256 and size. Used by the `catalog-refresh` maintenance binary.

use crate::catalog::{
    AndroidApk, AndroidEntry, Archive, Asset, Catalog, Entry, Kind, LinuxAppImage, LinuxAsset,
    Policy, PortableStep,
};
use gu_http::Http;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Deserialize)]
pub struct Source {
    pub name: String,
    #[serde(default)]
    pub kind: Kind,
    #[serde(default)]
    pub systems: Vec<String>,
    pub license: String,
    pub license_url: String,
    pub homepage: String,
    pub donate_url: Option<String>,
    pub policy: Policy,
    #[serde(default)]
    pub policy_note: String,
    pub download_page: Option<String>,
    pub asset_pattern: Option<String>,
    pub github: Option<String>,
    pub asset: Option<String>,
    #[serde(default)]
    pub prerelease: bool,
    pub page: Option<String>,
    pub version: Option<String>,
    pub url: Option<String>,
    pub archive: Option<Archive>,
    /// Linux: Flathub id, installed with `flatpak install --user`.
    pub flatpak: Option<String>,
    /// Linux: GitHub repo and asset regex of an AppImage (when no Flatpak).
    pub linux_github: Option<String>,
    pub linux_asset: Option<String>,
    /// Name of the AppImage in `~/Applications`; default: the asset's file name.
    pub linux_file: Option<String>,
    #[serde(default)]
    pub root: String,
    pub exe: Option<String>,
    #[serde(default)]
    pub portable: Vec<PortableStep>,
    pub macos: Option<MacosSource>,
    pub android: Option<AndroidSource>,
}

/// The `[<emulator>.android]` table: the Android package and its official install channels.
#[derive(Debug, Clone, Deserialize)]
pub struct AndroidSource {
    pub package: String,
    #[serde(default)]
    pub play_store: bool,
    pub fdroid: Option<String>,
    pub apk: Option<AndroidApk>,
}

/// The `[<emulator>.macos]` table: the official macOS asset and the `.app` it contains.
#[derive(Debug, Clone, Deserialize)]
pub struct MacosSource {
    pub github: Option<String>,
    pub asset: Option<String>,
    /// The asset for Intel Macs, when the release has one file per processor (openMSX).
    pub asset_x64: Option<String>,
    #[serde(default)]
    pub prerelease: bool,
    pub page: Option<String>,
    pub version: Option<String>,
    pub url: Option<String>,
    pub archive: Option<Archive>,
    #[serde(default)]
    pub root: String,
    pub exe: Option<String>,
    pub app: Option<String>,
}

pub type Sources = BTreeMap<String, Source>;

pub fn fill(template: &str, version: &str) -> String {
    template
        .replace("{version_underscored}", &version.replace('.', "_"))
        .replace("{version}", version)
}

/// `v1.2`, `.1.2` and openMSX's `RELEASE_1_2` are version 1.2.
fn version_of_tag(tag: &str) -> String {
    match tag.strip_prefix("RELEASE_") {
        Some(v) => v.replace('_', "."),
        None => tag.trim_start_matches(['v', '.']).to_string(),
    }
}

/// Compares dotted versions numerically (`2506` > `2412`, `1.19.3` > `1.9`).
fn version_key(v: &str) -> Vec<u64> {
    v.split(|c: char| !c.is_ascii_digit())
        .filter(|s| !s.is_empty())
        .map(|s| s.parse().unwrap_or(0))
        .collect()
}

#[derive(Deserialize)]
struct GhRelease {
    tag_name: String,
    prerelease: bool,
    /// ISO 8601: compares as text. GitHub does not list every repository by date
    /// (rpcs3-binaries-win put a 2021 build first).
    #[serde(default)]
    published_at: Option<String>,
    assets: Vec<GhAsset>,
}

#[derive(Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
    /// `sha256:<hex>`, published by GitHub for assets uploaded since mid-2025.
    #[serde(default)]
    digest: Option<String>,
}

/// Where a release is found (GitHub, or a page and a URL template).
pub(crate) struct Spec<'a> {
    github: Option<&'a str>,
    asset: Option<&'a str>,
    prerelease: bool,
    page: Option<&'a str>,
    version: Option<&'a str>,
    url: Option<&'a str>,
}

pub(crate) fn spec_of(src: &Source) -> Spec<'_> {
    Spec {
        github: src.github.as_deref(),
        asset: src.asset.as_deref(),
        prerelease: src.prerelease,
        page: src.page.as_deref(),
        version: src.version.as_deref(),
        url: src.url.as_deref(),
    }
}

/// `intel`: the file for Intel Macs, when the release has one per processor.
pub(crate) fn spec_of_macos(src: &MacosSource, intel: bool) -> Spec<'_> {
    let x64 = src.asset_x64.as_deref().filter(|_| intel);
    Spec {
        github: src.github.as_deref(),
        asset: x64.or(src.asset.as_deref()),
        prerelease: src.prerelease,
        page: src.page.as_deref(),
        version: src.version.as_deref(),
        url: src.url.as_deref(),
    }
}

/// `(version, url)` of the latest release.
fn latest(spec: &Spec, http: &dyn Http) -> Result<(String, String), String> {
    latest_with_digest(spec, http).map(|(v, u, _)| (v, u))
}

/// `(version, url, sha256)` of the latest release; the SHA-256 when GitHub publishes it.
pub(crate) fn latest_with_digest(
    spec: &Spec,
    http: &dyn Http,
) -> Result<(String, String, Option<String>), String> {
    if let Some(repo) = spec.github {
        let re = regex::Regex::new(spec.asset.ok_or("asset regex missing")?)
            .map_err(|e| e.to_string())?;
        let found = |rel: &GhRelease, a: &GhAsset| {
            let v = version_of_tag(&rel.tag_name);
            let sha = a
                .digest
                .as_deref()
                .and_then(|d| d.strip_prefix("sha256:"))
                .filter(|h| h.len() == 64 && h.chars().all(|c| c.is_ascii_hexdigit()))
                .map(str::to_ascii_lowercase);
            (v, a.browser_download_url.clone(), sha)
        };
        // The list is not always in the order of the dates (Xenia's newest builds are on its
        // second page): the release GitHub calls the latest is asked for first.
        if !spec.prerelease {
            let r = http.get(&format!(
                "https://api.github.com/repos/{repo}/releases/latest"
            ))?;
            if let Ok(rel) = serde_json::from_slice::<GhRelease>(&r.body) {
                if let Some(a) = rel.assets.iter().find(|a| re.is_match(&a.name)) {
                    return Ok(found(&rel, a));
                }
            }
        }
        for page in 1..=10 {
            let r = http.get(&format!(
                "https://api.github.com/repos/{repo}/releases?per_page=100&page={page}"
            ))?;
            if r.status != 200 {
                return Err(format!("GitHub {repo}: HTTP {}", r.status));
            }
            let releases: Vec<GhRelease> =
                serde_json::from_slice(&r.body).map_err(|e| format!("GitHub {repo}: {e}"))?;
            if releases.is_empty() {
                break;
            }
            // The most recently published release of the page that has a matching asset.
            let best = releases
                .iter()
                .filter(|r| spec.prerelease || !r.prerelease)
                .filter_map(|r| {
                    r.assets
                        .iter()
                        .find(|a| re.is_match(&a.name))
                        .map(|a| (r, a))
                })
                // Reversed: on a tie (no dates), the first listed wins, as before.
                .rev()
                .max_by(|(x, _), (y, _)| x.published_at.cmp(&y.published_at));
            if let Some((rel, a)) = best {
                return Ok(found(rel, a));
            }
        }
        return Err(format!("GitHub {repo}: no release with a matching asset"));
    }
    let (page, vre, url) = match (spec.page, spec.version, spec.url) {
        (Some(p), Some(v), Some(u)) => (p, v, u),
        _ => return Err("neither github nor page/version/url".into()),
    };
    let r = http.get(page)?;
    if r.status != 200 {
        return Err(format!("{page}: HTTP {}", r.status));
    }
    let text = String::from_utf8_lossy(&r.body);
    let re = regex::Regex::new(vre).map_err(|e| e.to_string())?;
    let v = re
        .captures_iter(&text)
        .filter_map(|c| c.get(1).map(|m| m.as_str().to_string()))
        .max_by_key(|v| version_key(v))
        .ok_or_else(|| format!("{page}: no version found"))?;
    let u = fill(url, &v);
    Ok((v, u, None))
}

fn asset_of(src: &Source, http: &dyn Http) -> Result<Asset, String> {
    let (version, url) = latest(&spec_of(src), http)?;
    let r = http.get(&url)?;
    if r.status != 200 {
        return Err(format!("{url}: HTTP {}", r.status));
    }
    let root = fill(&src.root, &version);
    Ok(Asset {
        version,
        url,
        sha256: hex::encode(Sha256::digest(&r.body)),
        size: r.body.len() as u64,
        archive: src.archive.ok_or("archive missing")?,
        root,
        exe: src.exe.clone().ok_or("exe missing")?,
        app: None,
        portable: src.portable.clone(),
    })
}

fn macos_asset_of(src: &MacosSource, intel: bool, http: &dyn Http) -> Result<Asset, String> {
    let (version, url) = latest(&spec_of_macos(src, intel), http)?;
    let r = http.get(&url)?;
    if r.status != 200 {
        return Err(format!("{url}: HTTP {}", r.status));
    }
    let app = fill(src.app.as_deref().ok_or("macos app missing")?, &version);
    Ok(Asset {
        version: version.clone(),
        url,
        sha256: hex::encode(Sha256::digest(&r.body)),
        size: r.body.len() as u64,
        archive: src.archive.ok_or("archive missing")?,
        root: fill(&src.root, &version),
        exe: src.exe.clone().unwrap_or_default(),
        app: Some(app),
        portable: Vec::new(),
    })
}

/// Apple Silicon, then Intel: the same file, unless the release has one per processor.
fn macos_assets_of(
    src: &MacosSource,
    http: &dyn Http,
) -> Result<(Option<Asset>, Option<Asset>), String> {
    let arm = macos_asset_of(src, false, http)?;
    let intel = match src.asset_x64 {
        Some(_) => macos_asset_of(src, true, http)?,
        None => arm.clone(),
    };
    Ok((Some(arm), Some(intel)))
}

/// Linux side of an entry: Flathub id, or an AppImage from GitHub (hashed here).
fn linux_asset_of(src: &Source, http: &dyn Http) -> Result<Option<LinuxAsset>, String> {
    if let Some(id) = &src.flatpak {
        if !crate::catalog::valid_flatpak_id(id) {
            return Err(format!("bad Flathub id {id}"));
        }
        return Ok(Some(LinuxAsset::Flatpak {
            flatpak: id.clone(),
        }));
    }
    let Some(repo) = &src.linux_github else {
        return Ok(None);
    };
    let asset = src
        .linux_asset
        .as_deref()
        .ok_or("linux_asset regex missing")?;
    let spec = Spec {
        github: Some(repo),
        asset: Some(asset),
        prerelease: src.prerelease,
        page: None,
        version: None,
        url: None,
    };
    let (version, url) = latest(&spec, http)?;
    let r = http.get(&url)?;
    if r.status != 200 {
        return Err(format!("{url}: HTTP {}", r.status));
    }
    let file = src
        .linux_file
        .clone()
        .or_else(|| url.rsplit('/').next().map(str::to_string))
        .ok_or("linux_file missing")?;
    Ok(Some(LinuxAsset::AppImage(LinuxAppImage {
        version,
        url,
        sha256: hex::encode(Sha256::digest(&r.body)),
        size: r.body.len() as u64,
        archive: Archive::AppImage,
        file,
    })))
}

/// The catalogue for these sources; entries that fail are left out and reported (the
/// binary then keeps the previous entry, see `merge_previous`).
pub fn refresh(sources: &Sources, http: &dyn Http, version: u32) -> (Catalog, Vec<String>) {
    let mut emulators = Vec::new();
    let mut errors = Vec::new();
    for (id, s) in sources {
        let windows_x64 = match s.policy {
            Policy::Direct => match asset_of(s, http) {
                Ok(a) => Some(a),
                Err(e) => {
                    errors.push(format!("{id}: {e}"));
                    continue;
                }
            },
            _ => None,
        };
        let (macos_arm64, macos_x64) = match &s.macos {
            Some(m) => macos_assets_of(m, http).unwrap_or_else(|e| {
                errors.push(format!("{id} macos: {e}"));
                (None, None)
            }),
            None => (None, None),
        };
        let linux_x64 = match linux_asset_of(s, http) {
            Ok(a) => a,
            Err(e) => {
                errors.push(format!("{id}: linux: {e}"));
                None
            }
        };
        let android_arm64 = s.android.as_ref().map(|a| AndroidEntry {
            package: a.package.clone(),
            play_store: a.play_store,
            fdroid: a.fdroid.clone(),
            apk: a.apk.clone(),
        });
        emulators.push(Entry {
            id: id.clone(),
            name: s.name.clone(),
            kind: s.kind,
            systems: s.systems.clone(),
            license: s.license.clone(),
            license_url: s.license_url.clone(),
            homepage: s.homepage.clone(),
            donate_url: s.donate_url.clone(),
            policy: s.policy,
            policy_note: s.policy_note.clone(),
            download_page: s.download_page.clone(),
            asset_pattern: s.asset_pattern.clone(),
            windows_x64,
            macos_arm64,
            macos_x64,
            linux_x64,
            android_arm64,
        });
    }
    (
        Catalog {
            catalog_version: version,
            emulators,
        },
        errors,
    )
}

/// Entries missing from `new` (their source failed) are taken from `old`; an entry whose
/// macOS source failed keeps its previous macOS downloads.
pub fn merge_previous(mut new: Catalog, old: &Catalog) -> Catalog {
    for o in &old.emulators {
        match new.emulators.iter_mut().find(|e| e.id == o.id) {
            Some(e) => {
                if e.windows_x64.is_none() {
                    e.windows_x64 = o.windows_x64.clone();
                }
                if e.macos_arm64.is_none() {
                    e.macos_arm64 = o.macos_arm64.clone();
                }
                if e.macos_x64.is_none() {
                    e.macos_x64 = o.macos_x64.clone();
                }
                if e.linux_x64.is_none() {
                    e.linux_x64 = o.linux_x64.clone();
                }
                if e.android_arm64.is_none() {
                    e.android_arm64 = o.android_arm64.clone();
                }
            }
            None => new.emulators.push(o.clone()),
        }
    }
    new.emulators.sort_by(|a, b| a.id.cmp(&b.id));
    new
}

#[cfg(test)]
mod tests {
    use super::*;
    use gu_http::FakeHttp;

    const SRC: &str = r#"
[pcsx2]
name = "PCSX2"
flatpak = "net.pcsx2.PCSX2"
systems = ["ps2"]
license = "GPL-3.0-or-later"
license_url = "https://l"
homepage = "https://h"
policy = "direct"
github = "PCSX2/pcsx2"
asset = '^pcsx2-v[\d.]+-windows-x64-Qt\.7z$'
archive = "7z"
exe = "pcsx2-qt.exe"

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
exe = "Dolphin.exe"

[duckstation]
name = "DuckStation"
systems = ["psx"]
license = "CC-BY-NC-ND-4.0"
license_url = "https://l"
homepage = "https://h"
policy = "guided"
policy_note = "n"
download_page = "https://d"
asset_pattern = 'x\.zip'

[legendary]
name = "Legendary"
kind = "tool"
license = "GPL-3.0-only"
license_url = "https://l"
homepage = "https://h"
policy = "direct"
github = "legendary-gl/legendary"
asset = '^legendary_windows_x64\.exe$'
archive = "exe"
exe = "legendary.exe"
"#;

    fn http() -> FakeHttp {
        let h = FakeHttp::new();
        h.on(
            "api.github.com/repos/PCSX2/pcsx2/releases",
            200,
            r#"[{"tag_name":"v2.5.0","prerelease":true,"assets":[]},
                {"tag_name":"v2.4.0","prerelease":false,"assets":[
                  {"name":"pcsx2-v2.4.0-linux.AppImage","browser_download_url":"https://g/a"},
                  {"name":"pcsx2-v2.4.0-windows-x64-Qt.7z","browser_download_url":"https://g/pcsx2.7z"}]}]"#,
        );
        h.on("g/pcsx2.7z", 200, b"abc".to_vec());
        h.on(
            "dolphin-emu.org/download/",
            200,
            "releases/2503/dolphin x releases/2506/dolphin y releases/2412/dolphin",
        );
        h.on("dolphin-2506-x64.7z", 200, b"xyz".to_vec());
        h.on(
            "api.github.com/repos/legendary-gl/legendary/releases",
            200,
            r#"[{"tag_name":"0.21.1","prerelease":false,"assets":[
                {"name":"legendary_linux_x64","browser_download_url":"https://g/l"},
                {"name":"legendary_windows_x64.exe","browser_download_url":"https://g/legendary.exe"}]}]"#,
        );
        h.on("g/legendary.exe", 200, b"exe".to_vec());
        h
    }

    #[test]
    fn latest_takes_the_most_recently_published_release() {
        let h = FakeHttp::new();
        h.on(
            "api.github.com/repos/RPCS3/rpcs3-binaries-win/releases",
            200,
            r#"[{"tag_name":"build-fff","prerelease":false,"published_at":"2021-09-01T00:00:00Z",
                 "assets":[{"name":"rpcs3-v0.0.18-12817-fff0c96b_win64.7z","browser_download_url":"old"}]},
                {"tag_name":"build-abc","prerelease":false,"published_at":"2026-11-01T00:00:00Z",
                 "assets":[{"name":"rpcs3-v0.0.43-20372-abc_win64_msvc.7z","browser_download_url":"new"}]}]"#,
        );
        let spec = Spec {
            github: Some("RPCS3/rpcs3-binaries-win"),
            asset: Some(r"^rpcs3-v[\d.]+-\d+-[0-9a-f]+_win64(_msvc)?\.7z$"),
            prerelease: false,
            page: None,
            version: None,
            url: None,
        };
        assert_eq!(
            latest(&spec, &h).unwrap(),
            ("build-abc".into(), "new".into())
        );
    }

    #[test]
    fn latest_is_not_looked_for_in_a_list_out_of_order() {
        let h = FakeHttp::new();
        let release = |tag: &str, date: &str, file: &str| {
            format!(
                r#"{{"tag_name":"{tag}","prerelease":false,"published_at":"{date}",
                     "assets":[{{"name":"{file}","browser_download_url":"{tag}"}}]}}"#
            )
        };
        let old = release(
            "f2a90ce",
            "2026-03-23T07:30:21Z",
            "xenia_canary_windows.zip",
        );
        let new = release(
            "02d2cb5",
            "2026-03-24T06:36:29Z",
            "xenia_canary_windows_.zip",
        );
        h.on("releases/latest", 200, new);
        h.on("releases?per_page=100&page=1", 200, format!("[{old}]"));
        let spec = |asset| Spec {
            github: Some("xenia-canary/xenia-canary-releases"),
            asset: Some(asset),
            prerelease: false,
            page: None,
            version: None,
            url: None,
        };
        let version = |asset| latest(&spec(asset), &h).unwrap().0;
        assert_eq!(version(r"^xenia_canary_windows_?\.zip$"), "02d2cb5");
        // The latest has no such file: the last one that has it.
        assert_eq!(version(r"^xenia_canary_windows\.zip$"), "f2a90ce");
    }

    #[test]
    fn builds_entries_from_github_pages_and_guided() {
        let sources: Sources = toml::from_str(SRC).unwrap();
        let (cat, errors) = refresh(&sources, &http(), 5);
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(cat.catalog_version, 5);
        let p = cat.entry("pcsx2").unwrap().windows_x64.clone().unwrap();
        assert_eq!(p.version, "2.4.0");
        assert_eq!(p.url, "https://g/pcsx2.7z");
        assert_eq!(p.size, 3);
        assert_eq!(
            p.sha256,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            cat.entry("pcsx2").unwrap().linux_x64,
            Some(LinuxAsset::Flatpak {
                flatpak: "net.pcsx2.PCSX2".into()
            })
        );
        let d = cat.entry("dolphin").unwrap().windows_x64.clone().unwrap();
        assert_eq!(d.version, "2506");
        assert_eq!(
            d.url,
            "https://dl.dolphin-emu.org/releases/2506/dolphin-2506-x64.7z"
        );
        let g = cat.entry("duckstation").unwrap();
        assert_eq!(g.policy, Policy::Guided);
        assert!(g.windows_x64.is_none());
        let tool = cat.entry("legendary").unwrap();
        assert_eq!(tool.kind, Kind::Tool);
        assert!(tool.systems.is_empty());
        assert_eq!(tool.windows_x64.as_ref().unwrap().version, "0.21.1");
        assert_eq!(tool.windows_x64.as_ref().unwrap().archive, Archive::Exe);
        assert_eq!(
            cat.emulators().map(|e| e.id.as_str()).collect::<Vec<_>>(),
            vec!["dolphin", "duckstation", "pcsx2"],
            "tools come last (sorted by id) and are not emulators"
        );
    }

    #[test]
    fn a_failing_source_keeps_the_previous_entry() {
        let sources: Sources = toml::from_str(SRC).unwrap();
        let h = FakeHttp::new();
        let (cat, errors) = refresh(&sources, &h, 1);
        assert_eq!(errors.len(), 3, "{errors:?}");
        assert!(cat.entry("pcsx2").is_none());
    }

    #[test]
    fn android_tables_become_android_arm64_entries_without_downloads() {
        let src = r#"
[retroarch]
name = "RetroArch"
license = "GPL-3.0-only"
license_url = "https://l"
homepage = "https://h"
policy = "configure-only"
policy_note = "n"

[retroarch.android]
package = "com.retroarch"
fdroid = "com.retroarch"

[duckstation]
name = "DuckStation"
license = "CC-BY-NC-ND-4.0"
license_url = "https://l"
homepage = "https://h"
policy = "configure-only"
policy_note = "n"

[duckstation.android]
package = "com.github.stenzek.duckstation"
play_store = true

[flycast]
name = "Flycast"
license = "GPL-2.0-only"
license_url = "https://l"
homepage = "https://h"
policy = "configure-only"
policy_note = "n"

[flycast.android]
package = "com.flycast.emulator"
play_store = true
apk = { version = "2.7", url = "https://g/flycast-2.7.apk", sha256 = "1ac54d77b8283f6d58d077396d0916ec12c15b7e4ada9d957836a64590756c00", size = 36280670 }
"#;
        let h = FakeHttp::new();
        let sources: Sources = toml::from_str(src).unwrap();
        let (cat, errors) = refresh(&sources, &h, 1);
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(
            cat.entry("retroarch").unwrap().android_arm64,
            Some(AndroidEntry {
                package: "com.retroarch".into(),
                play_store: false,
                fdroid: Some("com.retroarch".into()),
                apk: None,
            })
        );
        let duck = cat
            .entry("duckstation")
            .unwrap()
            .android_arm64
            .clone()
            .unwrap();
        assert!(duck.play_store);
        assert!(duck.fdroid.is_none() && duck.apk.is_none());
        let fly = cat.entry("flycast").unwrap().android_arm64.clone().unwrap();
        assert_eq!(fly.apk.as_ref().unwrap().version, "2.7");
        assert_eq!(fly.apk.as_ref().unwrap().size, 36280670);
        assert_eq!(cat.validate(), Vec::<String>::new());
    }

    #[test]
    fn a_macos_table_builds_both_macos_downloads() {
        let src = r#"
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
exe = "Dolphin.exe"

[dolphin.macos]
page = "https://dolphin-emu.org/download/"
version = 'releases/(\d{4})/dolphin'
url = "https://dl.dolphin-emu.org/releases/{version}/dolphin-{version}-universal.dmg"
archive = "dmg"
app = "Dolphin.app"
"#;
        let h = FakeHttp::new();
        h.on("dolphin-emu.org/download/", 200, "releases/2506/dolphin");
        h.on("dolphin-2506-x64.7z", 200, b"win".to_vec());
        h.on("dolphin-2506-universal.dmg", 200, b"mac".to_vec());
        let sources: Sources = toml::from_str(src).unwrap();
        let (cat, errors) = refresh(&sources, &h, 1);
        assert!(errors.is_empty(), "{errors:?}");
        let e = cat.entry("dolphin").unwrap();
        let m = e.macos_arm64.as_ref().unwrap();
        assert_eq!(m.version, "2506");
        assert_eq!(m.archive, Archive::Dmg);
        assert_eq!(m.app.as_deref(), Some("Dolphin.app"));
        assert_eq!(e.macos_x64.as_ref().unwrap().sha256, m.sha256);
        assert_eq!(e.download_for(crate::catalog::Target::MacArm64), Some(m));
    }

    #[test]
    fn a_release_with_one_mac_file_per_processor_gives_each_mac_its_own() {
        let src = r#"
[openmsx]
name = "openMSX"
systems = ["msx"]
license = "GPL-2.0-or-later"
license_url = "https://l"
homepage = "https://h"
policy = "direct"
github = "openMSX/openMSX"
asset = '^openmsx-[\d.]+-windows-vc-x64-bin\.zip$'
archive = "zip"
exe = "openmsx.exe"

[openmsx.macos]
github = "openMSX/openMSX"
asset = '^openmsx-[\d.]+-mac-aarch64-bin\.dmg$'
asset_x64 = '^openmsx-[\d.]+-mac-x86_64-bin\.dmg$'
archive = "dmg"
app = "openMSX.app"
"#;
        let file = |name: &str| {
            format!(r#"{{"name":"{name}","browser_download_url":"https://g/{name}"}}"#)
        };
        let h = FakeHttp::new();
        h.on(
            "releases/latest",
            200,
            format!(
                r#"{{"tag_name":"RELEASE_22_0","prerelease":false,"assets":[{},{},{}]}}"#,
                file("openmsx-22.0-mac-aarch64-bin.dmg"),
                file("openmsx-22.0-mac-x86_64-bin.dmg"),
                file("openmsx-22.0-windows-vc-x64-bin.zip"),
            ),
        );
        h.on("aarch64-bin.dmg", 200, b"arm".to_vec());
        h.on("x86_64-bin.dmg", 200, b"intel".to_vec());
        h.on("vc-x64-bin.zip", 200, b"win".to_vec());
        let sources: Sources = toml::from_str(src).unwrap();
        let (cat, errors) = refresh(&sources, &h, 1);
        assert!(errors.is_empty(), "{errors:?}");
        let e = cat.entry("openmsx").unwrap();
        let (arm, intel) = (
            e.macos_arm64.as_ref().unwrap(),
            e.macos_x64.as_ref().unwrap(),
        );
        assert!(arm.url.ends_with("aarch64-bin.dmg"), "{}", arm.url);
        assert!(intel.url.ends_with("x86_64-bin.dmg"), "{}", intel.url);
        assert_ne!(arm.sha256, intel.sha256);
        assert_eq!(arm.version, "22.0");
    }

    #[test]
    fn version_placeholders() {
        assert_eq!(
            fill("https://x/{version}/{version_underscored}.zip", "1.19.3"),
            "https://x/1.19.3/1_19_3.zip"
        );
    }
}
