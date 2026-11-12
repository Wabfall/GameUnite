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

#[cfg(test)]
mod tests {
    use super::*;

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
