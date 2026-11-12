//! Installs done in a store's own client (Ubisoft Connect, EA app, Battle.net, Xbox): nothing
//! reports progress, so GameUnite waits for S4's detection to see the game.
//!
//! Detection is injected (the app runs it now and then), never done in a tick.

use crate::{now_s, Progress, State};

/// How long a client install may stay unseen before it is given up (the user may have
/// cancelled it in the client; the entry can then be retried).
pub const GIVE_UP_S: i64 = 24 * 3600;

type Detect = Box<dyn Fn(&str) -> bool + Send>;

pub struct ClientTracker {
    key: String,
    detect: Detect,
    started: i64,
    last_check: Option<i64>,
    seen: bool,
}

impl ClientTracker {
    pub fn new(key: &str, detect: Detect) -> Self {
        Self::new_at(key, detect, now_s())
    }

    pub fn new_at(key: &str, detect: Detect, now: i64) -> Self {
        Self {
            key: key.into(),
            detect,
            started: now,
            last_check: None,
            seen: false,
        }
    }

    pub fn poll(&mut self) -> (State, Progress) {
        self.poll_at(now_s())
    }

    pub fn poll_at(&mut self, now: i64) -> (State, Progress) {
        let due = self
            .last_check
            .is_none_or(|t| now.saturating_sub(t) >= DETECT_EVERY_S);
        if due {
            self.last_check = Some(now);
            self.seen = (self.detect)(&self.key);
        }
        if self.seen {
            return (State::Done, Progress::default());
        }
        if now.saturating_sub(self.started) >= GIVE_UP_S {
            return (
                State::Failed {
                    reason: "not seen".into(),
                },
                Progress::default(),
            );
        }
        (State::WaitingForClient, Progress::default())
    }
}

/// S4's detection is read every ten seconds, not on every tick.
pub const DETECT_EVERY_S: i64 = 10;

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::Arc;

    fn tracker(seen: Arc<AtomicBool>, calls: Arc<AtomicUsize>) -> ClientTracker {
        ClientTracker::new_at(
            "ubisoft:720",
            Box::new(move |key| {
                calls.fetch_add(1, Ordering::SeqCst);
                assert_eq!(key, "ubisoft:720");
                seen.load(Ordering::SeqCst)
            }),
            1000,
        )
    }

    #[test]
    fn waits_until_the_game_is_detected_then_finishes() {
        let seen = Arc::new(AtomicBool::new(false));
        let calls = Arc::new(AtomicUsize::new(0));
        let mut t = tracker(seen.clone(), calls.clone());
        let (state, p) = t.poll_at(1000);
        assert_eq!(state, State::WaitingForClient);
        assert_eq!(p.total, None, "indeterminate");
        // Not every tick: the next tick two seconds later does not detect again.
        t.poll_at(1002);
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        t.poll_at(1010);
        assert_eq!(calls.load(Ordering::SeqCst), 2);
        seen.store(true, Ordering::SeqCst);
        t.poll_at(1020);
        assert_eq!(t.poll_at(1021).0, State::Done);
    }

    #[test]
    fn gives_up_after_a_day_without_seeing_the_game() {
        let mut t = tracker(
            Arc::new(AtomicBool::new(false)),
            Arc::new(AtomicUsize::new(0)),
        );
        assert_eq!(t.poll_at(1000 + GIVE_UP_S - 1).0, State::WaitingForClient);
        assert!(matches!(
            t.poll_at(1000 + GIVE_UP_S).0,
            State::Failed { .. }
        ));
    }
}
