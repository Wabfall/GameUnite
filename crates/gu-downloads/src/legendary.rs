//! Legendary's progress lines and install command (D2).

use crate::tool::ToolParser;
use crate::Progress;

/// Watches `legendary install` output. Lines (checked against Legendary 0.21.1's
/// `downloader/mp/manager.py`):
/// `= Progress: 12.34% (123/998), Running for 00:01:00, ETA: 00:10:00`
/// ` - Downloaded: 123.45 MiB, Written: 234.56 MiB`
/// ` + Download - 10.00 MiB/s (raw) / 20.00 MiB/s (decompressed)`
#[derive(Debug, Default)]
pub struct LegendaryParser {
    percent: Option<f64>,
    downloaded_mib: Option<f64>,
    speed_mib: Option<f64>,
    eta_s: Option<u64>,
    last: Option<String>,
    done: bool,
}

const MIB: f64 = 1024.0 * 1024.0;

fn after<'a>(line: &'a str, marker: &str) -> Option<&'a str> {
    line.split_once(marker).map(|(_, r)| r)
}

fn number_before(s: &str, suffix: &str) -> Option<f64> {
    s.split_once(suffix)?.0.trim().parse().ok()
}

fn hhmmss(s: &str) -> Option<u64> {
    let mut it = s.split(':');
    let h: u64 = it.next()?.parse().ok()?;
    let m: u64 = it.next()?.parse().ok()?;
    let sec: u64 = it.next()?.trim().parse().ok()?;
    Some(h * 3600 + m * 60 + sec)
}

impl ToolParser for LegendaryParser {
    fn feed(&mut self, line: &str) {
        if let Some(rest) = after(line, "= Progress: ") {
            if let Some(p) = number_before(rest, "%") {
                self.percent = Some(p);
            }
            if let Some(rest) = after(rest, "ETA: ") {
                self.eta_s = hhmmss(rest);
            }
            return;
        }
        if let Some(rest) = after(line, " - Downloaded: ") {
            self.downloaded_mib = number_before(rest, " MiB");
            return;
        }
        if line.contains(" + Download") {
            if let Some(rest) = after(line, "/ ") {
                self.speed_mib = number_before(rest, " MiB/s");
            }
            return;
        }
        if line.contains("Finished installation process") {
            self.done = true;
            return;
        }
        if !line.trim().is_empty() {
            self.last = Some(line.trim().to_string());
        }
    }

    fn progress(&self) -> Progress {
        let done = self.downloaded_mib.unwrap_or(0.0) * MIB;
        let total = match (self.percent, self.downloaded_mib) {
            (Some(p), Some(_)) if p > 0.0 => Some(done / (p / 100.0)),
            _ => None,
        };
        let bytes = |v: Option<f64>| v.map(|x| (x * MIB).round() as u64);
        Progress {
            done: done.round() as u64,
            total: total.map(|t| t.round() as u64),
            speed_bps: bytes(self.speed_mib),
            eta_s: self.eta_s,
        }
    }

    fn finished(&self) -> bool {
        self.done || self.percent.is_some_and(|p| p >= 100.0)
    }

    fn last_line(&self) -> Option<String> {
        self.last.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legendary_progress_lines() {
        let mut p = LegendaryParser::default();
        for line in include_str!("../tests/fixtures/legendary/install.log").lines() {
            p.feed(line);
        }
        let pr = p.progress();
        assert!(pr.total.is_some() && pr.done > 0, "{pr:?}");
        assert!(pr.speed_bps.is_some() && pr.eta_s.is_some(), "{pr:?}");
        assert!(p.finished());
        assert!(p.last_line().is_some());
    }

    #[test]
    fn a_percent_line_alone_gives_an_indeterminate_total() {
        let mut p = LegendaryParser::default();
        p.feed("[DLManager] INFO: = Progress: 42.00% (1/2), Running for 00:00:10, ETA: 00:00:20");
        let pr = p.progress();
        assert_eq!(pr.total, None);
        assert_eq!(pr.eta_s, Some(20));
        assert!(!p.finished());
    }
}
