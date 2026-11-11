//! Everything the commands and the media protocol share.

use crate::events::UiSettings;
use anyhow::{anyhow, Context};
use gu_app::home::load_home;
use gu_app::pipeline::{load_sources, run_import, Sources, PC_SYSTEM};
use gu_app::resolve::resolve_game;
use gu_app::settings::{load_settings, Settings};
use gu_core::{AppPaths, GameId, MediaKind};
use gu_launcher::{open_uri, spawn, RealEnv, Resolved};
use gu_library::{
    CollectionRow, GameDetail, GameQuery, GameSummary, HomeRow, ImportReport, Library, SystemRow,
};
use gu_media::ThumbCache;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, RwLock};

/// What the media protocol asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Want {
    Kind(MediaKind),
    /// First present of fanart, screenshot, title screen, cover.
    Art,
}

#[allow(clippy::large_enum_variant)]
pub enum LaunchPlan {
    Uri(String),
    Command(Resolved),
}

pub struct AppState {
    pub paths: AppPaths,
    home: PathBuf,
    settings: RwLock<Settings>,
    lib: Mutex<Library>,
    media_lib: Mutex<Library>,
    pub thumbs: ThumbCache,
    sources: Mutex<Option<Arc<Sources>>>,
    pub(crate) importing: AtomicBool,
}

