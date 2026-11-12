//! Exit combo (spec §6.2): Select + Start pressed together twice within 3 s; the action fires
//! when both are released the second time. A press made while LB or RB is held does not count
//! (Moonlight's Start + Select + LB + RB).

use std::time::{Duration, Instant};

pub struct ExitCombo {
    window: Duration,
    /// Select and Start are (or were, until both are released) held together.
    both: bool,
    /// LB or RB was held during this press.
    tainted: bool,
    first: Option<Instant>,
}

impl Default for ExitCombo {
    fn default() -> Self {
        Self::new(Duration::from_secs(3))
    }
}

impl ExitCombo {
    pub fn new(window: Duration) -> Self {
        Self {
            window,
            both: false,
            tainted: false,
            first: None,
        }
    }

    /// A first Select + Start was made: the next one within the window closes the game.
    pub fn armed_since(&self) -> Option<Instant> {
        self.first
    }

    /// State of one pad now; true when the combo is complete.
    pub fn update(&mut self, select: bool, start: bool, shoulder: bool, now: Instant) -> bool {
        if select && start {
            if !self.both {
                self.both = true;
                self.tainted = shoulder;
            } else if shoulder {
                self.tainted = true;
            }
            return false;
        }
        if !self.both {
            return false;
        }
        if select || start {
            self.tainted |= shoulder;
            return false;
        }
        self.both = false;
        if self.tainted {
            self.first = None;
            return false;
        }
        match self.first {
            Some(t) if now.duration_since(t) <= self.window => {
                self.first = None;
                true
            }
            _ => {
                self.first = Some(now);
                false
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Pad {
        c: ExitCombo,
        t0: Instant,
    }

    impl Pad {
        fn new() -> Self {
            Self {
                c: ExitCombo::new(Duration::from_secs(3)),
                t0: Instant::now(),
            }
        }
        fn at(&mut self, ms: u64, select: bool, start: bool, shoulder: bool) -> bool {
            self.c
                .update(select, start, shoulder, self.t0 + Duration::from_millis(ms))
        }
        /// A full press: both down at `ms`, released 100 ms later.
        fn press(&mut self, ms: u64, shoulder: bool) -> bool {
            assert!(!self.at(ms, true, true, shoulder));
            self.at(ms + 100, false, false, false)
        }
    }

    #[test]
    fn two_presses_within_three_seconds_fire_on_release() {
        let mut p = Pad::new();
        assert!(!p.press(0, false));
        assert!(!p.at(1000, true, true, false), "not on press");
        assert!(!p.at(1050, true, false, false), "one still held");
        assert!(p.at(1100, false, false, false), "fires on full release");
        assert!(!p.press(1500, false), "starts over");
    }

    #[test]
    fn too_slow_counts_as_a_first_press() {
        let mut p = Pad::new();
        assert!(!p.press(0, false));
        assert!(!p.press(4000, false));
        assert!(p.press(5000, false));
    }

    #[test]
    fn shoulder_buttons_cancel() {
        let mut p = Pad::new();
        assert!(!p.press(0, true), "Moonlight combo");
        assert!(!p.press(500, false));
        assert!(p.press(900, false));
        let mut p = Pad::new();
        assert!(!p.press(0, false));
        assert!(!p.at(500, true, true, false));
        assert!(
            !p.at(550, true, true, true),
            "LB pressed during the second press"
        );
        assert!(!p.at(600, false, false, false));
    }
}
