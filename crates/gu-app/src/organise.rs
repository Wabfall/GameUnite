//! "Organise my ROMs": a plan first, a same-disk rename, and an undo file (spec 5.4).

use gu_systems::recognise::{Confidence, Recogniser};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Plan {
    pub moves: Vec<(PathBuf, PathBuf)>,
    /// Targets that already exist: never overwritten.
    pub conflicts: Vec<PathBuf>,
    /// Folders whose files do not agree on one system.
    pub unknown: Vec<PathBuf>,
}

/// Moves recognised top-level files and folders into `<root>/<system>/`.
pub fn plan(root: &Path, catalog: &gu_systems::Catalog) -> Plan {
    let recogniser = Recogniser::new(catalog);
    let mut out = Plan::default();
    let mut entries: Vec<_> = match std::fs::read_dir(root) {
        Ok(rd) => rd.flatten().collect(),
        Err(_) => return out,
    };
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        let path = entry.path();
        if path.is_dir() {
            // A folder already named after a system is organised.
            if recogniser.folder(&name).is_some() {
                continue;
            }
            match folder_system(&recogniser, &path) {
                Some(system) => propose(&mut out, root, &system, &path, &name),
                None => out.unknown.push(path),
            }
        } else {
            if gu_systems::debris::is_debris(&name) {
                continue;
            }
            if let Some((system, Confidence::Sure)) = recogniser.file(&path) {
                let target = root.join(system).join(&name);
                propose_to(&mut out, target, &path);
            }
        }
    }
    out
}

fn propose(out: &mut Plan, root: &Path, system: &str, from: &Path, name: &str) {
    let target = root.join(system).join(name);
    propose_to(out, target, from);
}

fn propose_to(out: &mut Plan, target: PathBuf, from: &Path) {
    if target.exists() {
        out.conflicts.push(from.to_path_buf());
    } else {
        out.moves.push((from.to_path_buf(), target));
    }
}

fn folder_system(recogniser: &Recogniser, folder: &Path) -> Option<String> {
    let mut files = Vec::new();
    collect(folder, &mut files);
    let mut found: Option<&str> = None;
    for file in files {
        if file
            .file_name()
            .is_some_and(|n| gu_systems::debris::is_debris(&n.to_string_lossy()))
        {
            continue;
        }
        let Some((system, Confidence::Sure)) = recogniser.file(&file) else {
            continue;
        };
        match found {
            None => found = Some(system),
            Some(known) if known != system => return None,
            _ => {}
        }
    }
    found.map(str::to_string)
}

fn collect(dir: &Path, out: &mut Vec<PathBuf>) {
    if out.len() >= 20 {
        return;
    }
    let Ok(read) = std::fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<_> = read.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        if out.len() >= 20 {
            return;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        let path = entry.path();
        if path.is_dir() {
            collect(&path, out);
        } else {
            out.push(path);
        }
    }
}

/// Renames every move, writing the undo file before the first one and after each.
pub fn apply(plan: &Plan, undo_file: &Path) -> std::io::Result<()> {
    write_undo(undo_file, &plan.moves)?;
    for (from, to) in &plan.moves {
        if let Some(parent) = to.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::rename(from, to)?;
        write_undo(undo_file, &plan.moves)?;
    }
    Ok(())
}

fn write_undo(file: &Path, moves: &[(PathBuf, PathBuf)]) -> std::io::Result<()> {
    let list: Vec<[String; 2]> = moves
        .iter()
        .map(|(from, to)| {
            [
                to.to_string_lossy().into_owned(),
                from.to_string_lossy().into_owned(),
            ]
        })
        .collect();
    let text = serde_json::to_string_pretty(&list)?;
    std::fs::write(file, text)
}

/// Moves everything back in reverse order, then removes the folders it emptied.
pub fn undo_from(undo_file: &Path) -> std::io::Result<()> {
    let text = std::fs::read_to_string(undo_file)?;
    let list: Vec<[String; 2]> = serde_json::from_str(&text)?;
    let mut parents: Vec<PathBuf> = Vec::new();
    for [to, from] in list.iter().rev() {
        let to = PathBuf::from(to);
        if let Some(parent) = to.parent() {
            if !parents.contains(&parent.to_path_buf()) {
                parents.push(parent.to_path_buf());
            }
        }
        std::fs::rename(&to, PathBuf::from(from))?;
    }
    parents.sort_by_key(|p| std::cmp::Reverse(p.components().count()));
    for parent in parents {
        let _ = std::fs::remove_dir(&parent);
    }
    std::fs::remove_file(undo_file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plan_moves_recognised_files_into_system_folders_only() {
        let tmp = tempfile::tempdir().unwrap();
        let r = tmp.path();
        std::fs::write(r.join("a.nds"), b"").unwrap();
        std::fs::write(r.join("b.gba"), b"").unwrap();
        std::fs::write(r.join("notes.txt"), b"").unwrap();
        std::fs::create_dir_all(r.join("gba")).unwrap();
        std::fs::write(r.join("gba/b.gba"), b"existing").unwrap();
        let p = plan(r, gu_systems::catalog());
        assert_eq!(p.moves, vec![(r.join("a.nds"), r.join("nds/a.nds"))]);
        assert_eq!(p.conflicts, vec![r.join("b.gba")], "never overwrite");
        assert!(p.moves.iter().all(|(f, _)| f != &r.join("notes.txt")));
    }

    #[test]
    fn apply_then_undo_restores_everything() {
        let tmp = tempfile::tempdir().unwrap();
        let r = tmp.path();
        std::fs::write(r.join("a.nds"), b"x").unwrap();
        let p = plan(r, gu_systems::catalog());
        let undo = r.join(".gameunite-organise.json");
        apply(&p, &undo).unwrap();
        assert!(r.join("nds/a.nds").is_file() && !r.join("a.nds").exists());
        undo_from(&undo).unwrap();
        assert!(r.join("a.nds").is_file() && !r.join("nds").exists());
    }
}
