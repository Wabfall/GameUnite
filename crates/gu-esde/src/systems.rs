//! `es_systems.xml`: reading and merging.

use crate::xml::{parse_document, Element};
use crate::EsdeError;

#[derive(Debug, Clone, PartialEq)]
pub struct CommandDef {
    pub label: Option<String>,
    pub template: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SystemDef {
    pub name: String,
    pub full_name: String,
    /// Raw `<path>`, usually `%ROMPATH%\<name>`.
    pub path: String,
    /// Lower-case, deduplicated, with the dot.
    pub extensions: Vec<String>,
    pub commands: Vec<CommandDef>,
    pub platforms: Vec<String>,
}

pub fn parse_systems(xml: &str) -> Result<Vec<SystemDef>, EsdeError> {
    let roots = parse_document(xml).map_err(EsdeError::Xml)?;
    let list = roots
        .iter()
        .find(|e| e.name == "systemList")
        .ok_or_else(|| EsdeError::Xml("missing <systemList>".into()))?;
    Ok(list
        .children_named("system")
        .filter_map(parse_system)
        .collect())
}

fn parse_system(e: &Element) -> Option<SystemDef> {
    let name = e.child_text("name")?;
    let path = e.child_text("path")?;
    let full_name = e.child_text("fullname").unwrap_or_else(|| name.clone());
    let mut extensions: Vec<String> = Vec::new();
    for ext in e
        .child_text("extension")
        .unwrap_or_default()
        .split_whitespace()
    {
        let ext = ext.to_lowercase();
        if !extensions.contains(&ext) {
            extensions.push(ext);
        }
    }
    let commands = e
        .children_named("command")
        .map(|c| CommandDef {
            label: c.attr("label").map(str::to_string),
            template: c.text().trim().to_string(),
        })
        .filter(|c| !c.template.is_empty())
        .collect();
    let platforms = e
        .child_text("platform")
        .map(|p| {
            p.split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect()
        })
        .unwrap_or_default();
    Some(SystemDef {
        name,
        full_name,
        path,
        extensions,
        commands,
        platforms,
    })
}

/// Custom systems replace bundled ones with the same name, as in ES-DE.
pub fn merge_systems(base: Vec<SystemDef>, custom: Vec<SystemDef>) -> Vec<SystemDef> {
    let mut out = base;
    for c in custom {
        match out.iter_mut().find(|s| s.name == c.name) {
            Some(slot) => *slot = c,
            None => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const XML: &str = r#"<?xml version="1.0"?>
<systemList>
    <system>
        <name>snes</name>
        <fullname>Nintendo SNES (Super Nintendo)</fullname>
        <path>%ROMPATH%\snes</path>
        <extension>.sfc .SFC .zip .ZIP</extension>
        <command label="Snes9x - Current">%EMULATOR_RETROARCH% -L %CORE_RETROARCH%\snes9x_libretro.dll %ROM%</command>
        <command label="Snes9x (Standalone)">%EMULATOR_SNES9X% %ROM%</command>
        <platform>snes, snes_widescreen</platform>
        <theme>snes</theme>
    </system>
    <system><name>broken</name></system>
</systemList>"#;

    #[test]
    fn parses_systems() {
        let systems = parse_systems(XML).unwrap();
        assert_eq!(systems.len(), 1, "a system without <path> is skipped");
        let s = &systems[0];
        assert_eq!(s.name, "snes");
        assert_eq!(s.extensions, vec![".sfc", ".zip"]);
        assert_eq!(s.commands.len(), 2);
        assert_eq!(s.commands[0].label.as_deref(), Some("Snes9x - Current"));
        assert!(s.commands[1].template.starts_with("%EMULATOR_SNES9X%"));
        assert_eq!(s.platforms, vec!["snes", "snes_widescreen"]);
    }

    #[test]
    fn custom_system_replaces_same_name_and_appends_new() {
        let base = parse_systems(XML).unwrap();
        let mut custom = base.clone();
        custom[0].full_name = "Custom SNES".into();
        let mut extra = base[0].clone();
        extra.name = "snesmsu".into();
        custom.push(extra);
        let merged = merge_systems(base, custom);
        assert_eq!(merged.len(), 2);
        assert_eq!(merged[0].full_name, "Custom SNES");
        assert_eq!(merged[1].name, "snesmsu");
    }
}
