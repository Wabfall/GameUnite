//! Gamepad thread → `nav` and `pad_changed` events. Commands are sent only while the
//! GameUnite window has the focus (a game in front keeps its gamepad to itself).

use crate::events::PadChanged;
use crate::state::AppState;
use gu_input::InputEvent;
use tauri::{AppHandle, Emitter, Manager};

fn focused(app: &AppHandle) -> bool {
    app.get_webview_window("main")
        .and_then(|w| w.is_focused().ok())
        .unwrap_or(false)
}

pub fn start(app: AppHandle) {
    let confirm_east = app.state::<AppState>().ui_settings().nintendo_confirm_east;
    let handle = app.clone();
    let started = gu_input::spawn(confirm_east, move |ev| match ev {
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
            let _ = handle.emit(
                "pad_changed",
                PadChanged {
                    kind,
                    name,
                    connected,
                },
            );
        }
    });
    if let Err(e) = started {
        tracing::warn!("gamepads unavailable: {e}");
    }
}
