//! gogdl's progress lines and download command (D2).

use crate::tool::ToolParser;
use crate::Progress;

/// Watches `gogdl download` output. Lines (checked against gogdl 1.4.0's
/// `gogdl/dl/progressbar.py`):
/// `= Progress: 12.34 1234/10000, Running for: 00:01:00, ETA: 00:10:00`
/// `= Downloaded: 123.45 MiB, Written: 234.56 MiB`
/// ` + Download - 10.00 MiB/s (raw) / 20.00 MiB/s (decompressed)`
#[derive(Debug, Default)]
pub struct GogdlParser {
    percent: Option<f64>,
    done: Option<u64>,
    total: Option<u64>,
    downloaded_mib: Option<f64>,
    speed_mib: Option<f64>,
    eta_s: Option<u64>,
    last: Option<String>,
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

impl ToolParser for GogdlParser {
    fn feed(&mut self, line: &str) {
        if let Some(rest) = after(line, "= Progress: ") {
            let mut parts = rest.split_whitespace();
            if let Some(p) = parts.next().and_then(|p| p.parse::<f64>().ok()) {
                self.percent = Some(p);
            }
            if let Some((done, total)) = parts.next().and_then(|p| p.split_once('/')) {
                self.done = done.trim_end_matches(',').parse().ok();
                self.total = total.trim_end_matches(',').parse().ok();
            }
            if let Some(rest) = after(rest, "ETA: ") {
                self.eta_s = hhmmss(rest);
            }
            return;
        }
        if let Some(rest) = after(line, "= Downloaded: ") {
            self.downloaded_mib = number_before(rest, " MiB");
            return;
        }
        if line.contains(" + Download") {
            if let Some(rest) = after(line, "/ ") {
                self.speed_mib = number_before(rest, " MiB/s");
            }
            return;
        }
        if !line.trim().is_empty() {
            self.last = Some(line.trim().to_string());
        }
    }

    fn progress(&self) -> Progress {
        let bytes = |v: Option<f64>| v.map(|x| (x * MIB).round() as u64);
        let done = self
            .done
            .or_else(|| bytes(self.downloaded_mib))
            .unwrap_or(0);
        let total = self.total.or_else(|| match (self.percent, self.done) {
            (Some(p), Some(d)) if p > 0.0 => Some((d as f64 / (p / 100.0)).round() as u64),
            _ => None,
        });
        Progress {
            done,
            total,
            speed_bps: bytes(self.speed_mib),
            eta_s: self.eta_s,
        }
    }

    fn finished(&self) -> bool {
        self.percent.is_some_and(|p| p >= 100.0)
            || matches!((self.done, self.total), (Some(d), Some(t)) if t > 0 && d >= t)
    }

    fn last_line(&self) -> Option<String> {
        self.last.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gogdl_progress_lines() {
        let mut p = GogdlParser::default();
        for line in include_str!("../tests/fixtures/gogdl/download.log").lines() {
            p.feed(line);
        }
        assert!(p.progress().done > 0);
        assert!(p.progress().total.is_some());
        assert!(p.progress().speed_bps.is_some());
        assert!(p.finished());
        assert!(p.last_line().is_some());
    }
}
