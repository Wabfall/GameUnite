//! While a game runs, the interface sleeps: the WebView2 renderer is suspended (no script, no
//! video, no sound, memory trimmed), the process runs in efficiency mode (EcoQoS) and the
//! gamepad thread polls at 20 Hz. What stays awake is the minimum to come back: the core, the
//! game thread and the exit combo. Bringing GameUnite in front during the game wakes the view;
//! leaving it again puts it back to sleep.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tauri::{AppHandle, Manager};

use crate::state::AppState;

/// A game runs and the interface should sleep.
static WANTED: AtomicBool = AtomicBool::new(false);

/// Time left to the interface to stop its videos and sounds before the view is frozen.
const SETTLE: Duration = Duration::from_millis(1500);

pub fn enter(app: &AppHandle) {
    WANTED.store(true, Ordering::SeqCst);
    crate::foreground::remember(app);
    eco(true);
    app_nap(true);
    app.state::<AppState>().set_input_idle(true);
    tracing::info!("interface asleep while the game runs");
    suspend_later(app);
}

pub fn leave(app: &AppHandle) {
    if !WANTED.swap(false, Ordering::SeqCst) {
        return;
    }
    app.state::<AppState>().set_input_idle(false);
    eco(false);
    app_nap(false);
    view(app, true);
    tracing::info!("interface awake");
}

/// The window gained or lost the focus.
pub fn on_focus(app: &AppHandle, focused: bool) {
    if !WANTED.load(Ordering::SeqCst) {
        return;
    }
    if focused {
        view(app, true);
    } else {
        suspend_later(app);
    }
}

fn suspend_later(app: &AppHandle) {
    #[cfg(desktop)]
    {
        let app = app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(SETTLE);
            // The game is still on and GameUnite is not the window in front (the game may take
            // a few seconds to show: the focus loss comes then).
            if WANTED.load(Ordering::SeqCst) && !crate::input::focused(&app) {
                view(&app, false);
            }
        });
    }
    #[cfg(not(desktop))]
    let _ = app;
}

#[cfg(windows)]
fn view(app: &AppHandle, awake: bool) {
    let Some(w) = app.get_webview_window("main") else {
        return;
    };
    let _ = w.with_webview(move |wv| {
        // SAFETY: WebView2 calls on the UI thread, where with_webview runs its closure.
        let r = unsafe { webview2::set_awake(&wv.controller(), awake) };
        if let Err(e) = r {
            tracing::warn!("webview {}: {e}", if awake { "resume" } else { "suspend" });
        }
    });
}

#[cfg(not(windows))]
fn view(_app: &AppHandle, _awake: bool) {}

#[cfg(windows)]
mod webview2 {
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        ICoreWebView2Controller, ICoreWebView2_19, ICoreWebView2_3,
        COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL,
    };
    use webview2_com::TrySuspendCompletedHandler;
    use windows::core::Interface;

    pub unsafe fn set_awake(c: &ICoreWebView2Controller, awake: bool) -> windows::core::Result<()> {
        let core = unsafe { c.CoreWebView2()? };
        // Older runtimes lack the memory target: the suspension alone still applies.
        let mem = core.cast::<ICoreWebView2_19>().ok();
        let v3: ICoreWebView2_3 = core.cast()?;
        if awake {
            unsafe {
                v3.Resume()?;
                if let Some(m) = &mem {
                    let _ =
                        m.SetMemoryUsageTargetLevel(COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL);
                }
                c.SetIsVisible(true)?;
            }
            return Ok(());
        }
        // TrySuspend refuses a visible view: the window stays, its content is not drawn.
        unsafe {
            c.SetIsVisible(false)?;
            if let Some(m) = &mem {
                let _ = m.SetMemoryUsageTargetLevel(COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW);
            }
            v3.TrySuspend(&TrySuspendCompletedHandler::create(Box::new(|r, ok| {
                match r {
                    Ok(()) if ok => tracing::info!("webview suspended"),
                    Ok(()) => tracing::info!("webview not suspended (busy)"),
                    Err(e) => tracing::warn!("webview suspend: {e}"),
                }
                Ok(())
            })))
        }
    }
}

/// EcoQoS: Windows runs the process slowly, on efficiency cores when it can. The priority
/// class is left alone: a child process (a disc swap, a script) would inherit a low one.
#[cfg(windows)]
fn eco(on: bool) {
    use windows::Win32::System::Threading::{
        GetCurrentProcess, ProcessPowerThrottling, SetProcessInformation,
        PROCESS_POWER_THROTTLING_CURRENT_VERSION, PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
        PROCESS_POWER_THROTTLING_STATE,
    };
    let state = PROCESS_POWER_THROTTLING_STATE {
        Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        ControlMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
        StateMask: if on {
            PROCESS_POWER_THROTTLING_EXECUTION_SPEED
        } else {
            0
        },
    };
    // SAFETY: the pointer and size describe `state`, alive for the call.
    let r = unsafe {
        SetProcessInformation(
            GetCurrentProcess(),
            ProcessPowerThrottling,
            &state as *const _ as *const std::ffi::c_void,
            std::mem::size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
        )
    };
    if let Err(e) = r {
        tracing::warn!("efficiency mode: {e}");
    }
}

#[cfg(not(windows))]
fn eco(_on: bool) {}

/// macOS App Nap: while a game runs, the input thread must keep receiving the exit combo even
/// when GameUnite has no window in front.
#[cfg(target_os = "macos")]
fn app_nap(on: bool) {
    macos_nap::set(on);
}

#[cfg(not(target_os = "macos"))]
fn app_nap(_on: bool) {}

#[cfg(target_os = "macos")]
mod macos_nap {
    use objc2::runtime::ProtocolObject;
    use objc2_foundation::{NSActivityOptions, NSObjectProtocol, NSProcessInfo, NSString};
    use std::sync::Mutex;

    /// The activity token, as a raw pointer so that the static can stay `Send`.
    static ACTIVITY: Mutex<Option<usize>> = Mutex::new(None);

    pub fn set(on: bool) {
        if on {
            let mut held = ACTIVITY.lock().unwrap_or_else(|e| e.into_inner());
            if held.is_some() {
                return;
            }
            let info = NSProcessInfo::processInfo();
            let reason = NSString::from_str("Watching the exit combo");
            let activity = info.beginActivityWithOptions_reason(
                NSActivityOptions::UserInitiatedAllowingIdleSystemSleep,
                &reason,
            );
            *held = Some(objc2::rc::Retained::into_raw(activity) as usize);
        } else {
            let Some(raw) = ACTIVITY.lock().unwrap_or_else(|e| e.into_inner()).take() else {
                return;
            };
            let Some(activity) = (unsafe {
                objc2::rc::Retained::from_raw(raw as *mut ProtocolObject<dyn NSObjectProtocol>)
            }) else {
                return;
            };
            let info = NSProcessInfo::processInfo();
            unsafe { info.endActivity(&activity) };
        }
    }
}
