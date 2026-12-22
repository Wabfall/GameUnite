use gu_app::cli::{run_console, CliCommand};
use gu_app::settings::{PcGamesSettings, Settings};
use gu_core::AppPaths;
use std::path::PathBuf;

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/esde-basic")
}

#[test]
fn import_list_and_resolve_on_the_console() {
    let tmp = tempfile::tempdir().unwrap();
    let paths = AppPaths::portable(tmp.path());
    let settings = Settings {
        esde_data_dir: Some(fixture().join("data")),
        esde_install_dir: Some(fixture().join("app")),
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
    let home = tmp.path().join("home");
    std::fs::create_dir_all(&home).unwrap();
    let out = run_console(&CliCommand::Import, &paths, &settings, &home).unwrap();
    assert!(out.contains("added 4"), "{out}");

    let list = CliCommand::List {
        what: "favorites".into(),
        limit: 10,
    };
    let json: serde_json::Value =
        serde_json::from_str(&run_console(&list, &paths, &settings, &home).unwrap()).unwrap();
    assert_eq!(json[0]["name"], "ActRaiser");
    assert_eq!(json[0]["launch"], "snes/ActRaiser (France).zip");
    assert!(json[0]["cover"]
        .as_str()
        .unwrap()
        .ends_with("ActRaiser (France).png"));

    // The fixture's emulators are Windows ones (`retroarch.exe`).
    if cfg!(windows) {
        let resolve = CliCommand::Resolve("snes/ActRaiser (France).zip".into());
        let out = run_console(&resolve, &paths, &settings, &home).unwrap();
        assert!(out.contains("retroarch.exe"), "{out}");
    }
    assert!(run_console(&CliCommand::Continue, &paths, &settings, &home).is_err());
}
