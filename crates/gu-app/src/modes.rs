//! Kiosk and Kid modes (spec §8): the 4-button code, its lockout, what a mode lets through.

use crate::settings::{Settings, UiMode};
use gu_library::Restriction;
use std::time::{Duration, Instant};

/// Buttons a code is made of (B cancels the entry; Menu and Select are not used).
pub const CODE_KEYS: [&str; 9] = [
    "up", "down", "left", "right", "accept", "favorite", "sound", "tab_prev", "tab_next",
];
pub const CODE_LEN: usize = 4;
pub const MAX_TRIES: u32 = 3;
pub const LOCKOUT: Duration = Duration::from_secs(30);

pub fn valid_code(code: &[String]) -> bool {
    code.len() == CODE_LEN && code.iter().all(|k| CODE_KEYS.contains(&k.as_str()))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodeCheck {
    Ok,
    Wrong { left: u32 },
    Locked { seconds: u64 },
}

/// Wrong codes and the lockout they cause; kept by the core for the whole session.
#[derive(Debug, Default)]
pub struct CodeGate {
    failures: u32,
    locked_until: Option<Instant>,
}

impl CodeGate {
    /// Seconds left before a code can be entered again (rounded up).
    pub fn locked_for(&self, now: Instant) -> Option<u64> {
        self.locked_until
            .filter(|t| *t > now)
            .map(|t| (t - now).as_secs_f64().ceil() as u64)
    }

    pub fn check(&mut self, expected: &[String], given: &[String], now: Instant) -> CodeCheck {
        if let Some(seconds) = self.locked_for(now) {
            return CodeCheck::Locked { seconds };
        }
        if self.locked_until.take().is_some() {
            self.failures = 0;
        }
        if !expected.is_empty() && expected == given {
            self.failures = 0;
            return CodeCheck::Ok;
        }
        self.failures += 1;
        if self.failures >= MAX_TRIES {
            self.failures = 0;
            self.locked_until = Some(now + LOCKOUT);
            return CodeCheck::Locked {
                seconds: LOCKOUT.as_secs(),
            };
        }
        CodeCheck::Wrong {
            left: MAX_TRIES - self.failures,
        }
    }
}

/// What the library lets through in the configured mode.
pub fn restriction(settings: &Settings) -> Restriction {
    let full = settings.interface.mode == UiMode::Full;
    Restriction {
        kid_only: settings.interface.mode == UiMode::Kid,
        max_age: settings.kid.max_age,
        show_hidden_games: full && settings.library.show_hidden_games,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn code(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn valid_codes() {
        assert!(valid_code(&code(&["up", "up", "down", "accept"])));
        assert!(valid_code(&code(&[
            "tab_prev", "tab_next", "favorite", "sound"
        ])));
        assert!(!valid_code(&code(&["up", "up", "down"])));
        assert!(
            !valid_code(&code(&["up", "up", "down", "back"])),
            "B cancels"
        );
        assert!(!valid_code(&code(&["up", "up", "down", "menu"])));
    }

    #[test]
    fn three_wrong_codes_lock_for_30_seconds() {
        let good = code(&["up", "up", "down", "accept"]);
        let bad = code(&["up", "up", "up", "up"]);
        let mut g = CodeGate::default();
        let t0 = Instant::now();
        assert_eq!(g.check(&good, &bad, t0), CodeCheck::Wrong { left: 2 });
        assert_eq!(g.check(&good, &bad, t0), CodeCheck::Wrong { left: 1 });
        assert_eq!(g.check(&good, &bad, t0), CodeCheck::Locked { seconds: 30 });
        assert_eq!(g.locked_for(t0 + Duration::from_secs(10)), Some(20));
        assert_eq!(
            g.check(&good, &good, t0 + Duration::from_secs(10)),
            CodeCheck::Locked { seconds: 20 },
            "even the right code"
        );
        assert_eq!(
            g.check(&good, &good, t0 + Duration::from_secs(31)),
            CodeCheck::Ok
        );
        assert_eq!(
            g.check(&good, &bad, t0 + Duration::from_secs(32)),
            CodeCheck::Wrong { left: 2 },
            "the counter starts over"
        );
    }

    #[test]
    fn restriction_follows_the_mode() {
        let mut s = Settings::default();
        assert_eq!(restriction(&s), Restriction::default());
        s.interface.mode = UiMode::Kid;
        s.kid.max_age = Some(7);
        assert_eq!(
            restriction(&s),
            Restriction {
                kid_only: true,
                max_age: Some(7),
                show_hidden_games: false,
            }
        );
        s.interface.mode = UiMode::Kiosk;
        assert!(!restriction(&s).kid_only);
    }

    #[test]
    fn hidden_games_only_in_full_mode() {
        let mut s = Settings::default();
        s.library.show_hidden_games = true;
        assert!(restriction(&s).show_hidden_games);
        s.interface.mode = UiMode::Kiosk;
        assert!(!restriction(&s).show_hidden_games);
    }
}
