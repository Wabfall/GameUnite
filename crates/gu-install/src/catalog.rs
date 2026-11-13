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
                portable: vec![PortableStep::Touch {
                    touch: "portable.ini".into(),
                }],
            }),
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
    fn json_keys_are_camel_case_and_kebab_policies() {
        let s = serde_json::to_string(&entry()).unwrap();
        assert!(
            s.contains("\"licenseUrl\"")
                && s.contains("\"windows-x64\"")
                && s.contains("\"direct\"")
        );
        let p: Policy = serde_json::from_str("\"configure-only\"").unwrap();
        assert_eq!(p, Policy::ConfigureOnly);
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
