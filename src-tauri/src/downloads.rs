//! The download manager: queue, one tracker per install, persistence, events and the library
//! import when a game is done.
//!
//! The [`Manager`] is pure (no Tauri) so it can be tested; the thread and the events live in
//! [`start`].

use gu_downloads::client::ClientTracker;
use gu_downloads::steam::{steam_libraries, SteamTracker};
use gu_downloads::{now_s, Backend, Download, Progress, Queue, State};
use std::collections::HashMap;
use std::path::Path;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager as _};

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

/// What `install_game` resolved before the manager takes it.
#[derive(Debug, Clone, PartialEq)]
pub struct StartSpec {
    pub key: String,
    pub name: String,
    pub backend: Backend,
    /// Opened once (`steam://install/<appid>`): the user confirms in the store's window.
    pub install_uri: Option<String>,
}

type OpenUri = Box<dyn Fn(&str) + Send>;
type NewTracker = Box<dyn FnMut(&StartSpec) -> Option<Box<dyn Tracker>> + Send>;

pub struct Manager {
    pub queue: Queue,
    trackers: HashMap<String, Box<dyn Tracker>>,
    open: OpenUri,
    make: NewTracker,
}

impl Manager {
    pub fn new(queue: Queue, open: OpenUri, make: NewTracker) -> Self {
        Self {
            queue,
            trackers: HashMap::new(),
            open,
            make,
        }
    }

    /// Queues the game and opens its install URI. False when it was already queued.
    pub fn start(&mut self, spec: &StartSpec, now: i64) -> Result<bool, String> {
        if self.queue.get(&spec.key).is_some() {
            return Ok(false);
        }
        let tracker = (self.make)(spec)
            .ok_or_else(|| format!("{} cannot be installed from GameUnite", spec.name))?;
        if let Some(uri) = &spec.install_uri {
            (self.open)(uri);
        }
        let mut d = Download::new(&spec.key, &spec.name, spec.backend, now);
        d.state = State::WaitingForClient;
        self.queue.push(d);
        self.trackers.insert(spec.key.clone(), tracker);
        Ok(true)
    }

    /// Tracks again an item found in `downloads.json` (no window opened).
    pub fn resume(&mut self, d: &Download) {
        let spec = StartSpec {
            key: d.key.clone(),
            name: d.name.clone(),
            backend: d.backend,
            install_uri: None,
        };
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
        finished
    }

    pub fn move_to_front(&mut self, key: &str) {
        self.queue.move_to_front(key);
    }

    pub fn remove(&mut self, key: &str) {
        self.queue.remove(key);
        self.trackers.remove(key);
    }

    /// A paused item forgets its tracker and starts again from the queue.
    pub fn pause(&mut self, key: &str) {
        if let Some(d) = self.queue.get_mut(key) {
            if d.state == State::Running || d.state == State::WaitingForClient {
                d.state = State::Paused;
                self.trackers.remove(key);
            }
        }
    }

    pub fn resume_one(&mut self, key: &str, now: i64) {
        let Some(d) = self.queue.get(key).cloned() else {
            return;
        };
        if d.state != State::Paused {
            return;
        }
        let spec = StartSpec {
            key: d.key.clone(),
            name: d.name.clone(),
            backend: d.backend,
            install_uri: None,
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

fn tracker_for(spec: &StartSpec) -> Option<Box<dyn Tracker>> {
    let prefix = spec.key.split(':').next()?.to_string();
    match spec.backend {
        Backend::Steam => {
            let dir = gu_pcgames::platform::steam_dir()?;
            let appid = spec.key.split(':').nth(1)?;
            Some(Box::new(SteamTracker::new(appid, steam_libraries(&dir))))
        }
        Backend::Client => {
            let key = spec.key.clone();
            Some(Box::new(ClientTracker::new(
                &key,
                Box::new(move |k: &str| detected(&prefix, k)),
            )))
        }
        Backend::Legendary | Backend::Gogdl => None,
    }
}

impl Manager {
    pub fn production(queue: Queue) -> Self {
        Self::new(queue, Box::new(open_uri), Box::new(tracker_for))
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
                let (changed, finished) = state.tick_downloads(now_s());
                if changed {
                    let _ = app.emit("downloads-changed", state.downloads());
                }
                for (key, name) in finished {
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

use crate::state::AppState;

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
                Backend::Steam | Backend::Client => {
                    let states = runs.pop_front().unwrap_or_else(|| vec![State::Done]);
                    Some(Box::new(Fake::new(states)) as Box<dyn Tracker>)
                }
                _ => None,
            }),
        )
    }

    fn spec(key: &str, backend: Backend, uri: Option<&str>) -> StartSpec {
        StartSpec {
            key: key.into(),
            name: "Game".into(),
            backend,
            install_uri: uri.map(str::to_string),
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
        let mut m = manager(vec![], Arc::new(Mutex::new(Vec::new())));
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
}
