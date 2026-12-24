//! Android launching: intents and play time (spec §7.2).
//!
//! Android lets an app start another one, never watch or close it. A game therefore ends when
//! GameUnite comes back to the front (`app-resumed`); the play time is that interval, or the
//! emulator's foreground time from `UsageStatsManager` when the user granted usage access.

use crate::play::{FailureKind, LaunchFailure};
use crate::remote_play::{MoonlightStream, RemoteTrouble, StartError, Streamer};
use gu_core::GameId;
use gu_launcher::IntentSpec;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

/// The emulator came back before this: it refused the intent.
pub const QUICK_EXIT: Duration = Duration::from_secs(5);
pub const CLOSED_RIGHT_AWAY: &str = "The emulator closed right away";

/// An answer of Android kept for a moment. Threads that ask together wait for one answer: the
/// questions of an import and of a launch would otherwise follow each other without end.
pub struct Kept<T>(Mutex<Option<(Instant, String, T)>>);

impl<T: Clone> Kept<T> {
    const FOR: Duration = Duration::from_secs(2);

    pub const fn new() -> Self {
        Self(Mutex::new(None))
    }

    /// The answer about `name`: the last one while it is fresh, else `ask`'s. No answer is not
    /// kept.
    pub fn get(&self, name: &str, ask: impl FnOnce() -> Option<T>) -> Option<T> {
        let mut kept = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((at, about, answer)) = kept.as_ref() {
            if about == name && at.elapsed() < Self::FOR {
                return Some(answer.clone());
            }
        }
        let answer = ask();
        *kept = answer
            .clone()
            .map(|answer| (Instant::now(), name.to_string(), answer));
        answer
    }

    /// Something was installed, removed or allowed.
    pub fn forget(&self) {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }
}

impl<T: Clone> Default for Kept<T> {
    fn default() -> Self {
        Self::new()
    }
}

/// What only Android can do for a launch: start an intent and read usage stats.
///
/// The Tauri plugin implements it; tests use a fake.
pub trait IntentHost: Send + Sync {
    fn launch(&self, spec: &IntentSpec) -> Result<(), String>;

    /// Foreground seconds of `package` between the two epoch seconds, when usage access is
    /// granted and the system knows the package.
    fn usage_time(&self, package: &str, from: i64, to: i64) -> Option<f64> {
        let _ = (package, from, to);
        None
    }
}

/// The `app-resumed` signal shared by the app state and the game thread.
#[derive(Debug, Default)]
pub struct IntentSignal {
    resumed: Mutex<bool>,
    waiters: Condvar,
}

impl IntentSignal {
    /// The app came back to the front: the intent session can end.
    pub fn resume(&self) {
        let mut resumed = self.resumed.lock().unwrap_or_else(|e| e.into_inner());
        *resumed = true;
        self.waiters.notify_all();
    }

    pub fn is_resumed(&self) -> bool {
        *self.resumed.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Blocks until the app resumes; true when it did, false on timeout.
    pub fn wait_timeout(&self, timeout: Duration) -> bool {
        let resumed = self.resumed.lock().unwrap_or_else(|e| e.into_inner());
        let (resumed, result) = self
            .waiters
            .wait_timeout_while(resumed, timeout, |resumed| !*resumed)
            .unwrap_or_else(|e| e.into_inner());
        !result.timed_out() && *resumed
    }

    pub fn wait(&self) {
        let mut resumed = self.resumed.lock().unwrap_or_else(|e| e.into_inner());
        while !*resumed {
            resumed = self
                .waiters
                .wait(resumed)
                .unwrap_or_else(|e| e.into_inner());
        }
    }
}

/// Exported by Moonlight Android and its forks, under this class name in all of them (see the
/// Android section of `moonlight.rs`).
pub const MOONLIGHT_SHORTCUT: &str = "com.limelight.ShortcutTrampoline";

/// An application that streams a PC's games here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StreamClient {
    pub package: &'static str,
    pub name: &'static str,
}

