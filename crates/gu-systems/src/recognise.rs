//! Which system a folder or a file belongs to (spec 5.2, steps 1 to 3).

use crate::{fold, Catalog};
use gu_core::{Loc, Storage};
use std::collections::HashMap;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Confidence {
    /// Folder alias, unique extension or header: used without asking.
    Sure,
    /// Shown in "Not recognised" with this guess preselected.
    Guess,
}

/// Extensions only one console uses, but that mean something else on most computers: scripts,
/// code, translations, disk images, saves. Alone they prove nothing; the folder's name, the
/// content or the player's choice still does.
const EVERYDAY: &[&str] = &[
    ".", ".0", ".cdr", ".cmt", ".cv", ".do", ".dump", ".hdd", ".hex", ".ids", ".int", ".jar",
    ".lua", ".lyx", ".min", ".o", ".p", ".pak", ".po", ".prc", ".prx", ".sh", ".sv", ".vb", ".vc",
    ".vec", ".wasm", ".z",
];

pub struct Recogniser<'c> {
    catalog: &'c Catalog,
    /// Extension → the only system that uses it, [`EVERYDAY`] ones left out.
    unique: HashMap<String, &'c str>,
}

impl<'c> Recogniser<'c> {
    pub fn new(catalog: &'c Catalog) -> Self {
        let mut count: HashMap<&str, Vec<&str>> = HashMap::new();
        for s in &catalog.systems {
            for e in &s.extensions {
                count.entry(e.as_str()).or_default().push(s.id.as_str());
            }
        }
        let unique = count
            .into_iter()
            .filter(|(e, ids)| ids.len() == 1 && !EVERYDAY.contains(e))
            .map(|(e, ids)| (e.to_string(), ids[0]))
            .collect();
        Self { catalog, unique }
    }

    pub fn folder(&self, name: &str) -> Option<&'c str> {
        self.catalog.by_alias(name).map(|s| s.id.as_str())
    }

    pub fn extension(&self, file_name: &str) -> Option<&'c str> {
        let lower = file_name.to_lowercase();
        let ext = &lower[lower.rfind('.')?..];
        self.unique.get(ext).copied()
    }

    /// Extension, then content. `None` when nothing is sure enough.
    pub fn file(&self, path: &Path) -> Option<(&'c str, Confidence)> {
        let name = path.file_name()?.to_string_lossy();
        if let Some(id) = self.extension(&name) {
            return Some((id, Confidence::Sure));
        }
        let id = crate::sniff::sniff(path)?;
        let id = self.catalog.get(id).map(|s| s.id.as_str())?;
        Some((id, Confidence::Sure))
    }

    /// Same, reading through a `Storage`: local folders and SAF trees (spec §7.3).
    pub fn file_in(&self, storage: &dyn Storage, loc: &Loc) -> Option<(&'c str, Confidence)> {
        let name = loc.file_name()?;
        if let Some(id) = self.extension(&name) {
            return Some((id, Confidence::Sure));
        }
        let id = crate::sniff::sniff_loc(storage, loc)?;
        let id = self.catalog.get(id).map(|s| s.id.as_str())?;
        Some((id, Confidence::Sure))
    }
}

/// Folder key used in `library.folderSystems` (case and accent insensitive).
pub fn folder_key(name: &str) -> String {
    fold(name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Catalog;

    fn cat() -> &'static Catalog {
        crate::catalog()
    }

    #[test]
    fn folder_names() {
        let r = Recogniser::new(cat());
        assert_eq!(r.folder("snes"), Some("snes"));
        assert_eq!(r.folder("Super Nintendo"), Some("snes"));
        assert_eq!(
            r.folder("Nintendo - Super Nintendo Entertainment System"),
            Some("snes")
        );
        assert_eq!(r.folder("Mes jeux"), None);
    }

    #[test]
    fn unique_extensions_only() {
        let r = Recogniser::new(cat());
        assert_eq!(r.extension("Mario Kart DS.nds"), Some("nds"));
        assert_eq!(r.extension("Zelda.3ds"), Some("n3ds"));
        assert_eq!(
            r.extension("Game.iso"),
            None,
            ".iso is used by many systems"
        );
        assert_eq!(r.extension("Game.zip"), None);
        for everyday in ["backup.sh", "SKATER.P", "fr.po", "main.lua", "app.jar"] {
            assert_eq!(r.extension(everyday), None, "{everyday}");
        }
    }

    #[test]
    fn debris_is_never_a_game() {
        for f in [
            "readme.txt",
            "Game.nfo",
            "x.sfv",
            "cover.jpg",
            "setup.exe",
            "a.msi",
            "Thumbs.db",
        ] {
            assert!(crate::debris::is_debris(f), "{f}");
        }
        assert!(!crate::debris::is_debris("Game.chd"));
    }
}
