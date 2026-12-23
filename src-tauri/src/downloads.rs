//! The download manager: queue, one tracker per install, persistence, events and the library
//! import when a game is done.
//!
//! The [`Manager`] is pure (no Tauri) so it can be tested; the thread and the events live in
//! [`start`].

use gu_downloads::client::ClientTracker;
use gu_downloads::gogdl::GogdlParser;
use gu_downloads::legendary::LegendaryParser;
use gu_downloads::steam::{steam_libraries, SteamTracker};
use gu_downloads::tool::{RealRunner, ToolPlan, ToolTracker};
use gu_downloads::{now_s, Backend, Download, Progress, Queue, State};
use gu_pcgames::Store;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager as _};

use crate::state::AppState;
use gu_core::AppPaths;

/// Where an install goes, for the game page's install panel.
#[derive(Debug, Clone, serde::Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct InstallTarget {
    /// Known before the install for the tools only (D2).
    #[ts(type = "number | null")]
    pub size: Option<u64>,
    /// Empty when the store chooses its own folder (clients).
    pub folder: String,
    #[ts(type = "number | null")]
    pub free: Option<u64>,
}

/// What a tracker reports for its install.
pub trait Tracker: Send {
    fn poll_at(&mut self, now: i64) -> (State, Progress);
    /// Stops the process when the tracker owns one (tools).
    fn pause(&mut self) {}
    /// Stops the process and deletes what it was installing (tools).
    fn cancel(&mut self) {}
}

impl Tracker for SteamTracker {
    fn poll_at(&mut self, now: i64) -> (State, Progress) {
        SteamTracker::poll_at(self, now)
    }
}

impl Tracker for ClientTracker {
    fn poll_at(&mut self, now: i64) -> (State, Progress) {
        ClientTracker::poll_at(self, now)
    }
}

impl Tracker for ToolTracker {
    fn poll_at(&mut self, now: i64) -> (State, Progress) {
        ToolTracker::poll_at(self, now)
    }

    fn pause(&mut self) {
        ToolTracker::pause(self);
    }

    fn cancel(&mut self) {
        ToolTracker::cancel(self);
    }
}

/// What `install_game` resolved before the manager takes it.
#[derive(Debug, Clone, PartialEq)]
pub struct StartSpec {
    pub key: String,
    pub name: String,
    pub backend: Backend,
    /// Opened once (`steam://install/<appid>`): the user confirms in the store's window.
    pub install_uri: Option<String>,
    /// An update of an installed game rather than a first install (D2).
    pub update: bool,
}

type OpenUri = Box<dyn Fn(&str) + Send>;
type NewTracker = Box<dyn FnMut(&StartSpec) -> Option<Box<dyn Tracker>> + Send>;

pub struct Manager {
    pub queue: Queue,
    trackers: HashMap<String, Box<dyn Tracker>>,
    open: OpenUri,
    make: NewTracker,
    /// Tool downloads stopped because a game is running, resumed when it ends.
    auto_paused: HashSet<String>,
}

impl Manager {
    pub fn new(queue: Queue, open: OpenUri, make: NewTracker) -> Self {
        Self {
            queue,
            trackers: HashMap::new(),
            open,
            make,
            auto_paused: HashSet::new(),
        }
    }

    /// Queues the game and opens its install URI. False when it was already queued.
    pub fn start(&mut self, spec: &StartSpec, now: i64) -> Result<bool, String> {
        if self.queue.get(&spec.key).is_some() {
            return Ok(false);
        }
        let tool = matches!(spec.backend, Backend::Legendary | Backend::Gogdl);
        let mut d = Download::new(&spec.key, &spec.name, spec.backend, now);
        d.update = spec.update;
        if tool && self.tool_active(spec.backend) {
            // One tool download at a time per store: this one waits its turn in the queue.
            d.state = State::Queued;
            self.queue.push(d);
            return Ok(true);
        }
        let tracker = (self.make)(spec)
            .ok_or_else(|| format!("{} cannot be installed from GameUnite", spec.name))?;
        if let Some(uri) = &spec.install_uri {
            (self.open)(uri);
        }
        d.state = if tool {
            State::Running
        } else {
            State::WaitingForClient
        };
        self.queue.push(d);
        self.trackers.insert(spec.key.clone(), tracker);
        Ok(true)
    }

    /// A tool download of this store is running (or starting).
    fn tool_active(&self, backend: Backend) -> bool {
        self.queue.items.iter().any(|d| {
            d.backend == backend && matches!(d.state, State::WaitingForClient | State::Running)
        })
    }

