use super::*;
use crate::events::ModeChange;
#[cfg(windows)]
use gu_app::play::FailureKind;
use gu_app::scrape_run::JobResult;
use gu_app::settings::PcGamesSettings;
use gu_core::GameId;
use gu_library::GameQuery;
use serde_json::json;
use std::sync::atomic::Ordering;

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../tests/fixtures/esde-basic")
}

pub(crate) fn state() -> (tempfile::TempDir, AppState) {
    let tmp = tempfile::tempdir().unwrap();
    let settings = Settings {
        esde_data_dir: Some(fixture().join("data")),
        esde_install_dir: Some(fixture().join("app")),
        pc_games: PcGamesSettings {
            steam: false,
            epic: false,
            ubisoft: false,
            ..PcGamesSettings::default()
        },
        ..Settings::default()
    };
    let home = tmp.path().join("home");
    std::fs::create_dir_all(&home).unwrap();
    let s = AppState::new(AppPaths::portable(tmp.path()), home, settings).unwrap();
    assert!(s.import_now().unwrap().is_some());
    (tmp, s)
}

pub(crate) fn actraiser(s: &AppState) -> GameId {
    s.search("actraiser", 0, 5).unwrap()[0].id
}

#[test]
fn imports_and_answers_the_interface() {
    let (_tmp, s) = state();
    let systems: Vec<String> = s.systems().unwrap().into_iter().map(|r| r.id).collect();
    assert!(systems.contains(&"snes".to_string()), "{systems:?}");
    let rows = s.home_rows().unwrap();
    assert!(rows.iter().any(|r| r.kind == "systems"));
    assert!(
        rows.iter().any(|r| r.kind == "continue"),
        "ActRaiser was played"
    );
    let id = actraiser(&s);
    let d = s.game(id).unwrap().unwrap();
    assert_eq!(d.developer.as_deref(), Some("Quintet"));
    assert_eq!(
        s.count_games(&GameQuery::default()).unwrap() as usize,
        s.list_games(&GameQuery::default()).unwrap().len()
    );
    assert!(s
        .collections(false)
        .unwrap()
        .iter()
        .any(|c| c.name == "Canapé"));
}

