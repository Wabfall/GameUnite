//! Android implementation: the Kotlin plugin does the work, this is the Rust handle to it.

use tauri::{plugin::PluginHandle, Runtime};

use crate::PadInfo;

/// Handle to the Kotlin `GuAndroidPlugin`.
pub struct GuAndroid<R: Runtime>(pub(crate) PluginHandle<R>);

impl<R: Runtime> GuAndroid<R> {
    /// The connected gamepads, D-pads and joysticks: name, vendor and product ids only.
    pub fn pad_info(&self) -> Result<Vec<PadInfo>, String> {
        self.0
            .run_mobile_plugin("padInfo", ())
            .map_err(|e| e.to_string())
    }
}
