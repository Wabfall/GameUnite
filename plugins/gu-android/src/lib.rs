//! Android plugin: gamepad and remote input, and the list of connected pads.
//!
//! The Kotlin side (`app.gameunite.android.GuAndroidPlugin`) forwards pad and remote events as
//! the same `nav` events the desktop `gu-input` thread emits, and answers `padInfo`.

use serde::Deserialize;
use tauri::{
    plugin::{Builder, TauriPlugin},
    Manager, Runtime,
};

#[cfg(mobile)]
mod mobile;
#[cfg(mobile)]
pub use mobile::GuAndroid;
#[cfg(not(mobile))]
mod desktop;
#[cfg(not(mobile))]
pub use desktop::GuAndroid;

/// A connected input device, as Android's `InputDevice` describes it: nothing personal.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PadInfo {
    pub name: String,
    pub vendor_id: i32,
    pub product_id: i32,
}

/// Access to the Android plugin from Rust code.
pub trait GuAndroidExt<R: Runtime> {
    fn gu_android(&self) -> &GuAndroid<R>;
}

impl<R: Runtime, T: Manager<R>> GuAndroidExt<R> for T {
    fn gu_android(&self) -> &GuAndroid<R> {
        self.state::<GuAndroid<R>>().inner()
    }
}

/// Initialises the plugin. On Android it registers the Kotlin plugin; on desktop it does
/// nothing (the app only depends on this crate for Android, this keeps the workspace buildable).
pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("gu-android")
        .setup(|app, api| {
            #[cfg(mobile)]
            {
                let handle =
                    api.register_android_plugin("app.gameunite.android", "GuAndroidPlugin")?;
                app.manage(GuAndroid(handle));
            }
            #[cfg(not(mobile))]
            {
                let _ = api;
                app.manage(GuAndroid::<R>::default());
            }
            Ok(())
        })
        .build()
}
