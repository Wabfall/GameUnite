#![cfg(windows)]

mod common;

use common::fake_esde;
use gu_app::play::{start, FailureKind, PlayConfig};
use gu_app::resolve::{prepare, Plan};
use gu_launcher::RealEnv;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

fn config(f: &common::Fake) -> PlayConfig {
    let mut cfg = PlayConfig::from_settings(
        &f.settings,
        &f.paths,
        std::sync::Arc::new(gu_app::credentials::MemSecrets::default()),
    );
    cfg.poll = Duration::from_millis(200);
    cfg.close_grace = Duration::from_secs(1);
    cfg
}

#[test]
fn quick_exit_gives_code_alternatives_and_script_messages() {
    let f = fake_esde("%HIDEWINDOW% %EMULATOR_OS-SHELL% /C exit 3");
    f.script(
        "game-end/sync.bat",
        "@echo gameunite-toast: synced %GU_PLAYTIME_S% %~2\r\n",
    );
    let id = f.id("Game.txt");
    let target = prepare(&f.src, &f.lib.lock().unwrap(), id, None, &RealEnv).unwrap();
    let cfg = config(&f);
    let (running, started) = start(&f.lib, &cfg, target).unwrap();
    assert_eq!(started.emulator.as_deref(), Some("Shell"));
    assert!(!started.background);
    let ended = running.wait(&f.lib, &cfg, |used| {
        assert_eq!(used, Some("Shell"));
        vec!["Other".into()]
    });
    assert_eq!(ended.exit_code, Some(3));
    assert!(ended.quick_exit);
    assert_eq!(ended.alternatives, vec!["Other"]);
    assert_eq!(
        ended.messages,
        vec![format!("synced {} Game", ended.duration_s)]
    );
    let d = f.lib.lock().unwrap().game(id).unwrap().unwrap();
    assert_eq!(d.summary.play_count, 1);
}

#[test]
fn stop_request_closes_then_kills() {
    let f = fake_esde("%HIDEWINDOW% %EMULATOR_OS-SHELL% /C ping -n 30 127.0.0.1");
    let id = f.id("Game.txt");
    let target = prepare(&f.src, &f.lib.lock().unwrap(), id, None, &RealEnv).unwrap();
    let cfg = config(&f);
    let (running, _) = start(&f.lib, &cfg, target).unwrap();
    let stop = running.stop_flag();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(500));
        stop.store(true, Ordering::SeqCst);
    });
    let t = Instant::now();
    let ended = running.wait(&f.lib, &cfg, |_| Vec::new());
    assert!(t.elapsed() < Duration::from_secs(6), "{:?}", t.elapsed());
    assert!(!ended.quick_exit, "asked to stop");
}

/// "Close the game" (quick menu, remote) closes even an emulator that exits by itself on the
/// exit combo: it would otherwise never close (RetroArch, the default self-exit emulator).
#[test]
fn stop_request_closes_a_self_exit_emulator() {
    let f = fake_esde("%HIDEWINDOW% %EMULATOR_OS-SHELL% /C ping -n 30 127.0.0.1");
    let id = f.id("Game.txt");
    let target = prepare(&f.src, &f.lib.lock().unwrap(), id, None, &RealEnv).unwrap();
    let mut cfg = config(&f);
    cfg.self_exit = vec!["cmd".into()];
    let (running, _) = start(&f.lib, &cfg, target).unwrap();
    let stop = running.stop_flag();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(500));
        stop.store(true, Ordering::SeqCst);
    });
    let t = Instant::now();
    let ended = running.wait(&f.lib, &cfg, |_| Vec::new());
    assert!(t.elapsed() < Duration::from_secs(6), "{:?}", t.elapsed());
    assert!(!ended.quick_exit, "asked to stop");
}

/// The exit combo leaves a self-exit emulator alone: it quits by itself (and saves its state).
#[test]
fn exit_combo_leaves_a_self_exit_emulator_alone() {
    let f = fake_esde("%HIDEWINDOW% %EMULATOR_OS-SHELL% /C ping -n 5 127.0.0.1");
    let id = f.id("Game.txt");
    let target = prepare(&f.src, &f.lib.lock().unwrap(), id, None, &RealEnv).unwrap();
    let mut cfg = config(&f);
    cfg.self_exit = vec!["cmd".into()];
    let (running, _) = start(&f.lib, &cfg, target).unwrap();
    let combo = running.combo_flag();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(500));
        combo.store(true, Ordering::SeqCst);
    });
    let t = Instant::now();
    running.wait(&f.lib, &cfg, |_| Vec::new());
    assert!(
        t.elapsed() >= Duration::from_secs(3),
        "closed by GameUnite: {:?}",
        t.elapsed()
    );
}

#[test]
fn game_start_script_can_cancel_the_launch() {
    let f = fake_esde("%HIDEWINDOW% %EMULATOR_OS-SHELL% /C exit 0");
    f.script(
        "game-start/check.bat",
        "@echo gameunite-toast: no NAS\r\n@exit /b 2\r\n",
    );
    let id = f.id("Game.txt");
    let target = prepare(&f.src, &f.lib.lock().unwrap(), id, None, &RealEnv).unwrap();
    let err = start(&f.lib, &config(&f), target).err().unwrap();
    assert_eq!(
        (err.kind, err.message.as_str()),
        (FailureKind::Blocked, "no NAS")
    );
    let d = f.lib.lock().unwrap().game(id).unwrap().unwrap();
    assert_eq!(d.summary.play_count, 0, "not counted");
}

#[test]
fn a_launch_that_fails_after_game_start_runs_game_end() {
    let f = fake_esde("%HIDEWINDOW% %EMULATOR_OS-SHELL% /C exit 0");
    let marker = f.paths.config_dir.join("ended.txt");
    f.script("game-start/on.bat", "@exit /b 0\r\n");
    f.script(
        "game-end/off.bat",
        &format!("@echo ended %GU_PLAYTIME_S% >\"{}\"\r\n", marker.display()),
    );
    let id = f.id("Game.txt");
    let mut target = prepare(&f.src, &f.lib.lock().unwrap(), id, None, &RealEnv).unwrap();
    let Plan::Command(r) = &mut target.plan else {
        panic!("an emulator command")
    };
    r.program = f.paths.config_dir.join("missing-emulator.exe");
    let err = start(&f.lib, &config(&f), target).err().unwrap();
    assert_eq!(err.kind, FailureKind::Failed);
    let text = std::fs::read_to_string(&marker).expect("game-end did not run");
    assert_eq!(text.trim(), "ended 0");
}
