//! Between catalog entries and ES-DE's `SystemDef` (what the launcher reads).

use crate::{Command, Ids, Kind, System};
use gu_esde::systems::{CommandDef, SystemDef};
use regex::Regex;
use std::sync::LazyLock;

static RE_EMU: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"%EMULATOR_([A-Za-z0-9_\-!]+)%").unwrap());
static RE_CORE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"%CORE_RETROARCH%[\\/]([A-Za-z0-9_\-]+)_libretro\.dll").unwrap());

fn emulator_of(template: &str) -> Option<String> {
    let rule = RE_EMU.captures(template)?.get(1)?.as_str().to_uppercase();
    gu_emu::KNOWN
        .iter()
        .find(|d| d.esde_rules.iter().any(|r| r.eq_ignore_ascii_case(&rule)))
        .map(|d| d.id.to_string())
}

/// An ES-DE system as a catalog entry; `previous` keeps the fields ES-DE does not have.
pub fn from_esde(def: &SystemDef, previous: Option<&System>) -> System {
    let known = gu_esde::known::known(&def.name);
    let commands = def
        .commands
        .iter()
        .map(|c| Command {
            label: c.label.clone(),
            template: c.template.clone(),
            emulator: emulator_of(&c.template),
            core: RE_CORE.captures(&c.template).map(|m| m[1].to_string()),
        })
        .collect();
    let mut aliases = previous.map(|p| p.aliases.clone()).unwrap_or_default();
    if !aliases
        .iter()
        .any(|a| crate::fold(a) == crate::fold(&def.name))
    {
        aliases.insert(0, def.name.clone());
    }
    System {
        id: def.name.clone(),
        name: previous
            .map(|p| p.name.clone())
            .or_else(|| known.as_ref().map(|k| k.name.to_string()))
            .unwrap_or_else(|| def.full_name.clone()),
        full_name: def.full_name.clone(),
        manufacturer: previous
            .and_then(|p| p.manufacturer.clone())
            .or_else(|| known.as_ref().map(|k| k.manufacturer.to_string())),
        year: previous
            .and_then(|p| p.year)
            .or_else(|| known.as_ref().and_then(|k| k.year)),
        kind: previous.map(|p| p.kind).unwrap_or(Kind::Console),
        extensions: def.extensions.clone(),
        aliases,
        platforms: def.platforms.clone(),
        commands,
        ids: previous.map(|p| p.ids.clone()).unwrap_or_else(Ids::default),
    }
}

/// What the launcher and the import read. The folder is `%ROMPATH%\<id>` (S1 changes the root).
pub fn to_def(s: &System) -> SystemDef {
    SystemDef {
        name: s.id.clone(),
        full_name: s.full_name.clone(),
        path: format!("%ROMPATH%\\{}", s.id),
        extensions: s.extensions.clone(),
        commands: s
            .commands
            .iter()
            .map(|c| CommandDef {
                label: c.label.clone(),
                template: c.template.clone(),
            })
            .collect(),
        platforms: s.platforms.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gu_esde::systems::{CommandDef, SystemDef};

    fn esde(cmds: &[(&str, &str)]) -> SystemDef {
        SystemDef {
            name: "ps2".into(),
            full_name: "Sony PlayStation 2".into(),
            path: "%ROMPATH%\\ps2".into(),
            extensions: vec![".chd".into(), ".iso".into()],
            commands: cmds
                .iter()
                .map(|(l, t)| CommandDef {
                    label: Some(l.to_string()),
                    template: t.to_string(),
                })
                .collect(),
            platforms: vec!["ps2".into()],
        }
    }

    #[test]
    fn an_esde_system_becomes_a_catalog_entry() {
        let s = from_esde(
            &esde(&[
                ("PCSX2 (Standalone)", "%EMULATOR_PCSX2% -batch %ROM%"),
                ("Play! (Standalone)", "%EMULATOR_PLAY!% %ROM%"),
                (
                    "LRPS2",
                    "%EMULATOR_RETROARCH% -L %CORE_RETROARCH%\\pcsx2_libretro.dll %ROM%",
                ),
            ]),
            None,
        );
        assert_eq!(s.id, "ps2");
        assert_eq!(s.aliases, vec!["ps2".to_string()]);
        assert_eq!(s.commands[0].emulator.as_deref(), Some("pcsx2"));
        assert_eq!(s.commands[1].emulator, None, "Play! is not a gu-emu emulator");
        assert_eq!(s.commands[2].emulator.as_deref(), Some("retroarch"));
        assert_eq!(s.commands[2].core.as_deref(), Some("pcsx2"));
    }

    #[test]
    fn hand_edited_fields_survive_a_refresh() {
        let mut old = from_esde(
            &esde(&[("PCSX2 (Standalone)", "%EMULATOR_PCSX2% %ROM%")]),
            None,
        );
        old.aliases.push("PlayStation 2".into());
        old.ids.screenscraper = Some(58);
        old.kind = Kind::Console;
        old.year = Some(2000);
        let new = from_esde(
            &esde(&[(
                "PCSX2 (Standalone)",
                "%EMULATOR_PCSX2% -batch -fullscreen %ROM%",
            )]),
            Some(&old),
        );
        assert_eq!(
            new.commands[0].template,
            "%EMULATOR_PCSX2% -batch -fullscreen %ROM%"
        );
        assert!(new.aliases.contains(&"PlayStation 2".to_string()));
        assert_eq!((new.ids.screenscraper, new.year), (Some(58), Some(2000)));
    }

    #[test]
    fn a_catalog_entry_becomes_the_launcher_definition() {
        let s = from_esde(
            &esde(&[("PCSX2 (Standalone)", "%EMULATOR_PCSX2% %ROM%")]),
            None,
        );
        let d = to_def(&s);
        assert_eq!(d.path, "%ROMPATH%\\ps2");
        assert_eq!(d.commands[0].label.as_deref(), Some("PCSX2 (Standalone)"));
        assert_eq!(d.commands[0].template, "%EMULATOR_PCSX2% %ROM%");
        assert_eq!(d.extensions, s.extensions);
    }
}
