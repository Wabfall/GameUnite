//! Everything the commands, the media protocol and the game thread share.

use crate::events::{
    ModeChange, ModeView, PadChanged, QuotaView, ScrapeStatus, Screensaver, UiSettings,
};
use anyhow::Context;
use gu_app::cli::{launch_target, CliCommand};
use gu_app::credentials::{self as creds, KeyringSecrets, Secrets};
use gu_app::esde_sync::{self, FlushReport, ESDE_PROCESS};
use gu_app::home::load_home;
use gu_app::media_files::{copy_as_cover, media_root};
use gu_app::modes::{self, valid_code, CodeCheck, CodeGate};
use gu_app::pipeline::{load_sources, run_import, Sources};
use gu_app::play::{self, Ended, FailureKind, LaunchFailure, PlayConfig, Running, Started};
use gu_app::resolve::{self, EmulatorChoice};
use gu_app::scrape_run::{build_engine, run_next, JobResult, ScrapeCtx};
use gu_app::settings::{load_settings, save_settings, ScreensaverKind, Settings, UiMode};
use gu_core::{AppPaths, GameId, MediaKind};
use gu_events::{Event, Outcome};
use gu_launcher::RealEnv;
use gu_library::{
    CollectionRow, EditField, EditValue, GameDetail, GameFields, GameFilter, GameQuery,
    GameSummary, GenreCount, HomeRow, ImportReport, Library, ScrapeScope, SortBy, SystemRow,
};
use gu_media::ThumbCache;
use gu_scraper::engine::Engine;
use gu_scraper::http::{Http, ReqwestHttp};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex, MutexGuard, RwLock};
use std::time::{Duration, Instant};

/// What the media protocol asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Want {
    Kind(MediaKind),
    /// First present of fanart, screenshot, title screen, cover.
    Art,
}

/// The game being played.
struct Active {
    name: String,
    stop: Arc<AtomicBool>,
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
    active: Mutex<Option<Active>>,
    last_log: Mutex<Option<PathBuf>>,
    esde_waker: Mutex<Option<mpsc::Sender<()>>>,
    startup: Mutex<Option<CliCommand>>,
    start_hidden: AtomicBool,
    gate: Mutex<CodeGate>,
    pad: Mutex<Option<PadChanged>>,
    scrape: Mutex<ScrapeStatus>,
    /// Built on first use; dropped when the account or the settings change.
    scrape_engine: Mutex<Option<Engine>>,
    scrape_waker: Mutex<Option<mpsc::Sender<()>>>,
    secrets: Box<dyn Secrets>,
    http: Mutex<Option<Arc<dyn Http>>>,
}

