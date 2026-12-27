#![allow(clippy::unwrap_used)] // The helpers of the tests, as the tests.

use gu_app::frontends::merge;
use gu_app::roots::SystemDir;
use gu_core::MediaKind;
use gu_core::SystemInfo;
use gu_frontends::{ExtCollection, ExtGame, Snapshot};
use gu_library::{
    GameQuery, ImportBatch, ImportCollection, ImportGame, ImportSystem, Library, SeedUser,
};
use std::path::{Path, PathBuf};

fn path(s: &str) -> PathBuf {
    PathBuf::from(s)
}

fn shown(s: &str) -> String {
    if cfg!(windows) {
        s.replace('/', "\\")
    } else {
        s.to_string()
    }
}

fn dirs() -> Vec<SystemDir> {
    vec![SystemDir {
        root_id: "main".into(),
        root: gu_core::Loc::Path(path("C:/r")),
        system: "snes".into(),
        dir: gu_core::Loc::Path(path("C:/r/snes")),
        only: None,
    }]
}

fn system(games: Vec<ImportGame>) -> ImportSystem {
    ImportSystem {
        info: SystemInfo {
            id: "snes".into(),
            name: "SNES".into(),
            full_name: "Super Nintendo".into(),
            manufacturer: None,
            year: None,
            rom_dir: path("C:/r/snes"),
            extensions: vec![".sfc".into()],
            platform_ids: vec!["snes".into()],
            sort_order: 0,
            hidden: false,
        },
        alt_emulator: None,
        games,
    }
}

fn a_game() -> ImportGame {
    let mut a = ImportGame::new("a.sfc", "Alpha", "esde");
    a.seed_user = Some(SeedUser {
        playtime_s: 100,
        ..SeedUser::default()
    });
    a
}

fn setup() -> Library {
    let mut lib = Library::open_in_memory().unwrap();
    lib.apply_import(
        &ImportBatch {
            systems: vec![system(vec![
                a_game(),
                ImportGame::new("c.sfc", "Charlie", "esde"),
            ])],
            collections: vec![ImportCollection {
                name: "RPG".into(),
                games: vec![("snes".into(), "c.sfc".into())],
            }],
        },
        1,
    )
    .unwrap();
    lib
}

fn a_id(lib: &Library) -> i64 {
    lib.game_id("snes", "a.sfc").unwrap().unwrap()
}

fn members(lib: &Library, name: &str) -> Vec<String> {
    let id = lib
        .collections(false)
        .unwrap()
        .into_iter()
        .find(|c| c.name == name)
        .unwrap()
        .id;
    let mut keys: Vec<String> = lib
        .list_games(&GameQuery {
            collection: Some(id),
            ..GameQuery::default()
        })
        .unwrap()
        .into_iter()
        .map(|g| g.key)
        .collect();
    keys.sort();
    keys
}

fn touchdown(dir: &Path, name: &str, bytes: &[u8]) -> PathBuf {
    let p = dir.join(name);
    std::fs::write(&p, bytes).unwrap();
    p
}

#[test]
fn a_snapshot_game_is_merged_into_its_library_game() {
    let mut lib = setup();
    let media = tempfile::tempdir().unwrap();
    let snap = Snapshot {
        games: vec![ExtGame {
            file: path("C:/r/snes/a.sfc"),
            description: Some("D".into()),
            name: Some("Other name".into()),
            favorite: true,
            playtime_s: 500,
            play_count: 3,
            last_played: Some(10),
            ..ExtGame::default()
        }],
        ..Snapshot::default()
    };

    let report = merge(&mut lib, &dirs(), &snap, media.path(), false).unwrap();
    assert_eq!(report.matched, 1);
    assert_eq!(report.updated_fields, 1, "only the description was empty");
    assert_eq!(report.descriptions, 1);
    assert_eq!(report.favorites, 1);
    assert_eq!(report.not_found, 0);

    let id = a_id(&lib);
    let f = lib.game_fields(id).unwrap().unwrap();
    assert_eq!(f.description.as_deref(), Some("D"), "empty field filled");
    assert_eq!(f.name, "Alpha", "the set name is kept");
    assert!(f.locked.is_empty(), "an import does not lock a field");
    let d = lib.game(id).unwrap().unwrap();
    assert!(d.summary.favorite);
    assert_eq!(d.summary.playtime_s, 500, "max of 100 and 500");
    assert_eq!(d.summary.play_count, 3);
    assert_eq!(d.summary.last_played, Some(10));
}

