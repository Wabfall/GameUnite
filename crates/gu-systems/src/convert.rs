//! Between catalog entries and ES-DE's `SystemDef` (what the launcher reads).

use crate::{Command, Kind, System};
use gu_core::Platform;
use gu_esde::systems::{CommandDef, SystemDef};
use regex::Regex;
use std::sync::LazyLock;

static RE_EMU: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"%EMULATOR_([A-Za-z0-9_\-!]+)%").expect("a valid pattern"));
static RE_CORE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"%CORE_RETROARCH%[\\/]([A-Za-z0-9_\-]+)_libretro(?:_android)?\.(?:dll|dylib|so)")
        .expect("a valid pattern")
});

fn emulator_of(template: &str) -> Option<String> {
    let rule = RE_EMU.captures(template)?.get(1)?.as_str().to_uppercase();
    gu_emu::KNOWN
        .iter()
        .find(|d| d.esde_rules.iter().any(|r| r.eq_ignore_ascii_case(&rule)))
        .map(|d| d.id.to_string())
}

/// An ES-DE system as a catalog entry; `previous` keeps the fields ES-DE does not have and
/// the commands of the other platforms.
pub fn from_esde(def: &SystemDef, previous: Option<&System>, platform: Platform) -> System {
    let commands: Vec<Command> = def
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
    let mut by_platform = previous.map(|p| p.commands.clone()).unwrap_or_default();
    by_platform.insert(platform.key().to_string(), commands);
    let mut platforms = previous.map(|p| p.platforms.clone()).unwrap_or_default();
    for p in &def.platforms {
        if !platforms.contains(p) {
            platforms.push(p.clone());
        }
    }
    System {
        id: def.name.clone(),
        name: previous
            .map(|p| p.name.clone())
            .unwrap_or_else(|| def.full_name.clone()),
        full_name: def.full_name.clone(),
        manufacturer: previous.and_then(|p| p.manufacturer.clone()),
        year: previous.and_then(|p| p.year),
        kind: previous.map(|p| p.kind).unwrap_or(Kind::Console),
        extensions: def.extensions.clone(),
        extensions_by_platform: previous
            .map(|p| p.extensions_by_platform.clone())
            .unwrap_or_default(),
        aliases,
        platforms,
        commands: by_platform,
        ids: previous.map(|p| p.ids.clone()).unwrap_or_default(),
    }
}

/// What the launcher and the import read, with the commands of `platform`. The folder is
/// `%ROMPATH%\<id>` on Windows and `%ROMPATH%/<id>` elsewhere (S1 changes the root).
pub fn to_def(s: &System, platform: Platform) -> SystemDef {
    let sep = if platform == Platform::Windows {
        '\\'
    } else {
        '/'
    };
    SystemDef {
        name: s.id.clone(),
        full_name: s.full_name.clone(),
        path: format!("%ROMPATH%{sep}{}", s.id),
        extensions: s.extensions_for(platform).to_vec(),
        commands: s
            .commands_for(platform)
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
            Platform::Windows,
        );
        let commands = s.commands_for(Platform::Windows);
        assert_eq!(s.id, "ps2");
        assert_eq!(s.aliases, vec!["ps2".to_string()]);
        assert_eq!(commands[0].emulator.as_deref(), Some("pcsx2"));
        assert_eq!(commands[1].emulator, None, "Play! is not a gu-emu emulator");
        assert_eq!(commands[2].emulator.as_deref(), Some("retroarch"));
        assert_eq!(commands[2].core.as_deref(), Some("pcsx2"));
        assert!(s.commands_for(Platform::Linux).is_empty());
    }

    #[test]
    fn hand_edited_fields_survive_a_refresh() {
        let mut old = from_esde(
            &esde(&[("PCSX2 (Standalone)", "%EMULATOR_PCSX2% %ROM%")]),
            None,
            Platform::Windows,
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
            Platform::Windows,
        );
        assert_eq!(
            new.commands_for(Platform::Windows)[0].template,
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
            Platform::Windows,
        );
        let d = to_def(&s, Platform::Windows);
        assert_eq!(d.path, "%ROMPATH%\\ps2");
        assert_eq!(d.commands[0].label.as_deref(), Some("PCSX2 (Standalone)"));
        assert_eq!(d.commands[0].template, "%EMULATOR_PCSX2% %ROM%");
        assert_eq!(d.extensions, s.extensions);
        assert_eq!(to_def(&s, Platform::Linux).path, "%ROMPATH%/ps2");
    }

    #[test]
    fn the_definition_uses_the_extensions_of_the_platform() {
        let steam = crate::catalog().get("steam").unwrap();
        let android = to_def(steam, Platform::Android);
        assert!(android.extensions.contains(&".steam".to_string()));
        assert!(!android.extensions.contains(&".bat".to_string()));
        let windows = to_def(steam, Platform::Windows);
        assert!(windows.extensions.contains(&".bat".to_string()));
        assert!(!windows.extensions.contains(&".steam".to_string()));
    }

    #[test]
    fn a_refresh_keeps_the_per_platform_extensions() {
        let old = crate::catalog().get("steam").unwrap();
        let def = esde(&[("x", "%EMULATOR_PCSX2% %ROM%")]);
        let new = from_esde(&def, Some(old), Platform::Windows);
        assert_eq!(new.extensions_by_platform, old.extensions_by_platform);
    }

    #[test]
    fn commands_per_platform() {
        let c = crate::Catalog::parse(
            r#"{"catalogVersion":3,"systems":[{"id":"snes","name":"SNES","fullName":"SNES",
                "extensions":[".sfc"],"commands":{
                  "windows":[{"label":"Snes9x","template":"%EMULATOR_RETROARCH% -L %CORE_RETROARCH%\\snes9x_libretro.dll %ROM%"}],
                  "macos":[{"label":"Snes9x","template":"%EMULATOR_RETROARCH% -L %CORE_RETROARCH%/snes9x_libretro.dylib %ROM%"}]}}]}"#,
        )
        .unwrap();
        let s = c.get("snes").unwrap();
        assert!(s.commands_for(Platform::MacOs)[0]
            .template
            .contains(".dylib"));
        assert!(
            s.commands_for(Platform::Linux).is_empty(),
            "no Linux command: the system is not offered there"
        );
        assert!(to_def(s, Platform::Windows).commands[0]
            .template
            .contains(".dll"));
    }
}