fn locked<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl AppState {
    pub fn new(paths: AppPaths, home: PathBuf, settings: Settings) -> anyhow::Result<Self> {
        paths.ensure_dirs()?;
        let mut lib = Library::open(&paths.db_path()).context("opening the library")?;
        lib.set_restriction(modes::restriction(&settings));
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
            active: Mutex::new(None),
            last_log: Mutex::new(None),
            esde_waker: Mutex::new(None),
            startup: Mutex::new(None),
            start_hidden: AtomicBool::new(false),
            gate: Mutex::new(CodeGate::default()),
            pad: Mutex::new(None),
            scrape: Mutex::new(ScrapeStatus::default()),
            scrape_engine: Mutex::new(None),
            scrape_waker: Mutex::new(None),
            secrets: Box::new(KeyringSecrets),
            http: Mutex::new(None),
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

    pub fn settings(&self) -> Settings {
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
            start_hidden: self.start_hidden.load(Ordering::SeqCst),
            pause_interface: s.launch.pause_interface,
            mode: s.interface.mode.as_str().into(),
            screensaver_delay_min: s.screensaver.delay_min,
            show_hidden_games: s.library.show_hidden_games,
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
        let lib = locked(&self.lib);
        if lib.restriction().kid_only && !lib.is_visible(id)? {
            return Ok(None);
        }
        Ok(lib.game(id)?)
    }

    pub fn similar(&self, id: GameId) -> anyhow::Result<Vec<GameSummary>> {
        Ok(locked(&self.lib).similar(id, 16)?)
    }

    pub fn systems(&self) -> anyhow::Result<Vec<SystemRow>> {
        Ok(locked(&self.lib).systems()?)
    }

    pub fn collections(&self, include_hidden: bool) -> anyhow::Result<Vec<CollectionRow>> {
        let s = self.settings();
        let mut rows = locked(&self.lib).collections(include_hidden)?;
        if s.interface.mode == UiMode::Kid && !s.kid.collections.is_empty() {
            rows.retain(|c| s.kid.collections.contains(&c.name));
        }
        Ok(rows)
    }

    pub fn search(&self, text: &str, offset: u32, limit: u32) -> anyhow::Result<Vec<GameSummary>> {
        Ok(locked(&self.lib).search(text, offset, limit.min(500))?)
    }

    pub fn toggle_favorite(&self, id: GameId) -> anyhow::Result<bool> {
        let on = locked(&self.lib).toggle_favorite(id)?;
        self.wake_esde_writer();
        Ok(on)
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

    pub fn play_config(&self) -> PlayConfig {
        PlayConfig::from_settings(&self.settings(), &self.paths)
    }

    /// Prepares and starts a game; one at a time. `emulator`: for this launch only.
    pub fn begin(
        &self,
        id: GameId,
        emulator: Option<&str>,
    ) -> Result<(Running, Started), LaunchFailure> {
        let name = self
            .game(id)
            .ok()
            .flatten()
            .map(|d| d.summary.name)
            .unwrap_or_default();
        // Held while the game-start scripts run: a second launch waits for the slot.
        let mut active = locked(&self.active);
        if let Some(a) = active.as_ref() {
            return Err(LaunchFailure::new(
                id,
                &name,
                FailureKind::AlreadyRunning,
                a.name.clone(),
            ));
        }
        let src = self.sources();
        let target = {
            let lib = locked(&self.lib);
            resolve::prepare(&src, &lib, id, emulator, &RealEnv).map_err(|e| {
                let mut f = LaunchFailure::from_error(id, &name, &e);
                f.alternatives = resolve::alternatives(&src, &lib, id, None, &RealEnv);
                f
            })?
        };
        let (running, started) = play::start(&self.lib, &self.play_config(), target)?;
        *active = Some(Active {
            name: started.name.clone(),
            stop: running.stop_flag(),
        });
        Ok((running, started))
    }

    /// Waits for the game started by `begin`, then frees the slot and wakes the ES-DE writer.
    pub fn finish(&self, running: Running) -> Ended {
        let src = self.sources();
        let cfg = self.play_config();
        let id = running.id();
        let ended = running.wait(&self.lib, &cfg, |used| {
            let lib = locked(&self.lib);
            resolve::alternatives(&src, &lib, id, used, &RealEnv)
        });
        *locked(&self.last_log) = ended.log_path.as_ref().map(PathBuf::from);
        *locked(&self.active) = None;
        self.wake_esde_writer();
        ended
    }

    /// Exit combo: asks the running game to close. False when no game runs
    /// (or one is still starting).
    pub fn request_stop(&self) -> bool {
        let Ok(active) = self.active.try_lock() else {
            return false;
        };
        match active.as_ref() {
            Some(a) => {
                a.stop.store(true, Ordering::SeqCst);
                true
            }
            None => false,
        }
    }

    pub fn emulator_choice(&self, id: GameId) -> anyhow::Result<Option<EmulatorChoice>> {
        let src = self.sources();
        let lib = locked(&self.lib);
        resolve::emulator_choice(&src, &lib, id, &RealEnv)
    }

    pub fn set_game_emulator(&self, id: GameId, label: Option<&str>) -> anyhow::Result<()> {
        self.require_full()?;
        locked(&self.lib).set_game_emulator(id, label)?;
        self.wake_esde_writer();
        Ok(())
    }

    pub fn system_emulator_choice(&self, system: &str) -> anyhow::Result<Option<EmulatorChoice>> {
        let src = self.sources();
        let lib = locked(&self.lib);
        resolve::system_emulator_choice(&src, &lib, system, &RealEnv)
    }

    pub fn set_system_emulator(&self, system: &str, label: Option<&str>) -> anyhow::Result<()> {
        self.require_full()?;
        locked(&self.lib).set_system_emulator(system, label)?;
        self.wake_esde_writer();
        Ok(())
    }

    pub fn discs(&self, id: GameId) -> anyhow::Result<Vec<String>> {
        let src = self.sources();
        let lib = locked(&self.lib);
        resolve::discs(&src, &lib, id)
    }

    pub fn set_disc(&self, id: GameId, disc: Option<&str>) -> anyhow::Result<()> {
        self.require_full()?;
        Ok(locked(&self.lib).set_disc_choice(id, disc)?)
    }

    #[cfg(test)]
    pub fn set_secrets(&mut self, s: Box<dyn Secrets>) {
        self.secrets = s;
    }

    #[cfg(test)]
    pub fn set_http(&self, h: Arc<dyn Http>) {
        *locked(&self.http) = Some(h);
    }

    fn http(&self) -> anyhow::Result<Arc<dyn Http>> {
        let mut h = locked(&self.http);
        if h.is_none() {
            *h = Some(Arc::new(
                ReqwestHttp::new().map_err(|e| anyhow::anyhow!(e))?,
            ));
        }
        Ok(h.clone().expect("set"))
    }

    pub fn game_fields(&self, id: GameId) -> anyhow::Result<Option<GameFields>> {
        Ok(locked(&self.lib).game_fields(id)?)
    }

    pub fn edit_game(&self, id: GameId, field: EditField, value: EditValue) -> anyhow::Result<()> {
        self.edit(|l| l.edit_game(id, field, value))
    }

    pub fn reset_field(&self, id: GameId, field: EditField) -> anyhow::Result<()> {
        self.edit(|l| l.reset_field(id, field))
    }

    pub fn set_game_hidden(&self, id: GameId, hidden: bool) -> anyhow::Result<()> {
        self.edit(|l| l.set_hidden(id, hidden))
    }

    pub fn set_show_hidden_games(&self, on: bool) -> anyhow::Result<()> {
        self.require_full()?;
        let next = self.update_settings(|s| s.library.show_hidden_games = on)?;
        locked(&self.lib).set_restriction(gu_app::modes::restriction(&next));
        Ok(())
    }

    /// Another image of the game becomes its cover.
    pub fn cover_from(&self, id: GameId, kind: MediaKind) -> anyhow::Result<()> {
        self.require_full()?;
        let system = locked(&self.lib)
            .game(id)?
            .context("unknown game")?
            .summary
            .system_id;
        let root = media_root(
            &self.sources(),
            self.settings().esde.write_back,
            &self.paths.media_dir(),
            &system,
        );
        copy_as_cover(&mut locked(&self.lib), &root, id, kind)?;
        Ok(())
    }

    pub fn set_scrape_waker(&self, tx: mpsc::Sender<()>) {
        *locked(&self.scrape_waker) = Some(tx);
    }

    pub fn wake_scraper(&self) {
        if let Some(tx) = locked(&self.scrape_waker).as_ref() {
            let _ = tx.send(());
        }
    }

    /// Queues games; `overwrite` defaults to the setting. Refused outside Full mode.
    pub fn scrape(
        &self,
        scope: ScrapeScope,
        overwrite: Option<bool>,
        kinds: Option<Vec<MediaKind>>,
    ) -> anyhow::Result<usize> {
        let ow = overwrite.unwrap_or(self.settings().scraper.overwrite);
        let now = chrono::Utc::now().timestamp();
        let n = self.edit(|l| l.enqueue_scrape(&scope, ow, kinds.as_deref(), now))?;
        self.wake_scraper();
        Ok(n)
    }

    pub fn scrape_status(&self) -> ScrapeStatus {
        let mut st = locked(&self.scrape).clone();
        let now = chrono::Utc::now().timestamp();
        {
            let lib = locked(&self.lib);
            st.queued = lib.scrape_queue_len().unwrap_or(0);
            if let Ok(Some(q)) = lib.quota("screenscraper") {
                st.quota = Some(QuotaView {
                    used: q.used,
                    max: q.max,
                });
                st.waiting_until = q.blocked_until.filter(|b| *b > now);
            }
        }
        let s = self.settings();
        st.overwrite = s.scraper.overwrite;
        st.sources = s.scraper.sources.clone();
        st.account = creds::user(self.secrets.as_ref()).map(|c| c.id);
        st.has_dev = creds::dev(self.secrets.as_ref()).is_some();
        st
    }

    pub fn set_scrape_paused(&self, paused: bool) {
        locked(&self.scrape).paused = paused;
        self.wake_scraper();
    }

    pub fn clear_scrape(&self) -> anyhow::Result<usize> {
        self.require_full()?;
        let n = locked(&self.lib).clear_scrape_jobs()?;
        locked(&self.scrape).done = 0;
        Ok(n)
    }

    pub fn set_scraper_account(&self, login: &str, password: &str) -> anyhow::Result<()> {
        self.require_full()?;
        creds::set_user(self.secrets.as_ref(), login, password)?;
        *locked(&self.scrape_engine) = None;
        self.wake_scraper();
        Ok(())
    }

    pub fn set_scrape_overwrite(&self, on: bool) -> anyhow::Result<()> {
        self.require_full()?;
        self.update_settings(|s| s.scraper.overwrite = on)?;
        Ok(())
    }

    pub fn in_game(&self) -> bool {
        locked(&self.active).is_some()
    }

    /// The scraper may work now: not paused, not during a game, queue not empty, no quota wait.
    pub fn scrape_ready(&self, now: i64) -> bool {
        if locked(&self.scrape).paused || (self.in_game() && !self.settings().scraper.during_game) {
            return false;
        }
        let lib = locked(&self.lib);
        let blocked = lib
            .quota("screenscraper")
            .ok()
            .flatten()
            .and_then(|q| q.blocked_until)
            .is_some_and(|b| b > now);
        lib.scrape_queue_len().unwrap_or(0) > 0 && !blocked
    }

    /// Does the next job of the queue.
    pub fn scrape_step(&self, now: i64) -> anyhow::Result<JobResult> {
        let http = self.http()?;
        let s = self.settings();
        let mut engine = locked(&self.scrape_engine);
        if engine.is_none() {
            let (e, warnings) = build_engine(
                &s.scraper,
                http.clone(),
                &self.paths.scraper_cache_dir(),
                self.secrets.as_ref(),
            );
            for w in &warnings {
                tracing::warn!("scraper: {w}");
            }
            locked(&self.scrape).warnings = warnings;
            *engine = Some(e);
        }
        let current = {
            let l = locked(&self.lib);
            l.next_scrape_job()?
                .and_then(|j| l.summary(j.game_id).ok().flatten())
                .map(|g| g.name)
        };
        {
            let mut st = locked(&self.scrape);
            st.running = true;
            st.current = current;
        }
        let ctx = ScrapeCtx {
            settings: s.scraper.clone(),
            write_back: s.esde.write_back,
            sources: self.sources(),
            gu_media: self.paths.media_dir(),
            http,
        };
        let r = run_next(&ctx, engine.as_mut().expect("built"), &self.lib, now);
        drop(engine);
        let mut st = locked(&self.scrape);
        st.running = false;
        st.current = None;
        match &r {
            Ok(JobResult::Done(line)) => {
                st.done += 1;
                st.recent.insert(0, line.clone());
                st.recent.truncate(20);
                if !line.fields.is_empty() {
                    drop(st);
                    self.wake_esde_writer();
                }
            }
            Ok(JobResult::Empty) => st.done = 0,
            _ => {}
        }
        r
    }

    /// Edits are refused in Kiosk and Kid modes.
    fn require_full(&self) -> anyhow::Result<()> {
        if self.settings().interface.mode != UiMode::Full {
            anyhow::bail!("mode_locked");
        }
        Ok(())
    }

    /// Changes `settings.json` (saved first, then used).
    fn update_settings(&self, f: impl FnOnce(&mut Settings)) -> anyhow::Result<Settings> {
        let mut guard = self.settings.write().unwrap_or_else(|e| e.into_inner());
        let mut next = guard.clone();
        f(&mut next);
        save_settings(&self.paths.settings_path(), &next)?;
        *guard = next.clone();
        *locked(&self.scrape_engine) = None;
        Ok(next)
    }

    /// A library edit: refused outside Full mode, then the ES-DE writer is woken.
    fn edit<T>(&self, f: impl FnOnce(&mut Library) -> gu_library::Result<T>) -> anyhow::Result<T> {
        self.require_full()?;
        let out = f(&mut locked(&self.lib))?;
        self.wake_esde_writer();
        Ok(out)
    }

    pub fn create_collection(&self, name: &str) -> anyhow::Result<i64> {
        self.edit(|l| l.create_collection(name))
    }

    pub fn rename_collection(&self, id: i64, name: &str) -> anyhow::Result<()> {
        self.edit(|l| l.rename_collection(id, name))
    }

    pub fn delete_collection(&self, id: i64) -> anyhow::Result<()> {
        self.edit(|l| l.delete_collection(id))
    }

    pub fn set_in_collection(&self, id: i64, game: GameId, on: bool) -> anyhow::Result<()> {
        self.edit(|l| l.set_in_collection(id, game, on))
    }

    pub fn move_collection(&self, id: i64, delta: i32) -> anyhow::Result<()> {
        self.edit(|l| l.move_collection(id, delta))
    }

    pub fn set_collection_group(&self, id: i64, group: Option<&str>) -> anyhow::Result<()> {
        self.edit(|l| l.set_collection_group(id, group))
    }

    pub fn set_collection_hidden(&self, id: i64, hidden: bool) -> anyhow::Result<()> {
        self.edit(|l| l.set_collection_hidden(id, hidden))
    }

    pub fn save_filter(
        &self,
        name: &str,
        filter: &GameFilter,
        sort: SortBy,
    ) -> anyhow::Result<i64> {
        self.edit(|l| l.save_filter(name, filter, sort))
    }

    pub fn collection_groups(&self) -> anyhow::Result<Vec<String>> {
        Ok(locked(&self.lib).collection_groups()?)
    }

    pub fn genres(&self, q: &GameQuery) -> anyhow::Result<Vec<GenreCount>> {
        Ok(locked(&self.lib).genres(q)?)
    }

    pub fn mode_view(&self) -> ModeView {
        let s = self.settings();
        ModeView {
            mode: s.interface.mode.as_str().into(),
            has_code: !s.interface.code.is_empty(),
            locked_s: locked(&self.gate).locked_for(Instant::now()).unwrap_or(0),
        }
    }

    /// Leaving Kiosk or Kid mode needs the code; entering one without a code sets it.
    pub fn set_mode(&self, mode: UiMode, code: Option<Vec<String>>) -> anyhow::Result<ModeChange> {
        let s = self.settings();
        if s.interface.mode == mode {
            return Ok(ModeChange::Ok);
        }
        if s.interface.mode != UiMode::Full && !s.interface.code.is_empty() {
            let Some(given) = code.as_deref() else {
                return Ok(ModeChange::CodeRequired);
            };
            match locked(&self.gate).check(&s.interface.code, given, Instant::now()) {
                CodeCheck::Ok => {}
                CodeCheck::Wrong { left } => return Ok(ModeChange::Wrong { left }),
                CodeCheck::Locked { seconds } => return Ok(ModeChange::Locked { seconds }),
            }
        }
        let mut new_code = None;
        if mode != UiMode::Full && s.interface.code.is_empty() {
            match code {
                Some(c) if valid_code(&c) => new_code = Some(c),
                _ => return Ok(ModeChange::NewCode),
            }
        }
        let next = self.update_settings(|st| {
            st.interface.mode = mode;
            if let Some(c) = new_code {
                st.interface.code = c;
            }
        })?;
        locked(&self.lib).set_restriction(modes::restriction(&next));
        tracing::info!("mode: {}", mode.as_str());
        Ok(ModeChange::Ok)
    }

    /// A new code (Full mode only).
    pub fn set_code(&self, code: Vec<String>) -> anyhow::Result<()> {
        self.require_full()?;
        if !valid_code(&code) {
            anyhow::bail!("code_invalid");
        }
        self.update_settings(|s| s.interface.code = code)?;
        Ok(())
    }

    /// 40 games at random from the screensaver's source: with a video when asked (and if
    /// any), else with an illustration.
    pub fn screensaver(&self) -> anyhow::Result<Screensaver> {
        let cfg = self.settings().screensaver;
        let lib = locked(&self.lib);
        let mut q = GameQuery {
            sort: SortBy::Random,
            limit: 40,
            ..GameQuery::default()
        };
        if cfg.source == "favorites" {
            q.favorites_only = true;
        } else if let Some(name) = cfg.source.strip_prefix("collection:") {
            q.collection = lib
                .collections(true)?
                .into_iter()
                .find(|c| c.name == name)
                .map(|c| c.id);
        }
        if cfg.kind == ScreensaverKind::Video {
            let games = lib.list_games(&GameQuery {
                with_video: true,
                ..q.clone()
            })?;
            if !games.is_empty() {
                return Ok(Screensaver { video: true, games });
            }
        }
        let games = lib.list_games(&GameQuery {
            with_art: true,
            ..q
        })?;
        Ok(Screensaver {
            video: false,
            games,
        })
    }

    /// `screensaver-start` / `screensaver-end` scripts.
    pub fn screensaver_event(&self, start: bool) {
        let ev = if start {
            gu_events::Event::ScreensaverStart
        } else {
            gu_events::Event::ScreensaverEnd
        };
        for t in self.run_event(ev).toasts() {
            tracing::info!("screensaver script: {t}");
        }
    }

    /// Log of the last game that closed at once (launch error screen).
    pub fn last_log(&self) -> Option<PathBuf> {
        locked(&self.last_log).clone()
    }

    pub fn set_esde_waker(&self, tx: mpsc::Sender<()>) {
        *locked(&self.esde_waker) = Some(tx);
    }

    /// The last gamepad seen, so an interface opened after the pad still knows it.
    pub fn set_pad(&self, pad: PadChanged) {
        *locked(&self.pad) = Some(pad);
    }

    pub fn pad_state(&self) -> Option<PadChanged> {
        locked(&self.pad).clone()
    }

    pub fn wake_esde_writer(&self) {
        if let Some(tx) = locked(&self.esde_waker).as_ref() {
            let _ = tx.send(());
        }
    }

    /// Writes the queue to ES-DE, unless disabled or ES-DE is running.
    pub fn flush_esde(&self) -> anyhow::Result<FlushReport> {
        if !self.settings().esde.write_back {
            return Ok(FlushReport::default());
        }
        let src = self.sources();
        let running = gu_launcher::is_running(ESDE_PROCESS);
        let mut lib = locked(&self.lib);
        let mut report = esde_sync::flush(&mut lib, &src, running)?;
        let c = esde_sync::flush_collections(&mut lib, &src, running)?;
        report.collections = c.written + c.removed;
        report.waiting |= c.waiting;
        report.errors.extend(c.errors);
        Ok(report)
    }

    /// Scripts of an event without a game (startup, quit, library-updated).
    pub fn run_event(&self, ev: Event) -> Outcome {
        let timeout = Duration::from_secs(self.settings().events.timeout_s);
        gu_events::run(&self.paths.scripts_dir(), ev, None, &[], timeout)
    }

    /// The game of `--launch` / `--continue`.
    pub fn launch_id_for(&self, cmd: &CliCommand) -> anyhow::Result<GameId> {
        launch_target(&locked(&self.lib), cmd)
    }

    /// `--launch` / `--continue` given at startup: the window stays hidden until the game ends.
    pub fn set_startup(&self, cmd: Option<CliCommand>) {
        self.start_hidden.store(cmd.is_some(), Ordering::SeqCst);
        *locked(&self.startup) = cmd;
    }

    pub fn take_startup(&self) -> Option<CliCommand> {
        locked(&self.startup).take()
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

    #[cfg(windows)]
    #[test]
    fn launching_reports_a_broken_or_missing_emulator() {
        let (_tmp, s) = state();
        let id = actraiser(&s);
        // The fixture's retroarch.exe is an empty file: Windows cannot start it.
        let f = s.begin(id, None).err().unwrap();
        assert_eq!(f.kind, FailureKind::Failed, "{}", f.message);
        assert!(f.message.contains("starting"), "{}", f.message);
        // A command whose emulator has no find rule.
        s.set_game_emulator(id, Some("Snes9x (Standalone)"))
            .unwrap();
        let f = s.begin(id, None).err().unwrap();
        assert_eq!(f.kind, FailureKind::EmulatorNotFound);
        assert_eq!(f.alternatives, vec!["Snes9x - Current"]);
        assert!(!s.request_stop(), "nothing runs");
    }

    #[test]
    fn emulator_choices_through_the_state() {
        let (_tmp, s) = state();
        let id = actraiser(&s);
        let c = s.emulator_choice(id).unwrap().unwrap();
        assert_eq!(c.current.as_deref(), Some("Snes9x - Current"));
        assert_eq!(
            s.system_emulator_choice("snes")
                .unwrap()
                .unwrap()
                .options
                .len(),
            2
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
        let (_tmp, mut s) = state();
        let secrets = MemSecrets::default();
        set_dev(&secrets, "dev", "pw").unwrap();
        s.set_secrets(Box::new(secrets));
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
        let now = chrono::Utc::now().timestamp();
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
}
