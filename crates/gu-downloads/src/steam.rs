//! Steam installs followed through `steamapps/appmanifest_<appid>.acf`.
//!
//! Steam writes the manifest as soon as an install is confirmed, then updates its byte counts
//! and `StateFlags` while it downloads and stages. GameUnite reads it; it never writes it.

use crate::speed::Speed;
use crate::{now_s, Progress, State};
use gu_pcgames::vdf::{self, Vdf};
use std::path::{Path, PathBuf};

/// `StateFlags` bit: the app is fully installed.
const STATE_FULLY_INSTALLED: u32 = 4;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SteamState {
    pub to_download: u64,
    pub downloaded: u64,
    pub to_stage: u64,
    pub staged: u64,
    pub complete: bool,
}

/// What the progress counts: the download, then what is left of the writing to disk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    Download,
    Stage,
}

impl SteamState {
    /// Steam counts two things in two units: the bytes to download (compressed) and the bytes
    /// to write to disk (the game's size, `SizeOnDisk`), written while it downloads. The sum
    /// is neither: the progress is the download, then the disk writing still left after it.
    fn phase(&self) -> Phase {
        if self.downloaded < self.to_download
            || (self.to_download > 0 && self.staged >= self.to_stage)
        {
            Phase::Download
        } else {
            Phase::Stage
        }
    }

    /// `(done, total)` bytes of the current phase.
    pub fn as_progress(&self) -> (u64, u64) {
        match self.phase() {
            Phase::Download => (self.downloaded, self.to_download),
            Phase::Stage => (self.staged, self.to_stage),
        }
    }
}

fn number(app: &Vdf, key: &str) -> u64 {
    app.get(key)
        .and_then(Vdf::str)
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(0)
}

/// Reads an `appmanifest_<appid>.acf` content.
pub fn parse_manifest(text: &str) -> Result<SteamState, String> {
    let root = vdf::parse(text)?;
    let app = root.get("AppState").ok_or("no AppState")?;
    let flags: u32 = app
        .get("StateFlags")
        .and_then(Vdf::str)
        .and_then(|f| f.trim().parse().ok())
        .unwrap_or(0);
    let (to_download, downloaded) = (
        number(app, "BytesToDownload"),
        number(app, "BytesDownloaded"),
    );
    let (to_stage, staged) = (number(app, "BytesToStage"), number(app, "BytesStaged"));
    let nothing_left = downloaded >= to_download && staged >= to_stage;
    Ok(SteamState {
        to_download,
        downloaded,
        to_stage,
        staged,
        complete: flags & STATE_FULLY_INSTALLED != 0 && nothing_left,
    })
}

/// Follows one Steam app in every library folder.
pub struct SteamTracker {
    appid: String,
    libraries: Vec<PathBuf>,
    speed: Speed,
    /// A manifest was seen: its disappearance means the install was cancelled.
    seen: bool,
    /// The phase last measured: the speed starts again when it changes.
    phase: Option<Phase>,
}

impl SteamTracker {
    pub fn new(appid: &str, libraries: Vec<PathBuf>) -> Self {
        Self {
            appid: appid.into(),
            libraries,
            speed: Speed::new(5),
            seen: false,
            phase: None,
        }
    }

    fn manifest(&self) -> Option<PathBuf> {
        let file = format!("appmanifest_{}.acf", self.appid);
        self.libraries
            .iter()
            .map(|lib| lib.join("steamapps").join(&file))
            .find(|p| p.is_file())
    }

    pub fn poll(&mut self) -> (State, Progress) {
        self.poll_at(now_s())
    }

    pub fn poll_at(&mut self, now: i64) -> (State, Progress) {
        let Some(path) = self.manifest() else {
            let state = if self.seen {
                State::Failed {
                    reason: "the install was cancelled".into(),
                }
            } else {
                State::WaitingForClient
            };
            return (state, Progress::default());
        };
        self.seen = true;
        let Ok(text) = std::fs::read_to_string(&path) else {
            return (State::WaitingForClient, Progress::default());
        };
        let Ok(st) = parse_manifest(&text) else {
            return (State::WaitingForClient, Progress::default());
        };
        let (done, total) = st.as_progress();
        let phase = st.phase();
        if self.phase.is_some_and(|p| p != phase) {
            // Other bytes from here on: a speed across both would be meaningless.
            self.speed = Speed::new(5);
        }
        self.phase = Some(phase);
        self.speed.sample(now, done);
        let mut progress = Progress {
            done,
            total: (total > 0).then_some(total),
            speed_bps: self.speed.bytes_per_s(),
            eta_s: None,
        };
        if let (Some(total), Some(_)) = (progress.total, progress.speed_bps) {
            progress.eta_s = self.speed.eta_s(done, total);
        }
        if st.complete {
            progress.done = progress.total.unwrap_or(done);
            progress.eta_s = Some(0);
            (State::Done, progress)
        } else {
            (State::Running, progress)
        }
    }
}

