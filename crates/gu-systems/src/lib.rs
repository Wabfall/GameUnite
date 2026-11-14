//! GameUnite's own system definitions (`catalog/systems.json`), embedded at build time.

pub mod convert;
pub mod debris;
pub mod overrides;
pub mod recognise;
pub mod sniff;

use gu_core::Platform;
use serde::{Deserialize, Deserializer, Serialize};
use std::collections::BTreeMap;
use std::sync::LazyLock;

const EMBEDDED: &str = include_str!("../../../catalog/systems.json");

/// ES-DE's find rules of each platform, used when ES-DE is not installed (MIT, see
/// THIRD-PARTY.md).
const WINDOWS_FIND_RULES: &str = include_str!("../../../catalog/find_rules/windows.xml");
const MACOS_FIND_RULES: &str = include_str!("../../../catalog/find_rules/macos.xml");
const LINUX_FIND_RULES: &str = include_str!("../../../catalog/find_rules/linux.xml");
const ANDROID_FIND_RULES: &str = include_str!("../../../catalog/find_rules/android.xml");

pub fn find_rules_xml(platform: Platform) -> &'static str {
    match platform {
        Platform::Windows => WINDOWS_FIND_RULES,
        Platform::MacOs => MACOS_FIND_RULES,
        Platform::Linux => LINUX_FIND_RULES,
        Platform::Android => ANDROID_FIND_RULES,
    }
}

/// Which layer last touched a system.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Source {
    #[default]
    BuiltIn,
    Override,
    Esde,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    #[default]
    Console,
    Handheld,
    Arcade,
    Computer,
    Other,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Command {
    /// ES-DE's label, unchanged: emulator choices are stored by label.
    pub label: Option<String>,
    /// ES-DE variable syntax (`%EMULATOR_PCSX2% -batch %ROM%`).
    pub template: String,
    /// `gu-emu` id of the emulator, when known.
    #[serde(default)]
    pub emulator: Option<String>,
    /// RetroArch core name without `_libretro.dll`.
    #[serde(default)]
    pub core: Option<String>,
}

/// Launch commands by platform key: `{"windows": [...], "macos": [...]}`. An old catalog or
/// user override file with a plain list reads as Windows, as before.
pub(crate) fn commands_of_platform<'de, D>(d: D) -> Result<BTreeMap<String, Vec<Command>>, D::Error>
where
    D: Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Repr {
        ByPlatform(BTreeMap<String, Vec<Command>>),
        Old(Vec<Command>),
    }
    Ok(match Repr::deserialize(d)? {
        Repr::ByPlatform(m) => m,
        Repr::Old(v) => BTreeMap::from([(Platform::Windows.key().to_string(), v)]),
    })
}

