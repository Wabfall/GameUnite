//! "I'm starting from scratch": one folder per console, with a note saying which files go there.

use std::path::{Path, PathBuf};

/// `<drive>\Games\roms\<system>` for each system, with an `_info.txt` naming the console and its
/// extensions. Existing folders are kept; nothing is overwritten.
pub fn create<S: AsRef<str>>(
    drive_root: &Path,
    systems: &[S],
    catalog: &gu_systems::Catalog,
) -> std::io::Result<PathBuf> {
    let root = drive_root.join("Games").join("roms");
    std::fs::create_dir_all(&root)?;
    for system in systems {
        let id = system.as_ref();
        if id.is_empty() || id.contains(['.', '/', '\\']) {
            continue;
        }
        let dir = root.join(id);
        std::fs::create_dir_all(&dir)?;
        let info = dir.join("_info.txt");
        if !info.is_file() {
            let text = match catalog.get(id) {
                Some(def) => format!(
                    "{}\n{}\n\nPut the {} games here: {}.\nThis file is ignored by GameUnite.\n",
                    def.name,
                    def.full_name,
                    def.name,
                    def.extensions.join(" ")
                ),
                None => format!(
                    "{id}\n\nPut the {id} games here.\nThis file is ignored by GameUnite.\n"
                ),
            };
            std::fs::write(info, text)?;
        }
    }
    Ok(root)
}

/// The consoles GameUnite can install an emulator for by itself: the default list for a new
/// collection.
pub fn default_systems(catalog: &gu_install::Catalog) -> Vec<String> {
    let mut out: Vec<String> = catalog
        .emulators
        .iter()
        .filter(|e| e.policy == gu_install::Policy::Direct)
        .flat_map(|e| e.systems.iter().cloned())
        .collect();
    out.sort();
    out.dedup();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_one_folder_per_chosen_system_and_a_readme() {
        let tmp = tempfile::tempdir().unwrap();
        let root = create(tmp.path(), &["snes", "ps2"], gu_systems::catalog()).unwrap();
        assert_eq!(root, tmp.path().join("Games").join("roms"));
        assert!(root.join("snes").is_dir() && root.join("ps2").is_dir());
        let readme = std::fs::read_to_string(root.join("snes").join("_info.txt")).unwrap();
        assert!(readme.contains(".sfc"));
        create(tmp.path(), &["snes"], gu_systems::catalog()).unwrap();
    }

    #[test]
    fn the_default_list_only_has_direct_installs() {
        let systems = default_systems(&gu_install::Catalog::embedded());
        assert!(systems.contains(&"snes".to_string()));
        assert!(systems.contains(&"ps2".to_string()));
    }
}
