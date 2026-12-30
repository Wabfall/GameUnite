//! Everything the commands, the media protocol and the game thread share.

use crate::events::{PadChanged, ScrapeStatus};
use anyhow::Context;
use gu_app::android::{IntentHost, IntentSignal};
use gu_app::cli::CliCommand;
use gu_app::credentials::Secrets;
use gu_app::modes::{self, CodeGate};
use gu_app::pipeline::{load_sources, Sources};
use gu_app::settings::{load_settings, Settings};
use gu_core::locked;
use gu_core::{AppPaths, FsStorage, MediaKind, Storage};
use gu_input::InputHandle;
use gu_install::android::AndroidInstallHost;
use gu_launcher::HostEnv;
use gu_library::Library;
use gu_media::ThumbCache;
use gu_scraper::engine::Engine;
use gu_scraper::http::{Http, ReqwestHttp};
use readers::Readers;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{mpsc, Arc, Mutex, RwLock};
use std::time::Instant;

mod appearance;
mod cheevos;
mod controls;
mod downloads;
mod emulators;
mod esde;
mod library;
mod platform;
mod playing;
mod readers;
mod remote;
mod scraping;
mod settings;
mod stores;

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

#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, ts_rs::TS)]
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
    #[cfg_attr(not(desktop), allow(dead_code))]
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

/// What the platform gives. On Android its parts are set once the plugin is up.
struct Platform {
    secrets: Arc<SecretsSlot>,
    http: Mutex<Option<Arc<dyn Http>>>,
    /// Where ROM folders are read: local files, or the Android SAF bridge.
    storage: Mutex<Arc<dyn Storage>>,
    /// Android: the package-manager environment behind `androidpackage` find rules.
    host_env: Mutex<Option<Arc<dyn HostEnv>>>,
    /// Android: starts intents and reads usage stats.
    intent_host: Mutex<Option<Arc<dyn IntentHost>>>,
    /// Android: the system installer and the official store pages.
    install_host: Mutex<Option<Arc<dyn AndroidInstallHost>>>,
    /// Android: lists the installed apps (icons exported under the given media folder).
    apps: Mutex<Option<AppsSource>>,
    /// Android: how it sees the network towards a paired host.
    network_look: Mutex<Option<gu_app::network::Look>>,
}

/// The reading of the folders and the stores.
#[derive(Default)]
pub(crate) struct Import {
    pub(crate) running: AtomicBool,
    /// Asked while one was running: it runs once more, the folders may have changed.
    again: AtomicBool,
    last: Mutex<Option<Instant>>,
    /// Unreadable files of the last one (Settings › Library).
    warnings: Mutex<Vec<String>>,
    /// Local game folders are watched; network roots are rescanned on a timer.
    rom_watch: Mutex<Option<gu_app::watch::Watcher>>,
}

/// The consoles, the emulators and the folders, as last read.
#[derive(Default)]
struct ReadSources {
    read: Option<Arc<Sources>>,
    /// How many times they were forgotten: what was being read at that moment is out of date.
    forgotten: u64,
}

/// The game being played, the last one, and the one asked for on the command line.
#[derive(Default)]
struct Playing {
    active: Mutex<Option<Active>>,
    last_log: Mutex<Option<PathBuf>>,
    /// The last finished game and its played seconds, for the link's status.
    last_session: Mutex<Option<(String, u64)>>,
    startup: Mutex<Option<CliCommand>>,
    start_hidden: AtomicBool,
}

#[derive(Default)]
struct Controls {
    input: Mutex<Option<InputHandle>>,
    pad: Mutex<Option<PadChanged>>,
}

#[derive(Default)]
struct Scraping {
    status: Mutex<ScrapeStatus>,
    /// Built on first use; rebuilt after the account or the settings change. Held for a whole
    /// job (downloads included): never lock it from a command.
    engine: Mutex<Option<Engine>>,
    /// The account or the settings changed: the next job builds a new engine.
    engine_stale: AtomicBool,
    waker: Mutex<Option<mpsc::Sender<()>>>,
}

