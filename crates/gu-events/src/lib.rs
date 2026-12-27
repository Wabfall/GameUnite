//! Event scripts, like ES-DE: `scripts/<event>/*`, run in name order, hidden, with a time limit
//! (spec §6.3). A line `gameunite-toast: <message>` on standard output is shown by the interface;
//! a `game-start` script that exits with code 2 cancels the launch.

use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

pub const TOAST_PREFIX: &str = "gameunite-toast:";
const EXTENSIONS: [&str; 5] = ["bat", "cmd", "ps1", "py", "exe"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    Startup,
    Quit,
    GameStart,
    GameEnd,
    ScreensaverStart,
    ScreensaverEnd,
    LibraryUpdated,
}

impl Event {
    pub const ALL: [Event; 7] = [
        Event::Startup,
        Event::Quit,
        Event::GameStart,
        Event::GameEnd,
        Event::ScreensaverStart,
        Event::ScreensaverEnd,
        Event::LibraryUpdated,
    ];

    pub fn parse(s: &str) -> Option<Event> {
        Event::ALL.into_iter().find(|e| e.dir_name() == s)
    }

    /// Folder name under `scripts\`, as in ES-DE.
    pub fn dir_name(self) -> &'static str {
        match self {
            Event::Startup => "startup",
            Event::Quit => "quit",
            Event::GameStart => "game-start",
            Event::GameEnd => "game-end",
            Event::ScreensaverStart => "screensaver-start",
            Event::ScreensaverEnd => "screensaver-end",
            Event::LibraryUpdated => "library-updated",
        }
    }
}

/// Arguments given to game scripts, in ES-DE's order.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GameArgs {
    pub path: String,
    pub name: String,
    pub system: String,
    pub system_full: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScriptRun {
    pub script: PathBuf,
    pub exit_code: Option<i32>,
    pub timed_out: bool,
    pub toasts: Vec<String>,
    /// Could not start.
    pub error: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Outcome {
    pub runs: Vec<ScriptRun>,
    /// `game-start` only: a script exited with code 2; its messages.
    pub blocked: Option<String>,
}

impl Outcome {
    pub fn toasts(&self) -> Vec<String> {
        self.runs.iter().flat_map(|r| r.toasts.clone()).collect()
    }
}

/// Scripts of an event, by file name (case-insensitive).
pub fn scripts(root: &Path, ev: Event) -> Vec<PathBuf> {
    let Ok(rd) = std::fs::read_dir(root.join(ev.dir_name())) else {
        return Vec::new();
    };
    let mut list: Vec<PathBuf> = rd
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file())
        .filter(|p| {
            p.extension()
                .map(|e| e.to_string_lossy().to_lowercase())
                .is_some_and(|e| EXTENSIONS.contains(&e.as_str()))
        })
        .collect();
    list.sort_by_key(|p| p.file_name().map(|n| n.to_string_lossy().to_lowercase()));
    list
}

/// `%LOCALAPPDATA%\Microsoft\WindowsApps\python.exe` is a Store shortcut, not an interpreter.
fn is_store_alias(p: &Path) -> bool {
    p.components().any(|c| {
        c.as_os_str()
            .to_string_lossy()
            .eq_ignore_ascii_case("WindowsApps")
    })
}

fn python_in(dirs: &[PathBuf]) -> Option<PathBuf> {
    #[cfg(windows)]
    const NAMES: [&str; 4] = ["python.exe", "python", "py.exe", "py"];
    #[cfg(not(windows))]
    const NAMES: [&str; 2] = ["python3", "python"];
    for d in dirs {
        for name in NAMES {
            let p = d.join(name);
            if p.is_file() && !is_store_alias(&p) {
                return Some(p);
            }
        }
    }
    None
}

fn python() -> Result<PathBuf, String> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let dirs: Vec<PathBuf> = std::env::split_paths(&path).collect();
    python_in(&dirs).ok_or_else(|| {
        "no Python interpreter found (the Microsoft Store alias is ignored)".to_string()
    })
}

fn command(script: &Path) -> Result<Command, String> {
    let ext = script
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "ps1" => {
            let mut c = Command::new("powershell.exe");
            c.args([
                "-NoProfile",
                "-NonInteractive",
                "-ExecutionPolicy",
                "Bypass",
                "-File",
            ])
            .arg(script);
            Ok(c)
        }
        "py" => {
            let mut c = Command::new(python()?);
            c.arg(script);
            Ok(c)
        }
        // `.bat` and `.cmd`: the standard library runs them through cmd.exe with safe quoting.
        _ => Ok(Command::new(script)),
    }
}

