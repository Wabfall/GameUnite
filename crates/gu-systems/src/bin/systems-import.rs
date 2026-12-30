//! Maintenance: refreshes one platform's commands in `catalog/systems.json` from an ES-DE
//! `es_systems.xml`, and copies its `es_find_rules.xml` to `catalog/find_rules/<platform>.xml`.
//! Run from the repository root:
//! `cargo run -p gu-systems --bin systems-import -- --platform macos <es_systems.xml> <es_find_rules.xml> catalog/systems.json`.
//! Then read the printed summary and the diff before committing.

use gu_core::Platform;
use gu_esde::systems::SystemDef;
use gu_systems::convert::from_esde;
use gu_systems::{Catalog, System};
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

struct Args {
    platform: Platform,
    /// Only these systems, when a list was given.
    keep: Option<Vec<String>>,
    systems_xml: String,
    rules_xml: String,
    out: PathBuf,
}

fn args() -> Result<Args, Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let mut platform = None;
    let mut keep = None;
    let mut positional = Vec::new();
    while let Some(arg) = args.next() {
        let mut value = || args.next().ok_or_else(|| usage().to_string());
        match arg.as_str() {
            "--platform" => {
                let key = value()?;
                let found = platform_of(&key);
                platform =
                    Some(found.ok_or_else(|| format!("unknown platform {key}\n{}", usage()))?);
            }
            "--keep" => keep = Some(keep_ids(Path::new(&value()?))?),
            other => positional.push(other.to_string()),
        }
    }
    let [systems_xml, rules_xml, out] = <[String; 3]>::try_from(positional)
        .map_err(|_| format!("missing arguments\n{}", usage()))?;
    Ok(Args {
        platform: platform.ok_or_else(|| format!("missing --platform\n{}", usage()))?,
        keep,
        systems_xml,
        rules_xml,
        out: PathBuf::from(out),
    })
}

/// What an import changed.
#[derive(Default)]
struct Changes {
    added: Vec<String>,
    commands: Vec<String>,
}

/// The systems with the commands of `platform` read again. An existing system keeps its metadata
/// (name, aliases, ids, other platforms' commands) and its place; new ones go at the end.
fn refreshed(
    mut systems: Vec<System>,
    wanted: &[&SystemDef],
    platform: Platform,
) -> (Vec<System>, Changes) {
    let mut changes = Changes::default();
    for d in wanted {
        let mut fresh = from_esde(d, None, platform);
        let Some(s) = systems.iter_mut().find(|s| s.id == d.name) else {
            changes.added.push(fresh.id.clone());
            systems.push(fresh);
            continue;
        };
        if command_list(s, platform) != command_list(&fresh, platform) {
            changes.commands.push(s.id.clone());
        }
        let commands = fresh.commands.remove(platform.key()).unwrap_or_default();
        s.commands.insert(platform.key().to_string(), commands);
    }
    (systems, changes)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let Args {
        platform,
        keep,
        systems_xml,
        rules_xml,
        out,
    } = args()?;
    let defs = gu_esde::systems::parse_systems(&std::fs::read_to_string(&systems_xml)?)?;
    let wanted: Vec<_> = defs
        .iter()
        .filter(|d| keep.as_ref().is_none_or(|k| k.contains(&d.name)))
        .collect();
    let previous = std::fs::read_to_string(&out)
        .ok()
        .and_then(|t| Catalog::parse(&t).ok());
    let catalog_version = previous.as_ref().map_or(1, |c| c.catalog_version + 1);
    let before = previous.map(|c| c.systems).unwrap_or_default();
    let (systems, changes) = refreshed(before, &wanted, platform);
    let catalog = Catalog {
        catalog_version,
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
        changes.added.len(),
        changes.commands.len()
    );
    if !changes.added.is_empty() {
        println!("added: {}", changes.added.join(", "));
    }
    if !changes.commands.is_empty() {
        println!("commands changed: {}", changes.commands.join(", "));
    }
    println!("copied {} to {}", rules_xml, rules_out.display());
    Ok(())
}
