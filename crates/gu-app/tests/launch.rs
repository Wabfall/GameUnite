#![cfg(windows)]

mod common;

use common::fake_esde;
use gu_app::pipeline::{build_batch, load_sources};
use gu_app::play::{FailureKind, LaunchFailure};
use gu_app::resolve::{
    alternatives, discs, emulator_choice, prepare, system_emulator_choice, Plan,
};
use gu_app::roots::LibraryRoot;
use gu_core::SystemInfo;
use gu_launcher::RealEnv;
use gu_library::{ImportBatch, ImportGame, ImportSystem, Library};
use std::path::PathBuf;

#[test]
fn a_game_from_a_second_root_launches_from_that_root() {
    let mut f = fake_esde("%HIDEWINDOW% %EMULATOR_OS-SHELL% /C echo %ROMPATH% %ROM%");
    let r1 = f.tmp.path().join("r1");
    std::fs::create_dir_all(&r1).unwrap();
    std::fs::write(r1.join("b.txt"), "game").unwrap();
    f.settings.library.roots = vec![
        LibraryRoot {
            id: "main".into(),
            path: f.tmp.path().join("roms"),
            tree: None,
            system: None,
            watch: true,
        },
        LibraryRoot {
            id: "r1".into(),
            path: r1.clone(),
            tree: None,
            system: Some("test".into()),
            watch: true,
        },
    ];
    let src = load_sources(&f.settings, f.tmp.path(), &f.tmp.path().join("systems"));
    let (batch, _) = build_batch(&src, &[], true, &f.tmp.path().join("gu-media"));
    let mut lib = Library::open_in_memory().unwrap();
    lib.apply_import(&batch, 1).unwrap();
    let id = lib.game_id("test", "b.txt").unwrap().unwrap();
    let target = prepare(&src, &lib, id, None, &RealEnv).unwrap();
    let Plan::Command(r) = target.plan else {
        panic!("not a command");
    };
    assert!(
        r.args.contains(&r1.display().to_string()),
        "%ROMPATH% is the root: {}",
        r.args
    );
    assert!(r.args.ends_with("b.txt\""), "{}", r.args);
}

#[test]
fn emulator_choice_lists_the_system_commands() {
    let f = fake_esde("%HIDEWINDOW% %EMULATOR_OS-SHELL% /C exit 0");
    let id = f.id("Game.txt");
    let lib = f.lib.lock().unwrap();
    let c = emulator_choice(&f.src, &lib, id, &RealEnv)
        .unwrap()
        .unwrap();
    let opts: Vec<_> = c
        .options
        .iter()
        .map(|o| (o.label.as_str(), o.available))
        .collect();
    // "Missing" is not installed: only the installed emulator is offered.
    assert_eq!(opts, vec![("Shell", true)]);
    assert_eq!(c.current.as_deref(), Some("Shell"));
    assert_eq!((c.chosen, c.fallback.as_deref()), (None, Some("Shell")));
    let s = system_emulator_choice(&f.src, &lib, "test", &RealEnv)
        .unwrap()
        .unwrap();
    assert_eq!(s.current.as_deref(), Some("Shell"));
}

#[test]
fn a_chosen_emulator_that_is_missing_fails_with_alternatives() {
    let f = fake_esde("%HIDEWINDOW% %EMULATOR_OS-SHELL% /C exit 0");
    let id = f.id("Game.txt");
    let mut lib = f.lib.lock().unwrap();
    lib.set_game_emulator(id, Some("Missing")).unwrap();
    let err = prepare(&f.src, &lib, id, None, &RealEnv).unwrap_err();
    let fail = LaunchFailure::from_error(id, "Game", &err);
    assert_eq!(fail.kind, FailureKind::EmulatorNotFound);
    assert_eq!(
        alternatives(&f.src, &lib, id, Some("Missing"), &RealEnv),
        vec!["Shell"]
    );
    // Once only: the saved choice stays.
    let t = prepare(&f.src, &lib, id, Some("Shell"), &RealEnv).unwrap();
    assert!(matches!(t.plan, Plan::Command(ref r) if r.label.as_deref() == Some("Shell")));
    let c = emulator_choice(&f.src, &lib, id, &RealEnv)
        .unwrap()
        .unwrap();
    assert_eq!(c.chosen.as_deref(), Some("Missing"));
}

