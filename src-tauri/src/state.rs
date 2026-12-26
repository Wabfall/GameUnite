//! Everything the commands, the media protocol and the game thread share.

use crate::events::{
    About, EventScripts, InputMap, ModeChange, ModeView, PadChanged, QuotaView, ScrapeStatus,
    Screensaver, ScriptReport, SettingsChanged, UiSettings,
};
use anyhow::{anyhow, bail, Context};
use gu_app::android::{IntentHost, IntentSignal};
use gu_app::cli::{launch_target, CliCommand};
use gu_app::credentials::{self as creds, Secrets};
use gu_app::esde_sync::{self, FlushReport, ESDE_PROCESS};
use gu_app::home::{load_home, reset_home, save_home};
use gu_app::media_files::{copy_as_cover, media_root};
use gu_app::modes::{self, valid_code, CodeCheck, CodeGate};
use gu_app::pipeline::{load_sources, load_sources_with, Sources};
use gu_app::play::{self, Ended, FailureKind, LaunchFailure, PlayConfig, Running, Started};
use gu_app::resolve::{self, EmulatorChoice};
use gu_app::scrape_run::{build_engine, run_next, JobResult, ScrapeCtx};
use gu_app::settings::{
    input_config, load_settings, save_settings, ScreensaverKind, Settings, UiMode,
};
use gu_app::settings_edit::{apply_setting, reset, Effect};
use gu_app::themes::{self, ThemeEntry, ThemeView};
use gu_core::{AppPaths, FsStorage, GameId, MediaKind, Storage};
use gu_events::{Event, Outcome};
use gu_input::{Btn, InputHandle, Nav, PadKind, REMAP_ACTIONS, REMAP_BUTTONS};
use gu_install::android::AndroidInstallHost;
use gu_launcher::{HostEnv, RealEnv};
use gu_library::{
    CollectionRow, EditField, EditValue, GameDetail, GameFields, GameFilter, GameQuality,
    GameQuery, GameSummary, GenreCount, HomeRow, HomeSpec, ImportReport, Library, ScrapeScope,
    SortBy, SystemEntry, SystemRow, SystemSource,
};
use gu_media::ThumbCache;
use gu_pads::sdl::PadSource;
use gu_scraper::engine::Engine;
use gu_scraper::http::{Http, ReqwestHttp};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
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

#[derive(Debug, Clone, PartialEq, serde::Serialize, ts_rs::TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export)]
pub enum InstallJob {
    Install {
        id: String,
    },
    Uninstall {
        id: String,
        keep_data: bool,
    },
    Guided {
        id: String,
        since: i64,
    },
    Core {
        core: String,
    },
    /// Android: `playStore`, `fdroid` or `apk` (the APK is downloaded and checked first).
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    Android {
        id: String,
        channel: String,
    },
}

/// Android: APKs that wait for "install unknown apps", asked once for all of them.
#[derive(Debug, Default)]
struct WaitingInstalls {
    jobs: Vec<InstallJob>,
    told: bool,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct InstallProgress {
    pub job: Option<InstallJob>,
    /// 0..1 while downloading, `None` otherwise.
    pub fraction: Option<f32>,
    pub queued: u32,
    /// Last finished job: `None` ok, else the error text.
    pub last_error: Option<String>,
}

impl InstallJob {
    /// The emulator's name, for a message.
    pub fn name(&self) -> String {
        let id = match self {
            Self::Install { id }
            | Self::Uninstall { id, .. }
            | Self::Guided { id, .. }
            | Self::Android { id, .. } => id,
            Self::Core { core } => return core.clone(),
        };
        gu_app::emulators::catalog()
            .entry(id)
            .map_or_else(|| id.clone(), |e| e.name.clone())
    }
}

impl InstallProgress {
    fn with_queued(mut self, queued: u32) -> Self {
        self.queued = queued;
        self
    }
}

/// The game being played.
struct Active {
    id: i64,
    name: String,
    /// "Close the game": always closes.
    stop: Arc<AtomicBool>,
    /// The exit combo; `None` (remote stream): the combo closes like `stop`.
    combo: Option<Arc<AtomicBool>>,
    session: i64,
    count_playtime: bool,
    started: i64,
    /// Android: set by `on_app_resumed` to end the intent session.
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    intent: Option<Arc<IntentSignal>>,
}

/// A blocking client is built on its own thread: reqwest refuses to start one inside the
/// asynchronous runtime of a Tauri command.
fn new_http_client() -> Option<Arc<dyn Http>> {
    ReqwestHttp::on_own_thread().map(|h| Arc::new(h) as Arc<dyn Http>)
}

/// The end-to-end tests keep credentials in memory instead of the platform keyring.
fn test_secrets(config_dir: &Path, allow_file_fallback: bool) -> Arc<dyn Secrets> {
    #[cfg(debug_assertions)]
    if std::env::var_os("GU_TEST_SECRETS").is_some() {
        return Arc::new(gu_app::credentials::MemSecrets::default());
    }
    gu_app::credentials::platform_secrets(config_dir, allow_file_fallback)
}

/// Swappable credential store: the Android Keystore bridge is only known once Tauri's plugin
/// layer is up, after `AppState` was built.
struct SecretsSlot(Mutex<Arc<dyn Secrets>>);

impl Secrets for SecretsSlot {
    fn get(&self, entry: &str) -> Option<String> {
        locked(&self.0).get(entry)
    }

    fn set(&self, entry: &str, value: &str) -> anyhow::Result<()> {
        locked(&self.0).set(entry, value)
    }

    fn delete(&self, entry: &str) -> anyhow::Result<()> {
        locked(&self.0).delete(entry)
    }

    fn set_file_fallback(&self, allow: bool) {
        locked(&self.0).set_file_fallback(allow);
    }
}

impl SecretsSlot {
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    fn replace(&self, secrets: Arc<dyn Secrets>) {
        *locked(&self.0) = secrets;
    }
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
    /// Asked while an import was running: it runs once more, the folders may have changed.
    import_again: AtomicBool,
    last_import: Mutex<Option<std::time::Instant>>,
    active: Mutex<Option<Active>>,
    last_log: Mutex<Option<PathBuf>>,
    esde_waker: Mutex<Option<mpsc::Sender<()>>>,
    startup: Mutex<Option<CliCommand>>,
    start_hidden: AtomicBool,
    gate: Mutex<CodeGate>,
    input: Mutex<Option<InputHandle>>,
    /// Unreadable files of the last import (Settings › Library).
    warnings: Mutex<Vec<String>>,
    pad: Mutex<Option<PadChanged>>,
    scrape: Mutex<ScrapeStatus>,
    /// Built on first use; rebuilt after the account or the settings change. Held for a whole
    /// job (downloads included): never lock it from a command.
    scrape_engine: Mutex<Option<Engine>>,
    /// The account or the settings changed: the next job builds a new engine.
    scrape_engine_stale: AtomicBool,
    scrape_waker: Mutex<Option<mpsc::Sender<()>>>,
    install_jobs: Mutex<VecDeque<InstallJob>>,
    waiting_installs: Mutex<WaitingInstalls>,
    install_waker: Mutex<Option<mpsc::Sender<()>>>,
    install_status: Mutex<InstallProgress>,
    downloads: Mutex<crate::downloads::Manager>,
    downloads_waker: Mutex<Option<mpsc::Sender<()>>>,
    secrets: Arc<SecretsSlot>,
    http: Mutex<Option<Arc<dyn Http>>>,
    /// The last finished game and its played seconds, for the link's status.
    last_session: Mutex<Option<(String, u64)>>,
    /// The play request a stream session will consume (R1).
    pub(crate) pending_plays: gu_app::remote_host::PendingPlays,
    /// The host server and its mDNS announcement, when the setting is on.
    pub(crate) remote: Mutex<Option<crate::remote::RunningHost>>,
    /// The local endpoint `gameunite --stream-session` talks to.
    pub(crate) local_session: Mutex<Option<gu_link::local::LocalHandle>>,
    /// Local game folders are watched; network roots are rescanned on a timer.
    rom_watch: Mutex<Option<gu_app::watch::Watcher>>,
    /// Android: the package-manager environment behind `androidpackage` find rules.
    host_env: Mutex<Option<Arc<dyn HostEnv>>>,
    /// Android: starts intents and reads usage stats.
    intent_host: Mutex<Option<Arc<dyn IntentHost>>>,
    /// Android: the system installer and the official store pages.
    android_install_host: Mutex<Option<Arc<dyn AndroidInstallHost>>>,
    /// Android: lists the installed apps (icons exported under the given media folder).
    android_apps: Mutex<Option<AppsSource>>,
    /// Android: how it sees the network towards a paired host.
    network_look: Mutex<Option<gu_app::network::Look>>,
    /// Where ROM folders are read: local files, or the Android SAF bridge.
    storage: Mutex<Arc<dyn Storage>>,
}

/// Lists the launchable apps and exports their icons under `<media dir>/android`.
pub(crate) type AppsSource =
    Arc<dyn Fn(&Path) -> Vec<gu_app::android_apps::AppEntry> + Send + Sync>;

/// The Android applicationId (`build.gradle.kts`); `select` drops it from the app list.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
const OWN_PACKAGE: &str = "app.gameunite";

fn locked<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Reads a frontend's library (`dir` is the install folder, a Pegasus metadata file or a
/// Playnite library folder).
pub(crate) fn frontend_snapshot(kind: gu_frontends::Kind, dir: &Path) -> gu_frontends::Snapshot {
    match kind {
        gu_frontends::Kind::RetroBat => gu_frontends::retrobat::read(dir),
        gu_frontends::Kind::LaunchBox => gu_frontends::launchbox::read(dir),
        gu_frontends::Kind::Pegasus => gu_frontends::pegasus::read(dir),
        gu_frontends::Kind::Playnite => gu_frontends::playnite::read(dir),
        gu_frontends::Kind::OpenEmu => gu_frontends::openemu::read(dir),
    }
}

/// A badge file name from the media site: no folder, no traversal.
pub(crate) fn valid_badge_name(name: &str) -> bool {
    !name.is_empty()
        && name.ends_with(".png")
        && !name.contains("..")
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
}

impl AppState {
    pub fn new(paths: AppPaths, home: PathBuf, settings: Settings) -> anyhow::Result<Self> {
        paths.ensure_dirs()?;
        let mut lib = Library::open(&paths.db_path()).context("opening the library")?;
        lib.set_restriction(modes::restriction(&settings));
        let media_lib =
            Library::open_read_only(&paths.db_path()).context("opening the library for media")?;
        let queue = gu_downloads::Queue::load(&crate::downloads::queue_path(&paths.config_dir));
        let download_paths = paths.clone();
        let secrets = test_secrets(&paths.config_dir, settings.secrets.allow_file_fallback);
        let state = Self {
            thumbs: ThumbCache::new(paths.thumbs_dir()),
            paths,
            home,
            settings: RwLock::new(settings),
            lib: Mutex::new(lib),
            media_lib: Mutex::new(media_lib),
            sources: Mutex::new(None),
            importing: AtomicBool::new(false),
            import_again: AtomicBool::new(false),
            last_import: Mutex::new(None),
            active: Mutex::new(None),
            last_log: Mutex::new(None),
            esde_waker: Mutex::new(None),
            startup: Mutex::new(None),
            start_hidden: AtomicBool::new(false),
            gate: Mutex::new(CodeGate::default()),
            input: Mutex::new(None),
            warnings: Mutex::new(Vec::new()),
            pad: Mutex::new(None),
            scrape: Mutex::new(ScrapeStatus::default()),
            scrape_engine: Mutex::new(None),
            scrape_engine_stale: AtomicBool::new(false),
            scrape_waker: Mutex::new(None),
            install_jobs: Mutex::new(VecDeque::new()),
            waiting_installs: Mutex::default(),
            install_waker: Mutex::new(None),
            install_status: Mutex::new(InstallProgress {
                job: None,
                fraction: None,
                queued: 0,
                last_error: None,
            }),
            downloads: Mutex::new(crate::downloads::Manager::production(queue, download_paths)),
            downloads_waker: Mutex::new(None),
            secrets: Arc::new(SecretsSlot(Mutex::new(secrets))),
            http: Mutex::new(None),
            last_session: Mutex::new(None),
            pending_plays: gu_app::remote_host::PendingPlays::default(),
            remote: Mutex::new(None),
            local_session: Mutex::new(None),
            rom_watch: Mutex::new(None),
            host_env: Mutex::new(None),
            android_apps: Mutex::new(None),
            network_look: Mutex::new(None),
            intent_host: Mutex::new(None),
            android_install_host: Mutex::new(None),
            storage: Mutex::new(Arc::new(FsStorage)),
        };
        state.resume_downloads();
        Ok(state)
    }

