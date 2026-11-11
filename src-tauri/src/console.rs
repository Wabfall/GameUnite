//! `gameunite --import|--resolve|--list`: run without the interface, output in the console
//! that started GameUnite (release builds have no console of their own).

use gu_app::cli::{run_console, CliCommand};
use gu_app::settings::load_settings;
use gu_core::AppPaths;

pub fn attach() {
    #[cfg(windows)]
    unsafe {
        use windows::Win32::System::Console::{AttachConsole, ATTACH_PARENT_PROCESS};
        let _ = AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

/// Exit code of the command.
pub fn run(cmd: &CliCommand, paths: &AppPaths) -> i32 {
    let settings = load_settings(&paths.settings_path()).unwrap_or_default();
    let Some(home) = dirs::home_dir() else {
        eprintln!("gameunite: no home folder");
        return 1;
    };
    match run_console(cmd, paths, &settings, &home) {
        Ok(out) => {
            print!("{out}");
            0
        }
        Err(e) => {
            eprintln!("gameunite: {e:#}");
            1
        }
    }
}