#[test]
fn locked_fields_and_existing_media_are_kept() {
    let mut lib = setup();
    let tmp = tempfile::tempdir().unwrap();
    let media = tempfile::tempdir().unwrap();
    let id = a_id(&lib);
    lib.edit_game(
        id,
        gu_library::EditField::Description,
        gu_library::EditValue::Text(Some("Mine".into())),
    )
    .unwrap();
    let cover = touchdown(tmp.path(), "cover.png", b"cover");
    let shot = touchdown(tmp.path(), "shot.png", b"shot");
    lib.set_media(id, MediaKind::Cover, &cover).unwrap();

    let snap = Snapshot {
        games: vec![ExtGame {
            file: path("C:/r/snes/a.sfc"),
            description: Some("From the frontend".into()),
            media: vec![
                (MediaKind::Cover, cover.clone()),
                (MediaKind::Screenshot, shot),
            ],
            ..ExtGame::default()
        }],
        ..Snapshot::default()
    };
    let report = merge(&mut lib, &dirs(), &snap, media.path(), false).unwrap();

    let f = lib.game_fields(id).unwrap().unwrap();
    assert_eq!(f.description.as_deref(), Some("Mine"), "locked: unchanged");
    assert_eq!(f.locked, vec![gu_library::EditField::Description]);
    assert_eq!(report.covers, 0, "a cover already exists");
    assert_eq!(report.media_copied, 1, "the missing screenshot");
    assert_eq!(
        lib.media_path(id, MediaKind::Cover).unwrap().unwrap(),
        cover,
        "existing cover kept"
    );
    let target = media.path().join("snes/screenshots/a.png");
    assert!(target.is_file(), "{}", target.display());
    assert_eq!(
        lib.media_path(id, MediaKind::Screenshot).unwrap().unwrap(),
        target
    );
}

#[test]
fn games_outside_the_roots_are_reported_with_their_folder() {
    let mut lib = setup();
    let media = tempfile::tempdir().unwrap();
    let snap = Snapshot {
        games: vec![ExtGame {
            file: path("E:/other/snes/b.sfc"),
            ..ExtGame::default()
        }],
        ..Snapshot::default()
    };
    let report = merge(&mut lib, &dirs(), &snap, media.path(), false).unwrap();
    assert_eq!(report.matched, 0);
    assert_eq!(report.not_found, 1);
    assert_eq!(report.suggested_roots, vec![shown("E:/other")]);
}

#[test]
fn collections_are_created_or_extended() {
    let mut lib = setup();
    let media = tempfile::tempdir().unwrap();
    let snap = Snapshot {
        collections: vec![
            ExtCollection {
                name: "RPG".into(),
                files: vec![path("C:/r/snes/a.sfc")],
            },
            ExtCollection {
                name: "Empty".into(),
                files: vec![path("E:/nowhere/snes/x.sfc")],
            },
        ],
        ..Snapshot::default()
    };
    let report = merge(&mut lib, &dirs(), &snap, media.path(), false).unwrap();
    assert_eq!(report.collections, 1, "one collection touched");
    assert_eq!(members(&lib, "RPG"), vec!["a.sfc", "c.sfc"]);
    assert_eq!(
        lib.collections(false)
            .unwrap()
            .into_iter()
            .filter(|c| c.name.eq_ignore_ascii_case("RPG"))
            .count(),
        1,
        "no duplicate collection"
    );
    assert!(
        report.warnings.iter().any(|w| w.contains("Empty")),
        "an empty collection is reported: {:?}",
        report.warnings
    );
    assert!(lib
        .collections(false)
        .unwrap()
        .into_iter()
        .all(|c| c.name != "Empty"));
}

#[test]
fn a_dry_run_changes_nothing() {
    let mut lib = setup();
    let tmp = tempfile::tempdir().unwrap();
    let media = tempfile::tempdir().unwrap();
    let cover = touchdown(tmp.path(), "cover.png", b"cover");
    let id = a_id(&lib);
    let snap = Snapshot {
        games: vec![ExtGame {
            file: path("C:/r/snes/a.sfc"),
            description: Some("D".into()),
            favorite: true,
            play_count: 2,
            playtime_s: 500,
            last_played: Some(10),
            media: vec![(MediaKind::Cover, cover)],
            ..ExtGame::default()
        }],
        collections: vec![ExtCollection {
            name: "RPG".into(),
            files: vec![path("C:/r/snes/a.sfc")],
        }],
        ..Snapshot::default()
    };

    let dry = merge(&mut lib, &dirs(), &snap, media.path(), true).unwrap();
    assert_eq!(
        (
            dry.matched,
            dry.descriptions,
            dry.favorites,
            dry.covers,
            dry.media_copied,
            dry.collections
        ),
        (1, 1, 1, 1, 1, 1)
    );
    let f = lib.game_fields(id).unwrap().unwrap();
    assert_eq!(f.description, None, "nothing written");
    let d = lib.game(id).unwrap().unwrap();
    assert!(!d.summary.favorite);
    assert_eq!(d.summary.playtime_s, 100);
    assert!(d.summary.media.is_empty());
    assert_eq!(members(&lib, "RPG"), vec!["c.sfc"]);
    assert!(!media.path().join("snes/covers/a.png").exists(), "no copy");

    let real = merge(&mut lib, &dirs(), &snap, media.path(), false).unwrap();
    assert_eq!(dry, real, "the preview shows the same counts");
    assert!(media.path().join("snes/covers/a.png").is_file());
}
