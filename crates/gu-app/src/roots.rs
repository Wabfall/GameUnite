//! Library roots: the folders that contain games (spec 5.1, 7.3).

use crate::settings::{LibrarySettings, Settings};
use gu_core::{FsStorage, Loc, Storage};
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
    /// Android: the `content://…/tree/…` URI the user picked (spec §7.3); `path` is then the
    /// readable form of that tree.
    #[serde(default)]
    pub tree: Option<String>,
    /// `None`: a multi-system root, one system per sub-folder.
    pub system: Option<String>,
    pub watch: bool,
}

impl LibraryRoot {
    /// Where the scanner reads this root.
    pub fn loc(&self) -> Loc {
        match &self.tree {
            Some(tree) => Loc::tree_root(tree),
            None => Loc::Path(self.path.clone()),
        }
    }
}

/// The exact local path on desktop, the readable SAF path on Android.
fn shown_path(storage: &dyn Storage, loc: &Loc) -> PathBuf {
    match loc.as_path() {
        Some(path) => path.to_path_buf(),
        None => PathBuf::from(storage.display_path(loc)),
    }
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
        tree: None,
        system: None,
        watch: true,
    });
    true
}

fn next_id(lib: &LibrarySettings) -> String {
    let mut n = 1;
    loop {
        let id = format!("r{n}");
        if !lib.roots.iter().any(|r| r.id == id) {
            return id;
        }
        n += 1;
    }
}

/// Adds a root and returns its id (`r1`, `r2`…), the first free one.
pub fn add_root(lib: &mut LibrarySettings, path: PathBuf, system: Option<String>) -> String {
    // A folder already there is kept once; the new console choice wins.
    if let Some(root) = lib
        .roots
        .iter_mut()
        .find(|r| r.tree.is_none() && r.path == path)
    {
        root.system = system;
        return root.id.clone();
    }
    let id = next_id(lib);
    lib.roots.push(LibraryRoot {
        id: id.clone(),
        path,
        tree: None,
        system,
        watch: true,
    });
    id
}

/// Keeps one root per folder (same tree, or same local path), the first one; true when some
/// were removed. Older setups added the picked folder again at each run.
pub fn dedupe(lib: &mut LibrarySettings) -> bool {
    let before = lib.roots.len();
    let mut seen: Vec<(Option<String>, PathBuf)> = Vec::new();
    lib.roots.retain(|r| {
        let key = match &r.tree {
            Some(tree) => (Some(tree.clone()), PathBuf::new()),
            None => (None, r.path.clone()),
        };
        if seen.contains(&key) {
            return false;
        }
        seen.push(key);
        true
    });
    lib.roots.len() != before
}

/// Adds a folder chosen with the Android Storage Access Framework: the tree URI is kept so the
/// scanner can walk it after a restart (spec §7.3).
pub fn add_saf_root(
    lib: &mut LibrarySettings,
    path: PathBuf,
    tree: String,
    system: Option<String>,
) -> String {
    // The same tree picked again (each run of the setup) is kept once; the new choice wins.
    if let Some(root) = lib
        .roots
        .iter_mut()
        .find(|r| r.tree.as_deref() == Some(tree.as_str()))
    {
        root.system = system;
        root.path = path;
        return root.id.clone();
    }
    let id = next_id(lib);
    lib.roots.push(LibraryRoot {
        id: id.clone(),
        path,
        tree: Some(tree),
        system,
        // The file-event watcher cannot watch a content:// tree; imports stay manual.
        watch: false,
    });
    id
}