fn locked<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl AppState {
    pub fn new(paths: AppPaths, home: PathBuf, settings: Settings) -> anyhow::Result<Self> {
        paths.ensure_dirs()?;
        let lib = Library::open(&paths.db_path()).context("opening the library")?;
        let media_lib =
            Library::open_read_only(&paths.db_path()).context("opening the library for media")?;
        Ok(Self {
            thumbs: ThumbCache::new(paths.thumbs_dir()),
            paths,
            home,
            settings: RwLock::new(settings),
            lib: Mutex::new(lib),
            media_lib: Mutex::new(media_lib),
            sources: Mutex::new(None),
            importing: AtomicBool::new(false),
        })
    }

    /// Real paths and `settings.json` (defaults when it is unreadable, with a warning).
    pub fn load(paths: AppPaths) -> anyhow::Result<Self> {
        let settings = load_settings(&paths.settings_path()).unwrap_or_else(|e| {
            tracing::warn!("settings.json ignored: {e:#}");
            Settings::default()
        });
        let home = dirs::home_dir().context("no home folder")?;
        Self::new(paths, home, settings)
    }

    fn settings(&self) -> Settings {
        self.settings
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// Full import (ES-DE + PC stores). `None` when another import is running.
    pub fn import_now(&self) -> anyhow::Result<Option<ImportReport>> {
        if self.importing.swap(true, Ordering::SeqCst) {
            return Ok(None);
        }
        let result = run_import(&self.paths, &self.settings(), &self.home);
        self.importing.store(false, Ordering::SeqCst);
        let (report, warnings) = result?;
        for w in warnings {
            tracing::warn!("import: {w}");
        }
        *locked(&self.sources) = None;
        Ok(Some(report))
    }

    pub fn ui_settings(&self) -> UiSettings {
        let s = self.settings();
        UiSettings {
            language: s.language,
            nintendo_confirm_east: s.input.nintendo_confirm_east,
        }
    }

    pub fn home_rows(&self) -> anyhow::Result<Vec<HomeRow>> {
        let (spec, warning) = load_home(&self.paths.home_path());
        if let Some(w) = warning {
            tracing::warn!("home.json ignored: {w}");
        }
        Ok(locked(&self.lib).home_rows(&spec, chrono::Utc::now().timestamp())?)
    }

    pub fn list_games(&self, q: &GameQuery) -> anyhow::Result<Vec<GameSummary>> {
        Ok(locked(&self.lib).list_games(q)?)
    }

    pub fn count_games(&self, q: &GameQuery) -> anyhow::Result<i64> {
        Ok(locked(&self.lib).count_games(q)?)
    }

    pub fn game(&self, id: GameId) -> anyhow::Result<Option<GameDetail>> {
        Ok(locked(&self.lib).game(id)?)
    }

    pub fn similar(&self, id: GameId) -> anyhow::Result<Vec<GameSummary>> {
        Ok(locked(&self.lib).similar(id, 16)?)
    }

    pub fn systems(&self) -> anyhow::Result<Vec<SystemRow>> {
        Ok(locked(&self.lib).systems()?)
    }

    pub fn collections(&self) -> anyhow::Result<Vec<CollectionRow>> {
        Ok(locked(&self.lib).collections()?)
    }

    pub fn search(&self, text: &str, offset: u32, limit: u32) -> anyhow::Result<Vec<GameSummary>> {
        Ok(locked(&self.lib).search(text, offset, limit.min(500))?)
    }

    pub fn toggle_favorite(&self, id: GameId) -> anyhow::Result<bool> {
        Ok(locked(&self.lib).toggle_favorite(id)?)
    }

    /// File behind a media request, read through the read-only connection.
    pub fn media_file(&self, id: GameId, want: Want) -> anyhow::Result<Option<PathBuf>> {
        let lib = locked(&self.media_lib);
        let kinds: &[MediaKind] = match want {
            Want::Kind(ref k) => std::slice::from_ref(k),
            Want::Art => &[
                MediaKind::Fanart,
                MediaKind::Screenshot,
                MediaKind::Titlescreen,
                MediaKind::Cover,
            ],
        };
        for kind in kinds {
            if let Some(p) = lib.media_path(id, *kind)? {
                return Ok(Some(p));
            }
        }
        Ok(None)
    }

    fn sources(&self) -> Arc<Sources> {
        let mut cached = locked(&self.sources);
        cached
            .get_or_insert_with(|| Arc::new(load_sources(&self.settings(), &self.home)))
            .clone()
    }

    /// Game name and how to start it, without starting anything.
    pub fn launch_plan(&self, id: GameId) -> anyhow::Result<(String, LaunchPlan)> {
        let d = self
            .game(id)?
            .ok_or_else(|| anyhow!("game {id} is not in the library"))?;
        let name = d.summary.name.clone();
        if d.summary.system_id == PC_SYSTEM {
            let uri = d.launch_uri.context("no launch URI")?;
            return Ok((name, LaunchPlan::Uri(uri)));
        }
        let src = self.sources();
        let lib = locked(&self.lib);
        let r = resolve_game(&src, &lib, &d.summary.system_id, &d.path, &RealEnv)?;
        Ok((name, LaunchPlan::Command(r)))
    }

    /// Starts the game; returns its name.
    pub fn launch(&self, id: GameId) -> anyhow::Result<String> {
        let (name, plan) = self.launch_plan(id)?;
        match plan {
            LaunchPlan::Uri(uri) => {
                open_uri(&uri).with_context(|| format!("opening {uri}"))?;
                tracing::info!("launch {name}: {uri}");
            }
            LaunchPlan::Command(r) => {
                spawn(&r).with_context(|| format!("starting {}", r.program.display()))?;
                tracing::info!("launch {name}: {}", r.command_line);
            }
        }
        Ok(name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gu_app::settings::PcGamesSettings;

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
        assert_eq!(s.collections().unwrap()[0].name, "Canapé");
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
        s.importing.store(true, Ordering::SeqCst);
        assert!(s.import_now().unwrap().is_none());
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

    #[test]
    fn launch_plan_resolves_like_es_de() {
        let (_tmp, s) = state();
        let (name, plan) = s.launch_plan(actraiser(&s)).unwrap();
        assert_eq!(name, "ActRaiser");
        match plan {
            LaunchPlan::Command(r) => assert!(
                r.program.ends_with(r"Emulators\RetroArch\retroarch.exe"),
                "{:?}",
                r.program
            ),
            LaunchPlan::Uri(u) => panic!("unexpected URI {u}"),
        }
        assert!(s.launch_plan(99_999).is_err());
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
}