fn keys(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

#[test]
fn kid_mode_hides_games_and_locks_editing() {
    use gu_app::settings::UiMode;
    let (_tmp, s) = state();
    let id = actraiser(&s);
    let col = s.create_collection("Essai").unwrap();
    assert!(s.game(id).unwrap().is_some());
    assert_eq!(s.set_mode(UiMode::Kid, None).unwrap(), ModeChange::NewCode);
    let code = keys(&["up", "up", "down", "accept"]);
    assert_eq!(
        s.set_mode(UiMode::Kid, Some(code.clone())).unwrap(),
        ModeChange::Ok
    );
    assert!(
        s.game(id).unwrap().is_none(),
        "ActRaiser is not marked for kids"
    );
    assert!(s.search("actraiser", 0, 5).unwrap().is_empty());
    let e = s
        .launch_id_for(&CliCommand::Launch("snes/ActRaiser (France).zip".into()))
        .unwrap_err();
    assert_eq!(format!("{e:#}"), "game_not_allowed");
    let e = s.set_in_collection(col, id, true).unwrap_err();
    assert_eq!(format!("{e:#}"), "mode_locked");
    assert_eq!(
        s.set_mode(UiMode::Full, None).unwrap(),
        ModeChange::CodeRequired
    );
    let wrong = keys(&["up", "up", "up", "up"]);
    assert_eq!(
        s.set_mode(UiMode::Full, Some(wrong)).unwrap(),
        ModeChange::Wrong { left: 2 }
    );
    assert_eq!(
        s.set_mode(UiMode::Full, Some(code.clone())).unwrap(),
        ModeChange::Ok
    );
    assert!(s.game(id).unwrap().is_some());
    assert_eq!(s.mode_view().mode, "full");
    let saved = load_settings(&s.paths.settings_path()).unwrap();
    assert_eq!(saved.interface.code, code);
    assert_eq!(
        s.set_mode(UiMode::Kiosk, None).unwrap(),
        ModeChange::Ok,
        "a code exists: none is asked to leave Full mode"
    );
    let e = s.toggle_favorite(id).unwrap_err();
    assert_eq!(format!("{e:#}"), "mode_locked", "Kiosk refuses a favourite");
}

#[test]
fn collections_filters_and_screensaver_through_the_state() {
    let (_tmp, s) = state();
    let id = actraiser(&s);
    let col = s.create_collection("Essai").unwrap();
    s.set_in_collection(col, id, true).unwrap();
    let rows = s.collections(false).unwrap();
    assert_eq!(rows.iter().find(|c| c.id == col).unwrap().game_count, 1);
    assert!(rows.iter().any(|c| c.name == "auto:all"));
    assert_eq!(
        format!("{:#}", s.create_collection("essai").unwrap_err()),
        "name_taken"
    );
    assert!(!s.genres(&GameQuery::default()).unwrap().is_empty());
    assert!(
        !s.screensaver().unwrap().video,
        "no video in the fixture: slideshow"
    );
}

#[test]
fn favorites_survive_a_reimport() {
    let (_tmp, s) = state();
    let id = actraiser(&s);
    assert!(!s.toggle_favorite(id).unwrap(), "was a favorite in ES-DE");
    s.import_now().unwrap();
    assert!(!s.game(id).unwrap().unwrap().summary.favorite);
}

#[test]
fn one_import_at_a_time() {
    let (_tmp, s) = state();
    s.import.running.store(true, Ordering::SeqCst);
    assert!(s.import_now().unwrap().is_none());
    assert!(s.import.again.load(Ordering::SeqCst), "it runs once more");
    s.import.running.store(false, Ordering::SeqCst);
    assert!(s.import_now().unwrap().is_some());
    assert!(!s.import_running());
    assert!(!s.import.again.load(Ordering::SeqCst));
    assert!(!s.rescan_due(), "just read");
}

/// A disk that counts how often one folder is listed.
struct Counting {
    dir: gu_core::Loc,
    lists: Arc<std::sync::atomic::AtomicUsize>,
}

impl gu_core::Storage for Counting {
    fn list(&self, dir: &gu_core::Loc) -> Vec<gu_core::Entry> {
        if *dir == self.dir {
            self.lists.fetch_add(1, Ordering::SeqCst);
        }
        gu_core::FsStorage.list(dir)
    }
    fn read_head(&self, file: &gu_core::Loc, n: usize) -> Option<Vec<u8>> {
        gu_core::FsStorage.read_head(file, n)
    }
    fn display_path(&self, loc: &gu_core::Loc) -> String {
        gu_core::FsStorage.display_path(loc)
    }
    fn file_path(&self, loc: &gu_core::Loc) -> Option<PathBuf> {
        gu_core::FsStorage.file_path(loc)
    }
}

/// An app whose games are in one folder of its own, before its first import.
fn on_a_counted_disk() -> (
    tempfile::TempDir,
    AppState,
    Arc<std::sync::atomic::AtomicUsize>,
) {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    let roms = tmp.path().join("games");
    std::fs::create_dir_all(&home).unwrap();
    std::fs::create_dir_all(roms.join("snes")).unwrap();
    std::fs::write(roms.join("snes/ActRaiser.sfc"), "rom").unwrap();
    let mut settings = Settings::default();
    settings.pc_games.local = false;
    gu_app::roots::add_root(&mut settings.library, roms.clone(), None);
    let s = AppState::new(AppPaths::portable(tmp.path()), home, settings).unwrap();
    let lists = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    s.set_storage(Arc::new(Counting {
        dir: gu_core::Loc::Path(roms),
        lists: lists.clone(),
    }));
    (tmp, s, lists)
}

#[test]
fn a_start_reads_the_game_folders_once() {
    let (_tmp, s, lists) = on_a_counted_disk();
    // What a start does: the folder watcher, the import, then the screens.
    assert_eq!(s.folder_watch().1.len(), 1);
    s.import_now().unwrap();
    assert!(s.game(actraiser(&s)).unwrap().is_some());
    assert_eq!(lists.load(Ordering::SeqCst), 1);
}

#[test]
fn an_empty_library_gets_the_games_of_its_folders_before_the_pc_games() {
    let (_tmp, s, lists) = on_a_counted_disk();
    let first = s.import_folders_first().unwrap().unwrap();
    assert_eq!(first.added, 1);
    assert!(s.game(actraiser(&s)).unwrap().is_some());
    assert_eq!(s.import_now().unwrap().unwrap().removed, 0);
    assert_eq!(s.search("actraiser", 0, 5).unwrap().len(), 1);
    assert_eq!(lists.load(Ordering::SeqCst), 1, "read once for both");
    assert!(s.import_folders_first().unwrap().is_none(), "it has games");
}

#[test]
fn an_import_after_a_change_reads_the_game_folders_again() {
    let (tmp, s, lists) = on_a_counted_disk();
    s.import_now().unwrap();
    std::fs::create_dir_all(tmp.path().join("games/nes")).unwrap();
    std::fs::write(tmp.path().join("games/nes/Metroid.nes"), "rom").unwrap();
    s.import_now().unwrap();
    assert_eq!(s.search("metroid", 0, 5).unwrap().len(), 1);
    assert_eq!(s.folder_watch().1.len(), 2, "the screens know it too");
    assert_eq!(lists.load(Ordering::SeqCst), 2);
}

#[test]
fn folders_read_while_a_setting_changed_are_read_again() {
    struct Changing {
        app: std::sync::OnceLock<std::sync::Weak<AppState>>,
    }
    impl gu_core::Storage for Changing {
        fn list(&self, dir: &gu_core::Loc) -> Vec<gu_core::Entry> {
            if let Some(app) = self.app.get().and_then(|a| a.upgrade()) {
                app.forget_sources();
            }
            gu_core::FsStorage.list(dir)
        }
        fn read_head(&self, file: &gu_core::Loc, n: usize) -> Option<Vec<u8>> {
            gu_core::FsStorage.read_head(file, n)
        }
        fn display_path(&self, loc: &gu_core::Loc) -> String {
            gu_core::FsStorage.display_path(loc)
        }
        fn file_path(&self, loc: &gu_core::Loc) -> Option<PathBuf> {
            gu_core::FsStorage.file_path(loc)
        }
    }
    let (_tmp, s, _) = on_a_counted_disk();
    let s = Arc::new(s);
    s.import_now().unwrap();
    let storage = Arc::new(Changing {
        app: std::sync::OnceLock::new(),
    });
    s.set_storage(storage.clone());
    let _ = storage.app.set(Arc::downgrade(&s));
    s.read_sources_again();
    assert!(
        locked(&s.sources).read.is_none(),
        "what was read is out of date"
    );
}

#[test]
fn media_files_and_art_fallback() {
    let (_tmp, s) = state();
    let id = actraiser(&s);
    let cover = s
        .media_file(id, Want::Kind(MediaKind::Cover))
        .unwrap()
        .unwrap();
    assert!(cover.ends_with("ActRaiser (France).png"));
    assert_eq!(
        s.media_file(id, Want::Art).unwrap(),
        Some(cover),
        "art falls back to the cover"
    );
    assert_eq!(
        s.media_file(id, Want::Kind(MediaKind::Video)).unwrap(),
        None
    );
}

#[cfg(windows)]
#[test]
fn launching_reports_a_broken_or_missing_emulator() {
    let (_tmp, s) = state();
    let id = actraiser(&s);
    // The fixture's retroarch.exe is an empty file: Windows cannot start it.
    let f = s.begin(id, None, Default::default()).err().unwrap();
    assert_eq!(f.kind, FailureKind::Failed, "{}", f.message);
    assert!(f.message.contains("starting"), "{}", f.message);
    // A command whose emulator has no find rule.
    s.set_game_emulator(id, Some("Snes9x (Standalone)"))
        .unwrap();
    let f = s.begin(id, None, Default::default()).err().unwrap();
    assert_eq!(f.kind, FailureKind::EmulatorNotFound);
    assert_eq!(f.alternatives, vec!["Snes9x - Current"]);
    assert!(!s.request_stop(), "nothing runs");
}

// "Installed" means the fixture's Windows emulators (`retroarch.exe`).
#[cfg(windows)]
#[test]
fn emulator_choices_through_the_state() {
    let (_tmp, s) = state();
    let id = actraiser(&s);
    let c = s.emulator_choice(id).unwrap().unwrap();
    assert_eq!(c.current.as_deref(), Some("Snes9x - Current"));
    assert!(
        s.system_emulator_choice("snes")
            .unwrap()
            .unwrap()
            .options
            .iter()
            .all(|o| o.available),
        "only installed emulators are offered when one is"
    );
    s.set_system_emulator("snes", Some("Snes9x (Standalone)"))
        .unwrap();
    assert_eq!(
        s.emulator_choice(id).unwrap().unwrap().current.as_deref(),
        Some("Snes9x (Standalone)")
    );
    assert!(s.discs(id).unwrap().is_empty());
    assert!(!s.ui_settings().start_hidden);
}

#[test]
fn ui_settings_follow_settings_json() {
    let (_tmp, s) = state();
    let u = s.ui_settings();
    assert_eq!(u.language, None);
    assert!(u.nintendo_confirm_east);
}

#[test]
fn media_protocol_end_to_end() {
    use crate::protocol::respond;
    use tauri::http::{Request, StatusCode};
    let (_tmp, s) = state();
    let id = actraiser(&s);
    let get = |uri: String| respond(&s, &Request::builder().uri(uri).body(Vec::new()).unwrap());
    let orig = get(format!("gu://localhost/{id}/cover"));
    assert_eq!(orig.status(), StatusCode::OK);
    assert_eq!(orig.headers()["content-type"], "image/png");
    assert_eq!(
        get(format!("gu://localhost/{id}/cover?s=poster")).status(),
        StatusCode::NOT_FOUND,
        "unreadable image"
    );
    assert_eq!(
        get(format!("gu://localhost/{id}/video")).status(),
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        get("gu://localhost/abc/cover".into()).status(),
        StatusCode::BAD_REQUEST
    );
}

#[test]
fn edits_through_the_state_and_their_modes() {
    use gu_library::{EditField, EditValue};
    let (_tmp, s) = state();
    let id = actraiser(&s);
    s.edit_game(
        id,
        EditField::Name,
        EditValue::Text(Some("ActRaiser VF".into())),
    )
    .unwrap();
    assert_eq!(
        s.game_fields(id).unwrap().unwrap().locked,
        vec![EditField::Name]
    );
    s.reset_field(id, EditField::Name).unwrap();
    s.set_game_hidden(id, true).unwrap();
    assert!(
        s.game(id).unwrap().is_some(),
        "a hidden game still has its page"
    );
    assert!(s.search("actraiser", 0, 5).unwrap().is_empty());
    s.set_show_hidden_games(true).unwrap();
    assert!(s.ui_settings().show_hidden_games);
    assert_eq!(s.search("actraiser", 0, 5).unwrap().len(), 1);
    s.update_settings(|x| x.interface.mode = gu_app::settings::UiMode::Kiosk)
        .unwrap();
    let err = s.set_game_hidden(id, false).unwrap_err();
    assert_eq!(format!("{err:#}"), "mode_locked");
    assert!(s.scrape(gu_library::ScrapeScope::All, None, None).is_err());
}

#[test]
fn scraper_through_the_state() {
    use gu_app::credentials::{set_dev, MemSecrets};
    use gu_scraper::http::FakeHttp;
    let (_tmp, s) = state();
    let secrets = MemSecrets::default();
    set_dev(&secrets, "dev", "pw").unwrap();
    s.set_secrets(Arc::new(secrets));
    let http = Arc::new(FakeHttp::new());
    http.on("jeuInfos.php", 404, "");
    s.set_http(http.clone());
    // Media into GameUnite's folder: the fixture must not be written to.
    s.update_settings(|x| {
        x.esde.write_back = false;
        x.scraper.sources = vec!["screenscraper".into()];
    })
    .unwrap();
    let id = actraiser(&s);
    assert_eq!(
        s.scrape(gu_library::ScrapeScope::Game { id }, None, None)
            .unwrap(),
        1
    );
    let now = gu_core::time::now();
    assert!(s.scrape_ready(now));
    s.set_scrape_paused(true);
    assert!(!s.scrape_ready(now));
    s.set_scrape_paused(false);
    let JobResult::Done(line) = s.scrape_step(now).unwrap() else {
        panic!()
    };
    assert_eq!(line.status, gu_app::scrape_run::LineStatus::NotFound);
    let st = s.scrape_status();
    assert_eq!(
        (st.queued, st.recent.len(), st.has_dev, st.account.is_none()),
        (0, 1, true, true)
    );
    s.set_scraper_account("me", "pw").unwrap();
    assert_eq!(s.scrape_status().account.as_deref(), Some("me"));
}

#[test]
fn install_jobs_queue_once_each() {
    let (_tmp, s) = state();
    s.queue_install(InstallJob::Install { id: "xemu".into() });
    s.queue_install(InstallJob::Install { id: "xemu".into() });
    assert_eq!(s.install_progress().queued, 1);
}

#[test]
fn settings_change_by_path_and_hidden_consoles() {
    let (_tmp, s) = state();
    let r = s.settings_set("launch.killAfterS", json!(9)).unwrap();
    assert_eq!(r.settings.launch.kill_after_s, 9);
    assert!(!r.reimport);
    assert_eq!(
        load_settings(&s.paths.settings_path())
            .unwrap()
            .launch
            .kill_after_s,
        9
    );
    assert_eq!(
        format!(
            "{:#}",
            s.settings_set("interface.mode", json!("kid")).unwrap_err()
        ),
        "setting_locked"
    );
    let r = s
        .settings_set("library.hiddenSystems", json!(["snes"]))
        .unwrap();
    assert!(r.reimport);
    s.import_now().unwrap();
    assert!(!s.systems().unwrap().iter().any(|x| x.id == "snes"));
    assert!(
        s.search("actraiser", 0, 5).unwrap().is_empty(),
        "its games are hidden too"
    );
    assert!(s
        .system_list()
        .unwrap()
        .iter()
        .any(|x| x.id == "snes" && x.hidden));
    let r = s.settings_reset().unwrap();
    assert_eq!(r.settings.launch.kill_after_s, 6);
    assert!(r.reimport);
}

#[test]
fn a_console_without_games_has_its_name() {
    let (_tmp, s) = state();
    assert!(!s.system_list().unwrap().iter().any(|x| x.id == "n3ds"));
    let names = s.system_names().unwrap();
    assert_eq!(names["n3ds"], "Nintendo 3DS");
    // One with games has the same name as in the lists.
    for entry in s.system_list().unwrap() {
        assert_eq!(names[&entry.id], entry.full_name);
    }
}

#[test]
fn remapping_a_pad_swaps_buttons() {
    let (_tmp, s) = state();
    let m = s.remap_pad("xbox", "favorite", "west").unwrap();
    assert_eq!(m.profiles["xbox"]["favorite"], "west");
    assert_eq!(m.profiles["xbox"]["sound"], "north");
    assert_eq!(m.customized, vec!["xbox"]);
    let m = s.reset_pad("xbox").unwrap();
    assert_eq!(m.profiles["xbox"]["favorite"], "north");
    assert!(m.customized.is_empty());
    assert!(s.remap_pad("xbox", "up", "west").is_err());
    assert!(s.remap_pad("ps9", "favorite", "west").is_err());
}

#[test]
fn home_spec_themes_events_and_about() {
    let (_tmp, s) = state();
    let mut spec = s.home_spec();
    spec.rows.truncate(2);
    s.set_home_spec(&spec).unwrap();
    assert_eq!(s.home_spec().rows.len(), 2);
    spec.rows.clear();
    assert_eq!(
        format!("{:#}", s.set_home_spec(&spec).unwrap_err()),
        "home_empty"
    );
    s.reset_home().unwrap();
    assert_eq!(s.home_spec(), gu_app::home::default_home());
    let id = s.duplicate_theme("salon", "Mon thème").unwrap();
    assert_eq!(id, "mon-theme");
    s.settings_set("display.theme", json!(id)).unwrap();
    let v = s
        .set_theme_value(&id, "colors.accent", json!("#ff8800"))
        .unwrap();
    assert_eq!(v.vars["--accent"], "#ff8800");
    assert_eq!(s.theme_view().id, "mon-theme");
    assert!(s.themes().iter().any(|t| t.id == "mon-theme"));
    s.delete_theme(&id).unwrap();
    assert_eq!(s.settings().display.theme, "salon");
    assert!(s.event_scripts().iter().any(|e| e.event == "game-start"));
    assert!(
        s.test_event("game-start").unwrap().is_empty(),
        "no script in the fixture"
    );
    assert!(s.test_event("nope").is_err());
    assert_eq!(s.about().version, env!("CARGO_PKG_VERSION"));
    assert!(s.about().updates_ready, "updates are on by default");
    assert!(s.folder("themes").unwrap().is_dir());
    assert!(s.folder("x").is_err());
}

#[test]
fn theme_shapes_fill_the_rows_without_one() {
    let (_tmp, s) = state();
    let id = s.duplicate_theme("salon", "Larges").unwrap();
    s.set_theme_value(&id, "shapes", json!({"favorites": "wide"}))
        .unwrap();
    s.settings_set("display.theme", json!(id)).unwrap();
    let fav = s
        .home_rows()
        .unwrap()
        .into_iter()
        .find(|r| r.kind == "favorites");
    if let Some(r) = fav {
        assert_eq!(
            r.shape,
            gu_library::Shape::Poster,
            "home.json gives poster explicitly"
        );
    }
    let mut spec = s.home_spec();
    spec.rows
        .retain(|r| r.kind == "favorites" || r.kind == "systems");
    for r in &mut spec.rows {
        r.shape = None;
    }
    s.set_home_spec(&spec).unwrap();
    if let Some(r) = s
        .home_rows()
        .unwrap()
        .into_iter()
        .find(|r| r.kind == "favorites")
    {
        assert_eq!(r.shape, gu_library::Shape::Wide);
    }
}

#[test]
fn theme_fonts_through_the_media_protocol() {
    use crate::protocol::respond;
    use tauri::http::{Request, StatusCode};
    let (_tmp, s) = state();
    let id = s.duplicate_theme("salon", "Police").unwrap();
    std::fs::write(s.paths.themes_dir().join(&id).join("titre.woff2"), b"font").unwrap();
    s.settings_set("display.theme", json!(id)).unwrap();
    let get = |u: &str| respond(&s, &Request::builder().uri(u).body(Vec::new()).unwrap());
    assert_eq!(
        get("gu://localhost/theme/titre.woff2").status(),
        StatusCode::OK
    );
    let ok = get("gu://localhost/theme/titre.woff2");
    assert_eq!(
        ok.headers()[tauri::http::header::CACHE_CONTROL],
        "no-cache",
        "two themes can share a file name"
    );
    let part = respond(
        &s,
        &Request::builder()
            .uri("gu://localhost/theme/titre.woff2")
            .header("Range", "bytes=0-1")
            .body(Vec::new())
            .unwrap(),
    );
    assert_eq!(part.status(), StatusCode::PARTIAL_CONTENT);
    assert_eq!(part.body().as_slice(), b"fo");
    assert_eq!(
        get("gu://localhost/theme/..%2Fsettings.json").status(),
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        get("gu://localhost/theme/absent.woff2").status(),
        StatusCode::NOT_FOUND
    );
}

#[test]
fn theme_previews_through_the_media_protocol() {
    use crate::protocol::respond;
    use tauri::http::{Request, StatusCode};
    let (_tmp, s) = state();
    let id = s.duplicate_theme("salon", "Apercu").unwrap();
    let dir = s.paths.themes_dir().join(&id);
    std::fs::write(dir.join("apercu.png"), b"png").unwrap();
    s.set_theme_value(&id, "preview", json!("apercu.png"))
        .unwrap();
    let get = |u: &str| respond(&s, &Request::builder().uri(u).body(Vec::new()).unwrap());
    // Not the active theme: its preview is still served.
    assert_eq!(
        get(&format!("gu://localhost/theme-preview/{id}")).status(),
        StatusCode::OK
    );
    assert_eq!(
        get("gu://localhost/theme-preview/salon").status(),
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        get("gu://localhost/theme-preview/..%2F..").status(),
        StatusCode::NOT_FOUND
    );
}

#[test]
fn a_busy_library_does_not_hold_the_screens() {
    let (_tmp, s) = state();
    let id = actraiser(&s);
    let s = Arc::new(s);
    // A long write, and a list that takes its time: the others are read meanwhile.
    let _writing = locked(&s.lib);
    let _slow = s.readers.get();
    let (tx, rx) = std::sync::mpsc::channel();
    let screens = s.clone();
    std::thread::spawn(move || {
        let games = screens.list_games(&GameQuery::default()).unwrap().len();
        let page = screens.game(id).unwrap().is_some();
        let _ = tx.send((games, page, screens.home_rows().unwrap().len()));
    });
    let (games, page, rows) = rx
        .recv_timeout(std::time::Duration::from_secs(20))
        .expect("a screen waited for a connection that is in use");
    assert!(games > 0 && page && rows > 0);
}

#[test]
fn what_is_written_is_read_at_once_and_kid_mode_holds_everywhere() {
    let (_tmp, s) = state();
    let id = actraiser(&s);
    let on = s.toggle_favorite(id).unwrap();
    // Each connection in turn.
    let readers: Vec<_> = (0..3).map(|_| s.readers.get()).collect();
    for lib in &readers {
        assert_eq!(lib.summary(id).unwrap().unwrap().favorite, on);
        assert!(!lib.restriction().kid_only);
    }
    drop(readers);
    s.restrict(gu_library::Restriction {
        kid_only: true,
        ..Default::default()
    });
    let readers: Vec<_> = (0..3).map(|_| s.readers.get()).collect();
    assert!(readers.iter().all(|lib| lib.restriction().kid_only));
}
