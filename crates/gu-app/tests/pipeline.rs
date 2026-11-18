use gu_app::pipeline::{build_batch, load_sources, PC_SYSTEM};
use gu_app::resolve::resolve_game;
use gu_app::roots::LibraryRoot;
use gu_app::settings::{LibrarySettings, Settings};
use gu_core::MediaKind;
use gu_launcher::RealEnv;
use gu_library::{GameQuery, Library};
use gu_pcgames::{PcGame, Store};
use std::path::PathBuf;

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/esde-basic")
}

fn settings() -> Settings {
    Settings {
        esde_data_dir: Some(fixture().join("data")),
        esde_install_dir: Some(fixture().join("app")),
        ..Settings::default()
    }
}

#[test]
fn roots_import_games_from_every_folder() {
    let home = tempfile::tempdir().unwrap();
    let roms = home.path().join("roms");
    std::fs::create_dir_all(roms.join("snes")).unwrap();
    std::fs::write(roms.join("snes/a.sfc"), "").unwrap();
    let r1 = home.path().join("r1");
    std::fs::create_dir_all(&r1).unwrap();
    std::fs::write(r1.join("b.sfc"), "").unwrap();
    let settings = Settings {
        rom_dir: Some(roms.clone()),
        library: LibrarySettings {
            roots: vec![
                LibraryRoot {
                    id: "main".into(),
                    path: roms.clone(),
                    tree: None,
                    system: None,
                    watch: true,
                },
                LibraryRoot {
                    id: "r1".into(),
                    path: r1,
                    tree: None,
                    system: Some("snes".into()),
                    watch: true,
                },
            ],
            ..LibrarySettings::default()
        },
        ..Settings::default()
    };
    let src = load_sources(&settings, home.path(), &home.path().join("systems"));
    let (batch, _) = build_batch(&src, &[], true, &home.path().join("gu-media"));
    let snes = batch.systems.iter().find(|s| s.info.id == "snes").unwrap();
    let pairs: Vec<(&str, &str)> = snes
        .games
        .iter()
        .map(|g| (g.path.as_str(), g.root_id.as_str()))
        .collect();
    assert_eq!(pairs, vec![("a.sfc", "main"), ("b.sfc", "r1")]);
}

#[test]
#[ignore = "performance check, run with --ignored"]
fn scan_3000_files_under_10_s() {
    let home = tempfile::tempdir().unwrap();
    let roms = home.path().join("roms");
    let systems = [
        "snes",
        "gba",
        "nds",
        "n3ds",
        "n64",
        "psx",
        "ps2",
        "psp",
        "gc",
        "wii",
        "saturn",
        "dreamcast",
        "megadrive",
        "atari2600",
        "virtualboy",
    ];
    for name in systems {
        std::fs::create_dir_all(roms.join(name)).unwrap();
    }
    let settings = Settings {
        rom_dir: Some(roms),
        ..Settings::default()
    };
    let src = load_sources(&settings, home.path(), &home.path().join("systems"));
    let mut made = 0;
    for d in &src.dirs {
        let Some(def) = src.systems.iter().find(|s| s.name == d.system) else {
            continue;
        };
        let Some(ext) = def.extensions.first() else {
            continue;
        };
        for i in 0..200 {
            std::fs::write(d.dir.as_path().unwrap().join(format!("Game {i}{ext}")), "").unwrap();
            made += 1;
        }
        if made >= 3000 {
            break;
        }
    }
    assert!(made >= 3000, "only {made} files in {systems:?}");
    let started = std::time::Instant::now();
    let (batch, warnings) = build_batch(&src, &[], true, &home.path().join("gu-media"));
    let elapsed = started.elapsed();
    println!("build_batch of {made} files: {elapsed:?}");
    assert!(warnings.is_empty(), "{warnings:?}");
    assert!(!batch.systems.is_empty());
    assert!(
        elapsed < std::time::Duration::from_secs(10),
        "build_batch took {elapsed:?}"
    );
}

