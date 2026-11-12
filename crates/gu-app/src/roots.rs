//! Library roots: the folders that contain games (spec 5.1).

use crate::settings::{LibrarySettings, Settings};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use ts_rs::TS;

/// Id of the root made from `romDir` (or ES-DE's ROM directory).
pub const MAIN: &str = "main";

/// One folder that contains games: several consoles in sub-folders, or a single console.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LibraryRoot {
    pub id: String,
    #[ts(type = "string")]
    pub path: PathBuf,
    /// `None`: a multi-system root, one system per sub-folder.
    pub system: Option<String>,
    pub watch: bool,
}

/// Adds the old single ROM folder as the main root, once.
pub fn migrate_rom_dir(lib: &mut LibrarySettings, rom_dir: Option<&Path>) -> bool {
    if !lib.roots.is_empty() {
        return false;
    }
    let Some(path) = rom_dir else {
        return false;
    };
    lib.roots.push(LibraryRoot {
        id: MAIN.into(),
        path: path.to_path_buf(),
        system: None,
        watch: true,
    });
    true
}

/// Adds a root and returns its id (`r1`, `r2`…), the first free one.
pub fn add_root(lib: &mut LibrarySettings, path: PathBuf, system: Option<String>) -> String {
    let mut n = 1;
    let id = loop {
        let id = format!("r{n}");
        if !lib.roots.iter().any(|r| r.id == id) {
            break id;
        }
        n += 1;
    };
    lib.roots.push(LibraryRoot {
        id: id.clone(),
        path,
        system,
        watch: true,
    });
    id
}

/// The configured roots, or the one from `Sources` when the user never opened the screen.
pub fn effective_roots(settings: &Settings, sources_rom_root: &Path) -> Vec<LibraryRoot> {
    if settings.library.roots.is_empty() {
        vec![LibraryRoot {
            id: MAIN.into(),
            path: sources_rom_root.to_path_buf(),
            system: None,
            watch: true,
        }]
    } else {
        settings.library.roots.clone()
    }
}

/// A folder the scanner reads as one system.
#[derive(Debug, Clone, PartialEq)]
pub struct SystemDir {
    pub root_id: String,
    /// The root folder: `%ROMPATH%` for this system's commands.
    pub root: PathBuf,
    pub system: String,
    pub dir: PathBuf,
    /// Only these files of `dir` (relative, `/` separators) are games; loose files of a root.
    pub only: Option<Vec<String>>,
}

#[derive(Debug, Default)]
pub struct Resolved {
    pub dirs: Vec<SystemDir>,
    /// Sub-folders of a multi-system root whose name is not a system and whose files are
    /// not recognised either.
    pub unknown_folders: Vec<PathBuf>,
    /// Files at the top of a multi-system root, recognised.
    pub loose: Vec<(PathBuf, String)>,
    /// Files at the top of a multi-system root, not recognised (debris excluded).
    pub unrecognised: Vec<PathBuf>,
}

/// Turns roots into system folders, unknown folders and loose files.
pub fn resolve(
    roots: &[LibraryRoot],
    catalog: &gu_systems::Catalog,
    fixes: &std::collections::BTreeMap<String, String>,
) -> Resolved {
    use gu_systems::recognise::{folder_key, Recogniser};
    use std::collections::BTreeMap;

    let recogniser = Recogniser::new(catalog);
    let mut out = Resolved::default();
    for root in roots {
        if let Some(system) = &root.system {
            out.dirs.push(SystemDir {
                root_id: root.id.clone(),
                root: root.path.clone(),
                system: system.clone(),
                dir: root.path.clone(),
                only: None,
            });
            continue;
        }
        let mut entries: Vec<_> = match std::fs::read_dir(&root.path) {
            Ok(rd) => rd.flatten().collect(),
            Err(_) => continue,
        };
        entries.sort_by_key(|e| e.file_name());
        let mut loose: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for entry in entries {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') {
                continue;
            }
            let path = entry.path();
            if path.is_dir() {
                let system = fixes
                    .get(&folder_key(&name))
                    .cloned()
                    .or_else(|| recogniser.folder(&name).map(str::to_string))
                    .or_else(|| agreed_system(&recogniser, &path));
                match system {
                    Some(system) => out.dirs.push(SystemDir {
                        root_id: root.id.clone(),
                        root: root.path.clone(),
                        system,
                        dir: path,
                        only: None,
                    }),
                    None => out.unknown_folders.push(path),
                }
            } else if gu_systems::debris::is_debris(&name) {
                continue;
            } else if let Some((system, _)) = recogniser.file(&path) {
                loose
                    .entry(system.to_string())
                    .or_default()
                    .push(name.clone());
                out.loose.push((path, system.to_string()));
            } else {
                out.unrecognised.push(path);
            }
        }
        for (system, files) in loose {
            out.dirs.push(SystemDir {
                root_id: root.id.clone(),
                root: root.path.clone(),
                system,
                dir: root.path.clone(),
                only: Some(files),
            });
        }
    }
    out
}

