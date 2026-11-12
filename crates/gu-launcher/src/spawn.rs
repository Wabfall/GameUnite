//! Starting processes. Monitoring, play time and exit combo come with milestone 2.

use crate::command::Resolved;
use std::io;
use std::process::{Child, Command};

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
#[cfg(windows)]
const CREATE_SUSPENDED: u32 = 0x0000_0004;

fn command(r: &Resolved) -> Command {
    let mut cmd = Command::new(&r.program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        if !r.args.is_empty() {
            cmd.raw_arg(&r.args);
        }
        if r.hide_window {
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
    }
    #[cfg(not(windows))]
    cmd.args(r.args.split_whitespace());
    if let Some(dir) = &r.start_dir {
        cmd.current_dir(dir);
    }
    cmd
}

/// Starts a resolved command. The arguments are passed as a raw Windows command line,
/// exactly as ES-DE builds it.
pub fn spawn(r: &Resolved) -> io::Result<Child> {
    command(r).spawn()
}

/// Same, but the process waits before running its first instruction: the caller puts it in
/// its job, then [`crate::platform::resume`] lets it go. No child can escape the job.
#[cfg(windows)]
pub fn spawn_suspended(r: &Resolved) -> io::Result<Child> {
    use std::os::windows::process::CommandExt;
    let mut cmd = command(r);
    cmd.creation_flags(CREATE_SUSPENDED | if r.hide_window { CREATE_NO_WINDOW } else { 0 });
    cmd.spawn()
}

/// Opens `steam://…`, `com.epicgames.launcher://…`, `uplay://…` with the registered handler.
pub fn open_uri(uri: &str) -> io::Result<()> {
    #[cfg(windows)]
    {
        use windows::core::{w, PCWSTR};
        use windows::Win32::UI::Shell::ShellExecuteW;
        use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
        let file: Vec<u16> = uri.encode_utf16().chain(std::iter::once(0)).collect();
        let r = unsafe {
            ShellExecuteW(
                None,
                w!("open"),
                PCWSTR(file.as_ptr()),
                PCWSTR::null(),
                PCWSTR::null(),
                SW_SHOWNORMAL,
            )
        };
        let code = r.0 as isize;
        if code <= 32 {
            Err(io::Error::from_raw_os_error(code as i32))
        } else {
            Ok(())
        }
    }
    #[cfg(not(windows))]
    {
        Command::new("xdg-open").arg(uri).spawn().map(|_| ())
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use std::path::PathBuf;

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

    #[test]
    fn passes_the_raw_command_line_and_start_dir() {
        let tmp = tempfile::tempdir().unwrap();
        let mut r = cmd(r#"/C echo ok> "out file.txt""#);
        r.start_dir = Some(tmp.path().to_path_buf());
        let status = spawn(&r).unwrap().wait().unwrap();
        assert!(status.success());
        let text = std::fs::read_to_string(tmp.path().join("out file.txt")).unwrap();
        assert_eq!(text.trim(), "ok");
    }

    #[test]
    fn exit_code_is_visible() {
        let code = spawn(&cmd("/C exit 7")).unwrap().wait().unwrap().code();
        assert_eq!(code, Some(7));
    }

    #[test]
    fn escaped_rom_path_with_specials_launches() {
        use crate::command::{resolve, LaunchContext};
        use crate::find::tests::FakeEnv;
        use gu_esde::find_rules::parse_find_rules;
        let tmp = tempfile::tempdir().unwrap();
        for name in ["Tom & Jerry (2).bat", "100%Fun%.bat"] {
            let marker = tmp.path().join("marker.txt");
            let _ = std::fs::remove_file(&marker);
            std::fs::write(
                tmp.path().join(name),
                format!("@echo ok> \"{}\"\r\n", marker.display()),
            )
            .unwrap();
            let rules = parse_find_rules("<ruleList/>").unwrap();
            let ctx = LaunchContext {
                rom_root: tmp.path(),
                system_dir: tmp.path(),
                game_path: name,
                entry_dir: None,
                espath: None,
                rules: &rules,
            };
            let mut r = resolve(
                "%HIDEWINDOW% %ESCAPESPECIALS% cmd.exe /C %ROM%",
                &ctx,
                &FakeEnv::default(),
            )
            .unwrap();
            r.program = PathBuf::from(r"C:\Windows\System32\cmd.exe");
            let status = spawn(&r).unwrap().wait().unwrap();
            assert!(status.success(), "{name}: {}", r.command_line);
            assert!(marker.is_file(), "{name} did not run: {}", r.command_line);
        }
    }
}

#[cfg(all(test, windows))]
mod suspended_tests {
    use super::*;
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

    #[test]
    fn a_suspended_process_runs_only_after_resume() {
        let tmp = tempfile::tempdir().unwrap();
        let marker = tmp.path().join("ran.txt");
        let r = cmd(&format!("/C echo ok> \"{}\"", marker.display()));
        let mut child = spawn_suspended(&r).unwrap();
        std::thread::sleep(Duration::from_millis(300));
        assert!(!marker.exists(), "the suspended process ran before resume");
        crate::platform::resume(child.id()).unwrap();
        let t = Instant::now();
        while !marker.exists() && t.elapsed() < Duration::from_secs(5) {
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(marker.exists(), "the process did not run after resume");
        let _ = child.wait();
    }
}
