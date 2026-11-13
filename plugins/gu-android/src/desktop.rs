//! Desktop stub: the plugin only exists on Android, but the crate must build in the workspace.

use std::marker::PhantomData;

use tauri::Runtime;

use crate::PadInfo;
use gu_launcher::IntentSpec;

/// No-op handle: there is no Android input device on desktop.
/// `PhantomData<fn() -> R>` keeps the type `Send + Sync` whatever `R` is.
pub struct GuAndroid<R: Runtime>(PhantomData<fn() -> R>);

impl<R: Runtime> Default for GuAndroid<R> {
    fn default() -> Self {
        Self(PhantomData)
    }
}

impl<R: Runtime> GuAndroid<R> {
    /// Always empty on desktop; `gu-input` provides the pads there.
    pub fn pad_info(&self) -> Result<Vec<PadInfo>, String> {
        Ok(Vec::new())
    }

    /// Android only: desktop games start through a process.
    pub fn launch_intent(&self, _spec: &IntentSpec) -> Result<(), String> {
        Err("Android intents are not available on this platform".into())
    }

    /// Android only: no usage stats on desktop.
    pub fn usage_time(&self, _package: &str, _from: i64, _to: i64) -> Result<Option<f64>, String> {
        Ok(None)
    }

    /// Android only: no package manager on desktop.
    pub fn packages(&self) -> Result<Vec<String>, String> {
        Ok(Vec::new())
    }
}