    /// Real paths and `settings.json` (defaults when it is unreadable, with a warning).
    pub fn load(paths: AppPaths) -> anyhow::Result<Self> {
        let settings = load_settings(&paths.settings_path()).unwrap_or_else(|e| {
            tracing::warn!("settings.json ignored: {e:#}");
            Settings::default()
        });
        let home = std::env::var_os("GAMEUNITE_HOME")
            .filter(|d| !d.is_empty())
            .map(PathBuf::from)
            .or_else(dirs::home_dir)
            .context("no home folder")?;
        let mut state = Self::new(paths, home, settings)?;
        state.http = Mutex::new(new_http_client());
        if locked(&state.http).is_none() {
            tracing::warn!("could not create the HTTP client");
        }
        state.run_system_migration();
        state.run_rom_dir_migration();
        Ok(state)
    }

    /// S1: once, turns the old single ROM folder into the main library root.
    fn run_rom_dir_migration(&self) {
        if !self.settings().library.roots.is_empty() {
            // Older setups added the same picked folder at each run: one copy is kept.
            if gu_app::roots::dedupe(&mut self.settings().library.clone()) {
                if let Err(e) = self.update_settings(|s| {
                    gu_app::roots::dedupe(&mut s.library);
                }) {
                    tracing::warn!("library roots dedupe: {e:#}");
                }
            }
            return;
        }
        let src = load_sources(&self.settings(), &self.home, &self.paths.systems_dir());
        let rom_root = src.rom_root.clone();
        // A clean PC has nothing to migrate: the first-run setup asks where the games are.
        if self.settings().rom_dir.is_none() && src.location.is_none() && !rom_root.is_dir() {
            return;
        }
        if let Err(e) = self.update_settings(|s| {
            gu_app::roots::migrate_rom_dir(&mut s.library, Some(&rom_root));
        }) {
            tracing::warn!("library roots migration: {e:#}");
        }
    }

    /// S0: once, turns an ES-DE setup's differences from the catalog into user overrides.
    fn run_system_migration(&self) {
        let settings = self.settings();
        if settings.systems.migrated_from_esde {
            return;
        }
        match gu_app::migrate_systems::migrate(&self.paths, &settings, &self.home) {
            Ok(lines) => {
                for line in &lines {
                    tracing::info!("systems migration: {line}");
                }
                if !lines.is_empty() {
                    locked(&self.warnings).extend(lines);
                }
                if let Err(e) = self.update_settings(|s| s.systems.migrated_from_esde = true) {
                    tracing::warn!("systems migration flag not saved: {e:#}");
                }
            }
            Err(e) => tracing::warn!("systems migration: {e:#}"),
        }
    }

    /// The platform credential store (or the test store).
    pub fn secrets(&self) -> &dyn Secrets {
        self.secrets.as_ref()
    }

    /// Android: package visibility for `androidpackage` find rules.
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    pub fn set_host_env(&self, env: Arc<dyn HostEnv>) {
        *locked(&self.host_env) = Some(env);
    }

    /// Android: how it sees the network towards a paired host.
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    pub fn set_network_look(&self, look: gu_app::network::Look) {
        *locked(&self.network_look) = Some(look);
    }

    /// The networks where the paired hosts answered.
    pub fn networks(&self) -> gu_app::network::Networks {
        let dir = self.paths.config_dir.join("remote");
        match locked(&self.network_look).clone() {
            Some(look) => gu_app::network::Networks::new(&dir, look),
            None => gu_app::network::Networks::of_this_computer(&dir),
        }
    }

    /// Android: the plugin that lists the installed apps.
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    pub fn set_android_apps_source(&self, source: AppsSource) {
        *locked(&self.android_apps) = Some(source);
    }

    /// Android: the plugin that starts intents and reads usage stats.
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    pub fn set_intent_host(&self, host: Arc<dyn IntentHost>) {
        *locked(&self.intent_host) = Some(host);
    }

    /// Android: the system installer and the store pages.
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    pub fn set_android_install_host(&self, host: Arc<dyn AndroidInstallHost>) {
        *locked(&self.android_install_host) = Some(host);
    }

    fn android_install_host(&self) -> Option<Arc<dyn AndroidInstallHost>> {
        locked(&self.android_install_host).clone()
    }

    /// Android: reads ROM folders through the Storage Access Framework.
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    pub fn set_storage(&self, storage: Arc<dyn Storage>) {
        *locked(&self.storage) = storage;
        *locked(&self.sources) = None;
    }

    pub fn storage(&self) -> Arc<dyn Storage> {
        locked(&self.storage).clone()
    }

    pub(crate) fn host_env(&self) -> Arc<dyn HostEnv> {
        locked(&self.host_env)
            .clone()
            .unwrap_or_else(|| Arc::new(RealEnv))
    }

    /// The app came back to the front: an emulator started by an intent has ended.
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    pub fn on_app_resumed(&self) {
        let intent = locked(&self.active)
            .as_ref()
            .and_then(|active| active.intent.clone());
        if let Some(intent) = intent {
            intent.resume();
        }
    }

    pub fn settings(&self) -> Settings {
        self.settings
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// Full import (ES-DE + PC stores). `None` when another import is running: that one starts
    /// over when it ends.
    pub fn import_now(&self) -> anyhow::Result<Option<ImportReport>> {
        if self.importing.swap(true, Ordering::SeqCst) {
            self.import_again.store(true, Ordering::SeqCst);
            return Ok(None);
        }
        let mut total: Option<ImportReport> = None;
        loop {
            self.import_again.store(false, Ordering::SeqCst);
            let result = self.import_once();
            *locked(&self.last_import) = Some(std::time::Instant::now());
            self.importing.store(false, Ordering::SeqCst);
            let mut report = result?;
            if let Some(before) = total {
                report.added += before.added;
                report.updated += before.updated;
                report.removed += before.removed;
            }
            if !self.import_again.load(Ordering::SeqCst)
                || self.importing.swap(true, Ordering::SeqCst)
            {
                return Ok(Some(report));
            }
            total = Some(report);
        }
    }

    pub fn import_running(&self) -> bool {
        self.importing.load(Ordering::SeqCst)
    }

    /// Android stops the folder watcher with the app: back in front, the ROM folders are read
    /// again, unless that was just done.
    pub fn rescan_due(&self) -> bool {
        const EVERY: std::time::Duration = std::time::Duration::from_secs(60);
        !self.import_running()
            && !self.is_playing()
            && locked(&self.last_import).is_some_and(|at| at.elapsed() >= EVERY)
    }

    fn import_once(&self) -> anyhow::Result<ImportReport> {
        self.refresh_tool_lists();
        let pc = self.settings().pc_games;
        if pc.steam && pc.show_owned && creds::steam_key(self.secrets.as_ref()).is_some() {
            let now = chrono::Utc::now().timestamp();
            if gu_app::stores::needs_refresh(&self.paths.cache_dir, now) {
                if let (Some(id), Ok(http)) = (
                    gu_app::stores::steam_id(pc.steam_id.as_deref()),
                    self.http(),
                ) {
                    if let Err(e) = gu_app::stores::refresh_steam(
                        &self.paths.cache_dir,
                        self.secrets.as_ref(),
                        http.as_ref(),
                        &id,
                        now,
                    ) {
                        tracing::warn!("Steam owned games: {e}");
                    }
                }
            }
        }
        let settings = self.settings();
        let http = self.http().ok();
        let apps = self.android_app_entries(&settings);
        let result = gu_app::pipeline::run_import_with_steam(
            &self.paths,
            &settings,
            &self.home,
            http.as_deref(),
            self.storage(),
            &apps,
        );
        let (report, warnings) = result?;
        for w in &warnings {
            tracing::warn!("import: {w}");
        }
        *locked(&self.warnings) = warnings;
        *locked(&self.sources) = None;
        self.sync_remote_hosts();
        Ok(report)
    }

    /// Android: the installed apps the import lists (empty elsewhere or when the setting is off).
    fn android_app_entries(&self, settings: &Settings) -> Vec<gu_app::android_apps::AppEntry> {
        if !cfg!(target_os = "android")
            || !(settings.android_apps.games || settings.android_apps.all_apps)
        {
            return Vec::new();
        }
        let Some(source) = locked(&self.android_apps).clone() else {
            return Vec::new();
        };
        let entries = source(&self.paths.media_dir());
        let emulators = gu_app::android_apps::emulator_packages(&self.sources().rules);
        gu_app::android_apps::select(&entries, &settings.android_apps, &emulators, OWN_PACKAGE)
    }

    /// Takes the games of the hosts that are not paired any more out of the library.
    pub fn drop_unpaired_games(&self) {
        let dir = self.paths.config_dir.join("remote");
        let Some(hosts) = gu_app::remote_client::paired_ids(&dir) else {
            return;
        };
        let now = chrono::Utc::now().timestamp();
        match locked(&self.lib).keep_remote_hosts(&hosts, now) {
            Ok(0) => {}
            Ok(n) => tracing::info!("{n} games of hosts not paired any more left the library"),
            Err(e) => tracing::warn!("games of hosts not paired any more: {e:#}"),
        }
    }

    /// Hosts paired from this client: their games enter the library; an unreachable host
    /// changes nothing.
    pub fn sync_remote_hosts(&self) {
        self.drop_unpaired_games();
        let dir = self.paths.config_dir.join("remote");
        let hosts = gu_app::remote_client::load_hosts(&dir);
        if hosts.is_empty() {
            return;
        }
        let now = chrono::Utc::now().timestamp();
        // The library is locked for each write only: held during the downloads, it left the
        // interface without a single game until every image of the host had arrived.
        let mut store = |id: &str, games: &[gu_library::RemoteGame]| {
            let mut lib = locked(&self.lib);
            // Forgotten while its images were on their way.
            if gu_app::remote_client::paired_ids(&dir)
                .is_some_and(|ids| !ids.iter().any(|h| h == id))
            {
                anyhow::bail!("not paired any more");
            }
            Ok(lib.sync_remote(id, games, now)?)
        };
        let networks = self.networks();
        let synced = gu_app::remote_client::sync_hosts(
            &mut store,
            &self.paths.media_dir(),
            &hosts,
            self.secrets.as_ref(),
        );
        for (host, out) in hosts.iter().zip(synced) {
            if let (None, Ok(addr)) = (&out.error, host.socket_addr()) {
                networks.answered(&host.id, addr.ip());
            }
            match out.error {
                Some(e) => tracing::warn!("remote host {}: {e}", out.host),
                None => tracing::info!(
                    "remote host {}: {} added, {} merged, {} updated, {} missing",
                    out.host,
                    out.report.added,
                    out.report.merged,
                    out.report.updated,
                    out.report.missing
                ),
            }
        }
    }

    pub fn stores_status(&self) -> crate::commands::StoresStatus {
        let s = self.settings();
        let cache = &self.paths.cache_dir;
        let steam_dir = gu_pcgames::platform::steam_dir().unwrap_or_default();
        crate::commands::StoresStatus {
            steam_connected: creds::steam_key(self.secrets.as_ref()).is_some(),
            steam_id: gu_app::stores::steam_id(s.pc_games.steam_id.as_deref()),
            steam_refreshed_at: gu_app::stores::refreshed_at(cache),
            steam_owned: gu_app::stores::owned_cached(cache, &steam_dir).len(),
            gog_galaxy: gu_pcgames::platform::galaxy_db().is_file(),
            legendary: gu_pcgames::platform::legendary_metadata_dirs()
                .iter()
                .any(|d| d.is_dir()),
            epic_connected: gu_app::store_auth::epic_connected(&self.paths),
            gog_connected: gu_app::store_auth::gog_connected(&self.paths),
        }
    }

    /// Saves the key, asks Steam once; a wrong key or a private profile is not kept.
    /// Connects Steam with a Web API key. `account` (a profile link, a SteamID64 or a custom
    /// name) is needed only when no Steam client is signed in on this machine; it is kept as
    /// `pcGames.steamId`.
    pub fn steam_connect(&self, key: &str, account: Option<&str>) -> anyhow::Result<usize> {
        if let Some(account) = account.map(str::trim).filter(|a| !a.is_empty()) {
            let http = self.http()?;
            let id = gu_app::stores::resolve_steam_account(http.as_ref(), key, account)?;
            self.update_settings(|s| s.pc_games.steam_id = Some(id))?;
        }
        let id = gu_app::stores::steam_id(self.settings().pc_games.steam_id.as_deref())
            .ok_or_else(|| {
                anyhow!("no Steam account found: sign in to Steam on this computer, or give your Steam profile")
            })?;
        creds::set_steam_key(self.secrets.as_ref(), key)?;
        let http = self.http()?;
        match gu_app::stores::refresh_steam(
            &self.paths.cache_dir,
            self.secrets.as_ref(),
            http.as_ref(),
            &id,
            chrono::Utc::now().timestamp(),
        ) {
            Ok(n) => {
                *locked(&self.sources) = None;
                Ok(n)
            }
            Err(e) => {
                let _ = creds::set_steam_key(self.secrets.as_ref(), "");
                Err(e)
            }
        }
    }

    pub fn steam_disconnect(&self) -> anyhow::Result<()> {
        gu_app::stores::disconnect_steam(&self.paths.cache_dir, self.secrets.as_ref())?;
        *locked(&self.sources) = None;
        Ok(())
    }

    fn tool_id(store: gu_pcgames::Store) -> anyhow::Result<&'static str> {
        match store {
            gu_pcgames::Store::Epic => Ok("legendary"),
            gu_pcgames::Store::Gog => Ok("gogdl"),
            _ => anyhow::bail!("sign-in is for Epic and GOG only"),
        }
    }