/// Artemis first: who installs a fork made for Apollo beside Moonlight means to use it.
pub const STREAM_CLIENTS: [StreamClient; 2] = [
    StreamClient {
        package: "com.limelight.noir",
        name: "Artemis",
    },
    StreamClient {
        package: "com.limelight",
        name: "Moonlight",
    },
];

/// The streaming application of the last launch, and whether a game ran through it. No
/// application tells whether it is paired with the PC: with two of them, only trying does.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClientMemory {
    package: String,
    worked: bool,
}

impl ClientMemory {
    fn path(remote_dir: &Path) -> PathBuf {
        remote_dir.join("stream-client.json")
    }

    pub fn load(remote_dir: &Path) -> Self {
        std::fs::read_to_string(Self::path(remote_dir))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, remote_dir: &Path) {
        let written = serde_json::to_vec(self)
            .map_err(anyhow::Error::from)
            .and_then(|json| Ok(std::fs::write(Self::path(remote_dir), json)?));
        if let Err(e) = written {
            tracing::warn!("remembering the streaming application: {e:#}");
        }
    }

    /// The application to use among the installed ones: the remembered one, else the first of
    /// [`STREAM_CLIENTS`].
    pub fn choose(&self, installed: &[String]) -> Option<StreamClient> {
        let mut there = STREAM_CLIENTS
            .into_iter()
            .filter(|c| installed.iter().any(|p| p == c.package));
        let first = there.next()?;
        Some(
            std::iter::once(first)
                .chain(there)
                .find(|c| c.package == self.package)
                .unwrap_or(first),
        )
    }

    pub fn worked(client: StreamClient) -> Self {
        Self {
            package: client.package.into(),
            worked: true,
        }
    }

    /// No game came through `client`: the other installed one is next, unless `client` has
    /// worked before (then it is not the pairing).
    pub fn after_failure(
        &self,
        client: StreamClient,
        installed: &[String],
    ) -> Option<StreamClient> {
        if self.worked && self.package == client.package {
            return None;
        }
        STREAM_CLIENTS
            .into_iter()
            .find(|c| c.package != client.package && installed.iter().any(|p| p == c.package))
    }

    pub fn next(client: StreamClient) -> Self {
        Self {
            package: client.package.into(),
            worked: false,
        }
    }
}

/// The app the host's streamer opens, as far as the host said.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamApp {
    pub name: String,
    pub id: Option<i64>,
    pub uuid: Option<String>,
}

impl StreamApp {
    pub fn named(name: &str) -> Self {
        Self {
            name: name.into(),
            id: None,
            uuid: None,
        }
    }
}

/// What each paired host said of its "GameUnite" app the last time it answered
/// (`stream-apps.json`): the stream that opens a closed GameUnite asks for the same app, and
/// Artemis and Moonlight do not find it by its name alone in an old list.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
struct KnownApps(std::collections::BTreeMap<String, KnownApp>);

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
struct KnownApp {
    id: Option<i64>,
    uuid: Option<String>,
}

impl KnownApps {
    fn load(path: &Path) -> Self {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }
}

/// A streaming host as Sunshine/Apollo's plain-HTTP `/serverinfo` describes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MoonlightHost {
    /// `root.uniqueid`: the UUID Moonlight stores for this PC.
    pub uuid: String,
    /// `root.hostname`: the name Moonlight shows for this PC.
    pub name: String,
}

/// Reads `uniqueid` and `hostname` from `/serverinfo`, decoding the usual XML entities.
///
/// `/serverinfo` is served over plain HTTP (default port 47989), before any pairing: the
/// host's UUID is not private data Moonlight owns, it belongs to Sunshine/Apollo.
pub fn parse_serverinfo(xml: &str) -> Option<MoonlightHost> {
    let uuid = xml_element(xml, "uniqueid")?;
    let name = xml_element(xml, "hostname")?;
    if uuid.is_empty() || name.is_empty() {
        return None;
    }
    Some(MoonlightHost { uuid, name })
}

