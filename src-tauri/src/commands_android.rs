//! Commands that only do something on Android; the interface hides them elsewhere.

use tauri::AppHandle;

/// Enables or disables the home-screen alias, then opens Android's home app setting.
#[tauri::command]
pub fn set_home_app(app: AppHandle, on: bool) -> Result<(), String> {
    #[cfg(target_os = "android")]
    {
        use gu_android::GuAndroidExt;
        app.gu_android().set_home_app(on)
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = (app, on);
        Err("the home app is Android only".into())
    }
}

/// Applies `interface.orientation`; nothing to do on desktop.
#[tauri::command]
pub fn set_orientation(app: AppHandle, mode: String) -> Result<(), String> {
    #[cfg(target_os = "android")]
    {
        use gu_android::GuAndroidExt;
        app.gu_android().set_orientation(&mode)
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = (app, mode);
        Ok(())
    }
}

/// Android came back to the front: an intent game started by GameUnite has ended (§7.2).
#[tauri::command]
pub fn android_resumed(app: AppHandle) -> Result<(), String> {
    #[cfg(target_os = "android")]
    {
        use tauri::Manager;
        app.state::<crate::state::AppState>().on_app_resumed();
        Ok(())
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = app;
        Err("app-resumed is Android only".into())
    }
}

/// Android's package manager behind `HostEnv`: `androidpackage` find rules.
#[cfg(target_os = "android")]
pub fn host_env(app: AppHandle) -> std::sync::Arc<dyn gu_launcher::HostEnv> {
    use gu_android::GuAndroidExt;
    use gu_launcher::HostEnv;
    use std::path::{Path, PathBuf};

    struct AndroidHostEnv {
        app: AppHandle,
    }

    impl HostEnv for AndroidHostEnv {
        fn registry_app_path(&self, _exe: &str) -> Option<PathBuf> {
            None
        }

        fn registry_value(&self, _entry: &str) -> Option<String> {
            None
        }

        fn which(&self, _exe: &str) -> Option<PathBuf> {
            None
        }

        fn home(&self) -> Option<PathBuf> {
            None
        }

        fn exists(&self, path: &Path) -> bool {
            path.is_file()
        }

        fn glob(&self, _pattern: &str) -> Vec<PathBuf> {
            Vec::new()
        }

        fn installed_packages(&self) -> Vec<String> {
            // No cache: an emulator installed through A2.2 must be seen without a restart.
            match self.app.gu_android().packages() {
                Ok(packages) => packages,
                Err(e) => {
                    tracing::warn!("installed packages: {e}");
                    Vec::new()
                }
            }
        }
    }

    std::sync::Arc::new(AndroidHostEnv { app })
}

/// The installed launchable apps with their exported icons (`<media>/android`).
#[cfg(target_os = "android")]
pub fn apps_source(app: AppHandle) -> crate::state::AppsSource {
    std::sync::Arc::new(move |media_dir| crate::android_apps::collect(&app, media_dir))
}

/// The plugin behind `IntentHost`: starts intents and reads usage stats.
#[cfg(target_os = "android")]
pub fn intent_host(app: AppHandle) -> std::sync::Arc<dyn gu_app::android::IntentHost> {
    use gu_android::GuAndroidExt;
    use gu_app::android::IntentHost;
    use gu_launcher::IntentSpec;

    struct AndroidIntentHost(AppHandle);

    impl IntentHost for AndroidIntentHost {
        fn launch(&self, spec: &IntentSpec) -> Result<(), String> {
            self.0.gu_android().launch_intent(spec)
        }

        fn usage_time(&self, package: &str, from: i64, to: i64) -> Option<f64> {
            match self.0.gu_android().usage_time(package, from, to) {
                Ok(usage) => usage,
                Err(e) => {
                    tracing::warn!("usage stats of {package}: {e}");
                    None
                }
            }
        }
    }

    std::sync::Arc::new(AndroidIntentHost(app))
}