    /// Starts the next queued tool download of each store, one per store.
    fn start_waiting_tools(&mut self) {
        for backend in [Backend::Legendary, Backend::Gogdl] {
            if self.tool_active(backend) {
                continue;
            }
            let Some(spec) = self
                .queue
                .items
                .iter()
                .find(|d| d.backend == backend && d.state == State::Queued)
                .map(|d| StartSpec {
                    key: d.key.clone(),
                    name: d.name.clone(),
                    backend: d.backend,
                    install_uri: None,
                    update: d.update,
                })
            else {
                continue;
            };
            if let Some(t) = (self.make)(&spec) {
                if let Some(d) = self.queue.get_mut(&spec.key) {
                    d.state = State::Running;
                }
                self.trackers.insert(spec.key, t);
            }
        }
    }

    /// Tracks again an item found in `downloads.json` (no window opened).
    pub fn resume(&mut self, d: &Download) {
        let spec = StartSpec {
            key: d.key.clone(),
            name: d.name.clone(),
            backend: d.backend,
            install_uri: None,
            update: d.update,
        };
        let tool = matches!(d.backend, Backend::Legendary | Backend::Gogdl);
        if tool && self.tool_active(d.backend) {
            return;
        }
        if let Some(t) = (self.make)(&spec) {
            self.trackers.insert(d.key.clone(), t);
        }
    }

    /// Polls every tracker; the keys that just finished (reported once).
    pub fn tick(&mut self, now: i64) -> Vec<String> {
        let keys: Vec<String> = self.trackers.keys().cloned().collect();
        let mut finished = Vec::new();
        for key in keys {
            let Some(tracker) = self.trackers.get_mut(&key) else {
                continue;
            };
            let (state, progress) = tracker.poll_at(now);
            if let Some(d) = self.queue.get_mut(&key) {
                d.state = state.clone();
                d.progress = progress;
            }
            if state == State::Done {
                finished.push(key);
            }
        }
        for key in &finished {
            self.queue.set_state(key, State::Done, now);
            self.trackers.remove(key);
        }
        self.start_waiting_tools();
        finished
    }

    pub fn move_to_front(&mut self, key: &str) {
        self.queue.move_to_front(key);
    }

    pub fn remove(&mut self, key: &str) {
        if let Some(t) = self.trackers.remove(key) {
            let mut t = t;
            t.cancel();
        }
        self.queue.remove(key);
        self.auto_paused.remove(key);
    }

    /// A paused item forgets its tracker and starts again from the queue.
    pub fn pause(&mut self, key: &str) {
        if let Some(d) = self.queue.get_mut(key) {
            if matches!(
                d.state,
                State::Running | State::WaitingForClient | State::Queued
            ) {
                d.state = State::Paused;
                if let Some(mut t) = self.trackers.remove(key) {
                    t.pause();
                }
            }
        }
    }

    /// "Pause downloads while playing": stops the tool processes, remembering them.
    pub fn pause_tools_for_game(&mut self) -> bool {
        let keys: Vec<String> = self
            .queue
            .items
            .iter()
            .filter(|d| {
                matches!(d.backend, Backend::Legendary | Backend::Gogdl)
                    && matches!(
                        d.state,
                        State::Queued | State::WaitingForClient | State::Running
                    )
            })
            .map(|d| d.key.clone())
            .collect();
        let any = !keys.is_empty();
        for key in keys {
            self.pause(&key);
            self.auto_paused.insert(key);
        }
        any
    }

    /// A game ended: the tool downloads it stopped start again.
    pub fn resume_tools_after_game(&mut self, now: i64) -> bool {
        let keys: Vec<String> = self.auto_paused.drain().collect();
        let any = !keys.is_empty();
        for key in keys {
            self.resume_one(&key, now);
        }
        any
    }

    pub fn resume_one(&mut self, key: &str, now: i64) {
        let Some(d) = self.queue.get(key).cloned() else {
            return;
        };
        // Paused, or stopped by a problem the player has just fixed (a full drive).
        if !matches!(d.state, State::Paused | State::Failed { .. }) {
            return;
        }
        let spec = StartSpec {
            key: d.key.clone(),
            name: d.name.clone(),
            backend: d.backend,
            install_uri: None,
            update: d.update,
        };
        if let Some(t) = (self.make)(&spec) {
            if let Some(item) = self.queue.get_mut(key) {
                item.state = State::WaitingForClient;
                item.added_at = now;
            }
            self.trackers.insert(key.to_string(), t);
        }
    }
}