fn xml_element(xml: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let start = xml.find(&open)? + open.len();
    let end = xml[start..].find(&close)? + start;
    Some(xml_unescape(&xml[start..end]))
}

fn xml_unescape(text: &str) -> String {
    text.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

/// Finds the host's streamer; asked once the host is awake.
pub type FindHost = Box<dyn Fn() -> Result<MoonlightHost, String>>;

/// Starts Moonlight or Artemis through the plugin; the stream ends at the next `app-resumed`.
pub struct MoonlightStreamer {
    plugin: Arc<dyn IntentHost>,
    client: Option<StreamClient>,
    host: FindHost,
    app: Mutex<StreamApp>,
    /// Where the host's app is remembered, and the host's id there.
    known: Option<(PathBuf, String)>,
    signal: Arc<IntentSignal>,
}

impl MoonlightStreamer {
    /// `client`: none when this device has neither application.
    pub fn new(
        plugin: Arc<dyn IntentHost>,
        client: Option<StreamClient>,
        host: FindHost,
        app: &str,
        signal: Arc<IntentSignal>,
    ) -> Self {
        Self {
            plugin,
            client,
            host,
            app: Mutex::new(StreamApp::named(app)),
            known: None,
            signal,
        }
    }

    /// Starts from what `host` said of its app before, and keeps what it says next.
    pub fn remembering(mut self, remote_dir: &Path, host: &str) -> Self {
        let path = remote_dir.join("stream-apps.json");
        if let Some(known) = KnownApps::load(&path).0.remove(host) {
            let app = self.app.get_mut().unwrap_or_else(|e| e.into_inner());
            app.id = known.id;
            app.uuid = known.uuid;
        }
        self.known = Some((path, host.to_string()));
        self
    }
}

impl Streamer for MoonlightStreamer {
    fn start(&self) -> Result<Box<dyn MoonlightStream>, StartError> {
        let client = self.client.ok_or_else(|| StartError {
            trouble: RemoteTrouble::NoClient,
            detail: crate::moonlight::MOONLIGHT_ANDROID_HINT.into(),
        })?;
        let host = (self.host)().map_err(|detail| StartError {
            trouble: RemoteTrouble::NoStreamer,
            detail,
        })?;
        let app = self.app.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let spec = crate::moonlight::android_intent(client.package, &host, &app);
        self.plugin.launch(&spec)?;
        Ok(Box::new(ResumeStream {
            signal: self.signal.clone(),
        }))
    }

    fn answers(&self) -> bool {
        (self.host)().is_ok()
    }

    fn know_app(&self, id: Option<i64>, uuid: Option<&str>) {
        let mut app = self.app.lock().unwrap_or_else(|e| e.into_inner());
        app.id = id;
        app.uuid = uuid.map(str::to_string);
        let Some((path, host)) = &self.known else {
            return;
        };
        let mut known = KnownApps::load(path);
        let said = KnownApp {
            id: app.id,
            uuid: app.uuid.clone(),
        };
        if known.0.get(host) == Some(&said) {
            return;
        }
        known.0.insert(host.clone(), said);
        let written = serde_json::to_vec(&known)
            .map_err(anyhow::Error::from)
            .and_then(|json| Ok(std::fs::write(path, json)?));
        if let Err(e) = written {
            tracing::warn!("remembering the host's streamer app: {e:#}");
        }
    }
}

/// The stream is over when GameUnite comes back to the front (Android cannot watch the app).
struct ResumeStream {
    signal: Arc<IntentSignal>,
}

impl MoonlightStream for ResumeStream {
    fn exited(&mut self) -> bool {
        self.signal.is_resumed()
    }

    fn stop(&mut self) {
        // Android does not let one app close another: returning to GameUnite is the only stop.
    }
}

/// One game started through an intent, from the launch to the next `app-resumed`.
pub struct IntentSession {
    pub package: String,
    signal: Arc<IntentSignal>,
    started: Instant,
    started_epoch: i64,
}

/// How an intent session ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IntentEnd {
    /// Back within [QUICK_EXIT]: the emulator refused the intent.
    ClosedRightAway,
    Played {
        duration_s: i64,
    },
}

