//! First-run setup state (spec 7.3): `config_dir\setup.json`.
//!
//! The setup asks how the user plays first (`profile`: PC games, emulation, remote play,
//! sharing this PC), then only shows the steps those ways of playing need.

pub mod probe;
pub mod scratch;
pub mod steps;

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Step {
    Welcome,
    /// How the user plays: decides which of the next steps are shown.
    Profile,
    Existing,
    Stores,
    Roms,
    Emulators,
    Bios,
    /// Pair with a GameUnite host to play its games through Moonlight.
    Remote,
    /// Let other devices play this PC's games.
    Host,
    Startup,
    Summary,
}

impl Step {
    pub const ALL: &'static [Step] = &[
        Step::Welcome,
        Step::Profile,
        Step::Existing,
        Step::Stores,
        Step::Roms,
        Step::Emulators,
        Step::Bios,
        Step::Remote,
        Step::Host,
        Step::Startup,
        Step::Summary,
    ];

    /// Steps added after the first version of the setup: a setup finished before them does
    /// not open again for them.
    const ADDED_LATER: &'static [Step] = &[Step::Profile, Step::Remote, Step::Host];

    /// Key of the step in `setup.json` and in the interface (`welcome`, `roms`…).
    pub fn as_str(self) -> &'static str {
        match self {
            Step::Welcome => "welcome",
            Step::Profile => "profile",
            Step::Existing => "existing",
            Step::Stores => "stores",
            Step::Roms => "roms",
            Step::Emulators => "emulators",
            Step::Bios => "bios",
            Step::Remote => "remote",
            Step::Host => "host",
            Step::Startup => "startup",
            Step::Summary => "summary",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum StepStatus {
    Done,
    Skipped,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct StepRecord {
    pub status: StepStatus,
    #[ts(type = "number")]
    pub at: i64,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct SetupState {
    pub steps: BTreeMap<String, StepRecord>,
    /// Answers given (`roms.scratch`, `existing.sync`…), to resume and to re-run.
    #[ts(type = "Record<string, unknown>")]
    pub answers: BTreeMap<String, serde_json::Value>,
}

impl SetupState {
    /// For an install that was used before S3: every step counts as done.
    pub fn for_existing_install() -> Self {
        let mut s = Self::default();
        for step in Step::ALL {
            s.mark(*step, StepStatus::Done, 0);
        }
        s.answers
            .insert("existingInstall".into(), serde_json::json!(true));
        s
    }

    /// The setup file to write at start-up when nothing usable is there. `saved` is the file as
    /// it was read, `None` when it does not exist. A first start gets an empty setup at once: an
    /// interrupted one then opens again, instead of passing for an existing install because it
    /// had already written the settings. Android had such installs: with no folder and no ROM
    /// game (`empty`), they are asked again.
    pub fn at_start(
        saved: Option<&SetupState>,
        had_settings: bool,
        empty: bool,
        android: bool,
    ) -> Option<Self> {
        match saved {
            None if had_settings || !empty => Some(Self::for_existing_install()),
            None => Some(Self::default()),
            Some(s) if android && empty && s.is_existing_install() => Some(Self::default()),
            Some(_) => None,
        }
    }

    pub fn is_existing_install(&self) -> bool {
        self.answers
            .get("existingInstall")
            .and_then(|v| v.as_bool())
            == Some(true)
    }

    pub fn mark(&mut self, step: Step, status: StepStatus, at: i64) {
        self.steps
            .insert(step.as_str().to_string(), StepRecord { status, at });
    }

    pub fn status(&self, step: Step) -> Option<StepStatus> {
        self.steps.get(step.as_str()).map(|r| r.status)
    }

    pub fn next(&self) -> Option<Step> {
        Step::ALL
            .iter()
            .copied()
            .find(|s| !self.steps.contains_key(s.as_str()))
    }

    /// Open the setup by itself: a step was never answered.
    pub fn needs_setup(&self) -> bool {
        self.next().is_some()
    }

    /// Failed steps, shown in Settings › Setup.
    pub fn incomplete(&self) -> Vec<Step> {
        Step::ALL
            .iter()
            .copied()
            .filter(|s| self.status(*s) == Some(StepStatus::Failed))
            .collect()
    }

    /// Skipped steps, for the Settings › Setup line.
    pub fn skipped(&self) -> Vec<Step> {
        Step::ALL
            .iter()
            .copied()
            .filter(|s| self.status(*s) == Some(StepStatus::Skipped))
            .collect()
    }

    /// A step whose result got worse (a root folder disappeared…) is asked again.
    pub fn reopen(&mut self, step: Step) {
        self.steps.remove(step.as_str());
    }

    /// A setup finished with the first version (summary answered) counts the steps added
    /// since as skipped, so it does not open again by itself. The old `players`, `quality`
    /// and `accounts` keys stay in the file and are ignored.
    fn migrate(&mut self) {
        let Some(at) = self.steps.get(Step::Summary.as_str()).map(|r| r.at) else {
            return;
        };
        for step in Step::ADDED_LATER {
            self.steps
                .entry(step.as_str().to_string())
                .or_insert(StepRecord {
                    status: StepStatus::Skipped,
                    at,
                });
        }
    }

    /// The ways of playing chosen at the profile step (`pc`, `emulation`, `remote`, `host`).
    pub fn profile(&self) -> Vec<String> {
        self.answers
            .get(PROFILE_KEY)
            .and_then(|v| v.as_array())
            .map(|a| {
                a.iter()
                    .filter_map(|v| v.as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default()
    }
}

/// Key of the chosen ways of playing in `answers`.
pub const PROFILE_KEY: &str = "profile";

pub fn load(path: &Path) -> SetupState {
    let mut state: SetupState = std::fs::read_to_string(path)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    state.migrate();
    state
}

pub fn save(path: &Path, s: &SetupState) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(path, serde_json::to_string_pretty(s)?)
}

static RECORD_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Load, mark and save the setup file as one step, serialised process-wide: concurrent
/// callers (the interface skips several steps at once) must not lose each other's writes.
pub fn record(path: &Path, step: Step, status: StepStatus, at: i64) -> std::io::Result<()> {
    let _guard = RECORD_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut setup = load(path);
    setup.mark(step, status, at);
    save(path, &setup)
}

/// Keeps an answer (`profile`…) in the setup file, serialised like [`record`].
pub fn remember(path: &Path, key: &str, value: serde_json::Value) -> std::io::Result<()> {
    let _guard = RECORD_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut setup = load(path);
    setup.answers.insert(key.to_string(), value);
    save(path, &setup)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn concurrent_records_all_persist() {
        let dir = std::env::temp_dir().join(format!("gu-setup-rec-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("setup.json");
        let handles: Vec<_> = Step::ALL
            .iter()
            .copied()
            .map(|step| {
                let p = path.clone();
                std::thread::spawn(move || record(&p, step, StepStatus::Skipped, 1).unwrap())
            })
            .collect();
        for h in handles {
            h.join().unwrap();
        }
        let s = load(&path);
        for step in Step::ALL {
            assert_eq!(s.status(*step), Some(StepStatus::Skipped), "{step:?}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_new_install_starts_at_welcome() {
        let s = SetupState::default();
        assert_eq!(s.next(), Some(Step::Welcome));
        assert!(s.needs_setup());
    }

    #[test]
    fn done_and_skipped_steps_are_not_proposed_again() {
        let mut s = SetupState::default();
        s.mark(Step::Welcome, StepStatus::Done, 1);
        s.mark(Step::Profile, StepStatus::Done, 2);
        s.mark(Step::Existing, StepStatus::Skipped, 2);
        assert_eq!(s.next(), Some(Step::Stores));
        for step in Step::ALL {
            s.mark(*step, StepStatus::Done, 3);
        }
        assert_eq!(s.next(), None);
        assert!(!s.needs_setup());
    }

    #[test]
    fn a_failed_step_makes_the_setup_incomplete_but_not_blocking() {
        let mut s = SetupState::default();
        for step in Step::ALL {
            s.mark(*step, StepStatus::Done, 1);
        }
        s.mark(Step::Emulators, StepStatus::Failed, 2);
        assert!(!s.needs_setup(), "the setup does not open again by itself");
        assert_eq!(s.incomplete(), vec![Step::Emulators]);
    }

    #[test]
    fn an_interrupted_first_setup_opens_again() {
        let first = SetupState::at_start(None, false, true, true).unwrap();
        assert!(first.needs_setup());
        // Next start: settings exist by then (language, theme), the file says it is not over.
        assert_eq!(SetupState::at_start(Some(&first), true, true, true), None);
        // Used before the setup existed: nothing to ask.
        assert!(!SetupState::at_start(None, true, true, false)
            .unwrap()
            .needs_setup());
        assert!(!SetupState::at_start(None, false, false, false)
            .unwrap()
            .needs_setup());
        // An Android install that passed for an existing one, with nothing in it.
        let stuck = SetupState::for_existing_install();
        assert!(SetupState::at_start(Some(&stuck), true, true, true)
            .unwrap()
            .needs_setup());
        assert_eq!(SetupState::at_start(Some(&stuck), true, false, true), None);
        assert_eq!(SetupState::at_start(Some(&stuck), true, true, false), None);
    }

    #[test]
    fn an_existing_user_is_not_sent_to_the_setup() {
        let s = SetupState::for_existing_install();
        assert!(!s.needs_setup());
        assert!(s.incomplete().is_empty());
    }

    #[test]
    fn skipped_steps_are_listed_for_the_settings_line() {
        let mut s = SetupState::default();
        s.mark(Step::Bios, StepStatus::Skipped, 4);
        s.mark(Step::Host, StepStatus::Skipped, 5);
        assert_eq!(s.skipped(), vec![Step::Bios, Step::Host]);
    }

    #[test]
    fn a_setup_finished_before_the_profile_step_does_not_open_again() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("setup.json");
        let old = r#"{"steps":{
            "welcome":{"status":"done","at":1},"existing":{"status":"skipped","at":1},
            "stores":{"status":"done","at":1},"roms":{"status":"done","at":1},
            "emulators":{"status":"done","at":1},"bios":{"status":"skipped","at":1},
            "players":{"status":"done","at":1},"quality":{"status":"done","at":1},
            "accounts":{"status":"skipped","at":1},"startup":{"status":"done","at":1},
            "summary":{"status":"done","at":9}},"answers":{}}"#;
        std::fs::write(&p, old).unwrap();
        let s = load(&p);
        assert!(!s.needs_setup(), "{s:?}");
        assert_eq!(s.status(Step::Profile), Some(StepStatus::Skipped));
        assert_eq!(s.steps["remote"].at, 9);
    }

    #[test]
    fn an_unfinished_old_setup_resumes_at_the_profile_step() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("setup.json");
        std::fs::write(
            &p,
            r#"{"steps":{"welcome":{"status":"done","at":1}},"answers":{}}"#,
        )
        .unwrap();
        assert_eq!(load(&p).next(), Some(Step::Profile));
    }

    #[test]
    fn the_profile_is_remembered() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("setup.json");
        remember(&p, PROFILE_KEY, serde_json::json!(["pc", "remote"])).unwrap();
        record(&p, Step::Profile, StepStatus::Done, 3).unwrap();
        let s = load(&p);
        assert_eq!(s.profile(), vec!["pc", "remote"]);
        assert_eq!(s.status(Step::Profile), Some(StepStatus::Done));
    }

    #[test]
    fn round_trip() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("setup.json");
        let mut s = SetupState::default();
        s.mark(Step::Roms, StepStatus::Done, 7);
        s.answers
            .insert("roms.scratch".into(), serde_json::json!(false));
        save(&p, &s).unwrap();
        assert_eq!(load(&p), s);
        let text = std::fs::read_to_string(&p).unwrap();
        assert!(text.contains("\"roms\""), "{text}");
    }
}
