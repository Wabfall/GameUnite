//! The built `gameunite.exe` itself, not only the crates: `--import`, `--resolve` and
//! `--list` on the small ES-DE fixture (CI smoke test, V1 phase 3).

use std::path::PathBuf;
use std::process::Command;

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../tests/fixtures/esde-basic")
}

#[test]
fn the_built_executable_imports_lists_and_resolves() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path();
    let settings = serde_json::json!({
        "esdeDataDir": fixture().join("data"),
        "esdeInstallDir": fixture().join("app"),
        "pcGames": {
            "steam": false, "epic": false, "ubisoft": false,
            "gog": false, "ea": false, "battlenet": false, "xbox": false,
            "riot": false, "ankama": false, "minecraft": false,
            "amazon": false, "itch": false, "rockstar": false, "hoyoverse": false,
            "wargaming": false, "roblox": false, "lutris": false, "launchers": false,
            "local": false,
        },
    });
    std::fs::write(
        data.join("settings.json"),
        serde_json::to_vec(&settings).unwrap(),
    )
    .unwrap();
    let exe = env!("CARGO_BIN_EXE_gameunite");
    let run = |args: &[&str]| {
        let out = Command::new(exe)
            .args(args)
            .env("GAMEUNITE_DATA_DIR", data)
            .output()
            .unwrap();
        (
            out.status,
            String::from_utf8_lossy(&out.stdout).into_owned(),
        )
    };

    let (status, out) = run(&["--import"]);
    assert!(status.success(), "import failed: {out}");
    if !out.is_empty() {
        assert!(out.contains("added 4"), "{out}");
    }
    assert!(data.join("gameunite.db").is_file());

    // The fixture is a Windows ES-DE with its emulators: elsewhere the command needs a real
    // RetroArch and its cores.
    if cfg!(windows) {
        let (status, out) = run(&["--resolve", "snes/ActRaiser (France).zip"]);
        assert!(status.success(), "resolve failed: {out}");
        if !out.is_empty() {
            assert!(out.to_lowercase().contains("retroarch"), "{out}");
        }
    }

    let (status, out) = run(&["--list", "favorites", "--json"]);
    assert!(status.success(), "list failed: {out}");
    if !out.is_empty() {
        let json: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert_eq!(json[0]["name"], "ActRaiser");
    }
}
