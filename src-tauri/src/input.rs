//! Gamepad thread → `nav` and `pad_changed` events. Commands are sent only while the
//! GameUnite window has the focus (a game in front keeps its gamepad to itself).

use crate::events::{PadButton, PadChanged};
use crate::state::AppState;
use gu_input::InputEvent;
use tauri::{AppHandle, Emitter, Manager};

#[cfg(windows)]
pub(crate) fn focused(app: &AppHandle) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
    let Some(w) = app.get_webview_window("main") else {
        return false;
    };
    let Ok(hwnd) = w.hwnd() else {
        return false;
    };
    // The gamepad thread is not the UI thread: Tauri's is_focused() can miss the foreground.
    unsafe { GetForegroundWindow() == hwnd }
}

#[cfg(not(windows))]
pub(crate) fn focused(app: &AppHandle) -> bool {
    app.get_webview_window("main")
        .and_then(|w| w.is_focused().ok())
        .unwrap_or(false)
}

pub fn start(app: AppHandle) {
    let state = app.state::<AppState>();
    let config = gu_app::settings::input_config(&state.settings());
    let handle = app.clone();
    let started = gu_input::spawn(config, move |ev| match ev {
        InputEvent::Nav(nav) => {
            if focused(&handle) {
                let _ = handle.emit("nav", nav);
            }
        }
        InputEvent::ExitCombo => {
            let state = handle.state::<AppState>();
            if state.settings().launch.exit_combo && state.request_stop() {
                tracing::info!("exit combo: closing the game");
            }
        }
        InputEvent::PadChanged {
            kind,
            name,
            connected,
        } => {
            tracing::info!("gamepad {name} ({kind:?}) connected: {connected}");
            let payload = PadChanged {
                kind,
                name,
                connected,
            };
            handle.state::<AppState>().set_pad(payload.clone());
            let _ = handle.emit("pad_changed", payload);
        }
        InputEvent::Button { btn, kind } => {
            let _ = handle.emit("pad_button", PadButton { btn, kind });
        }
    });
    match started {
        Ok(h) => state.set_input(h),
        Err(e) => tracing::warn!("gamepads unavailable: {e}"),
    }
}
