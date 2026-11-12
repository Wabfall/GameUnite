//! Maintenance: refreshes one platform's commands in `catalog/systems.json` from an ES-DE
//! `es_systems.xml`, and copies its `es_find_rules.xml` to `catalog/find_rules/<platform>.xml`.
//! Run from the repository root:
//! `cargo run -p gu-systems --bin systems-import -- --platform macos <es_systems.xml> <es_find_rules.xml> catalog/systems.json`.
//! Then read the printed summary and the diff before committing.

use gu_core::Platform;
use gu_systems::convert::from_esde;
use gu_systems::{Catalog, System};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

fn usage() -> &'static str {
    "usage: systems-import --platform <windows|macos|linux|android> <es_systems.xml> <es_find_rules.xml> <out systems.json> [--keep <ids file>]"
}

fn platform_of(key: &str) -> Option<Platform> {
    Some(match key {
        "windows" => Platform::Windows,
        "macos" => Platform::MacOs,
        "linux" => Platform::Linux,
        "android" => Platform::Android,
        _ => return None,
    })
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

fn command_list(s: &System, platform: Platform) -> Vec<(Option<String>, String)> {
    s.commands_for(platform)
        .iter()
        .map(|c| (c.label.clone(), c.template.clone()))
        .collect()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let mut platform = None;
    let mut keep = None;
    let mut positional = Vec::new();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--platform" => {
                let key = args.next().ok_or_else(|| usage().to_string())?;
                platform = Some(
                    platform_of(&key)
                        .ok_or_else(|| format!("unknown platform {key}\n{}", usage()))?,
                );
            }
            "--keep" => {
                keep = Some(keep_ids(Path::new(
                    &args.next().ok_or_else(|| usage().to_string())?,
                ))?);
            }
            other => positional.push(other.to_string()),
        }
    }
    let platform = platform.ok_or_else(|| format!("missing --platform\n{}", usage()))?;
    let [systems_xml, rules_xml, out_path] = <[String; 3]>::try_from(positional)
        .map_err(|_| format!("missing arguments\n{}", usage()))?;
    let out = PathBuf::from(&out_path);

    let xml = std::fs::read_to_string(&systems_xml)?;
    let defs = gu_esde::systems::parse_systems(&xml)?;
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

    let wanted: Vec<_> = defs
        .iter()
        .filter(|d| keep.as_ref().is_none_or(|k| k.contains(&d.name)))
        .collect();
    let mut refreshed: HashMap<String, System> = HashMap::new();
    let mut added = Vec::new();
    let mut changed = Vec::new();
    for d in &wanted {
        let prev = old.get(&d.name);
        let fresh = from_esde(d, None, platform);
        let s = match prev {
            // An existing system keeps its metadata (name, aliases, ids, other platforms'
            // commands); only this platform's commands are refreshed.
            Some(p) => {
                let mut s = p.clone();
                let commands = fresh
                    .commands
                    .get(platform.key())
                    .cloned()
                    .unwrap_or_default();
                if command_list(p, platform) != command_list(&fresh, platform) {
                    changed.push(s.id.clone());
                }
                s.commands.insert(platform.key().to_string(), commands);
                s
            }
            None => {
                added.push(fresh.id.clone());
                fresh
            }
        };
        refreshed.insert(s.id.clone(), s);
    }

    // Systems of the other platforms stay in the catalog, in their current order; refreshed
    // ones keep their place. New systems go at the end.
    let mut order: Vec<String> = previous
        .as_ref()
        .map(|c| c.systems.iter().map(|s| s.id.clone()).collect())
        .unwrap_or_default();
    for id in refreshed.keys() {
        if !order.contains(id) {
            order.push(id.clone());
        }
    }
    let old_systems = old;
    let systems: Vec<System> = order
        .into_iter()
        .filter_map(|id| {
            refreshed
                .remove(&id)
                .or_else(|| old_systems.get(&id).cloned())
        })
        .collect();

    let catalog = Catalog {
        catalog_version: previous.as_ref().map_or(1, |c| c.catalog_version + 1),
        systems,
    };
    std::fs::write(&out, serde_json::to_string_pretty(&catalog)? + "\n")?;
    let rules_out = out
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join("find_rules")
        .join(format!("{}.xml", platform.key()));
    std::fs::create_dir_all(rules_out.parent().unwrap_or_else(|| Path::new(".")))?;
    std::fs::copy(&rules_xml, &rules_out)?;

    println!(
        "{}: version {}, {} systems for {} (+{} added, {} commands changed)",
        out.display(),
        catalog.catalog_version,
        catalog.systems.len(),
        platform.key(),
        added.len(),
        changed.len()
    );
    if !added.is_empty() {
        println!("added: {}", added.join(", "));
    }
    if !changed.is_empty() {
        println!("commands changed: {}", changed.join(", "));
    }
    println!("copied {} to {}", rules_xml, rules_out.display());
    Ok(())
}
