//! User overrides (`config_dir\systems\*.json`, a JSON array per file) and imported ES-DE
//! custom systems, merged over the built-in catalog. Priority: later layers win.

use crate::{Command, Ids, Kind, Source, System};
use gu_esde::systems::SystemDef;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct SystemOverride {
    pub id: String,
    pub name: Option<String>,
    pub full_name: Option<String>,
    pub kind: Option<Kind>,
    /// Replaces the extensions.
    pub extensions: Option<Vec<String>>,
    pub add_extensions: Vec<String>,
    pub aliases: Vec<String>,
    /// Replaces the commands.
    pub commands: Option<Vec<Command>>,
    /// Put in front of the commands (a label already there moves to the front).
    pub commands_first: Vec<Command>,
}

impl SystemOverride {
    /// An ES-DE custom system: everything it defines, plus the catalog's kind when known.
    pub fn from_esde(def: &SystemDef) -> Self {
        let s = crate::convert::from_esde(def, None);
        Self {
            id: s.id.clone(),
            name: Some(s.name),
            full_name: Some(s.full_name),
            kind: Some(
                crate::catalog()
                    .get(&def.name)
                    .map(|c| c.kind)
                    .unwrap_or(Kind::Console),
            ),
            extensions: Some(s.extensions),
            add_extensions: Vec::new(),
            aliases: s.aliases,
            commands: Some(s.commands),
            commands_first: Vec::new(),
        }
    }
}

fn apply(s: &mut System, o: &SystemOverride) {
    if let Some(v) = &o.name {
        s.name = v.clone();
    }
    if let Some(v) = &o.full_name {
        s.full_name = v.clone();
    }
    if let Some(v) = o.kind {
        s.kind = v;
    }
    if let Some(v) = &o.extensions {
        s.extensions = v.iter().map(|e| e.to_lowercase()).collect();
    }
    for e in &o.add_extensions {
        let e = e.to_lowercase();
        if !s.extensions.contains(&e) {
            s.extensions.push(e);
        }
    }
    for a in &o.aliases {
        if !s.aliases.contains(a) {
            s.aliases.push(a.clone());
        }
    }
    if let Some(v) = &o.commands {
        s.commands = v.clone();
    }
    for c in o.commands_first.iter().rev() {
        s.commands
            .retain(|x| x.label.is_none() || x.label != c.label);
        s.commands.insert(0, c.clone());
    }
}

fn new_system(o: &SystemOverride) -> System {
    let name = o
        .name
        .clone()
        .or_else(|| o.full_name.clone())
        .unwrap_or_else(|| o.id.clone());
    let mut s = System {
        id: o.id.clone(),
        full_name: o.full_name.clone().unwrap_or_else(|| name.clone()),
        name,
        manufacturer: None,
        year: None,
        kind: o.kind.unwrap_or(Kind::Other),
        extensions: Vec::new(),
        aliases: vec![o.id.clone()],
        platforms: Vec::new(),
        commands: Vec::new(),
        ids: Ids::default(),
    };
    apply(&mut s, o);
    s
}

pub fn merge(
    mut base: Vec<System>,
    layers: &[(Source, Vec<SystemOverride>)],
) -> (Vec<System>, HashMap<String, Source>) {
    let mut sources = HashMap::new();
    for (source, layer) in layers {
        for o in layer {
            match base.iter_mut().find(|s| s.id == o.id) {
                Some(s) => apply(s, o),
                None => base.push(new_system(o)),
            }
            sources.insert(o.id.clone(), *source);
        }
    }
    (base, sources)
}

/// Every `*.json` of `dir`, in name order. Bad files are skipped with a warning.
pub fn load_dir(dir: &Path) -> (Vec<SystemOverride>, Vec<String>) {
    let mut files: Vec<_> = std::fs::read_dir(dir)
        .map(|rd| rd.flatten().map(|e| e.path()).collect())
        .unwrap_or_default();
    files.retain(|p: &std::path::PathBuf| p.extension().and_then(|e| e.to_str()) == Some("json"));
    files.sort();
    let mut out = Vec::new();
    let mut warnings = Vec::new();
    for f in files {
        match std::fs::read_to_string(&f)
            .map_err(|e| e.to_string())
            .and_then(|t| {
                serde_json::from_str::<Vec<SystemOverride>>(&t).map_err(|e| e.to_string())
            }) {
            Ok(list) => out.extend(list),
            Err(e) => warnings.push(format!("{}: {e}", f.display())),
        }
    }
    (out, warnings)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Catalog, Command};

    fn base() -> Vec<System> {
        Catalog::parse(include_str!("../tests/fixtures/two.json"))
            .unwrap()
            .systems
    }

    #[test]
    fn an_override_changes_only_its_fields() {
        let o = SystemOverride {
            id: "snes".into(),
            add_extensions: vec![".bs".into()],
            commands_first: vec![Command {
                label: Some("bsnes (Standalone)".into()),
                template: "%EMULATOR_BSNES% %ROM%".into(),
                emulator: None,
                core: None,
            }],
            ..SystemOverride::default()
        };
        let (merged, _) = merge(base(), &[(Source::Override, vec![o])]);
        let snes = merged.iter().find(|s| s.id == "snes").unwrap();
        assert!(
            snes.extensions.contains(&".bs".into()) && snes.extensions.contains(&".sfc".into())
        );
        assert_eq!(
            snes.commands[0].label.as_deref(),
            Some("bsnes (Standalone)")
        );
        assert_eq!(snes.commands.len(), 2);
        assert_eq!(snes.name, "Super Nintendo");
    }

    #[test]
    fn an_override_can_add_a_system() {
        let o = SystemOverride {
            id: "pico8".into(),
            full_name: Some("PICO-8".into()),
            extensions: Some(vec![".p8".into()]),
            commands: Some(vec![Command {
                label: None,
                template: "%EMULATOR_PICO8% %ROM%".into(),
                emulator: None,
                core: None,
            }]),
            ..SystemOverride::default()
        };
        let (merged, _) = merge(base(), &[(Source::Override, vec![o])]);
        let p = merged.iter().find(|s| s.id == "pico8").unwrap();
        assert_eq!(p.name, "PICO-8");
        assert_eq!(p.aliases, vec!["pico8".to_string()]);
    }

    #[test]
    fn later_layers_win() {
        let low = SystemOverride {
            id: "snes".into(),
            name: Some("Low".into()),
            ..Default::default()
        };
        let high = SystemOverride {
            id: "snes".into(),
            name: Some("High".into()),
            ..Default::default()
        };
        let (merged, _) = merge(
            base(),
            &[(Source::Esde, vec![low]), (Source::Override, vec![high])],
        );
        assert_eq!(merged.iter().find(|s| s.id == "snes").unwrap().name, "High");
    }

    #[test]
    fn reads_every_json_file_of_a_folder() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(
            tmp.path().join("a.json"),
            r#"[{"id":"snes","name":"Mine"}]"#,
        )
        .unwrap();
        std::fs::write(tmp.path().join("b.txt"), "ignored").unwrap();
        std::fs::write(tmp.path().join("c.json"), "{bad").unwrap();
        let (list, warnings) = load_dir(tmp.path());
        assert_eq!(list.len(), 1);
        assert_eq!(warnings.len(), 1, "a bad file is reported, not fatal");
    }
}