    /// The tool of a store, installed from the catalogue when needed.
    pub fn store_tool(&self, store: gu_pcgames::Store) -> anyhow::Result<PathBuf> {
        let id = Self::tool_id(store)?;
        let http = self.http()?;
        gu_app::store_auth::ensure_tool(&self.paths, http.as_ref(), id)
    }

    /// Exchanges an authorization code for the tool's tokens. The tools answer with the
    /// tokens: only their error text (never the tokens) is passed on.
    pub fn store_connect_code(&self, store: gu_pcgames::Store, code: &str) -> anyhow::Result<()> {
        let code = gu_app::store_auth::clean_code(code);
        if code.len() < 8 {
            anyhow::bail!("that authorization code looks too short");
        }
        let tool = self.store_tool(store)?;
        let out = gu_app::store_auth::auth_command(store, &tool, &code, &self.paths)
            .output()
            .map_err(|e| anyhow::anyhow!("running {}: {e}", tool.display()))?;
        if !out.status.success() {
            let stderr = String::from_utf8_lossy(&out.stderr);
            let stdout = String::from_utf8_lossy(&out.stdout);
            let text: String = stdout
                .lines()
                .chain(stderr.lines())
                .filter(|l| !l.trim().is_empty())
                .rev()
                .take(3)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect::<Vec<_>>()
                .join("\n");
            anyhow::bail!("sign-in failed: {text}");
        }
        *locked(&self.sources) = None;
        gu_app::stores::forget_tools(&self.paths.cache_dir);
        gu_app::stores::forget_updates(&self.paths.cache_dir);
        self.refresh_tool_lists();
        Ok(())
    }

    pub fn store_disconnect(&self, store: gu_pcgames::Store) -> anyhow::Result<()> {
        let id = Self::tool_id(store)?;
        let tool = gu_app::store_auth::tool_exe(&self.paths, id);
        gu_app::store_auth::disconnect(store, tool.as_deref(), &self.paths)?;
        *locked(&self.sources) = None;
        Ok(())
    }

    /// Refreshes the cached Legendary / Heroic answers (same lifetime as the Steam list).
    /// Best effort: the import still runs on the last cache.
    pub fn refresh_tool_lists(&self) {
        let now = chrono::Utc::now().timestamp();
        let cache = &self.paths.cache_dir;
        if !gu_app::stores::tools_need_refresh(cache, now) {
            return;
        }
        let pc = self.settings().pc_games;
        if pc.epic {
            if let Some(exe) = gu_app::store_auth::tool_exe(&self.paths, "legendary") {
                let config = gu_app::store_auth::legendary_config(&self.paths);
                if let Err(e) = gu_app::stores::refresh_legendary(cache, &exe, &config, now) {
                    tracing::warn!("Legendary library: {e}");
                    return;
                }
            }
        }
        if pc.gog {
            if let Err(e) = gu_app::stores::cache_heroic_gog(cache) {
                tracing::debug!("Heroic GOG installs: {e}");
            }
        }
        if let Err(e) = gu_app::stores::stamp_tools(cache, now) {
            tracing::warn!("saving the tools stamp: {e}");
        }
        if gu_app::stores::updates_need_refresh(cache, now) {
            if pc.epic {
                if let Some(exe) = gu_app::store_auth::tool_exe(&self.paths, "legendary") {
                    let config = gu_app::store_auth::legendary_config(&self.paths);
                    if let Err(e) =
                        gu_app::stores::refresh_legendary_updates(cache, &exe, &config, now)
                    {
                        tracing::warn!("Legendary updates: {e}");
                    }
                }
            }
            if pc.gog {
                if let Some(exe) = gu_app::store_auth::tool_exe(&self.paths, "gogdl") {
                    let auth = gu_app::store_auth::gogdl_auth_file(&self.paths);
                    if let Err(e) = gu_app::stores::refresh_gog_updates(cache, &exe, &auth, now) {
                        tracing::warn!("gogdl updates: {e}");
                    }
                }
            }
        }
    }

    pub fn install_store_game(&self, id: GameId) -> anyhow::Result<()> {
        self.install_game(id)
    }

    /// Queues an owned store game and opens its client's install window (or waits for a
    /// client that only opens). S4's `install_store_game` is now an alias of this.
    pub fn install_game(&self, id: GameId) -> anyhow::Result<()> {
        self.queue_game(id, false)
    }

    /// Queues the update of an installed Epic / GOG game (D2).
    pub fn update_game(&self, id: GameId) -> anyhow::Result<()> {
        self.queue_game(id, true)
    }

    fn queue_game(&self, id: GameId, update: bool) -> anyhow::Result<()> {
        use gu_downloads::{Backend, State};
        let p = locked(&self.lib)
            .launch_prefs(id)?
            .ok_or_else(|| anyhow!("game {id} is not in the library"))?;
        if p.system_id != gu_app::pipeline::PC_SYSTEM {
            bail!("{} is not a store game", p.name);
        }
        if p.installed && !update {
            return Ok(());
        }
        if update && !p.path.starts_with("epic:") && !p.path.starts_with("gog:") {
            bail!("{} updates through its own store", p.name);
        }
        let prefix = p.path.split(':').next().unwrap_or_default();
        let backend = match prefix {
            "steam" => Backend::Steam,
            "ubisoft" | "ea" | "battlenet" | "xbox" => Backend::Client,
            "epic" => {
                self.store_tool(gu_pcgames::Store::Epic)?;
                Backend::Legendary
            }
            "gog" => {
                self.store_tool(gu_pcgames::Store::Gog)?;
                Backend::Gogdl
            }
            _ => bail!("{} cannot be installed from GameUnite yet", p.name),
        };
        let appid = p.path.split(':').nth(1).unwrap_or_default();
        let install_uri = if update {
            None
        } else {
            p.install_uri
                .clone()
                .or_else(|| (prefix == "steam").then(|| format!("steam://install/{appid}")))
        };
        let spec = crate::downloads::StartSpec {
            key: p.path.clone(),
            name: p.name.clone(),
            backend,
            install_uri,
            update,
        };
        let now = chrono::Utc::now().timestamp();
        let started = {
            let mut m = locked(&self.downloads);
            // A failed entry can be retried; a running one is queued once.
            if matches!(
                m.queue.get(&p.path).map(|d| &d.state),
                Some(State::Failed { .. })
            ) {
                m.remove(&p.path);
            }
            m.start(&spec, now).map_err(anyhow::Error::msg)?
        };
        if started {
            self.save_downloads();
            self.wake_downloads();
        }
        Ok(())
    }

    pub fn downloads(&self) -> gu_downloads::Queue {
        locked(&self.downloads).queue.clone()
    }

    pub fn downloads_active(&self) -> bool {
        !locked(&self.downloads).queue.items.is_empty()
    }

    /// A game is running (the downloads thread pauses tool downloads).
    pub fn is_playing(&self) -> bool {
        locked(&self.active).is_some()
    }

    pub fn pause_tool_downloads_for_game(&self) {
        if locked(&self.downloads).pause_tools_for_game() {
            self.save_downloads();
        }
    }

    pub fn resume_tool_downloads_after_game(&self) {
        if locked(&self.downloads).resume_tools_after_game(chrono::Utc::now().timestamp()) {
            self.save_downloads();
            self.wake_downloads();
        }
    }

    pub fn pause_downloads_while_playing(&self) -> bool {
        self.settings().pc_games.pause_while_playing
    }

    pub fn move_download_to_front(&self, key: &str) {
        locked(&self.downloads).move_to_front(key);
        self.save_downloads();
        self.wake_downloads();
    }

    /// D1: the line goes, the store's own download continues.
    pub fn remove_download(&self, key: &str) {
        locked(&self.downloads).remove(key);
        self.save_downloads();
        self.wake_downloads();
    }

