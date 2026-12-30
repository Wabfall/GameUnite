//! The same games are found through a SAF tree and through a local folder (spec §7.3).

use gu_app::roots::{resolve, LibraryRoot};
use gu_core::storage::{Entry, Loc, Storage};
use gu_esde::scan::scan_system;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

struct Doc {
    name: String,
    parent: String,
    is_dir: bool,
    content: Vec<u8>,
}

/// An in-memory document provider: no local path is exposed.
struct FakeSaf {
    tree: String,
    docs: HashMap<String, Doc>,
}

impl FakeSaf {
    fn new() -> Self {
        let root = "content://fake/tree/root/document/root";
        let mut docs = HashMap::new();
        docs.insert(
            root.into(),
            Doc {
                name: "ROMs".into(),
                parent: String::new(),
                is_dir: true,
                content: Vec::new(),
            },
        );
        for (parent, name, is_dir, content) in [
            (root, "snes", true, &b""[..]),
            (root, "psp", true, &b""[..]),
            (root, "readme.txt", false, &b"not a game"[..]),
            (
                "content://fake/tree/root/document/root/snes",
                "Mario.sfc",
                false,
                &b"0123456789"[..],
            ),
            (
                "content://fake/tree/root/document/root/snes",
                "Zelda.sfc",
                false,
                &b"abcdefghij"[..],
            ),
            (
                "content://fake/tree/root/document/root/psp",
                "Game.iso",
                false,
                &b"ISO"[..],
            ),
        ] {
            let id = format!("{parent}/{name}");
            docs.insert(
                id,
                Doc {
                    name: name.into(),
                    parent: parent.into(),
                    is_dir,
                    content: content.to_vec(),
                },
            );
        }
        Self {
            tree: "content://fake/tree/root".into(),
            docs,
        }
    }

    fn root(&self) -> Loc {
        Loc::tree_root(&self.tree)
    }
}

impl Storage for FakeSaf {
    fn list(&self, dir: &Loc) -> Vec<Entry> {
        let Some(parent) = dir.document() else {
            return Vec::new();
        };
        let mut out: Vec<Entry> = self
            .docs
            .iter()
            .filter(|(_, d)| d.parent == parent)
            .map(|(id, d)| Entry {
                name: d.name.clone(),
                is_dir: d.is_dir,
                size: d.content.len() as u64,
                modified: None,
                loc: Loc::saf(&self.tree, id.clone()),
            })
            .collect();
        out.sort_by(|a, b| a.name.cmp(&b.name));
        out
    }

    fn read_head(&self, file: &Loc, n: usize) -> Option<Vec<u8>> {
        let uri = file.document()?;
        let doc = self
            .docs
            .get(uri)
            .or_else(|| self.docs.get(&uri.replace("%2F", "/")))?;
        Some(doc.content.iter().copied().take(n).collect())
    }

    fn display_path(&self, loc: &Loc) -> String {
        format!("Saf:{}", loc.document().unwrap_or(""))
    }

    fn file_path(&self, _loc: &Loc) -> Option<PathBuf> {
        None
    }
}