/// One name or a list, so an entry can keep several LaunchBox or libretro names.
fn one_or_many<'de, D>(d: D) -> Result<Vec<String>, D::Error>
where
    D: Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum OneOrMany {
        One(String),
        Many(Vec<String>),
    }
    Ok(match OneOrMany::deserialize(d)? {
        OneOrMany::One(s) => vec![s],
        OneOrMany::Many(v) => v,
    })
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Ids {
    pub screenscraper: Option<u32>,
    #[serde(deserialize_with = "one_or_many")]
    pub launchbox: Vec<String>,
    #[serde(deserialize_with = "one_or_many")]
    pub libretro: Vec<String>,
    pub retroachievements: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct System {
    pub id: String,
    pub name: String,
    pub full_name: String,
    #[serde(default)]
    pub manufacturer: Option<String>,
    #[serde(default)]
    pub year: Option<u16>,
    #[serde(default)]
    pub kind: Kind,
    /// Lower case, with the dot.
    pub extensions: Vec<String>,
    /// Lower case extensions that replace `extensions` on a platform (key as in
    /// `commands`, e.g. "android"). ES-DE's per-platform files replace too.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub extensions_by_platform: BTreeMap<String, Vec<String>>,
    /// Folder names the scanner accepts for this system (S1). The id is always one.
    #[serde(default)]
    pub aliases: Vec<String>,
    /// ES-DE `<platform>` values (themes, scrapers).
    #[serde(default)]
    pub platforms: Vec<String>,
    #[serde(default, deserialize_with = "commands_of_platform")]
    pub commands: BTreeMap<String, Vec<Command>>,
    #[serde(default)]
    pub ids: Ids,
}

impl System {
    /// The extensions of `platform`: its own list when the catalog has one, else the common one.
    pub fn extensions_for(&self, platform: Platform) -> &[String] {
        self.extensions_by_platform
            .get(platform.key())
            .unwrap_or(&self.extensions)
    }

    /// The launch commands of `platform`; empty when the system is not offered there.
    pub fn commands_for(&self, platform: Platform) -> &[Command] {
        self.commands
            .get(platform.key())
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Catalog {
    pub catalog_version: u32,
    pub systems: Vec<System>,
}

/// Lower case, accents removed, only letters and digits: `Super Nintendo` → `supernintendo`.
pub fn fold(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            'à' | 'â' | 'ä' | 'á' | 'À' | 'Â' | 'Ä' | 'Á' => 'a',
            'é' | 'è' | 'ê' | 'ë' | 'É' | 'È' | 'Ê' | 'Ë' => 'e',
            'î' | 'ï' | 'í' | 'Î' | 'Ï' | 'Í' => 'i',
            'ô' | 'ö' | 'ó' | 'Ô' | 'Ö' | 'Ó' => 'o',
            'ù' | 'û' | 'ü' | 'ú' | 'Ù' | 'Û' | 'Ü' | 'Ú' => 'u',
            'ç' | 'Ç' => 'c',
            c => c,
        })
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

impl Catalog {
    pub fn parse(json: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(json)
    }

    pub fn embedded() -> Self {
        Self::parse(EMBEDDED).expect("catalog/systems.json is checked by tests/catalog.rs")
    }

    pub fn get(&self, id: &str) -> Option<&System> {
        self.systems.iter().find(|s| s.id == id)
    }

    /// The system a folder name stands for (S1). The id counts as an alias.
    pub fn by_alias(&self, folder: &str) -> Option<&System> {
        let key = fold(folder);
        if key.is_empty() {
            return None;
        }
        self.systems
            .iter()
            .find(|s| fold(&s.id) == key || s.aliases.iter().any(|a| fold(a) == key))
    }
}

/// The embedded catalog, parsed once.
pub fn catalog() -> &'static Catalog {
    static CATALOG: LazyLock<Catalog> = LazyLock::new(Catalog::embedded);
    &CATALOG
}

#[cfg(test)]
mod tests {
    use super::*;

    const ONE: &str = r#"{"catalogVersion":1,"systems":[{
        "id":"snes","name":"Super Nintendo","fullName":"Nintendo SNES (Super Nintendo)",
        "manufacturer":"Nintendo","year":1990,"kind":"console",
        "extensions":[".sfc",".smc",".zip"],
        "aliases":["snes","sfc","super nintendo","Nintendo - Super Nintendo Entertainment System"],
        "platforms":["snes"],
        "commands":[{"label":"Snes9x - Current","emulator":"retroarch","core":"snes9x",
          "template":"%EMULATOR_RETROARCH% -L %CORE_RETROARCH%\\snes9x_libretro.dll %ROM%"}],
        "ids":{"screenscraper":4,"launchbox":"Super Nintendo Entertainment System",
               "libretro":"Nintendo - Super Nintendo Entertainment System","retroachievements":3}}]}"#;

    #[test]
    fn reads_a_catalog() {
        let c = Catalog::parse(ONE).unwrap();
        let s = c.get("snes").unwrap();
        assert_eq!(s.kind, Kind::Console);
        assert_eq!(
            s.commands_for(Platform::Windows)[0].emulator.as_deref(),
            Some("retroarch")
        );
        assert!(s.commands_for(Platform::Linux).is_empty());
        assert_eq!(s.ids.retroachievements, Some(3));
        assert_eq!(
            s.ids.launchbox,
            vec!["Super Nintendo Entertainment System".to_string()]
        );
        assert!(c.get("nope").is_none());
    }

    #[test]
    fn by_alias_ignores_case_accents_and_separators() {
        let c = Catalog::parse(ONE).unwrap();
        assert_eq!(
            c.by_alias("Super Nintendo").map(|s| s.id.as_str()),
            Some("snes")
        );
        assert_eq!(
            c.by_alias("super_nintendo").map(|s| s.id.as_str()),
            Some("snes")
        );
        assert_eq!(c.by_alias("SFC").map(|s| s.id.as_str()), Some("snes"));
        assert!(c.by_alias("megadrive").is_none());
    }
}
