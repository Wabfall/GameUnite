//! First-run setup state (spec 7.3): `config_dir\setup.json`.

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
    Existing,
    Stores,
    Roms,
    Emulators,
    Bios,
    Players,
    Quality,
    Accounts,
    Startup,
    Summary,
}

impl Step {
    pub const ALL: &'static [Step] = &[
        Step::Welcome,
        Step::Existing,
        Step::Stores,
        Step::Roms,
        Step::Emulators,
        Step::Bios,
        Step::Players,
        Step::Quality,
        Step::Accounts,
        Step::Startup,
        Step::Summary,
    ];

    /// Key of the step in `setup.json` and in the interface (`welcome`, `roms`…).
    pub fn as_str(self) -> &'static str {
        match self {
            Step::Welcome => "welcome",
            Step::Existing => "existing",
            Step::Stores => "stores",
            Step::Roms => "roms",
            Step::Emulators => "emulators",
            Step::Bios => "bios",
            Step::Players => "players",
            Step::Quality => "quality",
            Step::Accounts => "accounts",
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
}

pub fn load(path: &Path) -> SetupState {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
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
    fn an_existing_user_is_not_sent_to_the_setup() {
        let s = SetupState::for_existing_install();
        assert!(!s.needs_setup());
        assert!(s.incomplete().is_empty());
    }

    #[test]
    fn skipped_steps_are_listed_for_the_settings_line() {
        let mut s = SetupState::default();
        s.mark(Step::Bios, StepStatus::Skipped, 4);
        s.mark(Step::Accounts, StepStatus::Skipped, 5);
        assert_eq!(s.skipped(), vec![Step::Bios, Step::Accounts]);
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
