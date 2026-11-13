//! Desktop stub: the plugin only exists on Android, but the crate must build in the workspace.

use std::marker::PhantomData;

use tauri::Runtime;

use crate::PadInfo;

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
}