impl IntentEnd {
    pub fn failure(&self, id: GameId, name: &str) -> Option<LaunchFailure> {
        match self {
            IntentEnd::ClosedRightAway => Some(closed_right_away(id, name)),
            IntentEnd::Played { .. } => None,
        }
    }
}

pub fn closed_right_away(id: GameId, name: &str) -> LaunchFailure {
    LaunchFailure::new(id, name, FailureKind::ClosedRightAway, CLOSED_RIGHT_AWAY)
}

impl IntentSession {
    /// Starts the intent now; the signal is ready before the emulator can come back.
    pub fn start(host: &dyn IntentHost, spec: &IntentSpec) -> Result<Self, String> {
        let started = Instant::now();
        let started_epoch = chrono::Utc::now().timestamp();
        host.launch(spec)?;
        Ok(Self {
            package: spec.package.clone(),
            signal: Arc::new(IntentSignal::default()),
            started,
            started_epoch,
        })
    }

    /// Clone it into the app state, whose `on_app_resumed` sets it.
    pub fn signal(&self) -> Arc<IntentSignal> {
        self.signal.clone()
    }

    pub fn wait(&self) {
        self.signal.wait();
    }

    pub fn wait_timeout(&self, timeout: Duration) -> bool {
        self.signal.wait_timeout(timeout)
    }

    pub fn elapsed(&self) -> Duration {
        self.started.elapsed()
    }

