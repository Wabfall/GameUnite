//! One-time migration of an ES-DE setup's system differences to user overrides.

use crate::pipeline::load_sources;
use crate::settings::Settings;
use gu_core::AppPaths;
use gu_esde::detect::{default_candidates, detect};
use gu_esde::systems::{parse_systems, CommandDef, SystemDef};
use gu_systems::overrides::SystemOverride;
use gu_systems::System;
use std::collections::HashSet;
use std::path::Path;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Plan {
    pub overrides: Vec<SystemOverride>,
    pub same: usize,
}

fn command_list(commands: &[CommandDef]) -> Vec<(Option<String>, String)> {
    commands
        .iter()
        .map(|c| (c.label.clone(), c.template.clone()))
        .collect()
}

fn catalog_commands(s: &System, platform: gu_core::Platform) -> Vec<(Option<String>, String)> {
    s.commands_for(platform)
        .iter()
        .map(|c| (c.label.clone(), c.template.clone()))
        .collect()
}

fn same_extensions(a: &[String], b: &[String]) -> bool {
    let a: HashSet<&String> = a.iter().collect();
    let b: HashSet<&String> = b.iter().collect();
    a == b
}

/// What differs from the catalog; systems missing from it become overrides too.
pub fn plan(catalog: &[System], esde_bundled: &[SystemDef]) -> Plan {
    let platform = gu_core::platform::current();
    let mut out = Plan::default();
    for def in esde_bundled {
        let same = catalog.iter().find(|s| s.id == def.name).is_some_and(|s| {
            same_extensions(s.extensions_for(platform), &def.extensions)
                && catalog_commands(s, platform) == command_list(&def.commands)
        });
        if same {
            out.same += 1;
        } else {
            out.overrides.push(SystemOverride::from_esde(def, platform));
        }
    }
    out
}

/// Backs the database up once, writes the overrides and returns a short report.
pub fn apply(
    plan: &Plan,
    systems_dir: &Path,
    db_path: &Path,
    date: &str,
) -> anyhow::Result<String> {
    let backup = db_path.with_extension(format!("db.bak-{date}"));
    if db_path.is_file() && !backup.exists() {
        std::fs::copy(db_path, &backup)?;
    }
    let mut report = String::new();
    if !plan.overrides.is_empty() {
        std::fs::create_dir_all(systems_dir)?;
        std::fs::write(
            systems_dir.join(format!("es-de-{date}.json")),
            serde_json::to_string_pretty(&plan.overrides)? + "\n",
        )?;
        for o in &plan.overrides {
            report.push_str(&format!("{}: kept from your ES-DE setup\n", o.id));
        }
    }
    report.push_str(&format!(
        "{} system(s) identical to the catalog\n",
        plan.same
    ));
    Ok(report)
}

/// Reads ES-DE's bundled definitions when an ES-DE install is found; empty otherwise.
fn esde_bundled(settings: &Settings, home: &Path) -> Option<Vec<SystemDef>> {
    let (mut data_c, mut inst_c) = default_candidates(home);
    if let Some(d) = &settings.esde_data_dir {
        data_c.insert(0, d.clone());
    }
    if let Some(d) = &settings.esde_install_dir {
        inst_c.insert(0, d.clone());
    }
    let systems_dir = detect(&data_c, &inst_c)?.systems_dir()?;
    let xml = gu_esde::read_to_string(&systems_dir.join("es_systems.xml")).ok()?;
    parse_systems(&xml).ok()
}

/// Runs the migration when ES-DE is there; report lines, empty when nothing to do.
pub fn migrate(paths: &AppPaths, settings: &Settings, home: &Path) -> anyhow::Result<Vec<String>> {
    let Some(defs) = esde_bundled(settings, home) else {
        return Ok(Vec::new());
    };
    let src = load_sources(settings, home, &paths.systems_dir());
    let p = plan(&src.catalog, &defs);
    let date = gu_core::time::local(gu_core::time::now(), "%Y%m%d").unwrap_or_default();
    let report = apply(&p, &paths.systems_dir(), &paths.db_path(), &date)?;
    Ok(report.lines().map(str::to_string).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use gu_esde::systems::{CommandDef, SystemDef};

    fn def(id: &str, exts: &[&str], cmds: &[(&str, &str)]) -> SystemDef {
        SystemDef {
            name: id.into(),
            full_name: id.into(),
            path: format!("%ROMPATH%\\{id}"),
            extensions: exts.iter().map(|e| e.to_string()).collect(),
            commands: cmds
                .iter()
                .map(|(l, t)| CommandDef {
                    label: Some(l.to_string()),
                    template: t.to_string(),
                })
                .collect(),
            platforms: vec![id.into()],
        }
    }

    #[test]
    fn only_differences_become_overrides() {
        let catalog = vec![
            gu_systems::convert::from_esde(
                &def(
                    "snes",
                    &[".sfc"],
                    &[("Snes9x", "%EMULATOR_RETROARCH% %ROM%")],
                ),
                None,
                gu_core::platform::current(),
            ),
            gu_systems::convert::from_esde(
                &def("nes", &[".nes"], &[("Mesen", "%EMULATOR_RETROARCH% %ROM%")]),
                None,
                gu_core::platform::current(),
            ),
        ];
        let esde = vec![
            def(
                "snes",
                &[".sfc"],
                &[("Snes9x", "%EMULATOR_RETROARCH% %ROM%")],
            ),
            def(
                "nes",
                &[".nes", ".unf"],
                &[("Mesen", "%EMULATOR_RETROARCH% %ROM%")],
            ),
            def("custom", &[".x"], &[("X", "%EMULATOR_X% %ROM%")]),
        ];
        let plan = plan(&catalog, &esde);
        let ids: Vec<_> = plan.overrides.iter().map(|o| o.id.as_str()).collect();
        assert_eq!(ids, vec!["nes", "custom"]);
        assert_eq!(plan.same, 1);
    }

    #[test]
    fn apply_writes_the_overrides_and_a_backup_once() {
        let tmp = tempfile::tempdir().unwrap();
        let db = tmp.path().join("gameunite.db");
        std::fs::write(&db, b"db").unwrap();
        let systems_dir = tmp.path().join("systems");
        let p = Plan {
            overrides: vec![gu_systems::overrides::SystemOverride {
                id: "nes".into(),
                ..Default::default()
            }],
            same: 1,
        };
        let report = apply(&p, &systems_dir, &db, "20261112").unwrap();
        assert!(systems_dir.join("es-de-20261112.json").is_file());
        assert!(tmp.path().join("gameunite.db.bak-20261112").is_file());
        assert!(report.contains("nes"));
    }
}
