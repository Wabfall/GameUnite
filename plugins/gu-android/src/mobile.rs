//! Android implementation: the Kotlin plugin does the work, this is the Rust handle to it.

use serde::{Deserialize, Serialize};
use tauri::{plugin::PluginHandle, Runtime};

use crate::PadInfo;
use gu_launcher::IntentSpec;

#[derive(Serialize)]
struct SetHomeAppArgs {
    on: bool,
}

#[derive(Serialize)]
struct SecretArgs<'a> {
    entry: &'a str,
}

#[derive(Serialize)]
struct SecretSetArgs<'a> {
    entry: &'a str,
    value: &'a str,
}

#[derive(serde::Deserialize)]
struct SecretValue {
    value: Option<String>,
}

#[derive(Serialize)]
struct UsageArgs<'a> {
    package: &'a str,
    from: i64,
    to: i64,
}

#[derive(Deserialize)]
struct UsageMs {
    ms: Option<i64>,
}

/// Handle to the Kotlin `GuAndroidPlugin`.
pub struct GuAndroid<R: Runtime>(pub(crate) PluginHandle<R>);

impl<R: Runtime> GuAndroid<R> {
    /// The connected gamepads, D-pads and joysticks: name, vendor and product ids only.
    pub fn pad_info(&self) -> Result<Vec<PadInfo>, String> {
        self.0
            .run_mobile_plugin("padInfo", ())
            .map_err(|e| e.to_string())
    }

    /// The app's private files folder, where the configuration and the database live.
    pub fn files_dir(&self) -> Result<String, String> {
        self.0
            .run_mobile_plugin("filesDir", ())
            .map_err(|e| e.to_string())
    }

    /// Enables or disables the home-screen alias; Android then asks which home app to use.
    pub fn set_home_app(&self, on: bool) -> Result<(), String> {
        self.0
            .run_mobile_plugin("setHomeApp", SetHomeAppArgs { on })
            .map_err(|e| e.to_string())
    }

    pub fn secret_get(&self, entry: &str) -> Result<Option<String>, String> {
        self.0
            .run_mobile_plugin::<SecretValue>("secretGet", SecretArgs { entry })
            .map(|r| r.value)
            .map_err(|e| e.to_string())
    }

    pub fn secret_set(&self, entry: &str, value: &str) -> Result<(), String> {
        self.0
            .run_mobile_plugin("secretSet", SecretSetArgs { entry, value })
            .map_err(|e| e.to_string())
    }

    pub fn secret_delete(&self, entry: &str) -> Result<(), String> {
        self.0
            .run_mobile_plugin("secretDelete", SecretArgs { entry })
            .map_err(|e| e.to_string())
    }

    /// Starts an emulator with a component, action, data URI, extras and flags.
    pub fn launch_intent(&self, spec: &IntentSpec) -> Result<(), String> {
        self.0
            .run_mobile_plugin("launchIntent", spec)
            .map_err(|e| e.to_string())
    }

    /// Foreground seconds of `package` between two epoch seconds; `None` without usage access
    /// or when the system has no event for it.
    pub fn usage_time(&self, package: &str, from: i64, to: i64) -> Result<Option<f64>, String> {
        let usage: UsageMs = self
            .0
            .run_mobile_plugin("usageTime", UsageArgs { package, from, to })
            .map_err(|e| e.to_string())?;
        Ok(usage.ms.map(|ms| ms as f64 / 1000.0))
    }

    /// Package names installed on the device (limited to the manifest's `<queries>`).
    pub fn packages(&self) -> Result<Vec<String>, String> {
        self.0
            .run_mobile_plugin("packages", ())
            .map_err(|e| e.to_string())
    }
}
