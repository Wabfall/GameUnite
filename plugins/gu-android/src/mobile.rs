//! Android implementation: the Kotlin plugin does the work, this is the Rust handle to it.

use serde::{Deserialize, Serialize};
use tauri::{plugin::PluginHandle, Runtime};

use crate::{AndroidApp, AppIcons, PadInfo, SafEntry, SafFolder};
use gu_launcher::IntentSpec;

#[derive(Serialize)]
struct AppIconArgs<'a> {
    package: &'a str,
    icon: &'a str,
    banner: &'a str,
}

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

#[derive(Serialize)]
struct InstallArgs<'a> {
    path: &'a str,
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

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallState {
    pub can_install: bool,
    pub in_front: bool,
    pub result: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppAccessView {
    pub reads_files: bool,
    pub cores: Option<Vec<String>>,
    /// Folder of its libraries, named after its processor (`arm64`).
    pub library: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct DisplaySize {
    pub width: u32,
    pub height: u32,
    pub hz: u32,
}

/// The network behind one of this device's addresses.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct NetworkAround {
    pub routers: Vec<String>,
    pub tunnel: bool,
}

#[derive(Serialize)]
struct SourceArgs<'a> {
    source: &'a str,
}

#[derive(Serialize)]
struct AskArgs {
    ask: bool,
}

#[derive(Serialize)]
struct TreeArgs<'a> {
    tree: &'a str,
    document: &'a str,
}

#[derive(Serialize)]
struct HeadArgs<'a> {
    document: &'a str,
    n: usize,
}

#[derive(Serialize)]
struct DocumentArgs<'a> {
    document: &'a str,
}

#[derive(Deserialize)]
struct HeadBytes {
    data: Option<Vec<u8>>,
}

#[derive(Deserialize)]
struct OpenedDocument {
    fd: Option<i32>,
}

#[derive(Deserialize)]
struct LocalPath {
    path: Option<String>,
}

#[derive(Serialize)]
struct PackageArgs<'a> {
    package: &'a str,
}

#[derive(Deserialize)]
struct Allowed {
    allowed: bool,
}

