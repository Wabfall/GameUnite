//! A game's processes: job object for emulators, install folder for store games.

use crate::command::Resolved;
use crate::platform;
use std::path::Path;
use std::process::Child;

pub use platform::{close_windows, process_names, processes, terminate};

/// A process with this executable name (`ES-DE.exe`) is running.
pub fn is_running(exe: &str) -> bool {
    process_names()
        .iter()
        .any(|(_, n)| n.eq_ignore_ascii_case(exe))
}

/// Bootstrap executables that only hand over to a publisher's launcher and wait for it:
/// `PlayGTAV.exe` stays open behind the Rockstar launcher's error box while the game never
/// starts. Seeing only one of these does not mean the game is running.
const STUBS: &[&str] = &[
    "playgtav.exe",
    "playrdr2.exe",
    "playgtaiv.exe",
    "launcher.exe",
];

/// Whether this executable is a bootstrap stub (see `STUBS`).
pub fn is_stub(exe: &Path) -> bool {
    exe.file_name()
        .map(|n| n.to_string_lossy().to_lowercase())
        .is_some_and(|n| STUBS.contains(&n.as_str()))
}

/// Processes inside `dir` that are the game itself, not a bootstrap stub.
pub fn game_pids_under(dir: &Path) -> Vec<u32> {
    let prefix = folder_prefix(dir);
    processes()
        .into_iter()
        .filter(|(_, p)| comparable(p).starts_with(&prefix) && !is_stub(p))
        .map(|(pid, _)| pid)
        .collect()
}

/// A path compared without case and, on Windows, with either separator (game folders, process
/// paths). macOS volumes ignore case by default too.
fn comparable(p: &Path) -> String {
    let s = p.to_string_lossy().to_lowercase();
    if cfg!(windows) {
        s.replace('/', "\\")
    } else {
        s
    }
}

fn folder_prefix(dir: &Path) -> String {
    let sep = std::path::MAIN_SEPARATOR;
    let mut prefix = comparable(dir);
    if !prefix.ends_with(sep) {
        prefix.push(sep);
    }
    prefix
}

/// Processes whose executable is inside `dir` (store games, spec §6.2).
pub fn pids_under(dir: &Path) -> Vec<u32> {
    let prefix = folder_prefix(dir);
    processes()
        .into_iter()
        .filter(|(_, p)| comparable(p).starts_with(&prefix))
        .map(|(pid, _)| pid)
        .collect()
}

/// A started command and every process it creates (job object).
pub struct Tracked {
    child: Child,
    job: Option<platform::Job>,
}

impl Tracked {
    /// Starts the command in a new job, suspended until the job holds it: a child created in
    /// the first millisecond cannot escape. Without a job (creation refused), only the started
    /// process is followed.
    pub fn spawn(r: &Resolved) -> std::io::Result<Self> {
        #[cfg(windows)]
        if let Ok(job) = platform::Job::new() {
            let mut child = crate::spawn::spawn_suspended(r)?;
            if job.assign(&child).is_err() {
                let _ = platform::resume(child.id());
                return Ok(Self { child, job: None });
            }
            if let Err(e) = platform::resume(child.id()) {
                let _ = child.kill();
                return Err(e);
            }
            return Ok(Self {
                child,
                job: Some(job),
            });
        }
        #[cfg(unix)]
        if let Ok(job) = platform::Job::new() {
            let child = crate::spawn::spawn(r)?;
            return Ok(match job.assign(&child) {
                Ok(()) => Self {
                    child,
                    job: Some(job),
                },
                Err(_) => Self { child, job: None },
            });
        }
        let child = crate::spawn::spawn(r)?;
        Ok(Self { child, job: None })
    }

    pub fn pid(&self) -> u32 {
        self.child.id()
    }

    /// Exit code of the started process once it has ended.
    pub fn exit_code(&mut self) -> Option<i32> {
        match self.child.try_wait() {
            Ok(Some(s)) => s.code(),
            _ => None,
        }
    }

    fn main_alive(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }

    /// Processes of the game still alive.
    pub fn pids(&mut self) -> Vec<u32> {
        // Waited for first: an ended child stays a zombie until then, and Linux lists zombies
        // with their process group, so the game would never end.
        let main = self.main_alive();
        let mut v = self.job.as_ref().map(|j| j.pids()).unwrap_or_default();
        if v.is_empty() && main {
            v.push(self.child.id());
        }
        v
    }

    pub fn running(&mut self) -> bool {
        !self.pids().is_empty()
    }

