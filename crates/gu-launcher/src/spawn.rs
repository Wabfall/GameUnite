//! Starting processes. Monitoring, play time and exit combo come with milestone 2.

use crate::command::Resolved;
use std::io;
use std::process::{Child, Command};

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
#[cfg(windows)]
const CREATE_SUSPENDED: u32 = 0x0000_0004;

/// Splits an ES-DE command's arguments like a POSIX shell (quotes, spaces, escapes).
#[cfg(unix)]
fn argv_of(args: &str) -> io::Result<Vec<String>> {
    shell_words::split(args).map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))
}

/// AppImages downloaded or copied without their exec bit cannot start: set it before launch.
#[cfg(unix)]
fn make_appimage_executable(path: &std::path::Path) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let is_appimage = path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("AppImage"));
    if !is_appimage {
        return Ok(());
    }
    let mut perms = std::fs::metadata(path)?.permissions();
    if perms.mode() & 0o111 == 0 {
        perms.set_mode(perms.mode() | 0o755);
        std::fs::set_permissions(path, perms)?;
        tracing::info!(path = %path.display(), "set the exec bit on an AppImage");
    }
    Ok(())
}

/// The executable inside a macOS `.app` bundle, read from `CFBundleExecutable`. Some bundles
/// leave it empty (Eden): then, like Launch Services, the file named after the bundle (any case),
/// else the only file of `Contents/MacOS`.
pub fn bundle_executable(app: &std::path::Path) -> Option<std::path::PathBuf> {
    if app.extension().and_then(|e| e.to_str()) != Some("app") {
        return None;
    }
    let macos = app.join("Contents/MacOS");
    let declared = plist::Value::from_file(app.join("Contents/Info.plist"))
        .ok()
        .and_then(|info| {
            info.as_dictionary()?
                .get("CFBundleExecutable")?
                .as_string()
                .map(str::to_string)
        })
        .filter(|e| !e.trim().is_empty());
    if let Some(exe) = declared {
        let path = macos.join(exe);
        return path.is_file().then_some(path);
    }
    let files: Vec<std::path::PathBuf> = std::fs::read_dir(&macos)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file())
        .collect();
    let stem = app.file_stem()?.to_string_lossy().to_lowercase();
    files
        .iter()
        .find(|p| {
            p.file_name()
                .is_some_and(|n| n.to_string_lossy().to_lowercase() == stem)
        })
        .cloned()
        .or_else(|| (files.len() == 1).then(|| files[0].clone()))
}

/// On a Mac, Azahar shows a warning over each game when it was not started by the system
/// (`IsRunningFromTerminal`, which only looks whether its parent is `launchd`).
#[cfg(not(windows))]
fn wants_no_parent(program: &std::path::Path) -> bool {
    cfg!(target_os = "macos")
        && program
            .file_name()
            .is_some_and(|n| n.to_string_lossy().to_lowercase().starts_with("azahar"))
}

