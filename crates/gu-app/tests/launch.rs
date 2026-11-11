#![cfg(windows)]

mod common;

use common::fake_esde;
use gu_app::play::{FailureKind, LaunchFailure};
use gu_app::resolve::{
    alternatives, discs, emulator_choice, prepare, system_emulator_choice, Plan,
};
use gu_launcher::RealEnv;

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
    assert_eq!(opts, vec![("Shell", true), ("Missing", false)]);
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
            Plan::Store { .. } => panic!("not a store game"),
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
