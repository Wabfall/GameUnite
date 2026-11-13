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
    use std::sync::OnceLock;

    struct AndroidHostEnv {
        app: AppHandle,
        packages: OnceLock<Vec<String>>,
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
            self.packages
                .get_or_init(|| match self.app.gu_android().packages() {
                    Ok(packages) => packages,
                    Err(e) => {
                        tracing::warn!("installed packages: {e}");
                        Vec::new()
                    }
                })
                .clone()
        }
    }

    std::sync::Arc::new(AndroidHostEnv {
        app,
        packages: OnceLock::new(),
    })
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
