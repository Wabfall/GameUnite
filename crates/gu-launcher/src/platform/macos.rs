//! macOS: quit an application through AppKit so that it saves, as a menu Quit would.

use objc2_app_kit::NSRunningApplication;

/// Asks each application to quit; a pid without an `NSRunningApplication` (a command-line
/// helper) gets `SIGTERM`. Returns how many processes were asked.
pub fn close_windows(pids: &[u32]) -> usize {
    let mut asked = 0;
    for &pid in pids {
        match NSRunningApplication::runningApplicationWithProcessIdentifier(pid as libc::pid_t) {
            Some(app) => {
                let _ = app.terminate();
                asked += 1;
            }
            None => {
                unsafe {
                    libc::kill(pid as libc::pid_t, libc::SIGTERM);
                }
                asked += 1;
            }
        }
    }
    asked
}