    /// One tick: true when the queue changed, and the keys that just finished with their names.
    /// The tool updated the game: its cache entry no longer reports an update.
    pub fn mark_store_updated(&self, key: &str) {
        gu_app::stores::mark_updated(&self.paths.cache_dir, key);
    }

    pub fn tick_downloads(&self, now: i64) -> (bool, Vec<(String, String)>) {
        let mut m = locked(&self.downloads);
        let before = m.queue.clone();
        let finished = m.tick(now);
        let changed = m.queue != before;
        let names: Vec<(String, String)> = finished
            .iter()
            .map(|key| {
                let name = m
                    .queue
                    .completed
                    .iter()
                    .find(|d| &d.key == key)
                    .map(|d| d.name.clone())
                    .unwrap_or_default();
                (key.clone(), name)
            })
            .collect();
        drop(m);
        if changed {
            self.save_downloads();
        }
        (changed, names)
    }

    pub fn pause_download(&self, key: &str) {
        locked(&self.downloads).pause(key);
        self.save_downloads();
        self.wake_downloads();
    }

    pub fn resume_download(&self, key: &str) {
        locked(&self.downloads).resume_one(key, chrono::Utc::now().timestamp());
        self.save_downloads();
        self.wake_downloads();
    }

    fn save_downloads(&self) {
        let path = crate::downloads::queue_path(&self.paths.config_dir);
        if let Err(e) = locked(&self.downloads).queue.save(&path) {
            tracing::warn!("saving the downloads: {e}");
        }
    }

    fn resume_downloads(&self) {
        use gu_downloads::State;
        let items = self.downloads().items;
        let mut m = locked(&self.downloads);
        for d in items {
            if matches!(
                d.state,
                State::Queued | State::WaitingForClient | State::Running
            ) {
                m.resume(&d);
            }
        }
    }

    /// `Manage in Steam` opens Steam's downloads page; the other clients have no such page.
    pub fn manage_download(&self, key: &str) -> anyhow::Result<()> {
        match self.downloads().get(key).map(|d| d.backend) {
            Some(gu_downloads::Backend::Steam) => {
                gu_launcher::spawn::open_uri("steam://open/downloads")?;
                Ok(())
            }
            Some(_) => Ok(()),
            None => bail!("unknown download {key}"),
        }
    }

    /// Steam's library with the most free space (size unknown: Steam knows it, not the
    /// manifest before the install); clients choose their own folder.
    pub fn install_target(&self, id: GameId) -> anyhow::Result<crate::downloads::InstallTarget> {
        let p = locked(&self.lib)
            .launch_prefs(id)?
            .ok_or_else(|| anyhow!("game {id} is not in the library"))?;
        if p.system_id != gu_app::pipeline::PC_SYSTEM {
            bail!("{} is not a store game", p.name);
        }
        if p.path.starts_with("steam:") {
            let steam = gu_pcgames::platform::steam_dir()
                .ok_or_else(|| anyhow!("the Steam client was not found"))?;
            let best = gu_pcgames::steam::library_dirs(&steam)
                .into_iter()
                .filter_map(|lib| gu_app::disks::free_space(&lib).map(|free| (lib, free)))
                .max_by_key(|(_, free)| *free);
            let (folder, free) = best.unwrap_or((steam, 0));
            return Ok(crate::downloads::InstallTarget {
                size: None,
                folder: folder.display().to_string(),
                free: Some(free),
            });
        }
        let (store, app) = match p.path.split_once(':') {
            Some(("epic", app)) => (gu_pcgames::Store::Epic, app),
            Some(("gog", app)) => (gu_pcgames::Store::Gog, app),
            _ => {
                return Ok(crate::downloads::InstallTarget {
                    size: None,
                    folder: String::new(),
                    free: None,
                })
            }
        };
        let dirs = self.settings().pc_games.library_dirs;
        let folder = gu_app::pc_library::dir_for(&dirs, store);
        let _ = gu_app::pc_library::ensure_dir(&folder);
        let size = match store {
            gu_pcgames::Store::Epic => {
                let id = Self::tool_id(store)?;
                gu_app::store_auth::tool_exe(&self.paths, id).and_then(|exe| {
                    gu_app::pc_library::epic_size(
                        &exe,
                        &gu_app::store_auth::legendary_config(&self.paths),
                        app,
                    )
                    .ok()
                    .flatten()
                })
            }
            _ => {
                let id = Self::tool_id(store)?;
                gu_app::store_auth::tool_exe(&self.paths, id).and_then(|exe| {
                    gu_app::pc_library::gog_info(
                        &exe,
                        &gu_app::store_auth::gogdl_auth_file(&self.paths),
                        app,
                    )
                    .ok()
                    .and_then(|i| i.size)
                })
            }
        };
        Ok(crate::downloads::InstallTarget {
            size,
            folder: folder.display().to_string(),
            free: gu_app::disks::free_space(&folder),
        })
    }

    /// Changes the folder the next installs of a store go to.
    pub fn set_library_dir(&self, store: gu_pcgames::Store, folder: &str) -> anyhow::Result<()> {
        let dir = PathBuf::from(folder);
        gu_app::pc_library::ensure_dir(&dir)?;
        self.change_settings(|s| s.pc_games.library_dirs.set(store, dir))?;
        Ok(())
    }

    /// Uninstalls from GameUnite: Steam's own uninstaller, Legendary/gogdl for tool installs,
    /// else the store's page.
    pub fn uninstall_game(&self, id: GameId) -> anyhow::Result<()> {
        let p = locked(&self.lib)
            .launch_prefs(id)?
            .ok_or_else(|| anyhow!("game {id} is not in the library"))?;
        let appid = p.path.split(':').nth(1).unwrap_or_default();
        if let Some(app) = p.path.strip_prefix("epic:") {
            self.tool_uninstall(gu_pcgames::Store::Epic, app)?;
            *locked(&self.sources) = None;
            return Ok(());
        }
        if let Some(app) = p.path.strip_prefix("gog:") {
            self.tool_uninstall(gu_pcgames::Store::Gog, app)?;
            *locked(&self.sources) = None;
            return Ok(());
        }
        let uri = if p.path.starts_with("steam:") {
            format!("steam://uninstall/{appid}")
        } else {
            p.install_uri
                .clone()
                .or_else(|| p.launch_uri.clone())
                .ok_or_else(|| anyhow!("uninstall {} from its store", p.name))?
        };
        gu_launcher::spawn::open_uri(&uri)?;
        Ok(())
    }

    /// `legendary uninstall <app> -y`, or the gogdl install folder removed.
    fn tool_uninstall(&self, store: gu_pcgames::Store, app: &str) -> anyhow::Result<()> {
        let id = Self::tool_id(store)?;
        let exe = gu_app::store_auth::tool_exe(&self.paths, id)
            .ok_or_else(|| anyhow!("{id} is not installed"))?;
        match store {
            gu_pcgames::Store::Epic => {
                let out = std::process::Command::new(&exe)
                    .args(["uninstall", app, "-y"])
                    .env(
                        "LEGENDARY_CONFIG_PATH",
                        gu_app::store_auth::legendary_config(&self.paths),
                    )
                    .output()?;
                if !out.status.success() {
                    anyhow::bail!("{}", String::from_utf8_lossy(&out.stderr).trim());
                }
                Ok(())
            }
            _ => {
                let auth = gu_app::store_auth::gogdl_auth_file(&self.paths);
                let info = gu_app::pc_library::gog_info(&exe, &auth, app)?;
                let dirs = self.settings().pc_games.library_dirs;
                let library = gu_app::pc_library::dir_for(&dirs, store);
                let folder = info
                    .folder
                    .ok_or_else(|| anyhow!("gogdl does not know where {app} is installed"))?;
                let dir = library.join(folder);
                if dir.parent() != Some(library.as_path()) {
                    anyhow::bail!("refusing to delete {}", dir.display());
                }
                std::fs::remove_dir_all(&dir)?;
                Ok(())
            }
        }
    }

    pub fn set_downloads_waker(&self, tx: mpsc::Sender<()>) {
        *locked(&self.downloads_waker) = Some(tx);
    }

    pub fn wake_downloads(&self) {
        if let Some(tx) = locked(&self.downloads_waker).as_ref() {
            let _ = tx.send(());
        }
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
        let (mut spec, warning) = load_home(&self.paths.home_path());
        if let Some(w) = warning {
            tracing::warn!("home.json ignored: {w}");
        }
        let shapes = self.theme_view().theme.shapes;
        for r in &mut spec.rows {
            if r.shape.is_none() {
                r.shape = shapes.get(&r.kind).copied();
            }
        }
        let now = chrono::Utc::now().timestamp();
        let mut rows = locked(&self.lib).home_rows(&spec, now)?;
        if let Some(pos) = rows.iter().position(|r| r.kind == "cheevos_in_progress") {
            match self.cheevos_home_row(&rows[pos]) {
                Some(filled) => rows[pos] = filled,
                None => {
                    rows.remove(pos);
                }
            }
        }
        Ok(rows)
    }

    /// The "achievements in progress" row: started, unfinished games known locally.
    fn cheevos_home_row(&self, row: &HomeRow) -> Option<HomeRow> {
        let (user, key) = creds::get_ra_account(self.secrets.as_ref())?;
        let http = self.http().ok()?;
        let cache = gu_cheevos::cache::Cache::new(self.paths.cache_dir.join("cheevos"));
        let progress = cache.completion(http.as_ref(), &user, &key, false).ok()?;
        let show_hidden = self.settings().library.show_hidden_games;
        let lib = locked(&self.lib);
        let local = lib.ra_games().ok()?;
        let ids = gu_app::home::cheevos_rows(&progress, &local);
        let mut out = row.clone();
        out.games = ids
            .into_iter()
            .filter_map(|id| lib.summary(id).ok().flatten())
            .filter(|g| show_hidden || !g.hidden)
            .collect();
        (!out.games.is_empty()).then_some(out)
    }

    /// The RetroAchievements user name, when the account is set.
    pub fn cheevos_account(&self) -> Option<String> {
        creds::get_ra_account(self.secrets.as_ref()).map(|(user, _)| user)
    }

    /// Logs in with the password (never stored), keeps the token and the web API key.
    pub fn cheevos_login(&self, user: &str, key: &str, password: &str) -> anyhow::Result<()> {
        let http = self.http()?;
        gu_app::cheevos::login(self.secrets.as_ref(), http.as_ref(), user, key, password)
    }

    pub fn cheevos_logout(&self) -> anyhow::Result<()> {
        creds::clear_ra(self.secrets.as_ref())
    }

    /// Achievements of a library game; `None` when no emulator is configured for it.
    pub fn game_cheevos(
        &self,
        id: GameId,
        force: bool,
    ) -> anyhow::Result<Option<gu_cheevos::api::GameProgress>> {
        if creds::get_ra_account(self.secrets.as_ref()).is_none() {
            return Ok(None);
        }
        let src = self.sources();
        let env = self.host_env();
        let target = {
            let lib = locked(&self.lib);
            match resolve::prepare(&src, &lib, id, None, env.as_ref()) {
                Ok(t) => t,
                Err(_) => {
                    return Ok(None);
                }
            }
        };
        let mut file = PathBuf::from(&target.script_path);
        if file
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("m3u"))
        {
            let parent = file.parent().unwrap_or(Path::new("")).to_path_buf();
            if let Ok(text) = std::fs::read_to_string(&file) {
                if let Some(first) = text
                    .lines()
                    .map(str::trim)
                    .find(|l| !l.is_empty() && !l.starts_with('#'))
                {
                    file = parent.join(first);
                }
            }
        }
        let cache = gu_cheevos::cache::Cache::new(self.paths.cache_dir.join("cheevos"));
        let http = self.http()?;
        let lib = locked(&self.lib);
        gu_app::cheevos::game_cheevos(
            &lib,
            self.secrets.as_ref(),
            http.as_ref(),
            &cache,
            id,
            &target.system_id,
            &file,
            force,
        )
    }

