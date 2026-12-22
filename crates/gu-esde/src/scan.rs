//! Walking a system's ROM folder like ES-DE.

use crate::extras::is_side_folder;
use gu_core::{Loc, Storage};
use std::collections::HashSet;

#[derive(Debug, Clone, PartialEq)]
pub struct RomFile {
    /// Relative to the system folder, `/` separators.
    pub rel_path: String,
    /// A folder whose name has a system extension (`Game.ps3`).
    pub is_dir: bool,
    /// In bytes; 0 for a folder.
    pub size: u64,
}

/// `skip_folders`: lower-case relative paths of folders marked hidden in the gamelist.
/// `folder_games`: lower-case relative paths of non-hidden gamelist `<folder>` entries that have a
/// `<folderlink>`; they are games, emitted as directories and not descended into.
pub fn scan_system(
    storage: &dyn Storage,
    dir: &Loc,
    extensions: &[String],
    skip_folders: &HashSet<String>,
    folder_games: &HashSet<String>,
) -> Vec<RomFile> {
    let mut out = Vec::new();
    walk(
        storage,
        dir,
        "",
        extensions,
        skip_folders,
        folder_games,
        &mut out,
    );
    out.sort_by(|a, b| a.rel_path.cmp(&b.rel_path));
    out
}

fn walk(
    storage: &dyn Storage,
    dir: &Loc,
    prefix: &str,
    exts: &[String],
    skip: &HashSet<String>,
    folder_games: &HashSet<String>,
    out: &mut Vec<RomFile>,
) {
    for entry in storage.list(dir) {
        let name = entry.name;
        if name.starts_with('.') {
            continue;
        }
        let rel = if prefix.is_empty() {
            name.clone()
        } else {
            format!("{prefix}/{name}")
        };
        let matches = has_extension(&name, exts);
        if entry.is_dir {
            if matches {
                out.push(RomFile {
                    rel_path: rel,
                    is_dir: true,
                    size: 0,
                });
            } else if !skip.contains(&rel.to_lowercase()) && !is_side_folder(&name) {
                if folder_games.contains(&rel.to_lowercase()) {
                    out.push(RomFile {
                        rel_path: rel,
                        is_dir: true,
                        size: 0,
                    });
                } else {
                    walk(storage, &entry.loc, &rel, exts, skip, folder_games, out);
                }
            }
        } else if matches {
            out.push(RomFile {
                rel_path: rel,
                is_dir: false,
                size: entry.size,
            });
        }
    }
}

fn has_extension(name: &str, exts: &[String]) -> bool {
    match name.rfind('.') {
        Some(i) if i > 0 => exts.iter().any(|e| e.eq_ignore_ascii_case(&name[i..])),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gu_core::FsStorage;
    use std::fs;

    #[test]
    fn scans_matching_files_folder_games_and_skips_hidden() {
        let tmp = tempfile::tempdir().unwrap();
        let d = tmp.path();
        fs::write(d.join("B.ZIP"), "").unwrap();
        fs::write(d.join("readme.txt"), "").unwrap();
        fs::write(d.join(".hidden.zip"), "").unwrap();
        fs::create_dir_all(d.join("sub")).unwrap();
        fs::write(d.join("sub/A.zip"), "").unwrap();
        fs::create_dir_all(d.join("_hidden")).unwrap();
        fs::write(d.join("_hidden/Old.zip"), "").unwrap();
        fs::create_dir_all(d.join("Game.ps3/PS3_GAME")).unwrap();
        fs::write(d.join("Game.ps3/PS3_GAME/inner.zip"), "").unwrap();

        let exts = vec![".zip".to_string(), ".ps3".to_string()];
        fs::create_dir_all(d.join("old")).unwrap();
        fs::write(d.join("old/Older.zip"), "").unwrap();

        // `_hidden` needs no gamelist: the folder is not for games on any computer.
        let skip: HashSet<String> = ["old".to_string()].into();
        let roms = scan_system(&FsStorage, &Loc::from(d), &exts, &skip, &HashSet::new());
        let paths: Vec<_> = roms
            .iter()
            .map(|r| (r.rel_path.as_str(), r.is_dir))
            .collect();
        assert_eq!(
            paths,
            vec![("B.ZIP", false), ("Game.ps3", true), ("sub/A.zip", false)]
        );
    }

    #[test]
    fn folder_games_are_emitted_and_not_descended() {
        let tmp = tempfile::tempdir().unwrap();
        let d = tmp.path();
        fs::create_dir_all(d.join("Mario Party 10/code")).unwrap();
        fs::write(d.join("Mario Party 10/code/x.rpx"), "").unwrap();
        let exts = vec![".rpx".to_string()];
        let folders: HashSet<String> = ["mario party 10".to_string()].into();
        let roms = scan_system(&FsStorage, &Loc::from(d), &exts, &HashSet::new(), &folders);
        assert_eq!(
            roms,
            vec![RomFile {
                rel_path: "Mario Party 10".into(),
                is_dir: true,
                size: 0
            }]
        );
        let skip = folders.clone();
        assert!(scan_system(&FsStorage, &Loc::from(d), &exts, &skip, &folders).is_empty());
    }
}