fn command(r: &Resolved) -> io::Result<Command> {
    #[cfg(windows)]
    let mut cmd = Command::new(&r.program);
    #[cfg(not(windows))]
    let mut cmd = {
        use std::os::unix::process::CommandExt;
        let program = bundle_executable(&r.program).unwrap_or_else(|| r.program.clone());
        make_appimage_executable(&program)?;
        let mut c = if wants_no_parent(&program) {
            // The shell ends at once and the game becomes the system's, still in its group.
            let mut c = Command::new("/bin/sh");
            c.args(["-c", r#""$0" "$@" &"#]).arg(program);
            c
        } else {
            Command::new(program)
        };
        c.args(argv_of(&r.args)?);
        // Its own process group: the game and its helpers can be followed and ended together.
        c.process_group(0);
        c
    };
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
    if let Some(dir) = &r.start_dir {
        cmd.current_dir(dir);
    }
    Ok(cmd)
}

/// Starts a resolved command. On Windows the arguments are passed as a raw command line,
/// exactly as ES-DE builds it; elsewhere as an argument vector.
pub fn spawn(r: &Resolved) -> io::Result<Child> {
    command(r)?.spawn()
}

/// Same, but the process waits before running its first instruction: the caller puts it in
/// its job, then [`crate::platform::resume`] lets it go. No child can escape the job.
#[cfg(windows)]
pub fn spawn_suspended(r: &Resolved) -> io::Result<Child> {
    use std::os::windows::process::CommandExt;
    let mut cmd = command(r)?;
    cmd.creation_flags(CREATE_SUSPENDED | if r.hide_window { CREATE_NO_WINDOW } else { 0 });
    cmd.spawn()
}

/// One argument of a Windows command line, quoted like the C runtime reads it.
#[cfg(any(windows, test))]
fn quoted(arg: &str) -> String {
    if !arg.is_empty() && !arg.contains([' ', '\t', '"']) {
        return arg.to_string();
    }
    let mut out = String::from("\"");
    let mut slashes = 0;
    for c in arg.chars() {
        match c {
            '\\' => slashes += 1,
            // Backslashes count double before a quote, the closing one too.
            '"' => {
                out.push_str(&"\\".repeat(slashes * 2 + 1));
                slashes = 0;
            }
            _ => {
                out.push_str(&"\\".repeat(slashes));
                slashes = 0;
            }
        }
        if c != '\\' {
            out.push(c);
        }
    }
    out.push_str(&"\\".repeat(slashes * 2));
    out.push('"');
    out
}

/// Starts a program that needs administrator rights: only the shell may ask for them.
#[cfg(windows)]
pub fn open_elevated(
    program: &std::path::Path,
    args: &[String],
    dir: Option<&std::path::Path>,
) -> io::Result<()> {
    use windows::core::{w, PCWSTR};
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let wide = |s: &str| -> Vec<u16> { s.encode_utf16().chain(std::iter::once(0)).collect() };
    let file = wide(&program.to_string_lossy());
    let line: Vec<String> = args.iter().map(|a| quoted(a)).collect();
    let line = wide(&line.join(" "));
    let dir = dir.map(|d| wide(&d.to_string_lossy()));
    let r = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            PCWSTR(file.as_ptr()),
            PCWSTR(line.as_ptr()),
            dir.as_ref().map_or(PCWSTR::null(), |d| PCWSTR(d.as_ptr())),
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

/// Opens `steam://…`, `com.epicgames.launcher://…`, `uplay://…` with the registered handler.
pub fn open_uri(uri: &str) -> io::Result<()> {
    // The end-to-end tests must open nothing on the screen of the person at work.
    #[cfg(debug_assertions)]
    if std::env::var_os("GU_TEST_NO_OPEN").is_some() {
        tracing::info!("not opened (test): {uri}");
        return Ok(());
    }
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
    #[cfg(target_os = "macos")]
    {
        Command::new("open").arg(uri).spawn().map(|_| ())
    }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        match Command::new("xdg-open").arg(uri).status() {
            Ok(s) if s.success() => Ok(()),
            // Gaming Mode has no desktop URI handler; Steam itself takes `steam://` URIs.
            _ if uri.starts_with("steam://") => Command::new("steam").arg(uri).spawn().map(|_| ()),
            Ok(s) => Err(io::Error::other(format!("xdg-open failed: {s}"))),
            Err(e) => Err(e),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arguments_are_quoted_like_windows_reads_them() {
        assert_eq!(quoted("steam"), "steam");
        assert_eq!(quoted(""), "\"\"");
        assert_eq!(quoted(r"C:\My Games\"), "\"C:\\My Games\\\\\"");
        assert_eq!(quoted("a\"b"), "\"a\\\"b\"");
    }

    #[cfg(windows)]
    use std::path::PathBuf;

    const INFO_PLIST_WITH_EXECUTABLE_DOLPHIN: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleExecutable</key><string>Dolphin</string>
</dict></plist>"#;

    #[test]
    fn bundle_targets_become_their_executable() {
        let tmp = tempfile::tempdir().unwrap();
        let app = tmp.path().join("Dolphin.app");
        std::fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
        std::fs::write(app.join("Contents/MacOS/Dolphin"), b"").unwrap();
        std::fs::write(
            app.join("Contents/Info.plist"),
            INFO_PLIST_WITH_EXECUTABLE_DOLPHIN,
        )
        .unwrap();
        assert_eq!(
            bundle_executable(&app),
            Some(app.join("Contents/MacOS/Dolphin"))
        );
        assert_eq!(bundle_executable(&tmp.path().join("plain")), None);
    }

    #[test]
    fn an_empty_bundle_executable_falls_back_to_the_bundle_name() {
        let tmp = tempfile::tempdir().unwrap();
        let app = tmp.path().join("Eden.app");
        std::fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
        std::fs::write(app.join("Contents/MacOS/eden"), b"").unwrap();
        std::fs::write(app.join("Contents/MacOS/helper"), b"").unwrap();
        std::fs::write(
            app.join("Contents/Info.plist"),
            INFO_PLIST_WITH_EXECUTABLE_DOLPHIN.replace(">Dolphin<", "><"),
        )
        .unwrap();
        assert_eq!(
            bundle_executable(&app),
            Some(app.join("Contents/MacOS/eden"))
        );
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn real_bundles_of_this_mac() {
        // Only the bundles installed here; nothing is required.
        for app in [
            "RetroArch",
            "Dolphin",
            "PCSX2",
            "Eden",
            "PPSSPPSDL",
            "Azahar",
        ] {
            let path = std::path::Path::new("/Applications").join(format!("{app}.app"));
            if path.is_dir() {
                let exe = bundle_executable(&path);
                assert!(exe.is_some_and(|e| e.is_file()), "{app}");
            }
        }
    }

    #[cfg(unix)]
    #[test]
    fn appimages_get_their_exec_bit() {
        use std::os::unix::fs::PermissionsExt;
        let tmp = tempfile::tempdir().unwrap();
        let image = tmp.path().join("RetroArch-Linux-x86_64.AppImage");
        std::fs::write(&image, b"x").unwrap();
        std::fs::set_permissions(&image, std::fs::Permissions::from_mode(0o644)).unwrap();
        make_appimage_executable(&image).unwrap();
        let mode = std::fs::metadata(&image).unwrap().permissions().mode();
        assert_eq!(mode & 0o111, 0o111);
        let other = tmp.path().join("retroarch");
        std::fs::write(&other, b"x").unwrap();
        std::fs::set_permissions(&other, std::fs::Permissions::from_mode(0o644)).unwrap();
        make_appimage_executable(&other).unwrap();
        assert_eq!(
            std::fs::metadata(&other).unwrap().permissions().mode() & 0o111,
            0
        );
    }

    #[cfg(unix)]
    #[test]
    fn unix_arguments_are_split_like_a_shell() {
        let argv = argv_of(r#"-L "/Users/u/Library/Application Support/RetroArch/cores/snes9x_libretro.dylib" "/Users/u/ROMs/snes/Super Mario World (USA).sfc""#).unwrap();
        assert_eq!(argv.len(), 3);
        assert_eq!(argv[2], "/Users/u/ROMs/snes/Super Mario World (USA).sfc");
    }

    #[cfg(windows)]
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

    #[cfg(windows)]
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

    #[cfg(windows)]
    #[test]
    fn exit_code_is_visible() {
        let code = spawn(&cmd("/C exit 7")).unwrap().wait().unwrap().code();
        assert_eq!(code, Some(7));
    }

    #[cfg(windows)]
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
