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

impl SteamState {
    /// Downloaded and staged bytes out of everything the install has to do.
    pub fn as_progress(&self) -> (u64, u64) {
        (
            self.downloaded.saturating_add(self.staged),
            self.to_download.saturating_add(self.to_stage),
        )
    }

    fn fraction_done(&self) -> (u64, u64) {
        self.as_progress()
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
}

impl SteamTracker {
    pub fn new(appid: &str, libraries: Vec<PathBuf>) -> Self {
        Self {
            appid: appid.into(),
            libraries,
            speed: Speed::new(5),
            seen: false,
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
        let (done, total) = st.fraction_done();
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

    #[test]
    fn download_then_staging_make_one_progress() {
        let s = SteamState {
            to_download: 1000,
            downloaded: 500,
            to_stage: 1000,
            staged: 0,
            complete: false,
        };
        // The plan's literal expected 750 here; the stated formula (downloaded + staged,
        // to_download + to_stage) gives 500. The formula is what the UI shows.
        assert_eq!(s.as_progress(), (500, 2000));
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
