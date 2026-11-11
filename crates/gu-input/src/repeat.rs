//! Held directions repeat: first after 360 ms, then every 105 ms (spec §7.2).

use crate::Nav;
use std::collections::HashMap;
use std::time::{Duration, Instant};

pub struct Repeater {
    first: Duration,
    next: Duration,
    held: HashMap<(usize, Nav), (Instant, u32)>,
}

impl Default for Repeater {
    fn default() -> Self {
        Self::new()
    }
}

impl Repeater {
    pub fn new() -> Self {
        Self {
            first: Duration::from_millis(360),
            next: Duration::from_millis(105),
            held: HashMap::new(),
        }
    }

    /// `pressed`: what pad `pad` holds now. Returns the commands to send.
    pub fn update(&mut self, pad: usize, pressed: &[Nav], now: Instant) -> Vec<Nav> {
        let mut out = Vec::new();
        self.held
            .retain(|(p, nav), _| *p != pad || pressed.contains(nav));
        for &nav in pressed {
            match self.held.get_mut(&(pad, nav)) {
                None => {
                    self.held.insert((pad, nav), (now, 0));
                    out.push(nav);
                }
                Some((since, n)) if nav.repeats() => {
                    let wait = if *n == 0 { self.first } else { self.next };
                    if now.duration_since(*since) >= wait {
                        *since = now;
                        *n += 1;
                        out.push(nav);
                    }
                }
                Some(_) => {}
            }
        }
        out
    }

    /// A pad was disconnected.
    pub fn forget(&mut self, pad: usize) {
        self.held.retain(|(p, _), _| *p != pad);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Nav;
    use std::time::{Duration, Instant};

    #[test]
    fn first_press_then_repeat_after_360_then_every_105() {
        let mut r = Repeater::new();
        let t0 = Instant::now();
        let ms = |n| t0 + Duration::from_millis(n);
        assert_eq!(r.update(0, &[Nav::Down], ms(0)), vec![Nav::Down]);
        assert!(r.update(0, &[Nav::Down], ms(200)).is_empty());
        assert_eq!(r.update(0, &[Nav::Down], ms(360)), vec![Nav::Down]);
        assert!(r.update(0, &[Nav::Down], ms(400)).is_empty());
        assert_eq!(r.update(0, &[Nav::Down], ms(465)), vec![Nav::Down]);
        assert!(r.update(0, &[], ms(470)).is_empty(), "release");
        assert_eq!(
            r.update(0, &[Nav::Down], ms(480)),
            vec![Nav::Down],
            "new press"
        );
    }

    #[test]
    fn buttons_fire_once_and_pads_are_independent() {
        let mut r = Repeater::new();
        let t0 = Instant::now();
        assert_eq!(r.update(0, &[Nav::Accept], t0), vec![Nav::Accept]);
        assert!(r
            .update(0, &[Nav::Accept], t0 + Duration::from_secs(2))
            .is_empty());
        assert_eq!(r.update(1, &[Nav::Accept], t0), vec![Nav::Accept]);
        r.forget(0);
        assert_eq!(
            r.update(0, &[Nav::Accept], t0 + Duration::from_secs(3)),
            vec![Nav::Accept]
        );
    }
}