    /// Downloads a badge (only from the achievements media site) and returns its file name.
    pub fn cheevos_badge(&self, url: &str) -> anyhow::Result<String> {
        let prefix = format!("{}/Badge/", gu_cheevos::api::media_site());
        let name = url
            .strip_prefix(&prefix)
            .ok_or_else(|| anyhow!("bad badge URL"))?;
        if !valid_badge_name(name) {
            bail!("bad badge name");
        }
        let dir = self.paths.cache_dir.join("cheevos").join("badges");
        std::fs::create_dir_all(&dir)?;
        let dest = dir.join(name);
        if dest.is_file() {
            return Ok(name.to_string());
        }
        let status = self.http()?.download(url, &dest).map_err(|e| anyhow!(e))?;
        if status != 200 {
            let _ = std::fs::remove_file(&dest);
            bail!("RetroAchievements: badge HTTP {status}");
        }
        Ok(name.to_string())
    }

    pub fn list_games(&self, q: &GameQuery) -> anyhow::Result<Vec<GameSummary>> {
        Ok(locked(&self.lib).list_games(q)?)
    }

    pub fn count_games(&self, q: &GameQuery) -> anyhow::Result<i64> {
        Ok(locked(&self.lib).count_games(q)?)
    }

    pub fn game(&self, id: GameId) -> anyhow::Result<Option<GameDetail>> {
        let src = self.sources();
        let lib = locked(&self.lib);
        if lib.restriction().kid_only && !lib.is_visible(id)? {
            return Ok(None);
        }
        let mut detail = lib.game(id)?;
        if let Some(d) = detail.as_mut() {
            // Read before launching: an empty file or an encrypted 3DS dump is told on the
            // page instead of by the emulator's own error.
            d.rom_issue = resolve::rom_issue(&src, &lib, id)
                .ok()
                .flatten()
                .map(|i| i.key().to_string());
        }
        drop(lib);
        if let Some(d) = detail.as_mut() {
            d.local_runner = self.local_runner(d.store_key.as_deref());
            for c in &mut d.copies {
                c.local_runner = self.local_runner(c.store_key.as_deref());
            }
        }
        Ok(detail)
    }

    /// Android: the app that can run this PC game here (GameNative), when installed.
    fn local_runner(&self, store_key: Option<&str>) -> Option<String> {
        if !cfg!(target_os = "android") {
            return None;
        }
        gu_app::gamenative::source_of(store_key?)?;
        self.host_env()
            .installed_packages()
            .iter()
            .any(|p| p == gu_app::gamenative::PACKAGE)
            .then(|| "GameNative".to_string())
    }

    pub fn similar(&self, id: GameId) -> anyhow::Result<Vec<GameSummary>> {
        Ok(locked(&self.lib).similar(id, 16)?)
    }

    pub fn systems(&self) -> anyhow::Result<Vec<SystemRow>> {
        Ok(locked(&self.lib).systems()?)
    }

    pub fn local_systems(&self) -> anyhow::Result<Vec<String>> {
        Ok(locked(&self.lib).local_systems()?)
    }

    pub fn collections(&self, include_hidden: bool) -> anyhow::Result<Vec<CollectionRow>> {
        let s = self.settings();
        let mut rows = {
            let mut lib = locked(&self.lib);
            // Genres, themes, decades… follow the metadata as it is now.
            lib.refresh_smart_collections()?;
            lib.collections(include_hidden)?
        };
        if s.interface.mode == UiMode::Kid && !s.kid.collections.is_empty() {
            rows.retain(|c| s.kid.collections.contains(&c.name));
        }
        Ok(rows)
    }

    pub fn search(&self, text: &str, offset: u32, limit: u32) -> anyhow::Result<Vec<GameSummary>> {
        Ok(locked(&self.lib).search(text, offset, limit.min(500))?)
    }