/// The configured roots, or the one from `Sources` when the user never opened the screen.
pub fn effective_roots(settings: &Settings, sources_rom_root: &Path) -> Vec<LibraryRoot> {
    if settings.library.roots.is_empty() {
        vec![LibraryRoot {
            id: MAIN.into(),
            path: sources_rom_root.to_path_buf(),
            tree: None,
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
    pub root: Loc,
    pub system: String,
    pub dir: Loc,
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

/// Turns roots into system folders, unknown folders and loose files, reading through `storage`.
pub fn resolve(
    storage: &dyn Storage,
    roots: &[LibraryRoot],
    catalog: &gu_systems::Catalog,
    fixes: &std::collections::BTreeMap<String, String>,
) -> Resolved {
    use gu_systems::recognise::{folder_key, Recogniser};
    use std::collections::BTreeMap;

    let recogniser = Recogniser::new(catalog);
    let mut out = Resolved::default();
    for root in roots {
        let root_loc = root.loc();
        if let Some(system) = &root.system {
            out.dirs.push(SystemDir {
                root_id: root.id.clone(),
                root: root_loc.clone(),
                system: system.clone(),
                dir: root_loc,
                only: None,
            });
            continue;
        }
        let mut entries = storage.list(&root_loc);
        entries.sort_by(|a, b| a.name.cmp(&b.name));
        let mut loose: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for entry in entries {
            let name = entry.name.clone();
            if name.starts_with('.') {
                continue;
            }
            if entry.is_dir {
                let system = fixes
                    .get(&folder_key(&name))
                    .cloned()
                    .or_else(|| recogniser.folder(&name).map(str::to_string))
                    .or_else(|| agreed_system(&recogniser, storage, &entry.loc));
                match system {
                    Some(system) => out.dirs.push(SystemDir {
                        root_id: root.id.clone(),
                        root: root_loc.clone(),
                        system,
                        dir: entry.loc,
                        only: None,
                    }),
                    // Mixed content (downloads in bulk): each game goes to its own system;
                    // a folder where nothing is recognised is reported as unknown.
                    None => {
                        let (mixed, unknown) =
                            mixed_folder(&recogniser, storage, fixes, &entry.loc);
                        if mixed.is_empty() {
                            out.unknown_folders.push(shown_path(storage, &entry.loc));
                        } else {
                            out.unrecognised
                                .extend(unknown.iter().map(|loc| shown_path(storage, loc)));
                        }
                        for (system, files) in mixed {
                            out.dirs.push(SystemDir {
                                root_id: root.id.clone(),
                                root: root_loc.clone(),
                                system,
                                dir: entry.loc.clone(),
                                only: Some(files),
                            });
                        }
                    }
                }
            } else if gu_systems::debris::is_debris(&name) {
                continue;
            } else if let Some(system) = file_system(&recogniser, storage, fixes, &entry.loc) {
                loose.entry(system.clone()).or_default().push(name.clone());
                out.loose.push((shown_path(storage, &entry.loc), system));
            } else {
                out.unrecognised.push(shown_path(storage, &entry.loc));
            }
        }
        for (system, files) in loose {
            out.dirs.push(SystemDir {
                root_id: root.id.clone(),
                root: root_loc.clone(),
                system,
                dir: root_loc.clone(),
                only: Some(files),
            });
        }
    }
    out
}

/// Kept for desktop callers that read local folders only.
pub fn resolve_fs(
    roots: &[LibraryRoot],
    catalog: &gu_systems::Catalog,
    fixes: &std::collections::BTreeMap<String, String>,
) -> Resolved {
    resolve(&FsStorage, roots, catalog, fixes)
}

/// The console of one file: the player's own choice for it, else what the file says.
fn file_system(
    recogniser: &gu_systems::recognise::Recogniser<'_>,
    storage: &dyn Storage,
    fixes: &std::collections::BTreeMap<String, String>,
    loc: &Loc,
) -> Option<String> {
    let name = loc.file_name()?;
    fixes
        .get(&gu_systems::recognise::folder_key(&name))
        .cloned()
        .or_else(|| {
            recogniser
                .file_in(storage, loc)
                .map(|(system, _)| system.to_string())
        })
}

/// Files that are games for sure, whatever the console: reported when it cannot be told.
const DISC_IMAGES: [&str; 6] = ["chd", "iso", "cso", "pbp", "cdi", "cue"];

/// Games of a folder whose files belong to several systems, per system (relative paths with
/// `/`, as the ROM scan writes them), and the disc images nobody recognises. Other unknown
/// files are left out: they are not games, or not ones GameUnite can place.
fn mixed_folder(
    recogniser: &gu_systems::recognise::Recogniser<'_>,
    storage: &dyn Storage,
    fixes: &std::collections::BTreeMap<String, String>,
    folder: &Loc,
) -> (std::collections::BTreeMap<String, Vec<String>>, Vec<Loc>) {
    let ext = |rel: &str| rel.rsplit('.').next().unwrap_or("").to_lowercase();
    let mut files = Vec::new();
    walk_files(storage, folder, "", 0, &mut files);
    files.retain(|(rel, _)| !gu_systems::debris::is_debris(rel.rsplit('/').next().unwrap_or(rel)));
    // A sheet (`.cue`, `.gdi`) or a playlist is the game; the tracks and discs it lists are not.
    // Its console is theirs.
    let mut parts: std::collections::HashMap<String, usize> = Default::default();
    for (i, (rel, loc)) in files.iter().enumerate() {
        let lower = rel.to_lowercase();
        let sheet = ext(rel);
        if !matches!(sheet.as_str(), "cue" | "gdi" | "m3u") {
            continue;
        }
        let head = storage.read_head(loc, 64 * 1024).unwrap_or_default();
        let text = String::from_utf8_lossy(&head);
        let named = if sheet == "m3u" {
            gu_esde::m3u::m3u_discs(&text, rel)
        } else {
            gu_esde::extras::sheet_files(&text, &lower, sheet == "gdi")
        };
        for part in named {
            parts.insert(part.to_lowercase(), i);
        }
    }
    let mut systems: Vec<Option<String>> = files
        .iter()
        .map(|(_, loc)| file_system(recogniser, storage, fixes, loc))
        .collect();
    // Twice: a playlist lists sheets, which list tracks.
    for _ in 0..2 {
        for (i, (rel, _)) in files.iter().enumerate() {
            if let Some(&sheet) = parts.get(&rel.to_lowercase()) {
                if systems[sheet].is_none() {
                    systems[sheet] = systems[i].clone();
                }
            }
        }
    }
    let mut by_system: std::collections::BTreeMap<String, Vec<String>> = Default::default();
    let mut unknown = Vec::new();
    for ((rel, loc), system) in files.into_iter().zip(systems) {
        if parts.contains_key(&rel.to_lowercase()) {
            continue;
        }
        match system {
            Some(system) => by_system.entry(system).or_default().push(rel),
            None if DISC_IMAGES.contains(&ext(&rel).as_str()) => unknown.push(loc),
            None => {}
        }
    }
    (by_system, unknown)
}

/// Every file under `dir` (hidden ones skipped), at most `MIXED_MAX_FILES` and
/// `MIXED_MAX_DEPTH` folders deep: a folder in bulk, not a whole disk.
fn walk_files(
    storage: &dyn Storage,
    dir: &Loc,
    prefix: &str,
    depth: usize,
    out: &mut Vec<(String, Loc)>,
) {
    const MIXED_MAX_FILES: usize = 5000;
    const MIXED_MAX_DEPTH: usize = 4;
    let mut entries = storage.list(dir);
    entries.sort_by(|a, b| a.name.cmp(&b.name));
    for entry in entries {
        if out.len() >= MIXED_MAX_FILES {
            return;
        }
        if entry.name.starts_with('.') {
            continue;
        }
        let rel = if prefix.is_empty() {
            entry.name.clone()
        } else {
            format!("{prefix}/{}", entry.name)
        };
        if entry.is_dir {
            if depth < MIXED_MAX_DEPTH {
                walk_files(storage, &entry.loc, &rel, depth + 1, out);
            }
        } else {
            out.push((rel, entry.loc));
        }
    }
}

/// A folder whose sampled files all belong to one system.
fn agreed_system<'c>(
    recogniser: &gu_systems::recognise::Recogniser<'c>,
    storage: &dyn Storage,
    folder: &Loc,
) -> Option<String> {
    let mut files = Vec::new();
    collect_files(storage, folder, &mut files);
    let mut found: Option<&str> = None;
    for file in files {
        let name = file.file_name();
        if name.as_deref().is_some_and(gu_systems::debris::is_debris) {
            continue;
        }
        let Some((system, _)) = recogniser.file_in(storage, &file) else {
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

fn collect_files(storage: &dyn Storage, dir: &Loc, out: &mut Vec<Loc>) {
    if out.len() >= 20 {
        return;
    }
    let mut entries = storage.list(dir);
    entries.sort_by(|a, b| a.name.cmp(&b.name));
    for entry in entries {
        if out.len() >= 20 {
            return;
        }
        if entry.name.starts_with('.') {
            continue;
        }
        if entry.is_dir {
            collect_files(storage, &entry.loc, out);
        } else {
            out.push(entry.loc);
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

    fn resolve(
        roots: &[LibraryRoot],
        catalog: &gu_systems::Catalog,
        fixes: &std::collections::BTreeMap<String, String>,
    ) -> Resolved {
        super::resolve(&FsStorage, roots, catalog, fixes)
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
            tree: None,
            system: None,
            watch: true,
        };
        let r = resolve(&[root], gu_systems::catalog(), &Default::default());
        let dirs: Vec<_> = r
            .dirs
            .iter()
            .map(|d| (d.system.as_str(), d.dir.file_name().unwrap()))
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
            tree: None,
            system: None,
            watch: true,
        };
        let r = resolve(&[root], gu_systems::catalog(), &Default::default());
        assert_eq!(r.dirs.len(), 1);
        assert_eq!(r.dirs[0].system, "nds");
        assert_eq!(r.dirs[0].dir, tmp.path().join("Mes jeux"));
    }

    #[test]
    fn a_mixed_folder_has_each_of_its_files_recognised() {
        let tmp = tempfile::tempdir().unwrap();
        touch(&tmp.path().join("Divers/a.gba"));
        touch(&tmp.path().join("Divers/DS/b.nds"));
        touch(&tmp.path().join("Divers/c.xyz"));
        let root = LibraryRoot {
            id: MAIN.into(),
            path: tmp.path().into(),
            tree: None,
            system: None,
            watch: true,
        };
        let r = resolve(&[root], gu_systems::catalog(), &Default::default());
        let mut dirs: Vec<_> = r
            .dirs
            .iter()
            .map(|d| (d.system.clone(), d.dir.clone(), d.only.clone()))
            .collect();
        dirs.sort_by(|a, b| a.0.cmp(&b.0));
        let divers = Loc::path(tmp.path().join("Divers"));
        assert_eq!(
            dirs,
            vec![
                (
                    "gba".to_string(),
                    divers.clone(),
                    Some(vec!["a.gba".to_string()])
                ),
                (
                    "nds".to_string(),
                    divers,
                    Some(vec!["DS/b.nds".to_string()])
                ),
            ]
        );
        assert!(
            r.unknown_folders.is_empty(),
            "the folder is not unrecognised: {:?}",
            r.unknown_folders
        );
    }

    #[test]
    fn a_mixed_folder_lists_sheets_not_tracks_and_reports_unknown_discs() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("Divers");
        touch(&dir.join("a.gba"));
        touch(&dir.join("Kirby.gb"));
        std::fs::write(
            dir.join("Crash.cue"),
            "FILE \"Crash.bin\" BINARY\r\n  TRACK 01 MODE2/2352\r\n",
        )
        .unwrap();
        // A PlayStation-less track: only the player can tell.
        std::fs::write(dir.join("Crash.bin"), [1u8; 4096]).unwrap();
        std::fs::write(dir.join("Mystery.chd"), [1u8; 64]).unwrap();
        let root = LibraryRoot {
            id: MAIN.into(),
            path: tmp.path().into(),
            tree: None,
            system: None,
            watch: true,
        };
        let r = resolve(
            std::slice::from_ref(&root),
            gu_systems::catalog(),
            &Default::default(),
        );
        assert_eq!(
            r.unrecognised,
            vec![dir.join("Crash.cue"), dir.join("Mystery.chd")]
        );
        // The player's choice for that file alone.
        let mut fixes = std::collections::BTreeMap::new();
        fixes.insert(
            gu_systems::recognise::folder_key("Crash.cue"),
            "psx".to_string(),
        );
        let r = resolve(&[root], gu_systems::catalog(), &fixes);
        assert_eq!(r.unrecognised, vec![dir.join("Mystery.chd")]);
        let psx = r.dirs.iter().find(|d| d.system == "psx").unwrap();
        assert_eq!(psx.only, Some(vec!["Crash.cue".to_string()]));
        assert!(r.dirs.iter().any(|d| d.system == "gb"));
    }

    #[test]
    fn single_system_root_and_folder_fix() {
        let tmp = tempfile::tempdir().unwrap();
        touch(&tmp.path().join("ps2/x.iso"));
        touch(&tmp.path().join("Mes jeux/c.md"));
        let single = LibraryRoot {
            id: "r1".into(),
            path: tmp.path().join("ps2"),
            tree: None,
            system: Some("ps2".into()),
            watch: true,
        };
        let multi = LibraryRoot {
            id: MAIN.into(),
            path: tmp.path().into(),
            tree: None,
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

    #[test]
    fn saf_root_keeps_its_tree_and_is_not_watched() {
        let mut lib = LibrarySettings::default();
        let id = add_saf_root(
            &mut lib,
            PathBuf::from("/storage/emulated/0/ROMs"),
            "content://com.android.externalstorage.documents/tree/primary%3AROMs".into(),
            None,
        );
        let root = lib.roots.iter().find(|r| r.id == id).unwrap();
        assert_eq!(
            root.tree.as_deref(),
            Some("content://com.android.externalstorage.documents/tree/primary%3AROMs")
        );
        assert!(!root.watch);
        assert_eq!(root.loc().display(), "/storage/emulated/0/ROMs");
    }

    #[test]
    fn adding_a_folder_twice_keeps_one_root() {
        // Each run of the setup added the picked folder again: 7 copies on the S24.
        let tree = "content://com.android.externalstorage.documents/tree/primary%3ARoms";
        let mut lib = LibrarySettings::default();
        let first = add_saf_root(
            &mut lib,
            PathBuf::from("/storage/emulated/0/Roms"),
            tree.into(),
            None,
        );
        let again = add_saf_root(
            &mut lib,
            PathBuf::from("/storage/emulated/0/Roms"),
            tree.into(),
            Some("nds".into()),
        );
        assert_eq!(first, again);
        assert_eq!(lib.roots.len(), 1);
        assert_eq!(
            lib.roots[0].system.as_deref(),
            Some("nds"),
            "the new choice wins"
        );

        // Settings written by an older version: the copies are dropped at start.
        lib.roots.push(lib.roots[0].clone());
        lib.roots.push(lib.roots[0].clone());
        assert!(dedupe(&mut lib));
        assert_eq!(lib.roots.len(), 1);
        assert!(!dedupe(&mut lib));

        let local = add_root(&mut lib, PathBuf::from("D:/Games/roms"), None);
        assert_eq!(
            add_root(&mut lib, PathBuf::from("D:/Games/roms"), None),
            local
        );
        assert_eq!(lib.roots.len(), 2);
    }
}
