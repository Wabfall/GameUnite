//! The catalogue of installable emulators (spec emulation §5.1, §5.2).

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Policy {
    /// Downloaded by GameUnite from the official source.
    Direct,
    /// The official page is opened; GameUnite installs the file the user downloaded.
    Guided,
    /// Never installed; configured when already present.
    ConfigureOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Archive {
    Zip,
    #[serde(rename = "7z")]
    SevenZ,
    /// Self-extracting 7z (`.exe`), run with `-y -o<dir>` after its hash was checked.
    Sfx,
    /// A single executable, copied as is (Legendary's and gogdl's release assets).
    Exe,
    /// A macOS disk image, attached with `hdiutil` before its `.app` is copied.
    #[serde(rename = "dmg")]
    Dmg,
    /// A `.tar.xz`, extracted before its `.app` is copied (PCSX2's macOS asset).
    #[serde(rename = "tar.xz")]
    TarXz,
    /// A Linux AppImage, downloaded to `~/Applications` and made executable.
    #[serde(rename = "appimage")]
    AppImage,
}

/// The build target a catalogue download is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    WindowsX64,
    MacArm64,
    MacX64,
    LinuxX64,
    AndroidArm64,
}

impl Target {
    /// The target of the running build.
    pub fn current() -> Self {
        if cfg!(target_os = "macos") {
            if cfg!(target_arch = "aarch64") {
                Target::MacArm64
            } else {
                Target::MacX64
            }
        } else if cfg!(target_os = "linux") {
            Target::LinuxX64
        } else if cfg!(target_os = "android") {
            Target::AndroidArm64
        } else {
            Target::WindowsX64
        }
    }
}

/// How GameUnite installs an emulator on Linux: a Flatpak `--user`, or an AppImage.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum LinuxAsset {
    /// `{ "flatpak": "org.libretro.RetroArch" }`
    Flatpak { flatpak: String },
    /// `{ "url": …, "sha256": …, "archive": "appimage", "file": … }`
    AppImage(LinuxAppImage),
}

