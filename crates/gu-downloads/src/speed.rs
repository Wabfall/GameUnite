//! Download speed and time left over a sliding window of samples.

use std::collections::VecDeque;

#[derive(Debug, Clone)]
pub struct Speed {
    window_s: i64,
    /// `(Unix seconds, bytes done)`, oldest first.
    samples: VecDeque<(i64, u64)>,
}

impl Speed {
    pub fn new(window_s: i64) -> Self {
        Self {
            window_s: window_s.max(1),
            samples: VecDeque::new(),
        }
    }

    /// Adds a measure and forgets the samples older than the window.
    pub fn sample(&mut self, t_s: i64, done: u64) {
        if let Some((last_t, _)) = self.samples.back() {
            if t_s <= *last_t {
                // A clock that goes back or two measures in the same second: keep the newest.
                if t_s == *last_t {
                    self.samples.pop_back();
                } else {
                    return;
                }
            }
        }
        self.samples.push_back((t_s, done));
        while let Some((t, _)) = self.samples.front() {
            if *t < t_s - self.window_s {
                self.samples.pop_front();
            } else {
                break;
            }
        }
    }

    pub fn bytes_per_s(&self) -> Option<u64> {
        let (t0, d0) = *self.samples.front()?;
        let (t1, d1) = *self.samples.back()?;
        let span = t1 - t0;
        (span >= 1 && d1 > d0).then(|| (d1 - d0) / span as u64)
    }

    /// Remaining bytes at the current speed, rounded up.
    pub fn eta_s(&self, done: u64, total: u64) -> Option<u64> {
        let left = total.saturating_sub(done);
        let speed = self.bytes_per_s()?;
        (speed > 0).then(|| left.div_ceil(speed))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speed_and_eta_over_a_window() {
        let mut s = Speed::new(5);
        s.sample(0, 0);
        s.sample(1, 10_000_000);
        s.sample(2, 20_000_000);
        assert_eq!(s.bytes_per_s(), Some(10_000_000));
        assert_eq!(s.eta_s(20_000_000, 100_000_000), Some(8));
        let mut idle = Speed::new(5);
        idle.sample(0, 5);
        assert_eq!(idle.bytes_per_s(), None);
    }

    #[test]
    fn old_samples_fall_out_of_the_window() {
        let mut s = Speed::new(5);
        s.sample(0, 0);
        s.sample(10, 100);
        assert_eq!(s.bytes_per_s(), None, "one sample left");
        s.sample(11, 200);
        assert_eq!(s.bytes_per_s(), Some(100));
    }
}
