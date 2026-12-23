//! Desktop stub: the plugin only exists on Android, but the crate must build in the workspace.

use std::marker::PhantomData;

use tauri::Runtime;

use crate::{AndroidApp, AppIcons, PadInfo, SafEntry, SafFolder};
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

    /// Android only: no navigation bar on desktop.
    pub fn set_immersive(&self, _on: bool) -> Result<(), String> {
        Ok(())
    }

    /// Android only: nothing to turn on desktop.
    pub fn set_orientation(&self, _mode: &str) -> Result<(), String> {
        Ok(())
    }

    /// Android only: no usage stats on desktop.
    pub fn usage_time(&self, _package: &str, _from: i64, _to: i64) -> Result<Option<f64>, String> {
        Ok(None)
    }

    /// Android only: no package manager on desktop.
    pub fn packages(&self) -> Result<Vec<String>, String> {
        Ok(Vec::new())
    }

    /// Android only: no launcher apps on desktop.
    pub fn apps(&self) -> Result<Vec<AndroidApp>, String> {
        Err("installed apps are Android only".into())
    }

    /// Android only: no app icons on desktop.
    pub fn app_icon(&self, _package: &str, _icon: &str, _banner: &str) -> Result<AppIcons, String> {
        Err("app icons are Android only".into())
    }

    /// Android only: no Storage Access Framework on desktop.
    pub fn pick_folder(&self) -> Result<SafFolder, String> {
        Err("the folder picker is Android only".into())
    }

    pub fn list_tree(&self, _tree: &str, _document: &str) -> Result<Vec<SafEntry>, String> {
        Ok(Vec::new())
    }

    pub fn read_head(&self, _document: &str, _n: usize) -> Result<Option<Vec<u8>>, String> {
        Ok(None)
    }

    pub fn file_path(&self, _document: &str) -> Result<Option<String>, String> {
        Ok(None)
    }

    /// The system installer only exists on Android.
    pub fn install_apk(&self, _path: &str) -> Result<(), String> {
        Err("the system installer is Android only".into())
    }

    /// Android only: no Play Store on desktop.
    pub fn open_store(&self, _package: &str) -> Result<(), String> {
        Err("the Play Store is Android only".into())
    }

    /// Android only: no F-Droid on desktop.
    pub fn open_fdroid(&self, _package: &str) -> Result<(), String> {
        Err("F-Droid is Android only".into())
    }

    /// Android only: no "install unknown apps" screen here.
    pub fn open_unknown_sources(&self) -> Result<(), String> {
        Err("unknown app sources are Android only".into())
    }

    /// Android only: the window is closed on desktop.
    pub fn move_to_back(&self) -> Result<(), String> {
        Err("moving to the background is Android only".into())
    }

    /// Android only: no usage access on desktop.
    pub fn open_usage_access(&self) -> Result<(), String> {
        Err("usage access is Android only".into())
    }
}