    pub fn kill(&mut self) {
        if let Some(j) = &self.job {
            j.terminate();
        }
        let _ = self.child.kill();
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use crate::command::Resolved;
    use std::path::PathBuf;
    use std::time::{Duration, Instant};

    fn cmd(args: &str) -> Resolved {
        Resolved {
            label: None,
            program: PathBuf::from(r"C:\Windows\System32\cmd.exe"),
            args: args.into(),
            start_dir: None,
            hide_window: true,
            run_in_background: false,
            emulator: None,
            core: None,
            command_line: String::new(),
        }
    }

    fn until(mut f: impl FnMut() -> bool, max: Duration) -> bool {
        let t = Instant::now();
        while t.elapsed() < max {
            if f() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        false
    }

    #[test]
    fn children_keep_the_game_running_after_the_parent_exits() {
        let mut t = Tracked::spawn(&cmd(r#"/C start "" /B ping -n 3 127.0.0.1"#)).unwrap();
        assert!(until(|| t.exit_code().is_some(), Duration::from_secs(5)));
        assert!(t.running(), "ping is still in the job");
        assert!(until(|| !t.running(), Duration::from_secs(10)));
        assert_eq!(t.exit_code(), Some(0));
    }

    #[test]
    fn kill_ends_the_whole_job() {
        let mut t = Tracked::spawn(&cmd("/C ping -n 30 127.0.0.1")).unwrap();
        assert!(t.running());
        assert!(!t.pids().is_empty());
        t.kill();
        assert!(until(|| !t.running(), Duration::from_secs(5)));
    }

    #[test]
    fn exit_code_of_a_short_process() {
        let mut t = Tracked::spawn(&cmd("/C exit 3")).unwrap();
        assert!(until(|| !t.running(), Duration::from_secs(5)));
        assert_eq!(t.exit_code(), Some(3));
    }

    #[test]
    fn finds_processes_under_a_folder_and_by_name() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("Game Folder");
        std::fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("game.exe");
        std::fs::copy(r"C:\Windows\System32\cmd.exe", &exe).unwrap();
        let mut child = std::process::Command::new(&exe)
            .args(["/C", "ping -n 4 127.0.0.1 >nul"])
            .spawn()
            .unwrap();
        assert!(until(
            || pids_under(tmp.path()).contains(&child.id()),
            Duration::from_secs(5)
        ));
        assert!(is_running("game.exe"));
        assert_eq!(close_windows(&[child.id()]), 0, "no window");
        terminate(&[child.id()]);
        let _ = child.wait();
        assert!(pids_under(tmp.path()).is_empty());
    }
}

#[cfg(all(test, unix))]
mod unix_tests {
    use super::*;
    use crate::command::Resolved;
    use std::path::PathBuf;
    use std::time::{Duration, Instant};

    fn sh(args: &str) -> Resolved {
        Resolved {
            label: None,
            program: PathBuf::from("/bin/sh"),
            args: args.into(),
            start_dir: None,
            hide_window: true,
            run_in_background: false,
            emulator: None,
            core: None,
            command_line: String::new(),
        }
    }

    fn until(mut f: impl FnMut() -> bool, max: Duration) -> bool {
        let t = Instant::now();
        while t.elapsed() < max {
            if f() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        false
    }

    #[test]
    fn follows_and_kills_a_process_group() {
        let mut t = Tracked::spawn(&sh(r#"-c "sleep 30""#)).unwrap();
        let pid = t.pid();
        assert!(until(|| t.pids().contains(&pid), Duration::from_secs(2)));
        t.kill();
        assert!(until(|| !t.running(), Duration::from_secs(2)));
    }

    #[test]
    fn a_game_that_quits_by_itself_is_no_longer_running() {
        // The ended leader stays a zombie until it is waited for: Linux still lists it, with
        // its process group. The session must end anyway.
        let mut t = Tracked::spawn(&sh(r#"-c "sleep 0.2""#)).unwrap();
        assert!(until(|| !t.running(), Duration::from_secs(3)));
        assert_eq!(t.exit_code(), Some(0));
    }

    #[test]
    fn children_of_the_shell_are_followed_and_killed() {
        let mut t = Tracked::spawn(&sh(r#"-c "sleep 30 & sleep 30""#)).unwrap();
        assert!(until(|| t.pids().len() >= 3, Duration::from_secs(2)));
        t.kill();
        assert!(until(|| !t.running(), Duration::from_secs(2)));
    }

    /// Azahar warns over the game when its parent is not the system.
    #[cfg(target_os = "macos")]
    #[test]
    fn azahar_belongs_to_the_system_and_is_still_followed() {
        use std::os::unix::fs::PermissionsExt;
        let tmp = tempfile::tempdir().unwrap();
        let azahar = tmp.path().join("azahar");
        let said = tmp.path().join("parent");
        std::fs::write(
            &azahar,
            "#!/bin/sh\nsleep 0.5\nps -o ppid= -p $$ > \"$1\"\nsleep 30\n",
        )
        .unwrap();
        std::fs::set_permissions(&azahar, std::fs::Permissions::from_mode(0o755)).unwrap();
        let mut r = sh(&format!("\"{}\"", said.display()));
        r.program = azahar;
        let mut t = Tracked::spawn(&r).unwrap();
        let parent = || std::fs::read_to_string(&said).unwrap_or_default();
        assert!(until(|| parent().trim() == "1", Duration::from_secs(5)));
        assert!(t.running());
        t.kill();
        assert!(until(|| !t.running(), Duration::from_secs(2)));
    }

    #[test]
    fn processes_include_this_test() {
        let pid = std::process::id();
        assert!(processes().iter().any(|(p, _)| *p == pid));
    }

    /// What the next test runs as a game.
    #[test]
    #[ignore = "a program for the test of the install folders"]
    fn stays_open() {
        std::thread::sleep(Duration::from_secs(30));
    }

    #[test]
    fn store_games_are_found_by_their_install_folder() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("steamapps/common/My Game");
        std::fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("MyGame");
        // This program, not a copy of `/bin/sleep`: macOS 27 freezes a copied system program for
        // good, not even killed by `kill -9`.
        std::fs::copy(std::env::current_exe().unwrap(), &exe).unwrap();
        let mut child = std::process::Command::new(&exe)
            .args(["--ignored", "--exact", "process::unix_tests::stays_open"])
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let folder = tmp.path().join("steamapps/common/My Game");
        assert!(until(
            || pids_under(&folder).contains(&child.id()),
            Duration::from_secs(5)
        ));
        assert!(
            pids_under(&tmp.path().join("steamapps/common/My")).is_empty(),
            "a folder is a whole path component"
        );
        assert!(game_pids_under(&folder).contains(&child.id()));
        terminate(&[child.id()]);
        let _ = child.wait();
        assert!(pids_under(&folder).is_empty());
    }
}
