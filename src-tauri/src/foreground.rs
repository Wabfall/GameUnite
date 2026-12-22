//! Bringing GameUnite back in front after a game (spec §6.2).

use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use tauri::{AppHandle, Manager};

/// The window's full screen state when the game started: 0 unknown, 1 window, 2 full screen.
/// An emulator in exclusive full screen (or a resolution change) can drop GameUnite's own
/// full screen: it is put back as it was when coming back.
static FULLSCREEN: AtomicU8 = AtomicU8::new(0);

/// Set by the end-to-end bridge: the window never shows, nothing comes to the front.
static HIDDEN: AtomicBool = AtomicBool::new(false);

#[cfg(all(desktop, feature = "e2e-bridge"))]
pub fn keep_hidden() {
    HIDDEN.store(true, Ordering::SeqCst);
}

/// The window must stay hidden (end-to-end tests through the bridge).
pub fn hidden() -> bool {
    HIDDEN.load(Ordering::SeqCst)
}

pub fn remember(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        if let Ok(f) = w.is_fullscreen() {
            FULLSCREEN.store(if f { 2 } else { 1 }, Ordering::SeqCst);
        }
    }
}

/// "Start in full screen": applied when the window shows, not before. A window still hidden
/// ignores the request on macOS, and on Windows showing the window (created `maximized`) can
/// undo a full screen asked while it was hidden: GameUnite sometimes opened windowed.
#[cfg(desktop)]
fn apply_start_fullscreen(app: &AppHandle, w: &tauri::WebviewWindow) {
    let wanted = app
        .state::<crate::state::AppState>()
        .settings()
        .interface
        .start_fullscreen;
    if wanted && w.is_fullscreen().ok() != Some(true) {
        let _ = w.set_fullscreen(true);
    }
}

/// Shows the main window, in full screen when the settings ask for it.
pub fn show_main(app: &AppHandle) {
    if hidden() {
        return;
    }
    let Some(w) = app.get_webview_window("main") else {
        return;
    };
    let _ = w.show();
    #[cfg(desktop)]
    apply_start_fullscreen(app, &w);
}

pub fn bring_to_front(app: &AppHandle) {
    if hidden() {
        return;
    }
    let Some(w) = app.get_webview_window("main") else {
        return;
    };
    let _ = w.show();
    let was = FULLSCREEN.swap(0, Ordering::SeqCst);
    if was != 0 && w.is_fullscreen().ok() != Some(was == 2) {
        // Full screen is a desktop window API; on Android the activity stays immersive.
        #[cfg(desktop)]
        let _ = w.set_fullscreen(was == 2);
    }
    // Started hidden (--hidden, --launch): no state was remembered, the setting decides.
    #[cfg(desktop)]
    if was == 0 {
        apply_start_fullscreen(app, &w);
    }
    #[cfg(desktop)]
    let _ = w.unminimize();
    #[cfg(windows)]
    if let Ok(h) = w.hwnd() {
        force_foreground(h.0 as isize);
    }
    #[cfg(target_os = "macos")]
    let _ = app.run_on_main_thread(macos::activate);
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