/// The emulators to install, one after the other.
#[derive(Default)]
struct Installs {
    jobs: Mutex<VecDeque<InstallJob>>,
    waiting: Mutex<WaitingInstalls>,
    status: Mutex<InstallProgress>,
    waker: Mutex<Option<mpsc::Sender<()>>>,
}

/// The PC games to install, one after the other.
struct Downloads {
    manager: Mutex<crate::downloads::Manager>,
    waker: Mutex<Option<mpsc::Sender<()>>>,
}

/// This PC lends its games to other devices.
#[derive(Default)]
pub(crate) struct Hosting {
    /// The play request a stream session will consume (R1).
    pub(crate) pending_plays: gu_app::remote_host::PendingPlays,
    /// The server and its mDNS announcement, when the setting is on.
    pub(crate) server: Mutex<Option<crate::remote::RunningHost>>,
    /// Its port was taken: a new try is on its way.
    pub(crate) retrying: AtomicBool,
    /// The local endpoint `gameunite --stream-session` talks to.
    pub(crate) local_session: Mutex<Option<gu_link::local::LocalHandle>>,
}

/// Each part has its own locks: a command waits only for the part it reads.
pub struct AppState {
    pub paths: AppPaths,
    home: PathBuf,
    settings: RwLock<Settings>,
    /// The connection that writes.
    lib: Mutex<Library>,
    /// The ones the screens read with.
    readers: Readers,
    /// The one the images are found with.
    media_lib: Mutex<Library>,
    pub thumbs: ThumbCache,
    sources: Mutex<ReadSources>,
    gate: Mutex<CodeGate>,
    esde_waker: Mutex<Option<mpsc::Sender<()>>>,
    platform: Platform,
    pub(crate) import: Import,
    playing: Playing,
    controls: Controls,
    scraping: Scraping,
    installs: Installs,
    downloads: Downloads,
    pub(crate) hosting: Hosting,
}

/// Lists the launchable apps and exports their icons under `<media dir>/android`.
pub(crate) type AppsSource =
    Arc<dyn Fn(&Path) -> Vec<gu_app::android_apps::AppEntry> + Send + Sync>;

/// The Android applicationId (`build.gradle.kts`); `select` drops it from the app list.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
const OWN_PACKAGE: &str = "app.gameunite";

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
        let readers = Readers::open(&paths.db_path(), modes::restriction(&settings))
            .context("opening the library to read it")?;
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
            readers,
            media_lib: Mutex::new(media_lib),
            sources: Mutex::default(),
            gate: Mutex::default(),
            esde_waker: Mutex::default(),
            platform: Platform {
                secrets: Arc::new(SecretsSlot(Mutex::new(secrets))),
                http: Mutex::default(),
                storage: Mutex::new(Arc::new(FsStorage)),
                host_env: Mutex::default(),
                intent_host: Mutex::default(),
                install_host: Mutex::default(),
                apps: Mutex::default(),
                network_look: Mutex::default(),
            },
            import: Import::default(),
            playing: Playing::default(),
            controls: Controls::default(),
            scraping: Scraping::default(),
            installs: Installs::default(),
            downloads: Downloads {
                manager: Mutex::new(crate::downloads::Manager::production(queue, download_paths)),
                waker: Mutex::default(),
            },
            hosting: Hosting::default(),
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
        state.platform.http = Mutex::new(new_http_client());
        if locked(&state.platform.http).is_none() {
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
                    locked(&self.import.warnings).extend(lines);
                }
                if let Err(e) = self.update_settings(|s| s.systems.migrated_from_esde = true) {
                    tracing::warn!("systems migration flag not saved: {e:#}");
                }
            }
            Err(e) => tracing::warn!("systems migration: {e:#}"),
        }
    }
}

#[cfg(test)]
pub(crate) mod tests;