/// The Storage Access Framework behind `gu_core::Storage` (spec §7.3).
#[cfg(target_os = "android")]
pub fn storage(app: AppHandle) -> std::sync::Arc<dyn gu_core::Storage> {
    use gu_android::GuAndroidExt;
    use gu_core::{SafBridge, SafEntry as CoreEntry, SafeStorage};
    use std::path::PathBuf;

    struct AndroidSaf(AppHandle);

    impl SafBridge for AndroidSaf {
        fn list(&self, tree: &str, document: &str) -> Vec<CoreEntry> {
            match self.0.gu_android().list_tree(tree, document) {
                Ok(entries) => entries
                    .into_iter()
                    .map(|e| CoreEntry {
                        name: e.name,
                        is_dir: e.is_dir,
                        size: e.size,
                        modified: e.modified,
                        document: e.document,
                    })
                    .collect(),
                Err(e) => {
                    tracing::warn!("SAF list of {document}: {e}");
                    Vec::new()
                }
            }
        }

        fn read_head(&self, document: &str, n: usize) -> Option<Vec<u8>> {
            match self.0.gu_android().read_head(document, n) {
                Ok(head) => head,
                Err(e) => {
                    tracing::warn!("SAF read of {document}: {e}");
                    None
                }
            }
        }

        fn file_path(&self, document: &str) -> Option<PathBuf> {
            match self.0.gu_android().file_path(document) {
                Ok(path) => path.map(PathBuf::from),
                Err(e) => {
                    tracing::warn!("SAF path of {document}: {e}");
                    None
                }
            }
        }
    }

    std::sync::Arc::new(SafeStorage::new(AndroidSaf(app)))
}

/// The system installer and the official store pages behind `AndroidInstallHost` (A2.2).
#[cfg(target_os = "android")]
pub fn android_install_host(
    app: AppHandle,
) -> std::sync::Arc<dyn gu_install::android::AndroidInstallHost> {
    use gu_android::GuAndroidExt;
    use gu_install::android::{AndroidInstallHost, AndroidInstallStart};
    use std::path::Path;

    struct AndroidInstaller(AppHandle);

    impl AndroidInstallHost for AndroidInstaller {
        fn install_apk(&self, path: &Path) -> Result<AndroidInstallStart, String> {
            match self.0.gu_android().install_apk(&path.to_string_lossy()) {
                Ok(()) => Ok(AndroidInstallStart::Started),
                // A3's installer opens the setting itself and reports this code.
                Err(e) if e.contains("needs_permission") => {
                    Ok(AndroidInstallStart::NeedsPermission)
                }
                Err(e) => Err(e),
            }
        }

        fn open_play_store(&self, package: &str) -> Result<(), String> {
            self.0.gu_android().open_store(package)
        }

        fn open_fdroid(&self, package: &str) -> Result<(), String> {
            self.0.gu_android().open_fdroid(package)
        }
    }

    std::sync::Arc::new(AndroidInstaller(app))
}

/// Queues an Android install: `playStore`, `fdroid`, or `apk` (downloaded and hash-checked).
#[tauri::command(async)]
pub fn android_install(app: AppHandle, id: String, channel: String) -> Result<(), String> {
    #[cfg(target_os = "android")]
    {
        use tauri::Manager;
        match channel.as_str() {
            "playStore" | "fdroid" | "apk" => {}
            _ => return Err(format!("unknown Android install channel {channel}")),
        }
        app.state::<crate::state::AppState>()
            .queue_install(crate::state::InstallJob::Android { id, channel });
        Ok(())
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = (app, id, channel);
        Err("installing emulators is Android only".into())
    }
}

/// Android's "install unknown apps" screen, for GameUnite itself.
#[tauri::command]
pub fn android_open_unknown_sources(app: AppHandle) -> Result<(), String> {
    #[cfg(target_os = "android")]
    {
        use gu_android::GuAndroidExt;
        app.gu_android().open_unknown_sources()
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = app;
        Err("unknown app sources are Android only".into())
    }
}

/// Back at the root of the interface: the app goes to the background instead of closing.
#[tauri::command]
pub fn android_move_to_back(app: AppHandle) -> Result<(), String> {
    #[cfg(target_os = "android")]
    {
        use gu_android::GuAndroidExt;
        app.gu_android().move_to_back()
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = app;
        Err("moving to the background is Android only".into())
    }
}

/// Android's usage-access screen, optional and used for exact play time (A1.2).
#[tauri::command]
pub fn android_open_usage_access(app: AppHandle) -> Result<(), String> {
    #[cfg(target_os = "android")]
    {
        use gu_android::GuAndroidExt;
        app.gu_android().open_usage_access()
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = app;
        Err("usage access is Android only".into())
    }
}
