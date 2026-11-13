//! Downloads of store games (spec: installs and remote play, section 2).
//!
//! One [`Download`] per library key, a [`Queue`] persisted as JSON, and one tracker per kind
//! of install: Steam's manifest, a client that only opens, or a tool run by GameUnite (D2).

pub mod client;
pub mod gogdl;
pub mod legendary;
pub mod speed;
pub mod steam;
pub mod tool;

use serde::{Deserialize, Serialize};
use std::path::Path;
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Backend {
    /// Steam's own client downloads; GameUnite reads its manifest.
    Steam,
    /// A client that only opens on the game (Ubisoft, EA, Battle.net, Xbox).
    Client,
    /// Legendary (Epic) or gogdl (GOG), run by GameUnite (D2).
    Legendary,
    Gogdl,
}

/// Unix seconds now.
pub fn now_s() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", tag = "kind")]
#[ts(export)]
pub enum State {
    Queued,
    /// Waiting for the user to confirm in the store's window (Steam) or to finish in its client.
    WaitingForClient,
    Running,
    Paused,
    Failed {
        reason: String,
    },
    Done,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Progress {
    #[ts(type = "number")]
    pub done: u64,
    #[ts(type = "number | null")]
    pub total: Option<u64>,
    #[ts(type = "number | null")]
    pub speed_bps: Option<u64>,
    #[ts(type = "number | null")]
    pub eta_s: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Download {
    /// Library key: `steam:<appid>`, `epic:<app>`…
    pub key: String,
    pub name: String,
    pub backend: Backend,
    pub state: State,
    pub progress: Progress,
    /// Unix seconds.
    #[ts(type = "number")]
    pub added_at: i64,
    #[ts(type = "number | null")]
    pub finished_at: Option<i64>,
    /// An update of an installed game rather than a first install (D2).
    pub update: bool,
}

impl Download {
    pub fn new(key: &str, name: &str, backend: Backend, now: i64) -> Self {
        Self {
            key: key.into(),
            name: name.into(),
            backend,
            state: State::Queued,
            progress: Progress::default(),
            added_at: now,
            finished_at: None,
            update: false,
        }
    }

    pub fn fraction(&self) -> Option<f64> {
        let total = self.progress.total.filter(|t| *t > 0)?;
        Some(self.progress.done as f64 / total as f64)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct Queue {
    pub items: Vec<Download>,
    /// Newest first, 20 at most.
    pub completed: Vec<Download>,
}

impl Queue {
    /// False when the game is already queued.
    pub fn push(&mut self, d: Download) -> bool {
        if self.items.iter().any(|x| x.key == d.key) {
            return false;
        }
        self.items.push(d);
        true
    }

    pub fn get_mut(&mut self, key: &str) -> Option<&mut Download> {
        self.items.iter_mut().find(|d| d.key == key)
    }

    pub fn get(&self, key: &str) -> Option<&Download> {
        self.items.iter().find(|d| d.key == key)
    }

    pub fn move_to_front(&mut self, key: &str) {
        if let Some(i) = self.items.iter().position(|d| d.key == key) {
            let d = self.items.remove(i);
            self.items.insert(0, d);
        }
    }

    pub fn remove(&mut self, key: &str) -> Option<Download> {
        let i = self.items.iter().position(|d| d.key == key)?;
        Some(self.items.remove(i))
    }

    pub fn set_state(&mut self, key: &str, state: State, now: i64) {
        let done = state == State::Done;
        if let Some(d) = self.get_mut(key) {
            d.state = state;
        }
        if done {
            if let Some(mut d) = self.remove(key) {
                d.finished_at = Some(now);
                self.completed.insert(0, d);
                self.completed.truncate(20);
            }
        }
    }

    pub fn load(path: &Path) -> Self {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        std::fs::write(path, serde_json::to_string_pretty(self)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dl(key: &str) -> Download {
        Download::new(key, "Game", Backend::Steam, 0)
    }

    #[test]
    fn queue_order_and_move_to_front() {
        let mut q = Queue::default();
        q.push(dl("steam:1"));
        q.push(dl("epic:A"));
        q.push(dl("gog:9"));
        q.move_to_front("gog:9");
        let keys: Vec<_> = q.items.iter().map(|d| d.key.as_str()).collect();
        assert_eq!(keys, vec!["gog:9", "steam:1", "epic:A"]);
        assert!(!q.push(dl("steam:1")), "a game is queued once");
    }

    #[test]
    fn progress_fraction_and_display() {
        let mut d = dl("steam:1");
        d.progress = Progress {
            done: 4_500_000_000,
            total: Some(7_200_000_000),
            speed_bps: Some(38_000_000),
            eta_s: Some(70),
        };
        assert_eq!(d.fraction(), Some(0.625));
        d.progress.total = None;
        assert_eq!(d.fraction(), None, "indeterminate");
    }

    #[test]
    fn finished_items_move_to_completed_and_persist() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("downloads.json");
        let mut q = Queue::default();
        q.push(dl("steam:1"));
        q.set_state("steam:1", State::Done, 50);
        assert!(q.items.is_empty());
        assert_eq!(q.completed[0].key, "steam:1");
        assert_eq!(q.completed[0].finished_at, Some(50));
        q.save(&p).unwrap();
        assert_eq!(Queue::load(&p), q);
    }

    #[test]
    fn completed_list_keeps_the_last_twenty() {
        let mut q = Queue::default();
        for i in 0..25 {
            q.push(dl(&format!("steam:{i}")));
            q.set_state(&format!("steam:{i}"), State::Done, i);
        }
        assert_eq!(q.completed.len(), 20);
        assert_eq!(q.completed[0].key, "steam:24", "newest first");
    }
}
