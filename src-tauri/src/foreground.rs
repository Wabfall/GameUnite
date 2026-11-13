//! Bringing GameUnite back in front after a game (spec §6.2).

use tauri::{AppHandle, Manager};

pub fn bring_to_front(app: &AppHandle) {
    let Some(w) = app.get_webview_window("main") else {
        return;
    };
    let _ = w.show();
    #[cfg(desktop)]
    let _ = w.unminimize();
    #[cfg(windows)]
    if let Ok(h) = w.hwnd() {
        force_foreground(h.0 as isize);
    }
    #[cfg(target_os = "macos")]
    let _ = app.run_on_main_thread(|| macos::activate());
    #[cfg(target_os = "linux")]
    {
        // gamescope shows the newest window: there is nothing to force. On a desktop,
        // Wayland compositors may refuse focus stealing: the window stays behind and the
        // user clicks it (KDE and GNOME behaviour is in the manual test).
        if !gu_launcher::in_gamescope() {
            let _ = w.set_always_on_top(true);
            let _ = w.set_always_on_top(false);
        }
    }
    let _ = w.set_focus();
}

/// macOS only lets the active application bring a window to the front: activate it first.
#[cfg(target_os = "macos")]
mod macos {
    use objc2::MainThreadMarker;
    use objc2_app_kit::NSApplication;

    pub fn activate() {
        let Some(mtm) = MainThreadMarker::new() else {
            return;
        };
        let app = NSApplication::sharedApplication(mtm);
        app.activate();
    }
}

/// Windows lets only the foreground process change the foreground window; a simulated key
/// press counts as user input and lifts that lock.
#[cfg(windows)]
fn force_foreground(hwnd: isize) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP,
        VK_MENU,
    };
    use windows::Win32::UI::WindowsAndMessaging::{SetForegroundWindow, ShowWindow, SW_RESTORE};
    let key = |flags| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VK_MENU,
                wScan: 0,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    };
    let inputs = [key(KEYBD_EVENT_FLAGS(0)), key(KEYEVENTF_KEYUP)];
    let h = HWND(hwnd as *mut _);
    unsafe {
        let _ = ShowWindow(h, SW_RESTORE);
        SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
        let _ = SetForegroundWindow(h);
    }
}
