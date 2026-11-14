//! Is the game still running? An emulator through its job, a store game through the
//! processes of its install folder (spec §6.2).

use crate::process::{close_windows, game_pids_under, pids_under, terminate, Tracked};
use std::path::PathBuf;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Running,
    Ended {
        exit_code: Option<i32>,
    },
    /// A store game that never appeared (launcher closed, update, wrong folder).
    NeverStarted,
}

pub enum Watch {
    Process(Tracked),
    Folder {
        dir: PathBuf,
        since: Instant,
        /// How long to wait for the game to appear.
        appear: Duration,
        seen: bool,
    },
}

impl Watch {
    pub fn folder(dir: PathBuf, appear: Duration) -> Self {
        Watch::Folder {
            dir,
            since: Instant::now(),
            appear,
            seen: false,
        }
    }

    pub fn status(&mut self) -> Status {
        match self {
            Watch::Process(t) => {
                if t.running() {
                    Status::Running
                } else {
                    Status::Ended {
                        exit_code: t.exit_code(),
                    }
                }
            }
            Watch::Folder {
                dir,
                since,
                appear,
                seen,
            } => {
                if !game_pids_under(dir).is_empty() {
                    *seen = true;
                    Status::Running
                } else if *seen {
                    Status::Ended { exit_code: None }
                } else if since.elapsed() >= *appear {
                    // Only a stub left (the launcher refused to start the game): close it.
                    terminate(&pids_under(dir));
                    Status::NeverStarted
                } else {
                    Status::Running
                }
            }
        }
    }

    pub fn pids(&mut self) -> Vec<u32> {
        match self {
            Watch::Process(t) => t.pids(),
            Watch::Folder { dir, .. } => pids_under(dir),
        }
    }

    /// Asks the game's windows to close; returns how many were asked.
    pub fn close(&mut self) -> usize {
        let pids = self.pids();
        close_windows(&pids)
    }

    pub fn kill(&mut self) {
        match self {
            Watch::Process(t) => t.kill(),
            Watch::Folder { dir, .. } => terminate(&pids_under(dir)),
        }
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use std::time::Instant;

    #[test]
    fn store_game_never_seen() {
        let tmp = tempfile::tempdir().unwrap();
        let mut w = Watch::folder(tmp.path().to_path_buf(), Duration::ZERO);
        assert_eq!(w.status(), Status::NeverStarted);
    }

    #[test]
    fn store_game_seen_then_ended() {
        let tmp = tempfile::tempdir().unwrap();
        let exe = tmp.path().join("game.exe");
        std::fs::copy(r"C:\Windows\System32\cmd.exe", &exe).unwrap();
        let mut w = Watch::folder(tmp.path().to_path_buf(), Duration::from_secs(30));
        assert_eq!(w.status(), Status::Running, "still waiting for it");
        let mut child = std::process::Command::new(&exe)
            .args(["/C", "ping -n 3 127.0.0.1 >nul"])
            .spawn()
            .unwrap();
        let t = Instant::now();
        while w.pids().is_empty() && t.elapsed() < Duration::from_secs(5) {
            std::thread::sleep(Duration::from_millis(50));
        }
        assert_eq!(w.status(), Status::Running);
        let _ = child.wait();
        assert_eq!(w.status(), Status::Ended { exit_code: None });
    }
}
