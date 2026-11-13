//! Android launching: intents and play time (spec §7.2).
//!
//! Android lets an app start another one, never watch or close it. A game therefore ends when
//! GameUnite comes back to the front (`app-resumed`); the play time is that interval, or the
//! emulator's foreground time from `UsageStatsManager` when the user granted usage access.

use crate::play::{FailureKind, LaunchFailure};
use gu_core::GameId;
use gu_launcher::IntentSpec;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

/// The emulator came back before this: it refused the intent.
pub const QUICK_EXIT: Duration = Duration::from_secs(5);
pub const CLOSED_RIGHT_AWAY: &str = "The emulator closed right away";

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
    LaunchFailure::new(id, name, FailureKind::Failed, CLOSED_RIGHT_AWAY)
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
        assert_eq!(failure.kind, FailureKind::Failed);
        assert_eq!(failure.message, CLOSED_RIGHT_AWAY);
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
}
