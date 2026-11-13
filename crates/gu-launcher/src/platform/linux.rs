//! Linux: end games politely with `SIGTERM`, and know whether gamescope shows the windows.

/// Linux apps save on `SIGTERM` or on their window close; closing a window by pid is not
/// portable across X11 and Wayland, so the signal is the polite end. Returns how many
/// processes were asked.
pub fn close_windows(pids: &[u32]) -> usize {
    for &pid in pids {
        unsafe {
            libc::kill(pid as libc::pid_t, libc::SIGTERM);
        }
    }
    pids.len()
}

fn gamescope_from(get: impl Fn(&str) -> Option<String>) -> bool {
    if get("GAMESCOPE_WAYLAND_DISPLAY").is_some() {
        return true;
    }
    if get("XDG_CURRENT_DESKTOP")
        .is_some_and(|desktop| desktop.to_lowercase().contains("gamescope"))
    {
        return true;
    }
    get("SteamDeck").is_some() || get("SteamOS").is_some()
}

/// Gaming Mode (SteamOS on a Deck): gamescope only shows the newest window, so there is
/// nothing to force.
pub fn in_gamescope() -> bool {
    gamescope_from(|name| std::env::var(name).ok())
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};

    fn until(mut f: impl FnMut() -> bool, max: Duration) -> bool {
        let t = Instant::now();
        while t.elapsed() < max {
            if f() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        false
    }

    #[test]
    fn close_windows_sends_sigterm() {
        let mut child = Command::new("sleep")
            .arg("30")
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        assert_eq!(close_windows(&[child.id()]), 1);
        assert!(until(
            || child.try_wait().unwrap().is_some(),
            Duration::from_secs(5)
        ));
    }

    #[test]
    fn gamescope_sessions_are_detected() {
        assert!(gamescope_from(
            |n| (n == "GAMESCOPE_WAYLAND_DISPLAY").then(|| "wayland-1".to_string())
        ));
        assert!(gamescope_from(
            |n| (n == "XDG_CURRENT_DESKTOP").then(|| "gamescope".to_string())
        ));
        assert!(gamescope_from(
            |n| (n == "SteamDeck").then(|| "1".to_string())
        ));
        assert!(!gamescope_from(|_| None));
        assert!(!gamescope_from(
            |n| (n == "XDG_CURRENT_DESKTOP").then(|| "GNOME".to_string())
        ));
    }
}