    /// The outcome for an interval; usage stats replace it when available.
    pub fn outcome(
        &self,
        host: Option<&dyn IntentHost>,
        elapsed: Duration,
        now_epoch: i64,
    ) -> IntentEnd {
        if elapsed < QUICK_EXIT {
            return IntentEnd::ClosedRightAway;
        }
        let interval = elapsed.as_secs() as f64;
        let played = host
            .and_then(|h| h.usage_time(&self.package, self.started_epoch, now_epoch))
            .unwrap_or(interval);
        IntentEnd::Played {
            duration_s: played.max(0.0).round() as i64,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gu_launcher::{Extra, Flag};
    use std::collections::BTreeMap;
    use std::sync::Mutex;

    #[test]
    fn an_answer_is_asked_once_for_many_consoles() {
        let kept = Kept::new();
        let asked = std::sync::atomic::AtomicUsize::new(0);
        let ask = || {
            asked.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            std::thread::sleep(Duration::from_millis(20));
            Some(vec!["com.retroarch".to_string()])
        };
        // An import and a launch look for the emulators of every console at the same time.
        std::thread::scope(|s| {
            for _ in 0..4 {
                s.spawn(|| {
                    for _ in 0..25 {
                        assert_eq!(kept.get("", ask).unwrap(), ["com.retroarch"]);
                    }
                });
            }
        });
        assert_eq!(asked.load(std::sync::atomic::Ordering::SeqCst), 1);
    }

    #[test]
    fn an_answer_is_asked_again_when_it_may_have_changed() {
        let kept = Kept::new();
        assert_eq!(kept.get("a", || None::<u8>), None);
        assert_eq!(kept.get("a", || Some(1)), Some(1), "no answer is not kept");
        assert_eq!(kept.get("a", || Some(2)), Some(1));
        assert_eq!(kept.get("b", || Some(3)), Some(3), "another app");
        kept.forget();
        assert_eq!(kept.get("b", || Some(4)), Some(4));
    }

    #[derive(Default)]
    struct FakeHost {
        launched: Mutex<Vec<IntentSpec>>,
        usage: Option<f64>,
    }

    impl IntentHost for FakeHost {
        fn launch(&self, spec: &IntentSpec) -> Result<(), String> {
            self.launched
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .push(spec.clone());
            Ok(())
        }

        fn usage_time(&self, _package: &str, _from: i64, _to: i64) -> Option<f64> {
            self.usage
        }
    }

    fn spec() -> IntentSpec {
        IntentSpec {
            package: "com.retroarch.aarch64".into(),
            activity: Some("com.retroarch.browser.retroactivity.RetroActivityFuture".into()),
            action: Some("android.intent.action.VIEW".into()),
            category: None,
            mime: None,
            data: Some("content://roms/snes/Mario.sfc".into()),
            extras: BTreeMap::from([(
                "ROM".to_string(),
                Extra::Str("/storage/emulated/0/ROMs/snes/Mario.sfc".into()),
            )]),
            flags: vec![Flag::ClearTask],
            grant_read: true,
        }
    }

    #[test]
    fn the_launch_calls_the_host_with_the_spec() {
        let host = FakeHost::default();
        let session = IntentSession::start(&host, &spec()).unwrap();
        assert_eq!(session.package, "com.retroarch.aarch64");
        assert_eq!(*host.launched.lock().unwrap(), vec![spec()]);
    }

    #[test]
    fn the_session_ends_at_the_next_app_resumed() {
        let host = FakeHost::default();
        let session = IntentSession::start(&host, &spec()).unwrap();
        assert!(
            !session.wait_timeout(Duration::from_millis(20)),
            "nothing resumed yet"
        );
        let signal = session.signal();
        let waiter = std::thread::spawn(move || signal.resume());
        assert!(
            session.wait_timeout(Duration::from_secs(2)),
            "resume must end the wait"
        );
        waiter.join().unwrap();
    }

    #[test]
    fn a_resume_within_five_seconds_is_a_failure_without_play_time() {
        let session = IntentSession::start(&FakeHost::default(), &spec()).unwrap();
        let end = session.outcome(None, Duration::from_secs(2), 1_000);
        assert_eq!(end, IntentEnd::ClosedRightAway);
        let failure = end.failure(7, "Mario").unwrap();
        assert_eq!(failure.kind, FailureKind::ClosedRightAway);
        assert_eq!(&*failure.message, CLOSED_RIGHT_AWAY);
    }

    #[test]
    fn a_later_resume_uses_the_elapsed_interval() {
        let session = IntentSession::start(&FakeHost::default(), &spec()).unwrap();
        assert_eq!(
            session.outcome(None, Duration::from_secs(125), 1_000),
            IntentEnd::Played { duration_s: 125 }
        );
    }

    #[test]
    fn usage_stats_replace_the_interval() {
        let host = FakeHost {
            usage: Some(90.0),
            ..FakeHost::default()
        };
        let session = IntentSession::start(&host, &spec()).unwrap();
        assert_eq!(
            session.outcome(Some(&host), Duration::from_secs(125), 1_000),
            IntentEnd::Played { duration_s: 90 }
        );
    }

    #[test]
    fn the_manifest_queries_every_catalog_android_package() {
        let rules = gu_esde::find_rules::parse_find_rules(CATALOG_FIND_RULES).unwrap();
        let mut wanted: std::collections::BTreeSet<String> = rules
            .emulators
            .values()
            .flatten()
            .filter(|rule| rule.kind == gu_esde::find_rules::RuleKind::AndroidPackage)
            .flat_map(|rule| rule.entries.iter())
            .filter_map(|entry| entry.split('/').next())
            .filter(|package| !package.is_empty())
            .map(str::to_string)
            .collect();
        wanted.extend(json_packages(CATALOG_SYSTEMS));
        wanted.extend(json_packages(CATALOG_EMULATORS));
        wanted.extend(STREAM_CLIENTS.iter().map(|c| c.package.to_string()));
        let queried = manifest_packages(APP_MANIFEST);
        let missing: Vec<&String> = wanted.difference(&queried).collect();
        assert!(
            missing.is_empty(),
            "add these packages to the manifest's <queries>: {missing:?}"
        );
        assert!(
            !APP_MANIFEST.contains("android.permission.QUERY_ALL_PACKAGES"),
            "use <queries>, never the all-packages permission"
        );
    }

    const CATALOG_FIND_RULES: &str = include_str!("../../../catalog/find_rules/android.xml");
    const CATALOG_SYSTEMS: &str = include_str!("../../../catalog/systems.json");
    const CATALOG_EMULATORS: &str = include_str!("../../../catalog/emulators.json");
    const APP_MANIFEST: &str =
        include_str!("../../../src-tauri/gen/android/app/src/main/AndroidManifest.xml");

    fn manifest_packages(xml: &str) -> std::collections::BTreeSet<String> {
        xml.split("<package")
            .skip(1)
            .filter_map(|part| part.split("android:name=\"").nth(1))
            .filter_map(|part| part.split('"').next())
            .map(str::to_string)
            .collect()
    }

    /// Literal package names of a catalogue file (`"package": "com.x"`, `%ANDROIDAPP%=com.x/`).
    fn json_packages(json: &str) -> Vec<String> {
        let mut out = Vec::new();
        for line in json.lines() {
            let line = line.trim();
            if let Some(rest) = line.strip_prefix("\"package\"") {
                if let Some(value) = rest.split('"').nth(1) {
                    out.push(value.to_string());
                }
            }
            if let Some((_, rest)) = line.split_once("%ANDROIDAPP%=") {
                if let Some(package) = rest.split(['/', '"']).next() {
                    if package.contains('.') && !package.contains('%') {
                        out.push(package.to_string());
                    }
                }
            }
        }
        out
    }

    const SERVERINFO: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<root status_code="200">
  <hostname>Wabfall &amp; PC</hostname>
  <appversion>2025.1</appversion>
  <uniqueid>5D829413-FE2B-470A-DF0A-38C93E35FCA0</uniqueid>
  <HttpsPort>47984</HttpsPort>
</root>"#;

    #[test]
    fn serverinfo_gives_the_moonlight_host_uuid_and_name() {
        assert_eq!(
            parse_serverinfo(SERVERINFO),
            Some(MoonlightHost {
                uuid: "5D829413-FE2B-470A-DF0A-38C93E35FCA0".into(),
                name: "Wabfall & PC".into(),
            })
        );
        assert_eq!(
            parse_serverinfo("<root><hostname>PC</hostname></root>"),
            None
        );
        assert_eq!(
            parse_serverinfo("<root><uniqueid>u</uniqueid></root>"),
            None
        );
    }

    fn pc() -> MoonlightHost {
        MoonlightHost {
            uuid: "uuid-1".into(),
            name: "PC".into(),
        }
    }

    const ARTEMIS: StreamClient = STREAM_CLIENTS[0];
    const MOONLIGHT: StreamClient = STREAM_CLIENTS[1];

    /// GameUnite closed on the PC tells nothing: the app is asked for as it was the last time.
    #[test]
    fn the_hosts_app_is_remembered_for_when_gameunite_is_closed_there() {
        let tmp = tempfile::tempdir().unwrap();
        let sent = |known: Option<(Option<i64>, Option<&str>)>, host: &str| {
            let plugin = Arc::new(FakeHost::default());
            let streamer = MoonlightStreamer::new(
                plugin.clone(),
                Some(ARTEMIS),
                Box::new(|| Ok(pc())),
                "GameUnite",
                Arc::new(IntentSignal::default()),
            )
            .remembering(tmp.path(), host);
            if let Some((id, uuid)) = known {
                streamer.know_app(id, uuid);
            }
            streamer.start().unwrap();
            let app = streamer.app.lock().unwrap().clone();
            (app.id, app.uuid)
        };
        assert_eq!(sent(None, "pc"), (None, None));
        sent(Some((Some(42), Some("u-42"))), "pc");
        sent(Some((Some(7), None)), "attic");
        assert_eq!(sent(None, "pc"), (Some(42), Some("u-42".into())));
        assert_eq!(sent(None, "attic"), (Some(7), None));
    }

    #[test]
    fn the_android_streamer_opens_the_hosts_app_and_ends_at_the_next_resume() {
        let plugin = Arc::new(FakeHost::default());
        let signal = Arc::new(IntentSignal::default());
        let streamer = MoonlightStreamer::new(
            plugin.clone(),
            Some(ARTEMIS),
            Box::new(|| Ok(pc())),
            "GameUnite",
            signal.clone(),
        );
        streamer.know_app(Some(42), Some("app-uuid"));
        let mut stream = streamer.start().unwrap();
        let app = StreamApp {
            name: "GameUnite".into(),
            id: Some(42),
            uuid: Some("app-uuid".into()),
        };
        assert_eq!(
            plugin.launched.lock().unwrap().as_slice(),
            [crate::moonlight::android_intent(
                "com.limelight.noir",
                &pc(),
                &app
            )]
        );
        assert!(!stream.exited(), "Artemis was just started");
        signal.resume();
        assert!(stream.exited(), "coming back ends the stream");
    }

    #[test]
    fn a_device_without_a_client_or_a_pc_without_a_streamer_says_which() {
        let start = |client, host: FindHost| {
            MoonlightStreamer::new(
                Arc::new(FakeHost::default()),
                client,
                host,
                "GameUnite",
                Arc::new(IntentSignal::default()),
            )
            .start()
            .err()
            .map(|e| e.trouble)
        };
        assert_eq!(
            start(None, Box::new(|| Ok(pc()))),
            Some(RemoteTrouble::NoClient)
        );
        assert_eq!(
            start(Some(MOONLIGHT), Box::new(|| Err("no answer".into()))),
            Some(RemoteTrouble::NoStreamer)
        );
    }

    #[test]
    fn the_streaming_application_is_the_installed_one_then_the_one_that_works() {
        let both: Vec<String> = STREAM_CLIENTS.iter().map(|c| c.package.into()).collect();
        let only = |c: StreamClient| vec!["app.other".to_string(), c.package.to_string()];
        let fresh = ClientMemory::default();
        assert_eq!(fresh.choose(&[]), None);
        assert_eq!(fresh.choose(&only(MOONLIGHT)), Some(MOONLIGHT));
        assert_eq!(fresh.choose(&only(ARTEMIS)), Some(ARTEMIS));
        assert_eq!(fresh.choose(&both), Some(ARTEMIS));

        // Not paired: the other one is next, and back again.
        assert_eq!(fresh.after_failure(ARTEMIS, &only(ARTEMIS)), None);
        assert_eq!(fresh.after_failure(ARTEMIS, &both), Some(MOONLIGHT));
        let second = ClientMemory::next(MOONLIGHT);
        assert_eq!(second.choose(&both), Some(MOONLIGHT));
        assert_eq!(second.after_failure(MOONLIGHT, &both), Some(ARTEMIS));

        // One that has worked stays, unless it was removed.
        let good = ClientMemory::worked(MOONLIGHT);
        assert_eq!(good.after_failure(MOONLIGHT, &both), None);
        assert_eq!(good.choose(&both), Some(MOONLIGHT));
        assert_eq!(good.choose(&only(ARTEMIS)), Some(ARTEMIS));

        let dir = tempfile::tempdir().unwrap();
        assert_eq!(ClientMemory::load(dir.path()), fresh);
        good.save(dir.path());
        assert_eq!(ClientMemory::load(dir.path()), good);
    }
}
