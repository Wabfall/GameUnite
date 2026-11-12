use gu_app::pipeline::{build_batch, load_sources, PC_SYSTEM};
use gu_app::resolve::resolve_game;
use gu_app::settings::Settings;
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
fn imports_the_fixture_and_resolves_commands() {
    let home = tempfile::tempdir().unwrap();
    let src = load_sources(&settings(), home.path());
    assert!(src.warnings.is_empty(), "{:?}", src.warnings);
    assert_eq!(src.systems.len(), 4);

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
    }];
    let (batch, warnings) = build_batch(&src, &pc, true, &home.path().join("gu-media"));
    assert!(warnings.is_empty(), "{warnings:?}");
    let ids: Vec<_> = batch.systems.iter().map(|s| s.info.id.as_str()).collect();
    assert_eq!(
        ids,
        vec!["snes", "ps3", "wiiu", PC_SYSTEM],
        "n64 has no game"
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
    let src = load_sources(&settings(), home.path());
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
    let home = tempfile::tempdir().unwrap();
    let src = load_sources(&settings(), home.path());
    let (batch, _) = build_batch(&src, &[], true, &home.path().join("gu-media"));
    let mut lib = Library::open_in_memory().unwrap();
    lib.apply_import(&batch, 1).unwrap();
    let r = resolve_game(&src, &lib, "wiiu", "Super Mario Bros. U", &RealEnv).unwrap();
    assert!(
        r.args.ends_with(r#"Super Mario Bros. U\code\game.rpx""#),
        "{}",
        r.args
    );
}

#[test]
fn warns_when_the_rom_folder_is_missing() {
    let home = tempfile::tempdir().unwrap();
    let missing = home.path().join("no-such-roms");
    let s = Settings {
        rom_dir: Some(missing.clone()),
        ..Settings::default()
    };
    let src = load_sources(&s, home.path());
    assert!(
        src.warnings
            .iter()
            .any(|w| w.contains("ROM folder not found") && w.contains("no-such-roms")),
        "{:?}",
        src.warnings
    );
}