#[test]
fn multi_disc_games_and_disc_choice() {
    let f = fake_esde("%HIDEWINDOW% %EMULATOR_OS-SHELL% /C type %ROM%");
    let id = f.id("Multi.m3u");
    let mut lib = f.lib.lock().unwrap();
    assert!(lib
        .game_id("test", "discs/Multi (Disc 1).txt")
        .unwrap()
        .is_none());
    assert_eq!(
        discs(&f.src, &lib, id).unwrap(),
        vec!["discs/Multi (Disc 1).txt", "discs/Multi (Disc 2).txt"]
    );
    let args =
        |lib: &gu_library::Library| match prepare(&f.src, lib, id, None, &RealEnv).unwrap().plan {
            Plan::Command(r) => r.args,
            Plan::Intent(_) => panic!("not an Android intent"),
            Plan::Store { .. } => panic!("not a store game"),
            Plan::Remote { .. } => panic!("not a remote game"),
        };
    assert!(args(&lib).ends_with(r#"Multi.m3u""#));
    lib.set_disc_choice(id, Some("discs/Multi (Disc 2).txt"))
        .unwrap();
    assert!(
        args(&lib).ends_with(r#"Multi (Disc 2).txt""#),
        "{}",
        args(&lib)
    );
}

#[test]
fn an_uninstalled_store_game_is_not_launched() {
    let f = fake_esde("%HIDEWINDOW% %EMULATOR_OS-SHELL% /C exit 0");
    let mut lib = f.lib.lock().unwrap();
    let mut owned = ImportGame::new("steam:2", "Owned", "steam");
    owned.installed = false;
    owned.launch_uri = Some("steam://rungameid/2".into());
    owned.install_uri = Some("steam://install/2".into());
    let batch = ImportBatch {
        systems: vec![ImportSystem {
            info: SystemInfo {
                id: "pcgames".into(),
                name: "PC".into(),
                full_name: "PC (Windows)".into(),
                manufacturer: Some("PC".into()),
                year: None,
                rom_dir: PathBuf::new(),
                extensions: Vec::new(),
                platform_ids: vec!["pc".into()],
                sort_order: 0,
                hidden: false,
            },
            alt_emulator: None,
            games: vec![owned],
        }],
        collections: Vec::new(),
    };
    lib.apply_import(&batch, 1).unwrap();
    let id = lib.game_id("pcgames", "steam:2").unwrap().unwrap();
    let err = prepare(&f.src, &lib, id, None, &RealEnv).unwrap_err();
    assert!(err.to_string().contains("not installed"), "{err}");
    assert_eq!(
        lib.launch_prefs(id)
            .unwrap()
            .unwrap()
            .install_uri
            .as_deref(),
        Some("steam://install/2")
    );
}

#[test]
fn discs_without_a_playlist_are_offered_too() {
    let f = fake_esde("%HIDEWINDOW% %EMULATOR_OS-SHELL% /C type %ROM%");
    let dir = f.tmp.path().join("roms/test");
    for n in 1..=2 {
        std::fs::write(dir.join(format!("Saga (Disc {n}).txt")), "x").unwrap();
    }
    let (batch, _) = build_batch(&f.src, &[], true, &f.tmp.path().join("gu-media"));
    let mut lib = f.lib.lock().unwrap();
    lib.apply_import(&batch, 2).unwrap();
    let id = lib.game_id("test", "Saga (Disc 1).txt").unwrap().unwrap();
    assert!(lib.game_id("test", "Saga (Disc 2).txt").unwrap().is_none());
    assert_eq!(
        discs(&f.src, &lib, id).unwrap(),
        vec!["Saga (Disc 1).txt", "Saga (Disc 2).txt"]
    );
    lib.set_disc_choice(id, Some("Saga (Disc 2).txt")).unwrap();
    let Plan::Command(r) = prepare(&f.src, &lib, id, None, &RealEnv).unwrap().plan else {
        panic!("not a command");
    };
    assert!(r.args.ends_with(r#"Saga (Disc 2).txt""#), "{}", r.args);
}