#[derive(Serialize)]
struct PutArgs<'a> {
    package: &'a str,
    folder: &'a str,
    name: &'a str,
    path: &'a str,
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

    /// `true`: full screen; `false`: Android's navigation bar stays on screen.
    pub fn set_immersive(&self, on: bool) -> Result<(), String> {
        #[derive(Serialize)]
        struct Args {
            on: bool,
        }
        self.0
            .run_mobile_plugin("setImmersive", Args { on })
            .map_err(|e| e.to_string())
    }

    /// `auto`, `landscape` or `portrait` (the activity's requested orientation).
    pub fn set_orientation(&self, mode: &str) -> Result<(), String> {
        #[derive(Serialize)]
        struct Args<'a> {
            mode: &'a str,
        }
        self.0
            .run_mobile_plugin("setOrientation", Args { mode })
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

    /// Launchable apps (phone and TV launchers), one entry per package.
    pub fn apps(&self) -> Result<Vec<AndroidApp>, String> {
        self.0
            .run_mobile_plugin("apps", ())
            .map_err(|e| e.to_string())
    }

    /// Writes the app's icon and, when it has one, its banner as PNG files.
    pub fn app_icon(&self, package: &str, icon: &str, banner: &str) -> Result<AppIcons, String> {
        self.0
            .run_mobile_plugin(
                "appIcon",
                AppIconArgs {
                    package,
                    icon,
                    banner,
                },
            )
            .map_err(|e| e.to_string())
    }

    /// Opens Android's folder picker; the tree URI is kept by the user's permission.
    pub fn pick_folder(&self) -> Result<SafFolder, String> {
        self.0
            .run_mobile_plugin("pickFolder", ())
            .map_err(|e| e.to_string())
    }

    /// Direct children of `document` in a picked tree.
    pub fn list_tree(&self, tree: &str, document: &str) -> Result<Vec<SafEntry>, String> {
        self.0
            .run_mobile_plugin("listTree", TreeArgs { tree, document })
            .map_err(|e| e.to_string())
    }

    /// The first `n` bytes of a document, for content recognition.
    pub fn read_head(&self, document: &str, n: usize) -> Result<Option<Vec<u8>>, String> {
        let head: HeadBytes = self
            .0
            .run_mobile_plugin("readHead", HeadArgs { document, n })
            .map_err(|e| e.to_string())?;
        Ok(head.data)
    }

    /// The document opened for reading, or `None` when its provider gives no real file.
    #[cfg(target_os = "android")]
    pub fn open_document(&self, document: &str) -> Result<Option<std::fs::File>, String> {
        use std::io::Seek;
        use std::os::fd::FromRawFd;
        let opened: OpenedDocument = self
            .0
            .run_mobile_plugin("openDocument", DocumentArgs { document })
            .map_err(|e| e.to_string())?;
        // SAFETY: Kotlin detached the descriptor: this `File` is its only owner.
        let file = opened
            .fd
            .filter(|fd| *fd >= 0)
            .map(|fd| unsafe { std::fs::File::from_raw_fd(fd) });
        // A cloud provider streams through a pipe, which cannot be read anywhere.
        Ok(file.filter(|mut f| f.stream_position().is_ok()))
    }

    /// The local path behind a document, or `None` for a non-local provider.
    pub fn file_path(&self, document: &str) -> Result<Option<String>, String> {
        let found: LocalPath = self
            .0
            .run_mobile_plugin("filePath", DocumentArgs { document })
            .map_err(|e| e.to_string())?;
        Ok(found.path)
    }

    /// Hands an APK to the system installer (GameUnite's own update, or an emulator).
    pub fn install_apk(&self, path: &str) -> Result<(), String> {
        self.0
            .run_mobile_plugin("installApk", InstallArgs { path })
            .map_err(|e| e.to_string())
    }

    /// GameUnite may install apps, and is the app on screen; how the last install of `package`
    /// ended (`installed`, `declined`, `failed: …`), if it did.
    pub fn install_state(&self, package: &str) -> Result<InstallState, String> {
        self.0
            .run_mobile_plugin("installState", PackageArgs { package })
            .map_err(|e| e.to_string())
    }

    /// Whether the local network is open to GameUnite; `ask` shows Android's question.
    pub fn local_network(&self, ask: bool) -> Result<bool, String> {
        self.0
            .run_mobile_plugin("localNetwork", AskArgs { ask })
            .map_err(|e| e.to_string())
    }

    /// The name its owner gave the device ("S24 Ultra"), else its model.
    pub fn device_name(&self) -> Result<String, String> {
        self.0
            .run_mobile_plugin("deviceName", ())
            .map_err(|e| e.to_string())
    }

    /// The router of the network this device has the address `source` on, and whether it is a VPN.
    pub fn network(&self, source: &str) -> Result<NetworkAround, String> {
        self.0
            .run_mobile_plugin("network", SourceArgs { source })
            .map_err(|e| e.to_string())
    }

    /// The device's screen: width, height (landscape) and refresh rate.
    pub fn display(&self) -> Result<DisplaySize, String> {
        self.0
            .run_mobile_plugin("display", ())
            .map_err(|e| e.to_string())
    }

    pub fn open_app_settings(&self) -> Result<(), String> {
        self.0
            .run_mobile_plugin("openAppSettings", ())
            .map_err(|e| e.to_string())
    }

    /// What `package` can open, and its RetroArch cores when Android lists them.
    pub fn app_access(&self, package: &str) -> Result<AppAccessView, String> {
        self.0
            .run_mobile_plugin("appAccess", PackageArgs { package })
            .map_err(|e| e.to_string())
    }

    /// Whether the player allowed the private folder of `package`.
    pub fn app_folder_allowed(&self, package: &str) -> Result<bool, String> {
        self.0
            .run_mobile_plugin::<Allowed>("appFolderAllowed", PackageArgs { package })
            .map(|r| r.allowed)
            .map_err(|e| e.to_string())
    }

    /// Android's question for the private folder of `package`: once, then it is kept.
    pub fn allow_app_folder(&self, package: &str) -> Result<(), String> {
        self.0
            .run_mobile_plugin("allowAppFolder", PackageArgs { package })
            .map_err(|e| e.to_string())
    }

    /// Copies the file `path` as `folder/name` in the private folder of `package`.
    pub fn put_app_file(
        &self,
        package: &str,
        folder: &str,
        name: &str,
        path: &str,
    ) -> Result<(), String> {
        self.0
            .run_mobile_plugin(
                "putAppFile",
                PutArgs {
                    package,
                    folder,
                    name,
                    path,
                },
            )
            .map_err(|e| e.to_string())
    }

    /// Opens the Play Store page of `package`, falling back to its https page.
    pub fn open_store(&self, package: &str) -> Result<(), String> {
        self.0
            .run_mobile_plugin("openStore", PackageArgs { package })
            .map_err(|e| e.to_string())
    }

    /// Opens the F-Droid page of `package`, falling back to its web page.
    pub fn open_fdroid(&self, package: &str) -> Result<(), String> {
        self.0
            .run_mobile_plugin("openFdroid", PackageArgs { package })
            .map_err(|e| e.to_string())
    }

    /// Android's "install unknown apps" screen for GameUnite.
    pub fn open_unknown_sources(&self) -> Result<(), String> {
        self.0
            .run_mobile_plugin("openUnknownSources", ())
            .map_err(|e| e.to_string())
    }

    /// Sends the app to the background.
    pub fn move_to_back(&self) -> Result<(), String> {
        self.0
            .run_mobile_plugin("moveToBack", ())
            .map_err(|e| e.to_string())
    }

    /// Android's usage-access screen, for exact play time (A1.2).
    pub fn open_usage_access(&self) -> Result<(), String> {
        self.0
            .run_mobile_plugin("openUsageAccess", ())
            .map_err(|e| e.to_string())
    }
}