/// Where the queue is kept between two starts.
pub fn queue_path(config_dir: &Path) -> std::path::PathBuf {
    config_dir.join("downloads.json")
}

/// Opens the store's window; a debug build may skip it for the end-to-end tests.
fn open_uri(uri: &str) {
    #[cfg(debug_assertions)]
    if std::env::var_os("GU_TEST_NO_OPEN").is_some() {
        tracing::info!("install URI (test, not opened): {uri}");
        return;
    }
    if let Err(e) = gu_launcher::spawn::open_uri(uri) {
        tracing::warn!("opening {uri}: {e}");
    }
}

/// The store's own detection: installed games of `prefix` seen by S4.
fn detected(prefix: &str, key: &str) -> bool {
    use gu_pcgames::PcSources;
    let mut sources = PcSources::default();
    match prefix {
        "steam" => sources.steam = true,
        "epic" => sources.epic = true,
        "ubisoft" => sources.ubisoft = true,
        "gog" => sources.gog = true,
        "ea" => sources.ea = true,
        "battlenet" => sources.battlenet = true,
        "xbox" => sources.xbox = true,
        _ => return false,
    }
    gu_pcgames::detect_all(sources, &[])
        .iter()
        .any(|g| g.installed && g.key() == key)
}

fn tracker_for(spec: &StartSpec, paths: &AppPaths) -> Option<Box<dyn Tracker>> {
    let prefix = spec.key.split(':').next()?.to_string();
    let id = spec.key.split(':').nth(1)?.to_string();
    match spec.backend {
        Backend::Steam => {
            let dir = gu_pcgames::platform::steam_dir()?;
            Some(Box::new(SteamTracker::new(&id, steam_libraries(&dir))))
        }
        Backend::Client => {
            let key = spec.key.clone();
            Some(Box::new(ClientTracker::new(
                &key,
                Box::new(move |k: &str| detected(&prefix, k)),
            )))
        }
        Backend::Legendary => {
            let exe = gu_app::store_auth::tool_exe(paths, "legendary")?;
            let settings = gu_app::settings::load_settings(&paths.settings_path());
            let dirs = settings
                .map(|s| s.pc_games.library_dirs)
                .unwrap_or_default();
            let library =
                gu_app::pc_library::ensure_dir(&gu_app::pc_library::dir_for(&dirs, Store::Epic))
                    .ok()?;
            let plan = ToolPlan {
                program: exe,
                args: if spec.update {
                    vec!["update".into(), id.clone(), "-y".into()]
                } else {
                    vec![
                        "install".into(),
                        id.clone(),
                        "--base-path".into(),
                        library.display().to_string(),
                        "--game-folder".into(),
                        id.clone(),
                        "-y".into(),
                        "--skip-sdl".into(),
                    ]
                },
                env: vec![(
                    "LEGENDARY_CONFIG_PATH".into(),
                    gu_app::store_auth::legendary_config(paths)
                        .display()
                        .to_string(),
                )],
                game_dir: Some(library.join(&id)),
                library_dir: library,
            };
            let (tracker, _) = ToolTracker::start(
                plan,
                Box::new(RealRunner),
                Box::new(LegendaryParser::default()),
            );
            Some(Box::new(tracker))
        }
        Backend::Gogdl => {
            let exe = gu_app::store_auth::tool_exe(paths, "gogdl")?;
            let auth = gu_app::store_auth::gogdl_auth_file(paths);
            let settings = gu_app::settings::load_settings(&paths.settings_path());
            let dirs = settings
                .map(|s| s.pc_games.library_dirs)
                .unwrap_or_default();
            let library =
                gu_app::pc_library::ensure_dir(&gu_app::pc_library::dir_for(&dirs, Store::Gog))
                    .ok()?;
            let folder = gu_app::pc_library::gog_info(&exe, &auth, &id)
                .ok()
                .and_then(|i| i.folder);
            let plan = ToolPlan {
                program: exe,
                args: vec![
                    "--auth-config-path".into(),
                    auth.display().to_string(),
                    "download".into(),
                    id,
                    "--platform".into(),
                    "windows".into(),
                    "--path".into(),
                    library.display().to_string(),
                ],
                env: Vec::new(),
                game_dir: folder.map(|f| library.join(f)),
                library_dir: library,
            };
            let (tracker, _) =
                ToolTracker::start(plan, Box::new(RealRunner), Box::new(GogdlParser::default()));
            Some(Box::new(tracker))
        }
    }
}