#[test]
fn a_saf_tree_and_the_same_folder_give_the_same_games() {
    let fake = FakeSaf::new();
    let root = LibraryRoot {
        id: "main".into(),
        path: PathBuf::from("Saf:/ROMs"),
        tree: Some(fake.tree.clone()),
        system: None,
        watch: false,
    };
    let saf = resolve(&fake, &[root], gu_systems::catalog(), &Default::default());
    assert_eq!(saf.unknown_folders, Vec::<PathBuf>::new());
    assert_eq!(saf.unrecognised, Vec::<PathBuf>::new());
    let saf_systems: Vec<(String, Vec<String>)> = saf
        .dirs
        .iter()
        .map(|d| {
            let roms = scan_system(
                &fake,
                &d.dir,
                &extensions(d.system.as_str()),
                &HashSet::new(),
                &HashSet::new(),
            )
            .into_iter()
            .map(|r| r.rel_path)
            .collect();
            (d.system.clone(), roms)
        })
        .collect();

    let tmp = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(tmp.path().join("snes")).unwrap();
    std::fs::create_dir_all(tmp.path().join("psp")).unwrap();
    std::fs::write(tmp.path().join("snes/Mario.sfc"), b"0123456789").unwrap();
    std::fs::write(tmp.path().join("snes/Zelda.sfc"), b"abcdefghij").unwrap();
    std::fs::write(tmp.path().join("psp/Game.iso"), b"ISO").unwrap();
    std::fs::write(tmp.path().join("readme.txt"), b"not a game").unwrap();
    let fs_root = LibraryRoot {
        id: "main".into(),
        path: tmp.path().to_path_buf(),
        tree: None,
        system: None,
        watch: true,
    };
    let fs = resolve(
        &gu_core::FsStorage,
        &[fs_root],
        gu_systems::catalog(),
        &Default::default(),
    );
    let fs_systems: Vec<(String, Vec<String>)> = fs
        .dirs
        .iter()
        .map(|d| {
            let roms = scan_system(
                &gu_core::FsStorage,
                &d.dir,
                &extensions(d.system.as_str()),
                &HashSet::new(),
                &HashSet::new(),
            )
            .into_iter()
            .map(|r| r.rel_path)
            .collect();
            (d.system.clone(), roms)
        })
        .collect();

    assert_eq!(saf_systems, fs_systems);
    assert!(saf_systems
        .iter()
        .any(|(s, roms)| s == "snes" && roms.len() == 2));
    assert!(saf_systems
        .iter()
        .any(|(s, roms)| s == "psp" && roms == &["Game.iso"]));
}

#[test]
fn heads_are_read_and_a_non_local_provider_has_no_path() {
    let fake = FakeSaf::new();
    let rom = fake
        .list(&fake.root())
        .into_iter()
        .find(|e| e.name == "snes")
        .unwrap()
        .loc
        .join("Mario.sfc");
    assert_eq!(fake.read_head(&rom, 4).as_deref(), Some(b"0123".as_slice()));
    assert_eq!(fake.file_path(&rom), None);
    assert!(fake.display_path(&rom).starts_with("Saf:"));
}

fn extensions(system: &str) -> Vec<String> {
    let catalog = gu_systems::catalog();
    catalog
        .systems
        .iter()
        .find(|s| s.id == system)
        .map(|s| s.extensions.clone())
        .unwrap_or_default()
}

/// The import reads the library roots through the storage it is given: on Android the SAF
/// bridge. It used to build its own local-file storage, which sees nothing in a `content://`
/// tree: a folder picked on the phone gave no game at all.
#[test]
fn the_import_reads_a_saf_root_through_the_given_storage() {
    use gu_app::settings::{LibrarySettings, PcGamesSettings, Settings};
    use std::sync::Arc;

    let home = tempfile::tempdir().unwrap();
    let paths = gu_core::AppPaths::in_dir(&home.path().join("gameunite"));
    paths.ensure_dirs().unwrap();
    let saf = FakeSaf::new();
    let settings = Settings {
        library: LibrarySettings {
            roots: vec![LibraryRoot {
                id: "phone".into(),
                path: "/storage/emulated/0/ROMs".into(),
                tree: Some(saf.tree.clone()),
                system: None,
                watch: false,
            }],
            ..LibrarySettings::default()
        },
        pc_games: PcGamesSettings {
            steam: false,
            epic: false,
            ubisoft: false,
            gog: false,
            ea: false,
            battlenet: false,
            xbox: false,
            riot: false,
            ankama: false,
            minecraft: false,
            amazon: false,
            itch: false,
            rockstar: false,
            hoyoverse: false,
            wargaming: false,
            roblox: false,
            lutris: false,
            launchers: false,
            local: false,
            show_owned: false,
            ..PcGamesSettings::default()
        },
        ..Settings::default()
    };

    let src = gu_app::pipeline::load_sources_with(
        &settings,
        home.path(),
        &paths.systems_dir(),
        Arc::new(saf),
    );
    let (report, _) =
        gu_app::pipeline::run_import_with_steam(&paths, &settings, &src, None, &[]).unwrap();

    assert!(report.added >= 2, "games added: {}", report.added);
    let lib = gu_library::Library::open(&paths.db_path()).unwrap();
    let snes = lib
        .count_games(&gu_library::GameQuery {
            system: Some("snes".into()),
            limit: 100,
            ..Default::default()
        })
        .unwrap();
    assert_eq!(snes, 2, "Mario and Zelda");
}
