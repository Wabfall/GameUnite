//! Commands that only do something on Android; the interface hides them elsewhere.

#[cfg(target_os = "android")]
use gu_core::locked;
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

/// Full screen with a pad or in a game; with the fingers, Android keeps its navigation bar.
#[tauri::command]
pub fn set_immersive(app: AppHandle, on: bool) -> Result<(), String> {
    #[cfg(target_os = "android")]
    {
        use gu_android::GuAndroidExt;
        app.gu_android().set_immersive(on)
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = (app, on);
        Ok(())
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
        let state = app.state::<crate::state::AppState>();
        // The player may have installed or removed an app meanwhile.
        forget_apps();
        state.on_app_resumed();
        // Android cut the network while the app was away: postponed images are tried now.
        state.wake_scraper();
        state.resume_waiting_installs();
        crate::commands::library::rescan(app.clone());
        complete_cores(app.clone());
        Ok(())
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = app;
        Err("app-resumed is Android only".into())
    }
}

/// Both are asked for each command of each console, and Android is slow to list hundreds of apps:
/// its answers are kept a moment.
#[cfg(target_os = "android")]
static PACKAGES: gu_app::android::Kept<Vec<String>> = gu_app::android::Kept::new();
#[cfg(target_os = "android")]
static ACCESS: gu_app::android::Kept<gu_launcher::AppAccess> = gu_app::android::Kept::new();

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
            let packages = PACKAGES.get("", || {
                let packages = self.app.gu_android().packages();
                packages
                    .map_err(|e| tracing::warn!("installed packages: {e}"))
                    .ok()
            });
            packages.unwrap_or_default()
        }

        fn app_access(&self, package: &str) -> Option<gu_launcher::AppAccess> {
            ACCESS.get(package, || {
                let access = self.app.gu_android().app_access(package);
                access
                    .map(|v| gu_launcher::AppAccess {
                        reads_files: v.reads_files,
                        cores: v.cores,
                    })
                    .map_err(|e| tracing::warn!("access of {package}: {e}"))
                    .ok()
            })
        }
    }

    std::sync::Arc::new(AndroidHostEnv { app })
}

/// The installed launchable apps with their exported icons (`<media>/android`).
#[cfg(target_os = "android")]
pub fn apps_source(app: AppHandle) -> crate::state::AppsSource {
    std::sync::Arc::new(move |media_dir| crate::android_apps::collect(&app, media_dir))
}