fn run_one(
    script: &Path,
    game: Option<&GameArgs>,
    env: &[(String, String)],
    timeout: Duration,
) -> ScriptRun {
    let mut run = ScriptRun {
        script: script.to_path_buf(),
        exit_code: None,
        timed_out: false,
        toasts: Vec::new(),
        error: None,
    };
    let mut cmd = match command(script) {
        Ok(c) => c,
        Err(e) => {
            run.error = Some(e);
            return run;
        }
    };
    if let Some(g) = game {
        cmd.args([&g.path, &g.name, &g.system, &g.system_full]);
    }
    cmd.envs(env.iter().map(|(k, v)| (k.as_str(), v.as_str())))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    if let Some(dir) = script.parent() {
        cmd.current_dir(dir);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            run.error = Some(e.to_string());
            return run;
        }
    };
    // Lines are sent as they come: a process left behind by the script may keep the pipe open.
    let (tx, rx) = mpsc::channel::<String>();
    if let Some(out) = child.stdout.take() {
        std::thread::spawn(move || {
            let mut r = BufReader::new(out);
            let mut buf = Vec::new();
            while r
                .read_until(b'\n', &mut buf)
                .map(|n| n > 0)
                .unwrap_or(false)
            {
                let _ = tx.send(String::from_utf8_lossy(&buf).trim_end().to_string());
                buf.clear();
            }
        });
    }
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                run.exit_code = status.code();
                break;
            }
            Ok(None) if started.elapsed() >= timeout => {
                let _ = child.kill();
                let _ = child.wait();
                run.timed_out = true;
                break;
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(25)),
            Err(e) => {
                run.error = Some(e.to_string());
                break;
            }
        }
    }
    let deadline = Instant::now() + Duration::from_millis(200);
    while let Ok(line) = rx.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
        if let Some(msg) = line.trim().strip_prefix(TOAST_PREFIX) {
            let msg = msg.trim();
            if !msg.is_empty() {
                run.toasts.push(msg.to_string());
            }
        }
    }
    run
}

/// Runs the scripts of an event one after the other.
pub fn run(
    root: &Path,
    ev: Event,
    game: Option<&GameArgs>,
    env: &[(String, String)],
    timeout: Duration,
) -> Outcome {
    let mut out = Outcome::default();
    for script in scripts(root, ev) {
        let r = run_one(&script, game, env, timeout);
        let block = ev == Event::GameStart && r.exit_code == Some(2);
        if block {
            out.blocked = Some(r.toasts.join(" · "));
        }
        out.runs.push(r);
        if block {
            break;
        }
    }
    out
}

#[cfg(all(test, windows))]
#[allow(clippy::unwrap_used)] // Clippy only sees `cfg(test)` alone as tests.
mod tests {
    use super::*;

    fn write(root: &Path, rel: &str, text: &str) {
        let p = root.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }

    fn zelda() -> GameArgs {
        GameArgs {
            path: r"D:\roms\snes\Zelda.zip".into(),
            name: "Zelda".into(),
            system: "snes".into(),
            system_full: "Super Nintendo".into(),
        }
    }

    #[test]
    fn lists_scripts_in_name_order() {
        let tmp = tempfile::tempdir().unwrap();
        write(tmp.path(), "game-end/B.ps1", "");
        write(tmp.path(), "game-end/a.bat", "");
        write(tmp.path(), "game-end/readme.txt", "");
        let names: Vec<_> = scripts(tmp.path(), Event::GameEnd)
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, vec!["a.bat", "B.ps1"]);
        assert!(scripts(tmp.path(), Event::Startup).is_empty());
    }

    #[test]
    fn toasts_arguments_and_environment() {
        let tmp = tempfile::tempdir().unwrap();
        write(
            tmp.path(),
            "game-end/10-sync.bat",
            "@echo off\r\necho gameunite-toast: %~2 %GU_GAME_ID%\r\necho something else\r\n",
        );
        write(tmp.path(), "game-end/20-ok.cmd", "@exit /b 0\r\n");
        let out = run(
            tmp.path(),
            Event::GameEnd,
            Some(&zelda()),
            &[("GU_GAME_ID".into(), "42".into())],
            Duration::from_secs(20),
        );
        assert_eq!(out.runs.len(), 2);
        assert_eq!(out.toasts(), vec!["Zelda 42"]);
        assert_eq!(out.runs[1].exit_code, Some(0));
        assert_eq!(out.blocked, None);
    }

    #[test]
    fn game_start_code_2_blocks_the_launch() {
        let tmp = tempfile::tempdir().unwrap();
        write(
            tmp.path(),
            "game-start/05-check.bat",
            "@echo gameunite-toast: NAS absent\r\n@exit /b 2\r\n",
        );
        write(tmp.path(), "game-start/10-never.bat", "@exit /b 0\r\n");
        let out = run(
            tmp.path(),
            Event::GameStart,
            Some(&zelda()),
            &[],
            Duration::from_secs(20),
        );
        assert_eq!(out.blocked.as_deref(), Some("NAS absent"));
        assert_eq!(out.runs.len(), 1, "later scripts do not run");
        // Code 2 only blocks game-start.
        write(tmp.path(), "game-end/x.bat", "@exit /b 2\r\n");
        let out = run(
            tmp.path(),
            Event::GameEnd,
            Some(&zelda()),
            &[],
            Duration::from_secs(20),
        );
        assert_eq!(out.blocked, None);
    }

    #[test]
    fn slow_scripts_are_stopped() {
        let tmp = tempfile::tempdir().unwrap();
        write(tmp.path(), "quit/slow.bat", "@ping -n 6 127.0.0.1 >nul\r\n");
        let t = std::time::Instant::now();
        let out = run(
            tmp.path(),
            Event::Quit,
            None,
            &[],
            Duration::from_millis(400),
        );
        assert!(out.runs[0].timed_out);
        assert!(t.elapsed() < Duration::from_secs(3), "{:?}", t.elapsed());
    }

    #[test]
    fn powershell_scripts() {
        let tmp = tempfile::tempdir().unwrap();
        write(
            tmp.path(),
            "startup/hello.ps1",
            "Write-Output 'gameunite-toast: ps ok'\r\n",
        );
        let out = run(
            tmp.path(),
            Event::Startup,
            None,
            &[],
            Duration::from_secs(30),
        );
        assert_eq!(out.toasts(), vec!["ps ok"]);
    }
}