#[test]
fn imports_the_fixture_and_resolves_commands() {
    let home = tempfile::tempdir().unwrap();
    let src = load_sources(&settings(), home.path(), &home.path().join("systems"));
    assert!(src.warnings.is_empty(), "{:?}", src.warnings);
    let ids: Vec<&str> = src.systems.iter().map(|s| s.name.as_str()).collect();
    for id in ["snes", "ps3", "n64", "wiiu"] {
        assert!(ids.contains(&id), "{id} missing from the catalog");
    }

    let pc = vec![PcGame {
        store: Store::Steam,
        id: "1145360".into(),
        name: "Hades".into(),
        install_dir: Some(PathBuf::from(r"D:\Steam\common\Hades")),
        launch_uri: "steam://rungameid/1145360".into(),
        install_uri: Some("steam://install/1145360".into()),
        installed: true,
        playtime_s: None,
        last_played: None,
        images: vec![(
            MediaKind::Cover,
            PathBuf::from(r"D:\Steam\cache\1145360\library_600x900.jpg"),
        )],
        meta: None,
    }];
    let (batch, warnings) = build_batch(&src, &pc, true, &home.path().join("gu-media"));
    assert!(warnings.is_empty(), "{warnings:?}");
    let ids: Vec<_> = batch.systems.iter().map(|s| s.info.id.as_str()).collect();
    assert_eq!(
        ids,
        vec!["ps3", "snes", "wiiu", PC_SYSTEM],
        "n64 has no game; the catalog is in ES-DE's alphabetical order"
    );

    let mut lib = Library::open_in_memory().unwrap();
    let report = lib.apply_import(&batch, 1).unwrap();
    assert_eq!(report.added, 5);

    let snes = lib
        .list_games(&GameQuery {
            system: Some("snes".into()),
            ..GameQuery::default()
        })
        .unwrap();
    let names: Vec<_> = snes.iter().map(|g| g.name.as_str()).collect();
    assert_eq!(
        names,
        vec!["ActRaiser", "Super Metroid (Europe)"],
        "txt and _hidden skipped"
    );
    assert!(snes[0].favorite);
    assert_eq!(snes[0].year, Some(1990));
    let act = lib.game(snes[0].id).unwrap().unwrap();
    assert_eq!(act.summary.media, vec![MediaKind::Cover]);
    assert_eq!(
        act.collections
            .iter()
            .map(|c| c.name.as_str())
            .collect::<Vec<_>>(),
        vec!["Canapé"]
    );

    // Command resolution: the fixture's emulators are Windows ones (`retroarch.exe`).
    if !cfg!(windows) {
        return;
    }
    let r = resolve_game(&src, &lib, "snes", "ActRaiser (France).zip", &RealEnv).unwrap();
    assert!(
        r.program.ends_with(r"Emulators\RetroArch\retroarch.exe"),
        "{:?}",
        r.program
    );
    assert!(
        r.args.contains(r#"cores\snes9x_libretro.dll" "#),
        "{}",
        r.args
    );
    assert!(
        r.args.ends_with(r#"\snes\ActRaiser (France).zip""#),
        "{}",
        r.args
    );
    assert_eq!(r.label.as_deref(), Some("Snes9x - Current"));

    let r = resolve_game(&src, &lib, "ps3", "Demon's Souls.ps3", &RealEnv).unwrap();
    assert_eq!(
        r.label.as_deref(),
        Some("RPCS3 Directory (Standalone)"),
        "system alternative emulator"
    );
    assert!(
        r.program.ends_with(r"custom-emus\rpcs3.exe"),
        "custom rule wins: {:?}",
        r.program
    );
    assert!(r.args.starts_with("--no-gui \""), "{}", r.args);

    let hades = lib.game_id(PC_SYSTEM, "steam:1145360").unwrap().unwrap();
    assert_eq!(
        lib.game(hades).unwrap().unwrap().launch_uri.as_deref(),
        Some("steam://rungameid/1145360")
    );
    let hades_detail = lib.game(hades).unwrap().unwrap();
    assert_eq!(
        hades_detail.install_dir.as_deref(),
        Some(r"D:\Steam\common\Hades")
    );
    assert_eq!(
        lib.media_path(hades, MediaKind::Cover).unwrap(),
        Some(PathBuf::from(r"D:\Steam\cache\1145360\library_600x900.jpg"))
    );
}

#[test]
fn imports_folder_game_with_folderlink() {
    let home = tempfile::tempdir().unwrap();
    let src = load_sources(&settings(), home.path(), &home.path().join("systems"));
    let (batch, _) = build_batch(&src, &[], true, &home.path().join("gu-media"));
    let mut lib = Library::open_in_memory().unwrap();
    lib.apply_import(&batch, 1).unwrap();
    let wiiu = lib
        .list_games(&GameQuery {
            system: Some("wiiu".into()),
            ..GameQuery::default()
        })
        .unwrap();
    assert_eq!(wiiu.len(), 1);
    assert_eq!(wiiu[0].name, "New Super Mario Bros. U");
    let d = lib.game(wiiu[0].id).unwrap().unwrap();
    assert!(d.is_dir);
    assert_eq!(d.path, "Super Mario Bros. U");
    assert_eq!(d.folderlink.as_deref(), Some("code/game.rpx"));
}

#[test]
fn folder_game_launches_through_its_folderlink() {
    let rpx = if cfg!(windows) {
        r#"Super Mario Bros. U\code\game.rpx""#
    } else {
        r#"Super Mario Bros. U/code/game.rpx""#
    };
    let home = tempfile::tempdir().unwrap();
    let src = load_sources(&settings(), home.path(), &home.path().join("systems"));
    let (batch, _) = build_batch(&src, &[], true, &home.path().join("gu-media"));
    let mut lib = Library::open_in_memory().unwrap();
    lib.apply_import(&batch, 1).unwrap();
    // Whatever the machine has installed: every emulator is found.
    let r = resolve_game(&src, &lib, "wiiu", "Super Mario Bros. U", &EveryEmulator).unwrap();
    assert!(r.args.ends_with(rpx), "{}", r.args);
}

/// A machine where every find rule matches: `PATH` and static paths have every program.
struct EveryEmulator;

impl gu_launcher::HostEnv for EveryEmulator {
    fn registry_app_path(&self, exe: &str) -> Option<PathBuf> {
        Some(PathBuf::from("emu").join(exe))
    }
    fn registry_value(&self, _: &str) -> Option<String> {
        None
    }
    fn which(&self, exe: &str) -> Option<PathBuf> {
        Some(PathBuf::from("emu").join(exe))
    }
    fn home(&self) -> Option<PathBuf> {
        Some(PathBuf::from("home"))
    }
    fn exists(&self, _: &std::path::Path) -> bool {
        true
    }
    fn glob(&self, pattern: &str) -> Vec<PathBuf> {
        vec![PathBuf::from(pattern.replace('*', "x"))]
    }
}

#[test]
fn warns_when_the_rom_folder_is_missing() {
    let home = tempfile::tempdir().unwrap();
    let missing = home.path().join("no-such-roms");
    let s = Settings {
        rom_dir: Some(missing.clone()),
        ..Settings::default()
    };
    let src = load_sources(&s, home.path(), &home.path().join("systems"));
    assert!(
        src.warnings
            .iter()
            .any(|w| w.contains("ROM folder not found") && w.contains("no-such-roms")),
        "{:?}",
        src.warnings
    );
}

#[test]
fn no_missing_rom_folder_warning_once_the_player_picked_folders() {
    // Android: the default `files/ROMs` never exists, the player picks a SAF folder instead.
    let home = tempfile::tempdir().unwrap();
    let picked = home.path().join("picked");
    std::fs::create_dir_all(&picked).unwrap();
    let s = Settings {
        rom_dir: Some(home.path().join("no-such-roms")),
        library: LibrarySettings {
            roots: vec![LibraryRoot {
                id: "r1".into(),
                path: picked,
                tree: None,
                system: None,
                watch: true,
            }],
            ..LibrarySettings::default()
        },
        ..Settings::default()
    };
    let src = load_sources(&s, home.path(), &home.path().join("systems"));
    assert!(
        !src.warnings
            .iter()
            .any(|w| w.contains("ROM folder not found")),
        "{:?}",
        src.warnings
    );
}

#[test]
fn without_es_de_the_built_in_systems_are_used() {
    let home = tempfile::tempdir().unwrap();
    let settings = Settings {
        rom_dir: Some(home.path().join("roms")),
        ..Settings::default()
    };
    let src = load_sources(&settings, home.path(), &home.path().join("systems"));
    assert!(src.location.is_none());
    assert!(src.systems.iter().any(|s| s.name == "snes"));
    assert!(src.rules.emulators.contains_key("RETROARCH"));
    assert!(
        !src.warnings.iter().any(|w| w.contains("ES-DE")),
        "no ES-DE warning when it is not there: {:?}",
        src.warnings
    );
}

#[test]
fn es_de_custom_systems_and_user_overrides_are_layered() {
    let home = tempfile::tempdir().unwrap();
    let data = home.path().join("ES-DE");
    std::fs::create_dir_all(data.join("gamelists")).unwrap();
    std::fs::create_dir_all(data.join("custom_systems")).unwrap();
    std::fs::write(
        data.join("custom_systems/es_systems.xml"),
        r#"<?xml version="1.0"?>
<systemList><system><name>snes</name><fullname>Super Nintendo</fullname><path>%ROMPATH%\snes</path>
<extension>.sfc .bs</extension>
<command label="Snes9x - Current">%EMULATOR_RETROARCH% -L %CORE_RETROARCH%\snes9x_libretro.dll %ROM%</command>
<platform>snes</platform></system></systemList>"#,
    )
    .unwrap();
    let systems_dir = home.path().join("systems");
    std::fs::create_dir_all(&systems_dir).unwrap();
    std::fs::write(
        systems_dir.join("mine.json"),
        r#"[{"id":"snes","name":"Mine"}]"#,
    )
    .unwrap();
    let settings = Settings {
        esde_data_dir: Some(data),
        rom_dir: Some(home.path().join("roms")),
        ..Settings::default()
    };
    let src = load_sources(&settings, home.path(), &systems_dir);
    let snes = src.systems.iter().find(|s| s.name == "snes").unwrap();
    assert!(snes.extensions.contains(&".bs".to_string()));
    let cat = src.catalog.iter().find(|s| s.id == "snes").unwrap();
    assert_eq!(cat.name, "Mine", "the user override wins on the name");
}