/// The `steamapps` folder of every Steam library, the install folder of the client first.
pub fn steam_libraries(steam_dir: &Path) -> Vec<PathBuf> {
    gu_pcgames::steam::library_dirs(steam_dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_progress_of_a_running_install() {
        let p = parse_manifest(include_str!("../tests/fixtures/steam/middle.acf")).unwrap();
        assert!(!p.complete);
        assert!(p.to_download > 0 && p.downloaded < p.to_download);
    }

    #[test]
    fn a_finished_install_is_complete() {
        assert!(
            parse_manifest(include_str!("../tests/fixtures/steam/done.acf"))
                .unwrap()
                .complete
        );
    }

    fn state(to_download: u64, downloaded: u64, to_stage: u64, staged: u64) -> SteamState {
        SteamState {
            to_download,
            downloaded,
            to_stage,
            staged,
            complete: false,
        }
    }

    #[test]
    fn the_download_is_counted_in_downloaded_bytes() {
        // Crusader Kings III on a Mac: 8.3 GB to download (compressed), 20.8 GB on disk. The
        // sum (29.1 GB) is neither: the screen shows the download.
        let ck3 = state(8_306_051_024, 4_000_000_000, 20_783_561_408, 9_000_000_000);
        assert_eq!(ck3.as_progress(), (4_000_000_000, 8_306_051_024));
        assert_eq!(state(1000, 500, 1000, 0).as_progress(), (500, 1000));
    }

    #[test]
    fn once_downloaded_the_rest_of_the_disk_writing_is_counted() {
        assert_eq!(state(1000, 1000, 2500, 2000).as_progress(), (2000, 2500));
        // Nothing to download (files already there): the disk writing only.
        assert_eq!(state(0, 0, 2500, 500).as_progress(), (500, 2500));
        assert_eq!(state(1000, 1000, 2500, 2500).as_progress(), (1000, 1000));
    }

    #[test]
    fn the_speed_starts_again_when_the_phase_changes() {
        let tmp = tempfile::tempdir().unwrap();
        let apps = tmp.path().join("steamapps");
        std::fs::create_dir_all(&apps).unwrap();
        let file = apps.join("appmanifest_1145360.acf");
        let manifest = |downloaded: u64, staged: u64| {
            format!(
                "\"AppState\"\n{{\n\t\"appid\"\t\t\"1145360\"\n\t\"StateFlags\"\t\t\"1026\"\n\t\"BytesToDownload\"\t\t\"8000\"\n\t\"BytesDownloaded\"\t\t\"{downloaded}\"\n\t\"BytesToStage\"\t\t\"20000\"\n\t\"BytesStaged\"\t\t\"{staged}\"\n}}\n"
            )
        };
        let mut t = SteamTracker::new("1145360", vec![tmp.path().to_path_buf()]);
        std::fs::write(&file, manifest(2000, 5000)).unwrap();
        t.poll_at(100);
        std::fs::write(&file, manifest(6000, 15000)).unwrap();
        let (_, p) = t.poll_at(102);
        assert_eq!(
            (p.done, p.total, p.speed_bps),
            (6000, Some(8000), Some(2000))
        );
        // Downloaded: the disk writing goes on, measured on its own (no 8000 -> 18000 jump).
        std::fs::write(&file, manifest(8000, 18000)).unwrap();
        let (_, p) = t.poll_at(103);
        assert_eq!((p.done, p.total, p.speed_bps), (18000, Some(20000), None));
        std::fs::write(&file, manifest(8000, 19000)).unwrap();
        let (_, p) = t.poll_at(104);
        assert_eq!(p.speed_bps, Some(1000));
    }

    #[test]
    fn tracker_waits_for_the_manifest_then_follows_it() {
        let tmp = tempfile::tempdir().unwrap();
        let apps = tmp.path().join("steamapps");
        std::fs::create_dir_all(&apps).unwrap();
        let mut t = SteamTracker::new("1145360", vec![tmp.path().to_path_buf()]);
        assert_eq!(t.poll().0, State::WaitingForClient);
        std::fs::write(
            apps.join("appmanifest_1145360.acf"),
            include_str!("../tests/fixtures/steam/middle.acf"),
        )
        .unwrap();
        assert_eq!(t.poll().0, State::Running);
        std::fs::write(
            apps.join("appmanifest_1145360.acf"),
            include_str!("../tests/fixtures/steam/done.acf"),
        )
        .unwrap();
        assert_eq!(t.poll().0, State::Done);
    }

    #[test]
    fn a_manifest_that_disappears_means_cancelled() {
        let tmp = tempfile::tempdir().unwrap();
        let apps = tmp.path().join("steamapps");
        std::fs::create_dir_all(&apps).unwrap();
        let file = apps.join("appmanifest_1145360.acf");
        std::fs::write(&file, include_str!("../tests/fixtures/steam/middle.acf")).unwrap();
        let mut t = SteamTracker::new("1145360", vec![tmp.path().to_path_buf()]);
        assert_eq!(t.poll().0, State::Running);
        std::fs::remove_file(file).unwrap();
        assert!(matches!(t.poll().0, State::Failed { .. }));
    }

    #[test]
    fn speed_and_time_left_follow_the_bytes() {
        let tmp = tempfile::tempdir().unwrap();
        let apps = tmp.path().join("steamapps");
        std::fs::create_dir_all(&apps).unwrap();
        let manifest = |downloaded: u64| {
            format!(
                "\"AppState\"\n{{\n\t\"appid\"\t\t\"1145360\"\n\t\"name\"\t\t\"Hades\"\n\t\"StateFlags\"\t\t\"1042\"\n\t\"BytesToDownload\"\t\t\"7200000000\"\n\t\"BytesDownloaded\"\t\t\"{downloaded}\"\n\t\"BytesToStage\"\t\t\"0\"\n\t\"BytesStaged\"\t\t\"0\"\n}}\n"
            )
        };
        let file = apps.join("appmanifest_1145360.acf");
        std::fs::write(&file, manifest(0)).unwrap();
        let mut t = SteamTracker::new("1145360", vec![tmp.path().to_path_buf()]);
        t.poll_at(100);
        std::fs::write(&file, manifest(38_000_000)).unwrap();
        let (state, p) = t.poll_at(101);
        assert_eq!(state, State::Running);
        assert_eq!(p.speed_bps, Some(38_000_000));
        assert_eq!(p.eta_s, Some(189));
    }
}