    pub fn toggle_favorite(&self, id: GameId) -> anyhow::Result<bool> {
        self.require_full()?;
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

    pub fn sources(&self) -> Arc<Sources> {
        let mut cached = locked(&self.sources);
        cached
            .get_or_insert_with(|| {
                let mut src = load_sources_with(
                    &self.settings(),
                    &self.home,
                    &self.paths.systems_dir(),
                    self.storage(),
                );
                gu_app::emulators::add_installed(
                    &mut src.rules,
                    &gu_app::emulators::installed(&self.paths),
                    &self.paths.emulators_dir(),
                );
                gu_app::discover::add_found(
                    &mut src.rules,
                    &gu_app::discover::chosen(&self.paths, &self.settings()),
                );
                Arc::new(src)
            })
            .clone()
    }

    pub fn play_config(&self) -> PlayConfig {
        let mut cfg =
            PlayConfig::from_settings(&self.settings(), &self.paths, self.secrets.clone());
        cfg.intent_host = locked(&self.intent_host).clone();
        cfg
    }

    /// The roots and system folders the folder watcher uses.
    pub fn folder_watch(
        &self,
    ) -> (
        Vec<gu_app::roots::LibraryRoot>,
        Vec<gu_app::roots::SystemDir>,
        u32,
    ) {
        let settings = self.settings();
        let src = self.sources();
        let roots = gu_app::roots::effective_roots(&settings, &src.rom_root);
        (roots, src.dirs.clone(), settings.library.rescan_minutes)
    }

    /// Keeps the new watcher alive and stops the previous one.
    pub(crate) fn replace_rom_watch(&self, watcher: Option<gu_app::watch::Watcher>) {
        *locked(&self.rom_watch) = watcher;
    }

    /// The roots in use (the legacy folder when `library.roots` is empty).
    pub fn library_roots(&self) -> Vec<gu_app::roots::LibraryRoot> {
        let settings = self.settings();
        gu_app::roots::effective_roots(&settings, &self.sources().rom_root)
    }

    /// The user's home folder (Playnite's `%APPDATA%` lives under it).
    pub fn home(&self) -> &Path {
        &self.home
    }

    /// The ES-DE ROM folder in use.
    pub fn rom_root(&self) -> PathBuf {
        self.sources().rom_root.clone()
    }

    /// Merges another frontend's snapshot into the library. A dry run changes nothing.
    pub fn frontend_import(
        &self,
        kind: gu_frontends::Kind,
        dir: &Path,
        dry_run: bool,
    ) -> anyhow::Result<gu_app::frontends::FrontendReport> {
        self.require_full()?;
        let snapshot = frontend_snapshot(kind, dir);
        let src = self.sources();
        let report = gu_app::frontends::merge(
            &mut locked(&self.lib),
            &src.dirs,
            &snapshot,
            &self.paths.media_dir(),
            dry_run,
        )?;
        if !dry_run {
            self.wake_esde_writer();
        }
        Ok(report)
    }

    pub fn root_path(&self, id: &str) -> Option<PathBuf> {
        self.library_roots()
            .into_iter()
            .find(|r| r.id == id)
            .map(|r| r.path)
    }

    /// `(root_id, system_id, game count)` of the library.
    pub fn root_counts(&self) -> anyhow::Result<Vec<(String, String, i64)>> {
        Ok(locked(&self.lib).root_counts()?)
    }

    /// `(root_id, path, is_dir, guess)` of the "Not recognised" list.
    pub fn unrecognised(&self) -> anyhow::Result<Vec<gu_library::UnrecognisedRow>> {
        Ok(locked(&self.lib).unrecognised_rows()?)
    }

    /// Changes settings and forgets the cached sources (roots, systems, aliases).
    pub(crate) fn change_settings(
        &self,
        f: impl FnOnce(&mut Settings),
    ) -> anyhow::Result<Settings> {
        self.require_full()?;
        let next = self.update_settings(f)?;
        *locked(&self.sources) = None;
        Ok(next)
    }

    /// Prepares and starts a game; one at a time. `emulator`: for this launch only.
    pub fn begin(
        &self,
        id: GameId,
        emulator: Option<&str>,
        mode: gu_app::save_state::LaunchMode,
    ) -> Result<(Running, Started), LaunchFailure> {
        let name = self
            .game(id)
            .ok()
            .flatten()
            .map(|d| d.summary.name)
            .unwrap_or_default();
        {
            let lib = locked(&self.lib);
            if lib.restriction().kid_only && !lib.is_visible(id).unwrap_or(false) {
                return Err(LaunchFailure::new(
                    id,
                    &name,
                    FailureKind::Failed,
                    "game_not_allowed",
                ));
            }
        }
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
        let env = self.host_env();
        let target = {
            let lib = locked(&self.lib);
            resolve::prepare(&src, &lib, id, emulator, env.as_ref()).map_err(|e| {
                let mut f = LaunchFailure::from_error(id, &name, &e);
                // A missing core: `message` is the emulator that was tried.
                let tried = matches!(f.kind, FailureKind::CoreMissing | FailureKind::CoreUnknown)
                    .then(|| f.message.clone());
                f.alternatives =
                    resolve::alternatives(&src, &lib, id, tried.as_deref(), env.as_ref());
                f
            })?
        };
        let mut cfg = self.play_config();
        cfg.mode = mode;
        let (running, started) = play::start(&self.lib, &cfg, target)?;
        *active = Some(Active {
            id,
            name: started.name.clone(),
            stop: running.stop_flag(),
            combo: Some(running.combo_flag()),
            session: running.session(),
            count_playtime: cfg.track_playtime,
            started: chrono::Utc::now().timestamp(),
            intent: running.intent_signal(),
        });
        Ok((running, started))
    }

    /// Starts a game on its paired host: no local process, Moonlight fills the slot.
    pub fn begin_remote(
        &self,
        id: GameId,
    ) -> Result<(gu_app::resolve::Target, Arc<AtomicBool>), LaunchFailure> {
        let name = self
            .game(id)
            .ok()
            .flatten()
            .map(|d| d.summary.name)
            .unwrap_or_default();
        {
            let lib = locked(&self.lib);
            if lib.restriction().kid_only && !lib.is_visible(id).unwrap_or(false) {
                return Err(LaunchFailure::new(
                    id,
                    &name,
                    FailureKind::Failed,
                    "game_not_allowed",
                ));
            }
        }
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
        let env = self.host_env();
        let target = {
            let lib = locked(&self.lib);
            resolve::prepare_at(
                &src,
                &lib,
                id,
                None,
                gu_app::resolve::PlayLocation::Remote,
                env.as_ref(),
            )
            .map_err(|e| LaunchFailure::from_error(id, &name, &e))?
        };
        let stop = Arc::new(AtomicBool::new(false));
        // Android: Moonlight is an intent, so `on_app_resumed` must find the session's signal.
        #[cfg(target_os = "android")]
        let intent = Some(Arc::new(IntentSignal::default()));
        #[cfg(not(target_os = "android"))]
        let intent: Option<Arc<IntentSignal>> = None;
        *active = Some(Active {
            id,
            name: target.name.clone(),
            stop: stop.clone(),
            combo: None,
            session: -1,
            count_playtime: false,
            started: chrono::Utc::now().timestamp(),
            intent,
        });
        Ok((target, stop))
    }

    /// The signal that ends the current remote stream when Android resumes this app.
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    pub fn remote_signal(&self) -> Option<Arc<IntentSignal>> {
        locked(&self.active)
            .as_ref()
            .and_then(|active| active.intent.clone())
    }

    /// The remote session ended (or was cancelled): free the game slot.
    pub fn finish_remote(&self) {
        *locked(&self.active) = None;
    }

    /// Waits for the game started by `begin`, then frees the slot and wakes the ES-DE writer.
    pub fn finish(&self, running: Running) -> Ended {
        let src = self.sources();
        let env = self.host_env();
        let cfg = self.play_config();
        let id = running.id();
        let core = running.retroarch_core();
        let ended = running.wait(&self.lib, &cfg, |used| {
            let lib = locked(&self.lib);
            resolve::alternatives(&src, &lib, id, used, env.as_ref())
        });
        *locked(&self.last_log) = ended.log_path.as_ref().map(PathBuf::from);
        *locked(&self.last_session) = Some((ended.name.clone(), ended.duration_s.max(0) as u64));
        *locked(&self.active) = None;
        self.wake_esde_writer();
        // Back within seconds: the core may not have been there after all, asked again.
        const TOO_SHORT_S: i64 = 20;
        let asked = &self.settings().emulators.retroarch_cores;
        if let Some(core) = core.filter(|c| ended.duration_s < TOO_SHORT_S && asked.contains(c)) {
            if let Err(e) = self.set_retroarch_core(&core, false) {
                tracing::warn!("forgetting the core {core}: {e:#}");
            }
        }
        ended
    }

    /// Quitting GameUnite during a game: close its session now, or its play time is lost.
    pub fn end_active_on_exit(&self) {
        self.close_active(None);
    }

    /// A panic in the game thread: free the slot and close the session.
    pub fn abandon_active(&self) {
        self.close_active(None);
    }

    fn close_active(&self, exit_code: Option<i32>) -> bool {
        let Some(active) = locked(&self.active).take() else {
            return false;
        };
        match locked(&self.lib).session_end(
            active.session,
            chrono::Utc::now().timestamp(),
            exit_code,
            active.count_playtime,
        ) {
            Ok(t) => tracing::info!("session of {} closed: {} s", active.name, t.duration_s),
            Err(e) => tracing::warn!("closing the session of {}: {e}", active.name),
        }
        self.wake_esde_writer();
        true
    }

    /// Name of the game running now, if any.
    pub fn running_game(&self) -> Option<(i64, String)> {
        locked(&self.active)
            .as_ref()
            .map(|a| (a.id, a.name.clone()))
    }

    /// `(game name, start)` of the running game.
    pub fn running_info(&self) -> (Option<String>, Option<i64>) {
        match locked(&self.active).as_ref() {
            Some(a) => (Some(a.name.clone()), Some(a.started)),
            None => (None, None),
        }
    }

    pub fn last_session(&self) -> Option<(String, u64)> {
        locked(&self.last_session).clone()
    }

    /// Games the interface shares with paired clients (Settings › Remote play).
    pub fn shared_items(&self) -> Vec<gu_link::LibraryItem> {
        let settings = self.settings();
        let src = self.sources();
        let env = self.host_env();
        let lib = locked(&self.lib);
        gu_app::remote_host::shared_items(&lib, &settings.remote, |system| {
            gu_app::resolve::system_emulator_choice(&src, &lib, system, env.as_ref())
                .ok()
                .flatten()
                .is_some_and(|c| c.options.iter().any(|o| o.available))
        })
    }

    /// Media of a game, for the link's image route: only a shared game's own file.
    pub fn shared_media(&self, id: GameId, kind: &str) -> Option<PathBuf> {
        let kind = MediaKind::parse(kind)?;
        let lib = locked(&self.lib);
        let system = lib.summary(id).ok().flatten()?.system_id;
        if !self.settings().remote.shared_systems.contains(&system) {
            return None;
        }
        lib.media_path(id, kind).ok().flatten()
    }

    /// Stores a play request for the next stream session; refuses an unshared game.
    pub fn request_remote_play(&self, game: &str, now: i64) -> Result<(), String> {
        let id: GameId = game.parse().map_err(|_| "unknown game".to_string())?;
        let detail = self
            .game(id)
            .ok()
            .flatten()
            .ok_or_else(|| "unknown game".to_string())?;
        if !self
            .settings()
            .remote
            .shared_systems
            .contains(&detail.summary.system_id)
        {
            return Err("this game is not shared".into());
        }
        if detail.summary.system_id == gu_app::pipeline::PC_SYSTEM && !detail.summary.installed {
            return Err("this game is not installed".into());
        }
        self.pending_plays.request(game, now);
        Ok(())
    }

    /// The name clients see: the setting, else the computer name.
    pub fn remote_host_name(&self) -> String {
        self.settings()
            .remote
            .host_name
            .filter(|n| !n.trim().is_empty())
            .unwrap_or_else(crate::remote::computer_name)
    }

    /// "Close the game" (quick menu, remote client): closes the running game, even under an
    /// emulator that exits by itself on the exit combo. False when no game runs (or one is
    /// still starting).
    pub fn request_stop(&self) -> bool {
        self.raise(|a| &a.stop)
    }

    /// Exit combo: like `request_stop`, but an emulator that exits by itself on the combo
    /// (RetroArch by default) is left to do it.
    pub fn request_combo_stop(&self) -> bool {
        self.raise(|a| a.combo.as_ref().unwrap_or(&a.stop))
    }

    fn raise(&self, flag: impl FnOnce(&Active) -> &Arc<AtomicBool>) -> bool {
        let Ok(active) = self.active.try_lock() else {
            return false;
        };
        match active.as_ref() {
            Some(a) => {
                flag(a).store(true, Ordering::SeqCst);
                true
            }
            None => false,
        }
    }

    /// The state "Continue" would load for this game, if its emulator has one.
    pub fn resume_state(
        &self,
        id: GameId,
    ) -> anyhow::Result<Option<gu_app::save_state::ResumeInfo>> {
        let src = self.sources();
        let env = self.host_env();
        let lib = locked(&self.lib);
        let target = resolve::prepare(&src, &lib, id, None, env.as_ref())?;
        Ok(gu_app::save_state::inspect(&target, &gu_emu::RealDirs))
    }

    pub fn emulator_choice(&self, id: GameId) -> anyhow::Result<Option<EmulatorChoice>> {
        let src = self.sources();
        let env = self.host_env();
        let lib = locked(&self.lib);
        resolve::emulator_choice(&src, &lib, id, env.as_ref())
    }

    pub fn set_game_emulator(&self, id: GameId, label: Option<&str>) -> anyhow::Result<()> {
        self.require_full()?;
        locked(&self.lib).set_game_emulator(id, label)?;
        self.wake_esde_writer();
        Ok(())
    }

    pub fn game_quality(&self, id: GameId) -> anyhow::Result<GameQuality> {
        Ok(locked(&self.lib).game_quality(id)?)
    }

    /// GameUnite only: the ES-DE writer never carries quality preferences.
    pub fn set_game_quality(&self, id: GameId, q: &GameQuality) -> anyhow::Result<()> {
        self.require_full()?;
        Ok(locked(&self.lib).set_game_quality(id, q)?)
    }

    /// Enhancements the game's emulator base offers (no file is written).
    pub fn game_quality_options(
        &self,
        id: GameId,
    ) -> anyhow::Result<gu_app::quality::GameQualityOptions> {
        let src = self.sources();
        let env = self.host_env();
        let lib = locked(&self.lib);
        let t = resolve::prepare(&src, &lib, id, None, env.as_ref())?;
        let resolve::Plan::Command(r) = t.plan else {
            return Ok(gu_app::quality::GameQualityOptions {
                widescreen: false,
                fps60: false,
            });
        };
        let det = gu_emu::detect(&r.program, &gu_emu::RealDirs)
            .ok_or_else(|| anyhow!("{} is not an emulator GameUnite knows", r.program.display()))?;
        Ok(gu_app::quality::game_options_for(
            &det,
            &t.system_id,
            std::path::Path::new(&t.script_path),
            &self.paths.cache_dir.join("quality"),
        ))
    }

    pub fn system_emulator_choice(&self, system: &str) -> anyhow::Result<Option<EmulatorChoice>> {
        let src = self.sources();
        let env = self.host_env();
        let lib = locked(&self.lib);
        resolve::system_emulator_choice(&src, &lib, system, env.as_ref())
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

    pub fn set_play_from(
        &self,
        id: GameId,
        location: Option<resolve::PlayLocation>,
    ) -> anyhow::Result<()> {
        self.require_full()?;
        let mut lib = locked(&self.lib);
        lib.set_play_from(id, location.map(resolve::PlayLocation::key))?;
        // Of several copies, this one is played, and stands for the game in the lists.
        Ok(lib.choose_copy(id, chrono::Utc::now().timestamp())?)
    }

    /// Replaces the credential store (Android's Keystore bridge, known once the plugin is up).
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    pub fn set_secrets(&self, s: Arc<dyn Secrets>) {
        self.secrets.replace(s);
    }

    #[cfg(test)]
    pub fn set_http(&self, h: Arc<dyn Http>) {
        *locked(&self.http) = Some(h);
    }

    pub(crate) fn http(&self) -> anyhow::Result<Arc<dyn Http>> {
        let mut h = locked(&self.http);
        if h.is_none() {
            *h =
                Some(new_http_client().ok_or_else(|| anyhow!("could not create the HTTP client"))?);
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

    pub fn queue_install(&self, job: InstallJob) {
        let mut q = locked(&self.install_jobs);
        if !q.contains(&job) {
            q.push_back(job);
        }
        drop(q);
        if let Some(w) = locked(&self.install_waker).as_ref() {
            let _ = w.send(());
        }
    }

    /// Names of the emulators waiting for the permission, once per new request.
    pub fn installs_to_allow(&self) -> Option<Vec<String>> {
        let mut waiting = locked(&self.waiting_installs);
        if waiting.told || waiting.jobs.is_empty() {
            return None;
        }
        waiting.told = true;
        Some(waiting.jobs.iter().map(InstallJob::name).collect())
    }

    /// Back in GameUnite: the installs that waited for the permission start if it was given.
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    pub fn resume_waiting_installs(&self) {
        if !self.android_install_host().is_some_and(|h| h.can_install()) {
            return;
        }
        let jobs = std::mem::take(&mut locked(&self.waiting_installs).jobs);
        for job in jobs {
            self.queue_install(job);
        }
    }

    /// Android: remembers (or forgets) that RetroArch has this core.
    pub fn set_retroarch_core(&self, core: &str, there: bool) -> anyhow::Result<()> {
        self.update_settings(|s| {
            let list = &mut s.emulators.retroarch_cores;
            list.retain(|c| c != core);
            if there {
                list.push(core.to_string());
            }
        })?;
        *locked(&self.sources) = None;
        Ok(())
    }

    pub fn drop_waiting_installs(&self) {
        *locked(&self.waiting_installs) = WaitingInstalls::default();
    }

    /// Installs an emulator the way of this system. Android: its best official channel.
    pub fn install_emulator(&self, id: String) -> anyhow::Result<()> {
        if !cfg!(target_os = "android") {
            self.queue_install(InstallJob::Install { id });
            return Ok(());
        }
        let channel = gu_app::emulators::catalog()
            .entry(&id)
            .and_then(gu_install::android::best_channel)
            .ok_or_else(|| anyhow!("{id} has no official Android app"))?;
        self.queue_install(InstallJob::Android {
            id,
            channel: channel.to_string(),
        });
        Ok(())
    }

    pub fn install_progress(&self) -> InstallProgress {
        locked(&self.install_status)
            .clone()
            .with_queued(locked(&self.install_jobs).len() as u32)
    }

    /// The next job, unless a game runs: installs never compete with a game.
    pub fn next_install_job(&self) -> Option<InstallJob> {
        if self.in_game() {
            return None;
        }
        locked(&self.install_jobs).pop_front()
    }

    pub fn set_install_waker(&self, tx: mpsc::Sender<()>) {
        *locked(&self.install_waker) = Some(tx);
    }

    pub fn set_install_current(&self, job: Option<InstallJob>) {
        let mut st = locked(&self.install_status);
        st.job = job;
        st.fraction = None;
    }

    pub fn set_install_fraction(&self, fraction: Option<f32>) {
        locked(&self.install_status).fraction = fraction;
    }

    pub fn finish_install(&self, error: Option<String>) {
        let mut st = locked(&self.install_status);
        st.job = None;
        st.fraction = None;
        st.last_error = error;
    }

    pub fn run_install_job(&self, job: &InstallJob) -> anyhow::Result<()> {
        let http = gu_http::ReqwestHttp::new().map_err(anyhow::Error::msg)?;
        // Read before: an update keeps the player's choice, a new install becomes it.
        let new = match job {
            InstallJob::Install { id } | InstallJob::Guided { id, .. } => {
                let had = gu_app::emulators::installed(&self.paths);
                (!had.emulators.contains_key(id)).then_some(id.as_str())
            }
            _ => None,
        };
        match job {
            InstallJob::Install { id } => gu_app::emulators::install_now(&self.paths, &http, id),
            InstallJob::Uninstall { id, keep_data } => {
                gu_app::emulators::uninstall_now(&self.paths, id, *keep_data)
            }
            InstallJob::Guided { id, since } => {
                gu_app::emulators::guided_now(&self.paths, id, *since)
            }
            InstallJob::Core { core } => {
                gu_app::emulators::install_core_now(&self.sources(), &http, core)
            }
            InstallJob::Android { id, channel } => self.run_android_install(&http, id, channel),
        }?;
        self.after_install(job, new)
    }

    /// The new install (or its absence) is what the next launch uses, without a restart.
    fn after_install(&self, job: &InstallJob, new: Option<&str>) -> anyhow::Result<()> {
        if matches!(job, InstallJob::Android { .. } | InstallJob::Core { .. }) {
            return Ok(());
        }
        if let Some(id) = new.filter(|id| self.settings().emulators.paths.contains_key(*id)) {
            self.update_settings(|s| {
                s.emulators.paths.remove(id);
            })?;
        }
        *locked(&self.sources) = None;
        self.run_discovery().map(|_| ())
    }

    /// Android: downloads and checks the official APK, or opens the Play Store or F-Droid page.
    fn run_android_install(&self, http: &dyn Http, id: &str, channel: &str) -> anyhow::Result<()> {
        let entry = gu_app::emulators::catalog()
            .entry(id)
            .cloned()
            .ok_or_else(|| anyhow!("{id} is not in the catalogue"))?;
        let host = self
            .android_install_host()
            .ok_or_else(|| anyhow!("Android installs are not available on this platform"))?;
        let downloads = self.paths.emulators_dir().join("_telechargements");
        let start = gu_install::android::run(http, host.as_ref(), &entry, channel, &downloads)?;
        if start == gu_install::android::AndroidInstallStart::NeedsPermission {
            let mut waiting = locked(&self.waiting_installs);
            let job = InstallJob::Android {
                id: id.to_string(),
                channel: channel.to_string(),
            };
            if !waiting.jobs.contains(&job) {
                waiting.jobs.push(job);
                waiting.told = false;
            }
        }
        Ok(())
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
        self.scrape_engine_stale.store(true, Ordering::SeqCst);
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
        // Read before taking the engine: `sources()` may read the settings, and a settings change
        // must never wait for a job.
        let sources = self.sources();
        let mut engine = locked(&self.scrape_engine);
        if engine.is_none() || self.scrape_engine_stale.swap(false, Ordering::SeqCst) {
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
            sources,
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
            Ok(JobResult::Later { line, .. }) if !line.fields.is_empty() => {
                drop(st);
                self.wake_esde_writer();
            }
            Ok(JobResult::Empty) => st.done = 0,
            _ => {}
        }
        r
    }

    /// Edits are refused in Kiosk and Kid modes.
    pub(crate) fn require_full(&self) -> anyhow::Result<()> {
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
        self.scrape_engine_stale.store(true, Ordering::SeqCst);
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

    pub fn set_input(&self, h: InputHandle) {
        *locked(&self.input) = Some(h);
    }

    fn apply_input(&self) {
        if let Some(h) = locked(&self.input).as_ref() {
            h.set_config(input_config(&self.settings()));
        }
    }

    /// Slower gamepad polling while the interface sleeps (a game runs).
    pub fn set_input_idle(&self, on: bool) {
        if let Some(h) = locked(&self.input).as_ref() {
            h.set_idle(on);
        }
    }

    /// Settings › Controls: buttons are reported instead of navigating.
    pub fn set_capture(&self, on: bool) {
        if let Some(h) = locked(&self.input).as_ref() {
            h.set_capture(on);
        }
    }

    pub fn input_map(&self) -> InputMap {
        let s = self.settings();
        let cfg = input_config(&s);
        InputMap {
            profiles: PadKind::ALL
                .iter()
                .map(|k| (k.as_str().to_string(), cfg.profile(*k).actions()))
                .collect(),
            customized: s.input.profiles.keys().cloned().collect(),
        }
    }

    /// "Start with Windows" follows the setting; also at startup (the executable may have moved).
    pub fn sync_autostart(&self) {
        // A test library never touches the user's start entry.
        if std::env::var_os(gu_core::paths::DATA_DIR_ENV).is_some_and(|d| !d.is_empty()) {
            return;
        }
        #[cfg(windows)]
        {
            let want = self.settings().interface.start_with_windows;
            let r = std::env::current_exe().and_then(|exe| {
                gu_app::autostart::sync(&gu_app::autostart::UserRunKey, want, &exe)
            });
            if let Err(e) = r {
                tracing::warn!("start with Windows: {e}");
            }
        }
        #[cfg(target_os = "macos")]
        {
            let want = self.settings().interface.start_with_windows;
            if let Err(e) = gu_app::autostart::sync_login(&gu_app::autostart::AppLoginItem, want) {
                tracing::warn!("start with macOS: {e}");
            }
        }
        #[cfg(target_os = "linux")]
        {
            let want = self.settings().interface.start_with_windows;
            match gu_app::autostart::XdgAutostart::for_current_exe() {
                Some(item) => {
                    if let Err(e) = gu_app::autostart::sync_login(&item, want) {
                        tracing::warn!("start with Linux: {e}");
                    }
                }
                None => tracing::warn!("start with Linux: no config folder or executable"),
            }
        }
    }

    /// Redoes what a change needs; true when an import must run.
    fn apply_effects(&self, effects: &[Effect]) -> bool {
        let mut reimport = false;
        for e in effects {
            match e {
                Effect::Input => self.apply_input(),
                Effect::Autostart => self.sync_autostart(),
                Effect::Restriction => {
                    locked(&self.lib).set_restriction(modes::restriction(&self.settings()))
                }
                Effect::Reimport => {
                    *locked(&self.sources) = None;
                    reimport = true;
                }
                // The commands call `remote::sync` once the settings are saved.
                Effect::Remote => {}
            }
        }
        reimport
    }

    /// One setting by its path in `settings.json` (Full mode only).
    pub fn settings_set(
        &self,
        path: &str,
        value: serde_json::Value,
    ) -> anyhow::Result<SettingsChanged> {
        self.require_full()?;
        let (next, effects) =
            apply_setting(&self.settings(), path, value).map_err(anyhow::Error::msg)?;
        let saved = self.update_settings(|s| *s = next)?;
        self.secrets
            .set_file_fallback(saved.secrets.allow_file_fallback);
        let reimport = self.apply_effects(&effects);
        tracing::info!("setting {path} changed");
        Ok(SettingsChanged {
            settings: saved,
            reimport,
        })
    }

    /// Default settings, mode and code kept.
    pub fn settings_reset(&self) -> anyhow::Result<SettingsChanged> {
        self.require_full()?;
        let saved = self.update_settings(|s| {
            let r = reset(s);
            *s = r;
        })?;
        self.secrets
            .set_file_fallback(saved.secrets.allow_file_fallback);
        let reimport = self.apply_effects(&[
            Effect::Input,
            Effect::Autostart,
            Effect::Restriction,
            Effect::Reimport,
        ]);
        Ok(SettingsChanged {
            settings: saved,
            reimport,
        })
    }

    /// `btn` now does `action` on this kind of pad (swapped with the button that did it).
    pub fn remap_pad(&self, kind: &str, action: &str, btn: &str) -> anyhow::Result<InputMap> {
        let invalid = || anyhow!("setting_invalid:input.profiles");
        let k = PadKind::parse(kind).ok_or_else(invalid)?;
        let n = Nav::parse(action)
            .filter(|n| REMAP_ACTIONS.contains(n))
            .ok_or_else(invalid)?;
        let b = Btn::parse(btn)
            .filter(|b| REMAP_BUTTONS.contains(b))
            .ok_or_else(invalid)?;
        let s = self.settings();
        let mut p = input_config(&s).profile(k).clone();
        p.assign(b, n);
        let mut profiles = s.input.profiles;
        profiles.insert(kind.to_string(), p.to_stored());
        self.settings_set("input.profiles", serde_json::to_value(profiles)?)?;
        Ok(self.input_map())
    }

    /// Back to the default profile of this kind of pad.
    pub fn reset_pad(&self, kind: &str) -> anyhow::Result<InputMap> {
        let mut profiles = self.settings().input.profiles;
        profiles.remove(kind);
        self.settings_set("input.profiles", serde_json::to_value(profiles)?)?;
        Ok(self.input_map())
    }

    pub fn system_list(&self) -> anyhow::Result<Vec<SystemEntry>> {
        let src = self.sources();
        let mut list = locked(&self.lib).all_systems()?;
        for e in &mut list {
            e.source = match src.system_sources.get(&e.id) {
                Some(gu_systems::Source::Override) => SystemSource::Override,
                Some(gu_systems::Source::Esde) => SystemSource::Esde,
                _ => SystemSource::BuiltIn,
            };
        }
        Ok(list)
    }

    /// S2: the cache is missing or older than a week.
    pub fn discovery_stale(&self) -> bool {
        let now = chrono::Utc::now().timestamp();
        gu_app::discover::load(&self.paths.emulators_config_dir())
            .is_none_or(|f| now - f.at > 7 * 86_400)
    }

    /// S2: finds the emulators already on the machine and refreshes the rules.
    pub fn run_discovery(&self) -> anyhow::Result<usize> {
        let src = self.sources();
        let found = gu_app::discover::run(&self.paths, &self.settings(), &src.rules, src.espath());
        let n = found.candidates.len();
        gu_app::discover::save(&self.paths.emulators_config_dir(), &found)?;
        *locked(&self.sources) = None;
        Ok(n)
    }

    /// S2: the start-up run, only when the cache is stale.
    pub fn refresh_discovery_if_stale(&self) -> anyhow::Result<Option<usize>> {
        if !self.discovery_stale() {
            return Ok(None);
        }
        self.run_discovery().map(Some)
    }

    /// S2: the user's install for one emulator (`None`: back to the recommendation).
    pub fn choose_emulator_path(&self, id: &str, path: Option<&Path>) -> anyhow::Result<()> {
        self.require_full()?;
        self.update_settings(|s| match path {
            Some(p) => {
                s.emulators.paths.insert(id.to_string(), p.to_path_buf());
            }
            None => {
                s.emulators.paths.remove(id);
            }
        })?;
        *locked(&self.sources) = None;
        Ok(())
    }

    /// S2: one more folder to search, then a new discovery.
    pub fn add_emulator_dir(&self, path: &Path) -> anyhow::Result<usize> {
        self.require_full()?;
        if !path.is_dir() {
            anyhow::bail!("not a folder: {}", path.display());
        }
        self.update_settings(|s| {
            if !s.emulators.extra_dirs.iter().any(|d| d == path) {
                s.emulators.extra_dirs.push(path.to_path_buf());
            }
        })?;
        self.run_discovery()
    }

    /// Réglages › Émulateurs: every catalogued emulator, with the systems that have games.
    /// Newer releases of the installed emulators (once a day unless `force`).
    pub fn check_emulator_updates(
        &self,
        force: bool,
    ) -> anyhow::Result<Vec<gu_app::emulators::EmulatorUpdate>> {
        let http = self.http()?;
        gu_app::emulators::check_updates(&self.paths, http.as_ref(), force)
    }

    /// Queues the update of every installed emulator that has one; returns how many.
    pub fn update_all_emulators(&self) -> usize {
        let list = gu_app::emulators::updates(&self.paths);
        for u in &list {
            self.queue_install(InstallJob::Install { id: u.id.clone() });
        }
        list.len()
    }

    pub fn emulator_rows(&self) -> anyhow::Result<Vec<gu_app::emulators::EmulatorRow>> {
        let systems: Vec<String> = self
            .systems()?
            .into_iter()
            .filter(|s| s.game_count > 0)
            .map(|s| s.id)
            .collect();
        Ok(gu_app::emulators::rows(
            &self.paths,
            &self.sources(),
            &systems,
            self.host_env().as_ref(),
        ))
    }

    /// Turns a domain of an emulator on or off (Full mode only).
    pub fn set_emulator_domain(&self, id: &str, domain: &str, on: bool) -> anyhow::Result<()> {
        self.require_full()?;
        let p = gu_app::prepare::Preparer::from_paths(&self.paths, Vec::new());
        let mut state = p.state();
        let m = state.emulators.entry(id.to_string()).or_default();
        match domain {
            "pads" => m.pads = on,
            "quality" => m.quality = on,
            "cheevos" => m.cheevos = on,
            _ => bail!("unknown domain {domain}"),
        }
        m.asked = true;
        p.save_state(&state)?;
        Ok(())
    }

    /// `--release` from the interface: finds the executable and gives back the report text.
    pub fn release_emulator(&self, id: &str) -> anyhow::Result<String> {
        self.require_full()?;
        let src = self.sources();
        let exe = gu_app::emulators::present(&src, self.host_env().as_ref())
            .remove(id)
            .ok_or_else(|| anyhow!("{id} was not found"))?;
        let p = gu_app::prepare::Preparer::from_paths(&self.paths, Vec::new());
        let report = p.release(id, None, &exe)?;
        Ok(gu_app::prepare::report_text(&report))
    }

    pub fn system_files(&self) -> anyhow::Result<Vec<gu_app::emulators::BiosLine>> {
        if cfg!(target_os = "android") {
            let local = self.local_systems().unwrap_or_default();
            let systems: Vec<String> = self
                .systems()?
                .into_iter()
                .filter(|s| s.game_count > 0 && local.contains(&s.id))
                .map(|s| s.id)
                .collect();
            return Ok(gu_app::emulators::bios_lines_android(&systems));
        }
        let s = self.settings();
        Ok(gu_app::emulators::bios_lines(
            &self.paths,
            &s,
            &self.home,
            None,
        ))
    }

    /// Copies recognised system files from `from`; returns `"<system>: <name>"` lines.
    pub fn import_system_files(&self, from: &std::path::Path) -> anyhow::Result<Vec<String>> {
        self.require_full()?;
        let s = self.settings();
        Ok(gu_app::emulators::bios_import_lines(
            &self.paths,
            &s,
            &self.home,
            from,
        ))
    }

    /// Opens a folder shown by `system_files` (and nothing else).
    pub fn open_path(&self, path: &str) -> anyhow::Result<()> {
        let allowed = self
            .system_files()?
            .iter()
            .filter_map(|l| l.folder.as_deref())
            .any(|folder| folder == path);
        if !allowed {
            bail!("unknown folder {path}");
        }
        gu_launcher::open_uri(path)?;
        Ok(())
    }

    /// `home.json` as used (the default when absent or broken).
    pub fn home_spec(&self) -> HomeSpec {
        load_home(&self.paths.home_path()).0
    }

    pub fn set_home_spec(&self, spec: &HomeSpec) -> anyhow::Result<()> {
        self.require_full()?;
        save_home(&self.paths.home_path(), spec).map_err(anyhow::Error::msg)
    }

    pub fn reset_home(&self) -> anyhow::Result<()> {
        self.require_full()?;
        Ok(reset_home(&self.paths.home_path())?)
    }

    pub fn themes(&self) -> Vec<ThemeEntry> {
        themes::list(&self.paths.themes_dir())
    }

    pub fn theme_view(&self) -> ThemeView {
        themes::load(&self.paths.themes_dir(), &self.settings().display.theme)
    }

    pub fn duplicate_theme(&self, from: &str, name: &str) -> anyhow::Result<String> {
        self.require_full()?;
        themes::duplicate(&self.paths.themes_dir(), from, name).map_err(anyhow::Error::msg)
    }

    pub fn set_theme_value(
        &self,
        id: &str,
        path: &str,
        value: serde_json::Value,
    ) -> anyhow::Result<ThemeView> {
        self.require_full()?;
        themes::set_value(&self.paths.themes_dir(), id, path, value).map_err(anyhow::Error::msg)
    }

    /// The active theme deleted: back to Salon.
    pub fn delete_theme(&self, id: &str) -> anyhow::Result<()> {
        self.require_full()?;
        themes::delete(&self.paths.themes_dir(), id).map_err(anyhow::Error::msg)?;
        if self.settings().display.theme == id {
            self.update_settings(|s| s.display.theme = themes::SALON.into())?;
        }
        Ok(())
    }

    /// A file of the active theme (fonts), for the media protocol.
    pub fn theme_file(&self, name: &str) -> Option<PathBuf> {
        themes::file(
            &self.paths.themes_dir(),
            &self.settings().display.theme,
            name,
        )
    }

    pub fn theme_preview(&self, id: &str) -> Option<PathBuf> {
        themes::preview_file(&self.paths.themes_dir(), id)
    }

    pub fn event_scripts(&self) -> Vec<EventScripts> {
        let root = self.paths.scripts_dir();
        Event::ALL
            .iter()
            .map(|e| EventScripts {
                event: e.dir_name().into(),
                scripts: gu_events::scripts(&root, *e)
                    .iter()
                    .filter_map(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
                    .collect(),
            })
            .collect()
    }

    /// Runs the scripts of an event now, without a game (`GU_TEST=1`).
    pub fn test_event(&self, name: &str) -> anyhow::Result<Vec<ScriptReport>> {
        self.require_full()?;
        let ev = Event::parse(name).ok_or_else(|| anyhow!("unknown event {name}"))?;
        let timeout = Duration::from_secs(self.settings().events.timeout_s);
        let env = [("GU_TEST".to_string(), "1".to_string())];
        let out = gu_events::run(&self.paths.scripts_dir(), ev, None, &env, timeout);
        Ok(out
            .runs
            .into_iter()
            .map(|r| ScriptReport {
                script: r
                    .script
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                exit_code: r.exit_code,
                timed_out: r.timed_out,
                error: r.error,
                toasts: r.toasts,
            })
            .collect())
    }

    pub fn about(&self) -> About {
        let u = self.settings().updates;
        About {
            version: env!("CARGO_PKG_VERSION").into(),
            config_dir: self.paths.config_dir.display().to_string(),
            log_dir: self.paths.log_dir.display().to_string(),
            portable: self.paths.portable,
            // Android reads the GitHub release directly (A3.3), without an updater endpoint.
            updates_ready: cfg!(target_os = "android") || u.enabled,
        }
    }

    /// `config`, `logs`, `scripts` or `themes`, created when missing.
    pub fn folder(&self, which: &str) -> anyhow::Result<PathBuf> {
        let p = match which {
            "config" => self.paths.config_dir.clone(),
            "logs" => self.paths.log_dir.clone(),
            "scripts" => self.paths.scripts_dir(),
            "themes" => self.paths.themes_dir(),
            _ => bail!("unknown folder {which}"),
        };
        std::fs::create_dir_all(&p)?;
        Ok(p)
    }

    pub fn import_warnings(&self) -> Vec<String> {
        locked(&self.warnings).clone()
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

    fn players_file(&self) -> PathBuf {
        self.paths.emulators_config_dir().join("players.json")
    }

    /// Pads seen by SDL, player 1 first as saved in `players.json`.
    pub fn players(&self) -> Vec<gu_pads::Player> {
        gu_pads::players::assign(
            &gu_pads::sdl::Sdl3::locate().pads(),
            &gu_pads::players::load(&self.players_file()),
        )
    }

    /// The pad of `key` becomes player 1 at the next launch.
    pub fn set_player_one(&self, key: &str) -> anyhow::Result<Vec<gu_pads::Player>> {
        let path = self.players_file();
        let saved = gu_pads::players::load(&path);
        gu_pads::players::save(&path, &gu_pads::players::make_first(&saved, key))?;
        Ok(self.players())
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
        let lib = locked(&self.lib);
        let id = launch_target(&lib, cmd)?;
        // `--launch` and a second instance may name a game the Kid mode hides.
        if lib.restriction().kid_only && !lib.is_visible(id)? {
            anyhow::bail!("game_not_allowed");
        }
        Ok(id)
    }

    /// `--launch` / `--continue` given at startup: the window stays hidden until the game ends.
    pub fn set_startup(&self, cmd: Option<CliCommand>) {
        self.start_hidden.store(cmd.is_some(), Ordering::SeqCst);
        *locked(&self.startup) = cmd;
    }

    /// `--hidden`: the window waits for the interface to be asked for (stream session).
    pub fn set_start_hidden(&self, hidden: bool) {
        self.start_hidden.store(hidden, Ordering::SeqCst);
    }

    pub fn take_startup(&self) -> Option<CliCommand> {
        locked(&self.startup).take()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gu_app::settings::PcGamesSettings;
    use serde_json::json;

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
        s.importing.store(true, Ordering::SeqCst);
        assert!(s.import_now().unwrap().is_none());
        assert!(s.import_again.load(Ordering::SeqCst), "it runs once more");
        s.importing.store(false, Ordering::SeqCst);
        assert!(s.import_now().unwrap().is_some());
        assert!(!s.import_running());
        assert!(!s.import_again.load(Ordering::SeqCst));
        assert!(!s.rescan_due(), "just read");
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
}