/// How Android sees the network towards a paired host.
#[cfg(target_os = "android")]
pub fn network_look(app: AppHandle) -> gu_app::network::Look {
    use gu_android::GuAndroidExt;
    std::sync::Arc::new(
        move |_host, source| match app.gu_android().network(&source.to_string()) {
            Ok(n) => gu_app::network::Surroundings {
                routers: n.routers,
                tunnel: n.tunnel,
            },
            Err(e) => {
                tracing::warn!("reading the network: {e}");
                gu_app::network::Surroundings::default()
            }
        },
    )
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

    /// A path looked for in each added folder is missing from the others: not worth a warning.
    fn log_saf(what: &str, document: &str, error: &str) {
        if error.contains("Failed to determine if") || error.contains("FileNotFound") {
            tracing::debug!("SAF {what} of {document}: {error}");
        } else {
            tracing::warn!("SAF {what} of {document}: {error}");
        }
    }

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
                    log_saf("list", document, &e.to_string());
                    Vec::new()
                }
            }
        }

        fn read_head(&self, document: &str, n: usize) -> Option<Vec<u8>> {
            match self.0.gu_android().read_head(document, n) {
                Ok(head) => head,
                Err(e) => {
                    log_saf("read", document, &e.to_string());
                    None
                }
            }
        }

        fn open(&self, document: &str) -> Option<std::fs::File> {
            match self.0.gu_android().open_document(document) {
                Ok(file) => file,
                Err(e) => {
                    tracing::warn!("SAF open of {document}: {e}");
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
    use gu_install::android::{AndroidInstallHost, AndroidInstallStart, InstallEnd};
    use std::path::Path;

    struct AndroidInstaller(AppHandle);

    impl AndroidInstallHost for AndroidInstaller {
        fn can_install(&self) -> bool {
            self.0
                .gu_android()
                .install_state("")
                .is_ok_and(|s| s.can_install)
        }

        fn in_front(&self) -> bool {
            self.0
                .gu_android()
                .install_state("")
                .map_or(true, |s| s.in_front)
        }

        fn install_result(&self, package: &str) -> Option<InstallEnd> {
            let end = self.0.gu_android().install_state(package).ok()?.result?;
            Some(match end.as_str() {
                "installed" => {
                    forget_apps();
                    InstallEnd::Installed
                }
                "declined" => InstallEnd::Declined,
                other => InstallEnd::Failed(other.trim_start_matches("failed: ").to_string()),
            })
        }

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

/// Opens RetroArch itself, to download a core (its first start also asks its permissions).
#[tauri::command(async)]
pub fn android_open_retroarch(app: AppHandle) -> Result<(), String> {
    #[cfg(target_os = "android")]
    {
        use gu_android::GuAndroidExt;
        let package = retroarch_package(&app)?;
        app.gu_android().launch_intent(&gu_launcher::IntentSpec {
            package,
            activity: None,
            action: None,
            category: None,
            mime: None,
            data: None,
            extras: Default::default(),
            flags: Vec::new(),
            grant_read: false,
        })
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = app;
        Err("this RetroArch is Android only".into())
    }
}

/// The player says RetroArch has this core: games start in it from now on.
#[tauri::command(async)]
pub fn retroarch_core_ready(app: AppHandle, core: String) -> Result<(), String> {
    use tauri::Manager;
    app.state::<crate::state::AppState>()
        .set_retroarch_core(&core, true)
        .map_err(|e| format!("{e:#}"))
}

#[cfg(target_os = "android")]
fn retroarch_package(app: &AppHandle) -> Result<String, String> {
    use gu_android::GuAndroidExt;
    app.gu_android()
        .packages()?
        .into_iter()
        .find(|p| p == "com.retroarch" || p.starts_with("com.retroarch."))
        .ok_or_else(|| "RetroArch is not installed".into())
}

/// Whether GameUnite may add cores to RetroArch. `ask` shows Android's question for its folder,
/// once: the answer is kept.
#[tauri::command(async)]
pub fn retroarch_allowed(app: AppHandle, ask: bool) -> Result<bool, String> {
    #[cfg(target_os = "android")]
    {
        use gu_android::GuAndroidExt;
        let package = retroarch_package(&app)?;
        if app.gu_android().app_folder_allowed(&package)? {
            return Ok(true);
        }
        if !ask {
            return Ok(false);
        }
        let answer = app.gu_android().allow_app_folder(&package);
        forget_apps();
        Ok(answer
            .map_err(|e| tracing::info!("RetroArch's folder: {e}"))
            .is_ok())
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = (app, ask);
        Err("this RetroArch is Android only".into())
    }
}

/// Installs the core a game waits for, or every core the consoles with games lack. `true` once
/// RetroArch has what was asked.
#[tauri::command(async)]
pub fn retroarch_install_cores(app: AppHandle, core: Option<String>) -> Result<bool, String> {
    #[cfg(target_os = "android")]
    {
        let package = retroarch_package(&app)?;
        let (tx, done) = std::sync::mpsc::channel();
        // A thread of its own: the HTTP client may not be created on Tauri's runtime.
        std::thread::spawn(move || {
            // A game waits for its core: it starts now, and Android cuts the network meanwhile.
            // The other cores come when GameUnite is back in front (`complete_cores`).
            let cores =
                core.map_or_else(|| crate::commands::setup::missing_cores(&app), |c| vec![c]);
            let _ = tx.send(install_cores(&app, &package, &cores));
        });
        done.recv()
            .map_err(|_| "the cores' installation stopped".into())
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = (app, core);
        Err("this RetroArch is Android only".into())
    }
}

#[cfg(target_os = "android")]
fn forget_apps() {
    PACKAGES.forget();
    ACCESS.forget();
}

/// Every console with games gets its core, without a word, once the player opened RetroArch's
/// folder: on the way back from a game, and when an import brings a new console.
#[cfg(target_os = "android")]
pub(crate) fn complete_cores(app: AppHandle) {
    use tauri::Emitter;
    std::thread::spawn(move || {
        let Ok(package) = retroarch_package(&app) else {
            return;
        };
        if !retroarch_allowed(app.clone(), false).unwrap_or(false) {
            return;
        }
        let missing = crate::commands::setup::missing_cores(&app);
        if missing.is_empty() {
            return;
        }
        install_cores(&app, &package, &missing);
        if crate::commands::setup::missing_cores(&app).len() < missing.len() {
            // The consoles that were not ready are shown again.
            let _ = app.emit(
                "library_changed",
                crate::events::LibraryChanged::refreshed(),
            );
        }
    });
}

/// One at a time: a core another call just installed is not downloaded again. `true` only once
/// RetroArch's folder has them all.
#[cfg(target_os = "android")]
fn install_cores(app: &AppHandle, package: &str, cores: &[String]) -> bool {
    use gu_android::GuAndroidExt;
    use gu_app::retroarch_android::{has_core, install_core};
    use tauri::Manager;
    static BUSY: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _one = locked(&BUSY);
    let state = app.state::<crate::state::AppState>();
    let tmp = state.paths.cache_dir.join("cores");
    let mut all = true;
    for core in cores {
        let installed = (|| -> Result<(), String> {
            let view = app.gu_android().app_access(package)?;
            let has = |cores| {
                let access = gu_launcher::AppAccess {
                    reads_files: false,
                    cores,
                };
                has_core(Some(&access), core) == Some(true)
            };
            if has(view.cores) {
                return Ok(());
            }
            let library = view.library.unwrap_or_default();
            let http = state.http().map_err(|e| format!("{e:#}"))?;
            install_core(http.as_ref(), &library, core, &tmp, &|name, file| {
                let file = file.to_string_lossy();
                app.gu_android().put_app_file(package, "cores", name, &file)
            })?;
            if has(app.gu_android().app_access(package)?.cores) {
                Ok(())
            } else {
                Err("RetroArch does not list it".into())
            }
        })();
        if let Err(e) = installed {
            tracing::warn!("RetroArch core {core}: {e}");
            all = false;
        }
        forget_apps();
    }
    all
}

/// Android 17+: whether GameUnite may talk to the player's PC. Asked (`ask`) only on the
/// screens that look for it, where the question makes sense.
#[tauri::command(async)]
pub fn local_network(app: AppHandle, ask: bool) -> bool {
    #[cfg(target_os = "android")]
    {
        use gu_android::GuAndroidExt;
        app.gu_android().local_network(ask).unwrap_or_else(|e| {
            tracing::warn!("local network permission: {e}");
            true
        })
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = (app, ask);
        true
    }
}

/// GameUnite's page in Android's settings.
#[tauri::command]
pub fn android_open_app_settings(app: AppHandle) -> Result<(), String> {
    #[cfg(target_os = "android")]
    {
        use gu_android::GuAndroidExt;
        app.gu_android().open_app_settings()
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = app;
        Err("these settings are Android only".into())
    }
}

/// "Later" on the permission question: the emulators waiting for it are not installed.
#[tauri::command]
pub fn android_drop_waiting_installs(app: AppHandle) {
    use tauri::Manager;
    app.state::<crate::state::AppState>()
        .drop_waiting_installs();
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
