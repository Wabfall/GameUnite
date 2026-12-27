#![allow(clippy::unwrap_used)] // The helpers of the tests, as the tests.

use gu_app::esde_sync::flush_collections;
use gu_app::pipeline::{build_batch, load_sources};
use gu_app::settings::Settings;
use gu_library::Library;
use gu_pcgames::PcGame;
use std::path::{Path, PathBuf};

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/esde-basic")
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        let dest = to.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            copy_dir(&e.path(), &dest);
        } else {
            std::fs::copy(e.path(), dest).unwrap();
        }
    }
}

#[test]
fn collections_go_to_es_de_files_and_settings() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path().join("data");
    copy_dir(&fixture().join("data"), &data);
    let settings = Settings {
        esde_data_dir: Some(data.clone()),
        esde_install_dir: Some(fixture().join("app")),
        ..Settings::default()
    };
    let home = tmp.path().join("home");
    std::fs::create_dir_all(&home).unwrap();
    let no_store: Vec<PcGame> = Vec::new();
    let src = load_sources(&settings, &home, &home.join("systems"));
    let (batch, _) = build_batch(&src, &no_store, true, &tmp.path().join("gu-media"));
    let mut lib = Library::open_in_memory().unwrap();
    lib.apply_import(&batch, 1).unwrap();
    let actraiser = lib
        .game_id("snes", "ActRaiser (France).zip")
        .unwrap()
        .unwrap();

    let soirees = lib.create_collection("Soirées").unwrap();
    lib.set_in_collection(soirees, actraiser, true).unwrap();
    let r = flush_collections(&mut lib, &src, true).unwrap();
    assert!(
        r.waiting && r.written == 0,
        "ES-DE is running: nothing written"
    );
    let r = flush_collections(&mut lib, &src, false).unwrap();
    assert_eq!(
        (r.written, r.removed, r.errors.len()),
        (1, 0, 0),
        "{:?}",
        r.errors
    );
    let cfg = std::fs::read_to_string(data.join("collections/custom-Soirées.cfg")).unwrap();
    assert_eq!(cfg, "%ROMPATH%/snes/ActRaiser (France).zip\n");
    let es = std::fs::read_to_string(data.join("settings/es_settings.xml")).unwrap();
    assert!(es.contains(r#"value="Canapé,Soirées""#), "{es}");
    assert!(data
        .join("settings/es_settings.xml.bak-gameunite")
        .is_file());
    assert!(lib.esde_dirty_collections().unwrap().items.is_empty());

    let canape = lib
        .collections(true)
        .unwrap()
        .into_iter()
        .find(|c| c.name == "Canapé")
        .unwrap()
        .id;
    lib.rename_collection(canape, "Salon").unwrap();
    flush_collections(&mut lib, &src, false).unwrap();
    assert!(!data.join("collections/custom-Canapé.cfg").exists());
    assert!(data
        .join("collections/custom-Canapé.cfg.bak-gameunite")
        .is_file());
    let es = std::fs::read_to_string(data.join("settings/es_settings.xml")).unwrap();
    assert!(es.contains(r#"value="Salon,Soirées""#), "{es}");

    // The next import reads the written files back unchanged.
    let src = load_sources(&settings, &home, &home.join("systems"));
    let (batch, _) = build_batch(&src, &no_store, true, &tmp.path().join("gu-media"));
    lib.apply_import(&batch, 2).unwrap();
    let names: Vec<String> = lib
        .collections(true)
        .unwrap()
        .into_iter()
        .filter(|c| c.kind == "custom")
        .map(|c| c.name)
        .collect();
    assert_eq!(names, vec!["Salon", "Soirées"]);
}