impl LinuxAsset {
    /// Flatpak brings the build of the machine's architecture; the AppImages of the catalogue
    /// are x86_64.
    pub fn runs_here(&self) -> bool {
        match self {
            LinuxAsset::Flatpak { .. } => true,
            LinuxAsset::AppImage(_) => gu_core::arch::Arch::X86_64.runs_here(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LinuxAppImage {
    #[serde(default)]
    pub version: String,
    pub url: String,
    pub sha256: String,
    #[serde(default)]
    pub size: u64,
    pub archive: Archive,
    /// File name put in `~/Applications` (`RetroArch-Linux-x86_64.AppImage`).
    pub file: String,
}

/// The `android-arm64` entry of an emulator: its package and the official channels that can
/// install it on Android. A direct APK carries the hash checked before the system installer runs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AndroidEntry {
    /// Android application id (`com.retroarch.aarch64`).
    pub package: String,
    /// The official Google Play page exists for `package`.
    #[serde(default)]
    pub play_store: bool,
    /// The package id published on F-Droid (it can differ from `package`).
    #[serde(default)]
    pub fdroid: Option<String>,
    /// Official APK from the author's releases, checked with its SHA-256.
    #[serde(default)]
    pub apk: Option<AndroidApk>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AndroidApk {
    pub version: String,
    pub url: String,
    pub sha256: String,
    pub size: u64,
}

/// A catalogue entry is an emulator, or a tool GameUnite runs for the stores (D2).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    #[default]
    Emulator,
    Tool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum PortableStep {
    Touch { touch: String },
    Dir { dir: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Asset {
    pub version: String,
    pub url: String,
    pub sha256: String,
    pub size: u64,
    pub archive: Archive,
    /// Folder inside the archive that holds the program (`""`: the archive's root).
    #[serde(default)]
    pub root: String,
    /// The executable, relative to the install folder.
    pub exe: String,
    /// The `.app` bundle inside the archive (macOS downloads).
    #[serde(default)]
    pub app: Option<String>,
    #[serde(default)]
    pub portable: Vec<PortableStep>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    /// `gu-emu` id.
    pub id: String,
    pub name: String,
    /// Emulator (default) or tool run for the stores (Legendary, gogdl).
    #[serde(default)]
    pub kind: Kind,
    /// ES-DE system ids it is the usual emulator for.
    #[serde(default)]
    pub systems: Vec<String>,
    /// SPDX identifier.
    pub license: String,
    pub license_url: String,
    pub homepage: String,
    #[serde(default)]
    pub donate_url: Option<String>,
    pub policy: Policy,
    /// Why this policy (shown to the user for `guided` and `configure-only`), and what was
    /// checked for `direct`.
    #[serde(default)]
    pub policy_note: String,
    /// Official download page (`guided`).
    #[serde(default)]
    pub download_page: Option<String>,
    /// File name of the download (`guided`), a regex.
    #[serde(default)]
    pub asset_pattern: Option<String>,
    #[serde(default, rename = "windows-x64")]
    pub windows_x64: Option<Asset>,
    #[serde(default, rename = "macos-arm64")]
    pub macos_arm64: Option<Asset>,
    #[serde(default, rename = "macos-x64")]
    pub macos_x64: Option<Asset>,
    #[serde(default, rename = "linux-x64")]
    pub linux_x64: Option<LinuxAsset>,
    #[serde(default, rename = "android-arm64")]
    pub android_arm64: Option<AndroidEntry>,
}

impl Entry {
    /// The download for `target`, if the catalogue has one.
    pub fn download_for(&self, target: Target) -> Option<&Asset> {
        match target {
            Target::WindowsX64 => self.windows_x64.as_ref(),
            Target::MacArm64 => self.macos_arm64.as_ref(),
            Target::MacX64 => self.macos_x64.as_ref(),
            Target::LinuxX64 | Target::AndroidArm64 => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Catalog {
    pub catalog_version: u32,
    pub emulators: Vec<Entry>,
}

const EMBEDDED: &str = include_str!("../../../catalog/emulators.json");

/// URLs are https only, except a local test server in debug builds with `GU_TEST_CATALOG`
/// set (the end-to-end tests).
fn url_ok(url: &str) -> bool {
    url.starts_with("https://")
        || (cfg!(debug_assertions)
            && std::env::var_os("GU_TEST_CATALOG").is_some()
            && url.starts_with("http://127.0.0.1:"))
}

/// `org.libretro.RetroArch`, `net.kuribo64.melonDS`: at least one dot, no space, no slash.
pub fn valid_flatpak_id(id: &str) -> bool {
    let mut parts = id.split('.');
    let Some(first) = parts.next() else {
        return false;
    };
    !first.is_empty()
        && first.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        && first.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        && parts.clone().count() >= 1
        && parts.all(|p| {
            !p.is_empty()
                && p.chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        })
}

/// `com.retroarch.aarch64`, `org.dolphinemu.dolphinemu`: at least two dot-separated identifiers
/// (Android application ids cannot contain `-`).
pub fn valid_android_package(id: &str) -> bool {
    let mut parts = id.split('.');
    let Some(first) = parts.next() else {
        return false;
    };
    !first.is_empty()
        && first.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        && first.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        && parts.clone().count() >= 1
        && parts.all(|p| {
            !p.is_empty()
                && p.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
                && p.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        })
}

impl Catalog {
    pub fn embedded() -> Self {
        serde_json::from_str(EMBEDDED).expect("catalog/emulators.json is checked by its test")
    }

    pub fn entry(&self, id: &str) -> Option<&Entry> {
        self.emulators.iter().find(|e| e.id == id)
    }

    /// The entries that are emulators: tools are not offered in Réglages › Émulateurs.
    pub fn emulators(&self) -> impl Iterator<Item = &Entry> {
        self.emulators.iter().filter(|e| e.kind == Kind::Emulator)
    }

    /// The entry of an ES-DE find-rule name (`PCSX2`, `RETROARCH`…).
    pub fn for_rule(&self, rule: &str) -> Option<&Entry> {
        let def = gu_emu::KNOWN
            .iter()
            .find(|d| d.esde_rules.iter().any(|r| r.eq_ignore_ascii_case(rule)))?;
        self.entry(def.id)
    }

    /// Problems, empty when the catalogue is fine.
    pub fn validate(&self) -> Vec<String> {
        let mut out = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for e in &self.emulators {
            let at = |m: &str| format!("{}: {m}", e.id);
            if !seen.insert(&e.id) {
                out.push(at("twice"));
            }
            if gu_emu::by_id(&e.id).is_none() && e.kind == Kind::Emulator {
                out.push(at("unknown to gu-emu"));
            }
            for (name, url) in [("licenseUrl", &e.license_url), ("homepage", &e.homepage)] {
                if !url_ok(url) {
                    out.push(at(&format!("{name} must be https")));
                }
            }
            if let Some(linux) = &e.linux_x64 {
                match linux {
                    LinuxAsset::Flatpak { flatpak } => {
                        if !valid_flatpak_id(flatpak) {
                            out.push(at("linux-x64 flatpak id must be a reverse-DNS id"));
                        }
                    }
                    LinuxAsset::AppImage(a) => {
                        if !url_ok(&a.url) {
                            out.push(at("linux-x64 asset url must be https"));
                        }
                        if a.sha256.len() != 64 || !a.sha256.chars().all(|c| c.is_ascii_hexdigit())
                        {
                            out.push(at("linux-x64 sha256 must be 64 hex characters"));
                        }
                        if a.archive != Archive::AppImage {
                            out.push(at("linux-x64 archive must be appimage"));
                        }
                        if !a.file.ends_with(".AppImage")
                            || a.file.contains("..")
                            || a.file.contains('/')
                            || a.file.contains('\\')
                        {
                            out.push(at("linux-x64 file must be an AppImage file name"));
                        }
                    }
                }
            }
            match e.policy {
                Policy::Direct => match &e.windows_x64 {
                    None => out.push(at("direct without windows-x64")),
                    Some(a) => {
                        if !url_ok(&a.url) {
                            out.push(at("asset url must be https"));
                        }
                        if a.sha256.len() != 64 || !a.sha256.chars().all(|c| c.is_ascii_hexdigit())
                        {
                            out.push(at("sha256 must be 64 hex characters"));
                        }
                        if a.exe.is_empty() || a.exe.contains("..") {
                            out.push(at("bad exe"));
                        }
                    }
                },
                Policy::Guided => {
                    if e.download_page.as_deref().is_none_or(|p| !url_ok(p)) {
                        out.push(at("guided needs an https downloadPage"));
                    }
                    if e.asset_pattern
                        .as_deref()
                        .is_none_or(|p| regex::Regex::new(p).is_err())
                    {
                        out.push(at("guided needs a valid assetPattern"));
                    }
                }
                Policy::ConfigureOnly => {
                    if e.policy_note.is_empty() {
                        out.push(at("configure-only needs a policyNote"));
                    }
                }
            }
            for (label, asset) in [("macos-arm64", &e.macos_arm64), ("macos-x64", &e.macos_x64)] {
                let Some(a) = asset else { continue };
                if !url_ok(&a.url) {
                    out.push(at(&format!("{label} url must be https")));
                }
                if a.sha256.len() != 64 || !a.sha256.chars().all(|c| c.is_ascii_hexdigit()) {
                    out.push(at(&format!("{label} sha256 must be 64 hex characters")));
                }
                if a.app
                    .as_deref()
                    .is_none_or(|app| app.is_empty() || app.contains(".."))
                {
                    out.push(at(&format!("{label} needs an app bundle")));
                }
            }
            if let Some(a) = &e.android_arm64 {
                if !valid_android_package(&a.package) {
                    out.push(at("android package must be a reverse-DNS id"));
                }
                if !a.play_store && a.fdroid.is_none() && a.apk.is_none() {
                    out.push(at("android-arm64 needs at least one install channel"));
                }
                if a.fdroid
                    .as_deref()
                    .is_some_and(|id| !valid_android_package(id))
                {
                    out.push(at("android fdroid must be a package id"));
                }
                if let Some(apk) = &a.apk {
                    if !url_ok(&apk.url) {
                        out.push(at("android apk url must be https"));
                    }
                    if apk.sha256.len() != 64 || !apk.sha256.chars().all(|c| c.is_ascii_hexdigit())
                    {
                        out.push(at("android apk sha256 must be 64 hex characters"));
                    }
                    if apk.version.is_empty() {
                        out.push(at("android apk version must not be empty"));
                    }
                    if apk.size == 0 {
                        out.push(at("android apk size must be positive"));
                    }
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry() -> Entry {
        Entry {
            id: "pcsx2".into(),
            name: "PCSX2".into(),
            kind: Kind::Emulator,
            systems: vec!["ps2".into()],
            license: "GPL-3.0-or-later".into(),
            license_url: "https://github.com/PCSX2/pcsx2/blob/master/COPYING.GPLv3".into(),
            homepage: "https://pcsx2.net".into(),
            donate_url: None,
            policy: Policy::Direct,
            policy_note: "GPL; GitHub releases; no objection known".into(),
            download_page: None,
            asset_pattern: None,
            windows_x64: Some(Asset {
                version: "2.4.0".into(),
                url: "https://github.com/PCSX2/pcsx2/releases/download/v2.4.0/x.7z".into(),
                sha256: "a".repeat(64),
                size: 1,
                archive: Archive::SevenZ,
                root: String::new(),
                exe: "pcsx2-qt.exe".into(),
                app: None,
                portable: vec![PortableStep::Touch {
                    touch: "portable.ini".into(),
                }],
            }),
            macos_arm64: None,
            macos_x64: None,
            linux_x64: None,
            android_arm64: None,
        }
    }

    #[test]
    fn a_good_entry_passes() {
        let c = Catalog {
            catalog_version: 1,
            emulators: vec![entry()],
        };
        assert_eq!(c.validate(), Vec::<String>::new());
    }

    #[test]
    fn bad_entries_are_reported() {
        let mut e = entry();
        e.id = "nope".into();
        let mut a = e.windows_x64.clone().unwrap();
        a.url = "http://x".into();
        a.sha256 = "zz".into();
        e.windows_x64 = Some(a);
        let mut g = entry();
        g.policy = Policy::Guided;
        let c = Catalog {
            catalog_version: 1,
            emulators: vec![e, g, entry()],
        };
        let errors = c.validate();
        assert!(
            errors.iter().any(|x| x.contains("unknown to gu-emu")),
            "{errors:?}"
        );
        assert!(errors.iter().any(|x| x.contains("https")), "{errors:?}");
        assert!(errors.iter().any(|x| x.contains("sha256")), "{errors:?}");
        assert!(
            errors.iter().any(|x| x.contains("downloadPage")),
            "{errors:?}"
        );
        assert!(errors.iter().any(|x| x.contains("twice")), "{errors:?}");
    }

    #[test]
    fn flatpak_ids_are_reverse_dns() {
        assert!(valid_flatpak_id("org.libretro.RetroArch"));
        assert!(valid_flatpak_id("net.kuribo64.melonDS"));
        assert!(!valid_flatpak_id("retroarch"));
        assert!(!valid_flatpak_id("org..RetroArch"));
        assert!(!valid_flatpak_id("org/retroarch"));
        assert!(!valid_flatpak_id("1org.RetroArch"));
    }

    #[test]
    fn linux_assets_are_flatpak_or_appimage() {
        let mut e = entry();
        e.linux_x64 = Some(LinuxAsset::Flatpak {
            flatpak: "net.pcsx2.PCSX2".into(),
        });
        let c = Catalog {
            catalog_version: 1,
            emulators: vec![e.clone()],
        };
        assert_eq!(c.validate(), Vec::<String>::new());

        e.linux_x64 = Some(LinuxAsset::AppImage(LinuxAppImage {
            version: "1".into(),
            url: "https://x/PCSX2.AppImage".into(),
            sha256: "a".repeat(64),
            size: 1,
            archive: Archive::AppImage,
            file: "PCSX2.AppImage".into(),
        }));
        let c = Catalog {
            catalog_version: 1,
            emulators: vec![e.clone()],
        };
        assert_eq!(c.validate(), Vec::<String>::new());

        let json = r#"{ "url": "https://x/a.AppImage", "sha256": "AA", "archive": "appimage", "file": "../a" }"#;
        let bad: LinuxAppImage = serde_json::from_str(json).unwrap();
        e.linux_x64 = Some(LinuxAsset::AppImage(bad));
        let errors = Catalog {
            catalog_version: 1,
            emulators: vec![e],
        }
        .validate();
        assert!(errors.iter().any(|x| x.contains("sha256")), "{errors:?}");
        assert!(errors.iter().any(|x| x.contains("file")), "{errors:?}");
    }

    #[test]
    fn json_keys_are_camel_case_and_kebab_policies() {
        let s = serde_json::to_string(&entry()).unwrap();
        assert!(
            s.contains("\"licenseUrl\"")
                && s.contains("\"windows-x64\"")
                && s.contains("\"direct\"")
        );
        let p: Policy = serde_json::from_str("\"configure-only\"").unwrap();
        assert_eq!(p, Policy::ConfigureOnly);

        let mut android = entry();
        android.android_arm64 = Some(AndroidEntry {
            package: "org.example.emu".into(),
            play_store: true,
            fdroid: Some("org.example.emu".into()),
            apk: None,
        });
        let s = serde_json::to_string(&android).unwrap();
        assert!(
            s.contains("\"android-arm64\"")
                && s.contains("\"playStore\"")
                && s.contains("\"fdroid\""),
            "{s}"
        );
    }

    #[test]
    fn macos_downloads_parse_and_need_an_app() {
        let mut e = entry();
        e.macos_arm64 = Some(Asset {
            version: "2609b".into(),
            url: "https://dl.dolphin-emu.org/releases/2609b/dolphin-2609b-universal.dmg".into(),
            sha256: "b".repeat(64),
            size: 2,
            archive: Archive::Dmg,
            root: String::new(),
            exe: String::new(),
            app: Some("Dolphin.app".into()),
            portable: Vec::new(),
        });
        let json = serde_json::to_string(&e).unwrap();
        assert!(json.contains("\"macos-arm64\""), "{json}");
        let parsed: Entry = serde_json::from_str(&json).unwrap();
        assert_eq!(
            parsed.download_for(Target::MacArm64),
            parsed.macos_arm64.as_ref()
        );
        let download = parsed.download_for(Target::MacArm64).unwrap();
        assert_eq!(download.archive, Archive::Dmg);
        assert_eq!(download.app.as_deref(), Some("Dolphin.app"));
        assert_eq!(parsed.download_for(Target::MacX64), None);

        let mut without_app = parsed;
        without_app.macos_arm64.as_mut().unwrap().app = None;
        let c = Catalog {
            catalog_version: 1,
            emulators: vec![without_app],
        };
        let errors = c.validate();
        assert!(
            errors.iter().any(|x| x.contains("app bundle")),
            "{errors:?}"
        );
    }

    #[test]
    fn android_entries_have_a_package_and_an_install_channel() {
        let c = Catalog::embedded();
        let retroarch = c
            .entry("retroarch")
            .unwrap()
            .android_arm64
            .as_ref()
            .expect("RetroArch has an Android entry");
        assert_eq!(retroarch.package, "com.retroarch");
        assert_eq!(retroarch.fdroid.as_deref(), Some("com.retroarch"));

        let flycast = c
            .entry("flycast")
            .unwrap()
            .android_arm64
            .as_ref()
            .expect("Flycast has an Android entry");
        assert_eq!(flycast.package, "com.flycast.emulator");
        assert!(flycast.play_store);
        let apk = flycast.apk.as_ref().expect("Flycast has a direct APK");
        assert_eq!(apk.version, "2.7");
        assert!(apk.url.starts_with("https://"));
        assert_eq!(apk.sha256.len(), 64);
        assert!(apk.size > 0);

        let dolphin = c
            .entry("dolphin")
            .unwrap()
            .android_arm64
            .as_ref()
            .expect("Dolphin has an Android entry");
        assert!(dolphin.play_store);
        assert_eq!(dolphin.fdroid.as_deref(), Some("org.dolphinemu.dolphinemu"));
    }

    #[test]
    fn android_catalogue_entries_have_a_decided_configuration_status() {
        let c = Catalog::embedded();
        for e in c.emulators().filter(|e| e.android_arm64.is_some()) {
            let def =
                gu_emu::by_id(&e.id).unwrap_or_else(|| panic!("{} is unknown to gu-emu", e.id));
            let expected = match e.id.as_str() {
                "retroarch" => gu_emu::AndroidConfig::Writable {
                    path: "retroarch.cfg",
                },
                "dolphin" | "ppsspp" | "azahar" | "flycast" | "duckstation" | "vita3k" => {
                    gu_emu::AndroidConfig::Manual
                }
                other => panic!("decide the Android configuration status of {other}"),
            };
            assert_eq!(def.android_config, expected, "{}", e.id);
            if expected == gu_emu::AndroidConfig::Manual {
                assert!(
                    !def.android_config.is_writable(),
                    "{}: a manual emulator must never be reported writable",
                    e.id
                );
            }
        }
    }

    #[test]
    fn android_validation_requires_a_channel_https_and_a_hash() {
        let mut e = entry();
        e.android_arm64 = Some(AndroidEntry {
            package: "org.example.emu".into(),
            play_store: false,
            fdroid: None,
            apk: None,
        });
        let errors = Catalog {
            catalog_version: 1,
            emulators: vec![e.clone()],
        }
        .validate();
        assert!(
            errors
                .iter()
                .any(|x| x.contains("at least one install channel")),
            "{errors:?}"
        );

        e.android_arm64 = Some(AndroidEntry {
            package: "org.example.emu".into(),
            play_store: false,
            fdroid: None,
            apk: Some(AndroidApk {
                version: "1".into(),
                url: "http://x/emu.apk".into(),
                sha256: "zz".into(),
                size: 1,
            }),
        });
        let errors = Catalog {
            catalog_version: 1,
            emulators: vec![e.clone()],
        }
        .validate();
        assert!(errors.iter().any(|x| x.contains("https")), "{errors:?}");
        assert!(errors.iter().any(|x| x.contains("sha256")), "{errors:?}");

        e.android_arm64 = Some(AndroidEntry {
            package: "not-a-package".into(),
            play_store: true,
            fdroid: None,
            apk: None,
        });
        let errors = Catalog {
            catalog_version: 1,
            emulators: vec![e],
        }
        .validate();
        assert!(
            errors.iter().any(|x| x.contains("android package")),
            "{errors:?}"
        );
    }

    #[test]
    fn the_embedded_catalogue_is_valid() {
        let c = Catalog::embedded();
        assert_eq!(c.validate(), Vec::<String>::new());
    }

    #[test]
    fn a_tool_is_valid_without_systems_and_is_not_an_emulator() {
        let mut tool = entry();
        tool.id = "legendary".into();
        tool.name = "Legendary".into();
        tool.kind = Kind::Tool;
        tool.systems = Vec::new();
        tool.windows_x64 = Some(Asset {
            version: "0.21.1".into(),
            url: "https://github.com/legendary-gl/legendary/releases/download/0.21.1/legendary_windows_x64.exe".into(),
            sha256: "a".repeat(64),
            size: 1,
            archive: Archive::Exe,
            root: String::new(),
            exe: "legendary.exe".into(),
            app: None,
            portable: Vec::new(),
        });
        let c = Catalog {
            catalog_version: 1,
            emulators: vec![tool, entry()],
        };
        assert_eq!(c.validate(), Vec::<String>::new());
        let ids: Vec<_> = c.emulators().map(|e| e.id.as_str()).collect();
        assert_eq!(ids, vec!["pcsx2"], "a tool is not offered as an emulator");
        assert_eq!(c.entry("legendary").unwrap().kind, Kind::Tool);
    }
}