impl Manager {
    pub fn production(queue: Queue, paths: AppPaths) -> Self {
        Self::new(
            queue,
            Box::new(open_uri),
            Box::new(move |spec| tracker_for(spec, &paths)),
        )
    }
}

/// Emitted when a game is ready: the interface offers to play it.
#[derive(Debug, Clone, serde::Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DownloadFinished {
    pub key: String,
    pub name: String,
}

/// Ticks every second while the queue has items, waiting otherwise; persists on changes and
/// imports the library when a game is done.
pub fn start(app: AppHandle) {
    let (tx, rx) = mpsc::channel::<()>();
    app.state::<AppState>().set_downloads_waker(tx);
    let spawned = std::thread::Builder::new()
        .name("downloads".into())
        .spawn(move || loop {
            let state = app.state::<AppState>();
            let active = state.downloads_active();
            let wait = if active {
                Duration::from_secs(1)
            } else {
                Duration::from_secs(60)
            };
            if active {
                if state.pause_downloads_while_playing() {
                    if state.is_playing() {
                        state.pause_tool_downloads_for_game();
                    } else {
                        state.resume_tool_downloads_after_game();
                    }
                }
                let (changed, finished) = state.tick_downloads(now_s());
                if changed {
                    let _ = app.emit("downloads-changed", state.downloads());
                }
                for (key, name) in finished {
                    state.mark_store_updated(&key);
                    if let Err(e) = state.import_now() {
                        tracing::warn!("import after {key}: {e:#}");
                    }
                    // Another import may be running: the tile turns installed on the next one.
                    let _ = app.emit(
                        "library_changed",
                        crate::events::LibraryChanged::refreshed(),
                    );
                    let _ = app.emit(
                        "download-finished",
                        DownloadFinished {
                            key: key.clone(),
                            name: name.clone(),
                        },
                    );
                    let _ = app.emit("downloads-changed", state.downloads());
                }
            }
            if let Err(RecvTimeoutError::Disconnected) = rx.recv_timeout(wait) {
                break;
            }
        });
    if let Err(e) = spawned {
        tracing::warn!("downloads not started: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;
    use std::sync::{Arc, Mutex};

    struct Fake {
        states: VecDeque<State>,
        progress: Progress,
    }

    impl Fake {
        fn new(states: impl IntoIterator<Item = State>) -> Self {
            Self {
                states: states.into_iter().collect(),
                progress: Progress {
                    done: 1,
                    total: Some(2),
                    speed_bps: None,
                    eta_s: None,
                },
            }
        }
    }

    impl Tracker for Fake {
        fn poll_at(&mut self, _now: i64) -> (State, Progress) {
            let state = if self.states.len() > 1 {
                self.states.pop_front().unwrap()
            } else {
                self.states.front().cloned().unwrap_or(State::Running)
            };
            (state, self.progress.clone())
        }
    }

    fn manager(runs: Vec<Vec<State>>, opened: Arc<Mutex<Vec<String>>>) -> Manager {
        let mut runs = VecDeque::from(runs);
        Manager::new(
            Queue::default(),
            Box::new(move |uri| opened.lock().unwrap().push(uri.to_string())),
            Box::new(move |spec| match spec.backend {
                Backend::Steam | Backend::Client | Backend::Legendary | Backend::Gogdl => {
                    let states = runs.pop_front().unwrap_or_else(|| vec![State::Done]);
                    Some(Box::new(Fake::new(states)) as Box<dyn Tracker>)
                }
            }),
        )
    }

    fn spec(key: &str, backend: Backend, uri: Option<&str>) -> StartSpec {
        StartSpec {
            key: key.into(),
            name: "Game".into(),
            backend,
            install_uri: uri.map(str::to_string),
            update: false,
        }
    }

    #[test]
    fn a_steam_game_opens_its_uri_and_is_queued() {
        let opened = Arc::new(Mutex::new(Vec::new()));
        let mut m = manager(vec![vec![State::WaitingForClient]], opened.clone());
        assert!(m
            .start(
                &spec(
                    "steam:1145360",
                    Backend::Steam,
                    Some("steam://install/1145360")
                ),
                10
            )
            .unwrap());
        assert_eq!(
            opened.lock().unwrap().as_slice(),
            ["steam://install/1145360"]
        );
        let d = m.queue.get("steam:1145360").unwrap();
        assert_eq!(d.backend, Backend::Steam);
        assert_eq!(d.state, State::WaitingForClient);
        assert!(!m
            .start(
                &spec(
                    "steam:1145360",
                    Backend::Steam,
                    Some("steam://install/1145360")
                ),
                11
            )
            .unwrap());
        assert_eq!(opened.lock().unwrap().len(), 1, "a game is queued once");
    }

    #[test]
    fn a_client_game_queues_a_client_download() {
        let opened = Arc::new(Mutex::new(Vec::new()));
        let mut m = manager(vec![vec![State::WaitingForClient]], opened.clone());
        m.start(
            &spec("ubisoft:720", Backend::Client, Some("uplay://install/720")),
            10,
        )
        .unwrap();
        assert_eq!(m.queue.get("ubisoft:720").unwrap().backend, Backend::Client);
        assert_eq!(opened.lock().unwrap().len(), 1);
    }

    #[test]
    fn a_no_tracker_game_is_refused() {
        let mut m = Manager::new(Queue::default(), Box::new(|_| {}), Box::new(|_| None));
        assert!(m
            .start(&spec("epic:A", Backend::Legendary, None), 10)
            .is_err());
        assert!(m.queue.items.is_empty());
    }

    #[test]
    fn tick_updates_the_queue_and_reports_a_finished_key_once() {
        let opened = Arc::new(Mutex::new(Vec::new()));
        let mut m = manager(vec![vec![State::Running, State::Done]], opened);
        m.start(&spec("steam:1", Backend::Steam, None), 10).unwrap();
        assert!(m.tick(11).is_empty());
        let d = m.queue.get("steam:1").unwrap();
        assert_eq!(d.state, State::Running);
        assert_eq!(d.progress.done, 1);
        assert_eq!(m.tick(12), vec!["steam:1"]);
        assert!(m.queue.items.is_empty());
        assert_eq!(m.queue.completed[0].key, "steam:1");
        assert!(m.tick(13).is_empty(), "reported once");
    }

    #[test]
    fn queue_actions_move_remove_and_pause() {
        let opened = Arc::new(Mutex::new(Vec::new()));
        let mut m = manager(
            vec![
                vec![State::Running, State::WaitingForClient],
                vec![State::Running, State::WaitingForClient],
            ],
            opened,
        );
        m.start(&spec("steam:1", Backend::Steam, None), 10).unwrap();
        m.start(&spec("steam:2", Backend::Steam, None), 10).unwrap();
        m.move_to_front("steam:2");
        assert_eq!(m.queue.items[0].key, "steam:2");
        m.pause("steam:2");
        assert_eq!(m.queue.get("steam:2").unwrap().state, State::Paused);
        m.remove("steam:1");
        assert!(m.queue.get("steam:1").is_none());
    }

    #[test]
    fn a_download_that_failed_starts_again() {
        let failed = State::Failed {
            reason: "No space left on the drive".into(),
        };
        let mut m = manager(
            vec![vec![failed.clone()], vec![State::Running]],
            Arc::new(Mutex::new(Vec::new())),
        );
        m.start(&spec("epic:A", Backend::Legendary, None), 10)
            .unwrap();
        m.tick(11);
        assert_eq!(m.queue.get("epic:A").unwrap().state, failed);
        m.resume_one("epic:A", 20);
        m.tick(21);
        assert_eq!(m.queue.get("epic:A").unwrap().state, State::Running);
    }

    #[test]
    fn one_tool_download_runs_at_a_time_per_store() {
        let opened = Arc::new(Mutex::new(Vec::new()));
        let mut m = manager(
            vec![
                vec![State::Running, State::Done],
                vec![State::Running, State::Running],
            ],
            opened,
        );
        m.start(&spec("epic:A", Backend::Legendary, None), 10)
            .unwrap();
        m.start(&spec("epic:B", Backend::Legendary, None), 10)
            .unwrap();
        m.start(&spec("gog:9", Backend::Gogdl, None), 10).unwrap();
        assert_eq!(m.queue.get("epic:A").unwrap().state, State::Running);
        assert_eq!(
            m.queue.get("epic:B").unwrap().state,
            State::Queued,
            "the second Epic install waits for the first"
        );
        assert_eq!(
            m.queue.get("gog:9").unwrap().state,
            State::Running,
            "GOG runs beside Epic"
        );
        assert!(m.tick(11).is_empty());
        assert_eq!(m.tick(12), vec!["epic:A"]);
        assert_eq!(
            m.queue.get("epic:B").unwrap().state,
            State::Running,
            "the next Epic install starts when the first finishes"
        );
    }
}
