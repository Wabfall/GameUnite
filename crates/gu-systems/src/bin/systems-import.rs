//! Maintenance: rewrites `catalog/systems.json` from an ES-DE `es_systems.xml`.
//! Run from the repository root:
//! `cargo run -p gu-systems --bin systems-import -- <es_systems.xml> <es_find_rules.xml> catalog/systems.json`.
//! Then read the printed summary and the diff before committing.

use gu_systems::convert::from_esde;
use gu_systems::{Catalog, System};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

fn usage() -> &'static str {
    "usage: systems-import <es_systems.xml> <es_find_rules.xml> <out systems.json> [--keep <ids file>]"
}

fn keep_ids(path: &Path) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let text = std::fs::read_to_string(path)?;
    Ok(text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(str::to_string)
        .collect())
}

fn command_list(s: &System) -> Vec<(Option<String>, String)> {
    s.commands
        .iter()
        .map(|c| (c.label.clone(), c.template.clone()))
        .collect()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let Some(systems_xml) = args.next() else {
        return Err(usage().into());
    };
    let Some(rules_xml) = args.next() else {
        return Err(usage().into());
    };
    let Some(out_path) = args.next() else {
        return Err(usage().into());
    };
    let mut keep = None;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--keep" => {
                keep = Some(keep_ids(Path::new(
                    &args.next().ok_or_else(|| usage().to_string())?,
                ))?);
            }
            other => return Err(format!("unknown argument {other}\n{}", usage()).into()),
        }
    }

    let xml = std::fs::read_to_string(&systems_xml)?;
    let defs = gu_esde::systems::parse_systems(&xml)?;
    let out = PathBuf::from(&out_path);
    let previous = std::fs::read_to_string(&out)
        .ok()
        .and_then(|t| Catalog::parse(&t).ok());
    let old: HashMap<String, System> = previous
        .as_ref()
        .map(|c| {
            c.systems
                .iter()
                .map(|s| (s.id.clone(), s.clone()))
                .collect()
        })
        .unwrap_or_default();

    let systems: Vec<System> = defs
        .iter()
        .filter(|d| keep.as_ref().is_none_or(|k| k.contains(&d.name)))
        .map(|d| from_esde(d, old.get(&d.name)))
        .collect();

    let mut added = Vec::new();
    let mut changed = Vec::new();
    for s in &systems {
        match old.get(&s.id) {
            None => added.push(s.id.clone()),
            Some(prev) if command_list(prev) != command_list(s) => changed.push(s.id.clone()),
            Some(_) => {}
        }
    }
    let kept: std::collections::HashSet<&str> = systems.iter().map(|s| s.id.as_str()).collect();
    let mut removed: Vec<&str> = old
        .keys()
        .filter(|id| !kept.contains(id.as_str()))
        .map(String::as_str)
        .collect();
    removed.sort();

    let catalog = Catalog {
        catalog_version: previous.as_ref().map_or(1, |c| c.catalog_version + 1),
        systems,
    };
    std::fs::write(&out, serde_json::to_string_pretty(&catalog)? + "\n")?;
    let rules_out = out
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join("es_find_rules.xml");
    std::fs::copy(&rules_xml, &rules_out)?;

    println!(
        "{}: version {}, {} systems (+{} added, -{} removed, {} commands changed)",
        out.display(),
        catalog.catalog_version,
        catalog.systems.len(),
        added.len(),
        removed.len(),
        changed.len()
    );
    if !added.is_empty() {
        println!("added: {}", added.join(", "));
    }
    if !removed.is_empty() {
        println!("removed: {}", removed.join(", "));
    }
    if !changed.is_empty() {
        println!("commands changed: {}", changed.join(", "));
    }
    println!("copied {} to {}", rules_xml, rules_out.display());
    Ok(())
}