/// A folder whose sampled files all belong to one system.
fn agreed_system<'c>(
    recogniser: &gu_systems::recognise::Recogniser<'c>,
    folder: &Path,
) -> Option<String> {
    let mut files = Vec::new();
    collect_files(folder, &mut files);
    let mut found: Option<&str> = None;
    for file in files {
        let name = file.file_name().map(|n| n.to_string_lossy().into_owned());
        if name.as_deref().is_some_and(gu_systems::debris::is_debris) {
            continue;
        }
        let Some((system, _)) = recogniser.file(&file) else {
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

fn collect_files(dir: &Path, out: &mut Vec<PathBuf>) {
    if out.len() >= 20 {
        return;
    }
    let mut entries: Vec<_> = match std::fs::read_dir(dir) {
        Ok(rd) => rd.flatten().collect(),
        Err(_) => return,
    };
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
            collect_files(&path, out);
        } else {
            out.push(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn touch(p: &Path) {
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, b"").unwrap();
    }

    #[test]
    fn multi_system_root_with_any_folder_names() {
        let tmp = tempfile::tempdir().unwrap();
        touch(&tmp.path().join("snes/a.sfc"));
        touch(&tmp.path().join("Nintendo - Game Boy Advance/b.gba"));
        touch(&tmp.path().join("Mes jeux/c.xyz"));
        touch(&tmp.path().join("loose.nds"));
        touch(&tmp.path().join("readme.txt"));
        let root = LibraryRoot {
            id: MAIN.into(),
            path: tmp.path().into(),
            system: None,
            watch: true,
        };
        let r = resolve(&[root], gu_systems::catalog(), &Default::default());
        let dirs: Vec<_> = r
            .dirs
            .iter()
            .map(|d| {
                (
                    d.system.as_str(),
                    d.dir.file_name().unwrap().to_string_lossy().into_owned(),
                )
            })
            .collect();
        assert!(dirs.contains(&("snes", "snes".into())));
        assert!(dirs.contains(&("gba", "Nintendo - Game Boy Advance".into())));
        assert_eq!(r.unknown_folders, vec![tmp.path().join("Mes jeux")]);
        assert_eq!(
            r.loose,
            vec![(tmp.path().join("loose.nds"), "nds".to_string())]
        );
        assert!(r.unrecognised.is_empty(), "debris is not reported");
    }

    #[test]
    fn a_folder_named_anything_full_of_one_system_is_recognised() {
        let tmp = tempfile::tempdir().unwrap();
        touch(&tmp.path().join("Mes jeux/a.nds"));
        touch(&tmp.path().join("Mes jeux/b.nds"));
        let root = LibraryRoot {
            id: MAIN.into(),
            path: tmp.path().into(),
            system: None,
            watch: true,
        };
        let r = resolve(&[root], gu_systems::catalog(), &Default::default());
        assert_eq!(r.dirs.len(), 1);
        assert_eq!(r.dirs[0].system, "nds");
        assert_eq!(r.dirs[0].dir, tmp.path().join("Mes jeux"));
    }

    #[test]
    fn single_system_root_and_folder_fix() {
        let tmp = tempfile::tempdir().unwrap();
        touch(&tmp.path().join("ps2/x.iso"));
        touch(&tmp.path().join("Mes jeux/c.md"));
        let single = LibraryRoot {
            id: "r1".into(),
            path: tmp.path().join("ps2"),
            system: Some("ps2".into()),
            watch: true,
        };
        let multi = LibraryRoot {
            id: MAIN.into(),
            path: tmp.path().into(),
            system: None,
            watch: true,
        };
        let mut fixes = std::collections::BTreeMap::new();
        fixes.insert(
            gu_systems::recognise::folder_key("Mes jeux"),
            "megadrive".to_string(),
        );
        let r = resolve(&[single, multi], gu_systems::catalog(), &fixes);
        assert!(r
            .dirs
            .iter()
            .any(|d| d.root_id == "r1" && d.system == "ps2" && d.dir == tmp.path().join("ps2")));
        assert!(r.dirs.iter().any(|d| d.system == "megadrive"));
    }

    #[test]
    fn rom_dir_becomes_the_main_root_once() {
        let mut lib = LibrarySettings::default();
        assert!(migrate_rom_dir(&mut lib, Some(Path::new(r"D:\Games\roms"))));
        assert_eq!(lib.roots.len(), 1);
        assert_eq!(lib.roots[0].id, MAIN);
        assert_eq!(lib.roots[0].system, None);
        assert!(
            !migrate_rom_dir(&mut lib, Some(Path::new(r"E:\other"))),
            "only when there is no root"
        );
    }

    #[test]
    fn new_ids_are_unique() {
        let mut lib = LibrarySettings::default();
        let a = add_root(&mut lib, PathBuf::from(r"E:\PS2 ISOs"), Some("ps2".into()));
        let b = add_root(&mut lib, PathBuf::from(r"\\nas\roms"), None);
        assert_ne!(a, b);
        assert!(lib.roots.iter().all(|r| r.watch));
    }
}
