//! Emulators installed by GameUnite, as seen by the rest of the application (spec emulation
//! §5.6): find rules in front of ES-DE's, install offers for launch errors.

use crate::pipeline::Sources;
use gu_core::arch::Arch;
use gu_core::AppPaths;
use gu_esde::find_rules::{FindRules, Rule, RuleKind};
use gu_install::installs::{Installs, LinuxInstall};
use gu_install::Catalog;
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use ts_rs::TS;

/// An installed emulator with a newer download.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct EmulatorUpdate {
    pub id: String,
    pub name: String,
    pub installed: String,
    pub latest: String,
}

/// One line of Réglages › Émulateurs.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct EmulatorRow {
    pub id: String,
    pub name: String,
    pub policy: String,
    pub policy_note: String,
    pub license: String,
    pub license_url: String,
    pub homepage: String,
    pub donate_url: Option<String>,
    /// Installed by GameUnite: its version.
    pub installed: Option<String>,
    /// Newer version in the catalogue.
    pub update: Option<String>,
    /// Found elsewhere (ES-DE rules): its executable.
    pub found: Option<String>,
    /// The one found is built for another processor and runs translated (`Intel` on Apple
    /// Silicon), while a build for this one can be installed.
    pub translated: Option<String>,
    /// Its cores have another architecture than itself: no game can start.
    pub broken: bool,
    /// Every install found on the machine; the recommended one first.
    pub candidates: Vec<CandidateRow>,
    /// The user's choice when several installs were found.
    pub user_choice: Option<String>,
    /// ES-DE systems with games that use it.
    pub systems: Vec<String>,
    /// Android's official install channels; `None` when the catalogue has no Android build.
    pub android: Option<AndroidRow>,
    /// Whether Android lets GameUnite write this emulator's settings; `None` when the
    /// catalogue has no Android build.
    pub android_config: Option<AndroidConfigRow>,
    pub pads: bool,
    pub quality: bool,
    pub cheevos: bool,
}

/// The Android channels of an emulator (spec §7.5): the Play Store, F-Droid or an official
/// APK whose SHA-256 is in the catalogue.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AndroidRow {
    pub package: String,
    pub play_store: bool,
    /// The package id F-Droid publishes, when it differs from the Android package.
    pub fdroid: Option<String>,
    /// Version of the official APK, when the catalogue has one.
    pub apk: Option<String>,
}

/// Android configuration of an emulator (spec §7.5): GameUnite writes it in shared storage,
/// or the user sets controller, resolution and achievements up by hand.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AndroidConfigRow {
    /// `automatic` when GameUnite writes the settings, `manual` otherwise.
    pub status: String,
    /// The file in the shared folder that GameUnite writes (`automatic` only).
    pub path: Option<String>,
}

fn android_config_row(def: &gu_emu::EmulatorDef) -> AndroidConfigRow {
    match def.android_config {
        gu_emu::AndroidConfig::Writable { path } => AndroidConfigRow {
            status: "automatic".into(),
            path: Some(path.into()),
        },
        gu_emu::AndroidConfig::Manual => AndroidConfigRow {
            status: "manual".into(),
            path: None,
        },
    }
}

/// One install of an emulator found on the machine.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CandidateRow {
    pub exe: String,
    pub version: Option<String>,
    /// `gameUnite`, `uninstall`, `scoop`, `shortcut`, `path`, `steam`, `folder`, `frontend`,
    /// `esdeRules`.
    pub source: String,
    pub portable: bool,
    /// The one the rules use now.
    pub chosen: bool,
    /// The one GameUnite recommends.
    pub recommended: bool,
}

/// What the launch error screen can offer.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct InstallOffer {
    pub id: String,
    pub name: String,
    pub guided: bool,
    /// A RetroArch core to install (`snes9x_libretro.dll`), RetroArch being installed.
    pub core: Option<String>,
}

pub fn installs_path(paths: &AppPaths) -> std::path::PathBuf {
    paths.emulators_dir().join("installs.json")
}

/// `src`, the emulators GameUnite installed in front of the others.
pub fn with_installed(mut src: Sources, paths: &AppPaths) -> Sources {
    add_installed(&mut src.rules, &installed(paths), &paths.emulators_dir());
    src
}

/// Same, with those found on the computer or chosen by the player.
pub fn with_all(src: Sources, paths: &AppPaths, settings: &crate::settings::Settings) -> Sources {
    let mut src = with_installed(src, paths);
    crate::discover::add_found(&mut src.rules, &crate::discover::chosen(paths, settings));
    src
}

/// Puts GameUnite's installs in front of the rules of every ES-DE name of the emulator, and
/// RetroArch's `cores` folder in front of its core rule.
pub fn add_installed(rules: &mut FindRules, installs: &Installs, root: &Path) {
    for (id, inst) in &installs.emulators {
        let Some(def) = gu_emu::by_id(id) else {
            continue;
        };
        let exe = root.join(id).join(&inst.exe);
        let entries = match &inst.linux {
            Some(LinuxInstall::Flatpak { id }) => vec![
                format!("~/.local/share/flatpak/exports/bin/{id}"),
                format!("/var/lib/flatpak/exports/bin/{id}"),
            ],
            Some(LinuxInstall::AppImage { path }) => {
                vec![path.to_string_lossy().into_owned()]
            }
            None => vec![exe.to_string_lossy().into_owned()],
        };
        for name in def.esde_rules {
            rules.emulators.entry(name.to_string()).or_default().insert(
                0,
                Rule {
                    kind: RuleKind::StaticPath,
                    entries: entries.clone(),
                },
            );
        }
        if *id == "retroarch" {
            let cores = match &inst.linux {
                Some(LinuxInstall::Flatpak { id }) => {
                    vec![format!("~/.var/app/{id}/config/retroarch/cores")]
                }
                _ => vec![gu_install::cores::cores_dir(&root.join(id))
                    .to_string_lossy()
                    .into_owned()],
            };
            rules.cores.entry("RETROARCH".into()).or_default().insert(
                0,
                Rule {
                    kind: RuleKind::CorePath,
                    entries: cores,
                },
            );
        }
    }
}

/// Installs a catalogue tool (Legendary, gogdl) without turning it into an emulator.
pub fn install_tool(paths: &AppPaths, http: &dyn gu_http::Http, id: &str) -> anyhow::Result<()> {
    let cat = catalog();
    let e = cat
        .entry(id)
        .ok_or_else(|| anyhow::anyhow!("{id} is not in the catalogue"))?;
    let mut ins = installed(paths);
    gu_install::installs::install(
        http,
        e,
        &paths.emulators_dir(),
        &mut ins,
        gu_core::time::now(),
    )?;
    ins.save(&installs_path(paths))?;
    Ok(())
}

pub fn installed(paths: &AppPaths) -> Installs {
    Installs::load(&installs_path(paths))
}

pub fn catalog() -> Catalog {
    // Test hook: the end-to-end tests point the application at a local catalogue.
    #[cfg(debug_assertions)]
    if let Some(text) =
        std::env::var_os("GU_TEST_CATALOG").and_then(|path| std::fs::read_to_string(path).ok())
    {
        if let Ok(cat) = serde_json::from_str(&text) {
            return cat;
        }
        tracing::warn!("GU_TEST_CATALOG: could not read the catalogue");
    }
    let mut cat = gu_install::remote::current_or_embedded();
    let paths = AppPaths::detect();
    let live = gu_install::live::Live::load(&paths.cache_dir);
    gu_install::live::overlay(
        &mut cat,
        &live,
        gu_install::catalog::Target::current(),
        env!("CARGO_PKG_VERSION"),
    );
    cat
}

/// Asks the emulators' authors for newer releases of the installed emulators, unless a
/// check of this build is less than a day old (`force`: always). Returns the emulators
/// that have an update.
pub fn check_updates(
    paths: &AppPaths,
    http: &dyn gu_http::Http,
    force: bool,
) -> anyhow::Result<Vec<EmulatorUpdate>> {
    use gu_install::live::{self, Live};
    let now = gu_core::time::now();
    let version = env!("CARGO_PKG_VERSION");
    let mut current = Live::load(&paths.cache_dir);
    if force || !current.is_fresh(now, version) {
        current = live::check(
            &live::sources(),
            &installed(paths),
            http,
            gu_install::catalog::Target::current(),
            now,
            version,
        );
        for e in &current.errors {
            tracing::warn!("emulator update check: {e}");
        }
        current.save(&paths.cache_dir)?;
    }
    Ok(updates(paths))
}

/// The installed emulators whose catalogue download is newer.
pub fn updates(paths: &AppPaths) -> Vec<EmulatorUpdate> {
    let cat = catalog();
    let ins = installed(paths);
    cat.emulators()
        .filter_map(|e| {
            let latest = e.download_for(gu_install::catalog::Target::current())?;
            let i = ins.emulators.get(&e.id)?;
            (i.version != latest.version && i.version != "guided" && i.linux.is_none()).then(|| {
                EmulatorUpdate {
                    id: e.id.clone(),
                    name: e.name.clone(),
                    installed: i.version.clone(),
                    latest: latest.version.clone(),
                }
            })
        })
        .collect()
}

/// The install offer for a missing emulator (ES-DE rule name), or for a missing core of the
/// RetroArch already here (the player's own or GameUnite's).
pub fn offer_for(cat: &Catalog, rule: &str, core: Option<&str>) -> Option<InstallOffer> {
    let e = cat.for_rule(rule)?;
    let guided = match e.policy {
        gu_install::Policy::Direct => false,
        gu_install::Policy::Guided => true,
        gu_install::Policy::ConfigureOnly => return None,
    };
    Some(InstallOffer {
        id: e.id.clone(),
        name: e.name.clone(),
        guided,
        core: core.filter(|_| e.id == "retroarch").map(String::from),
    })
}

/// `offer_for` with the embedded and downloaded catalogue.
pub fn offer(rule: &str, core: Option<&str>) -> Option<InstallOffer> {
    offer_for(&catalog(), rule, core)
}

/// Whether GameUnite can install a build of this emulator made for this processor.
fn has_native_build(e: &gu_install::catalog::Entry) -> bool {
    matches!(e.policy, gu_install::Policy::Direct)
        && if cfg!(target_os = "linux") {
            e.linux_x64.as_ref().is_some_and(|l| l.runs_here())
        } else {
            e.download_for(gu_install::catalog::Target::current())
                .is_some()
        }
}

/// What to install when a core and RetroArch have different architectures: the RetroArch made
/// for this processor when the one here is not and GameUnite has it, else the core made for
/// that RetroArch.
pub fn arch_offer(
    cat: &Catalog,
    ins: &Installs,
    runs: Arch,
    host: Arch,
    core: &str,
) -> Option<InstallOffer> {
    let retroarch = cat.for_rule("RETROARCH")?;
    let replace =
        runs != host && !ins.emulators.contains_key(&retroarch.id) && has_native_build(retroarch);
    offer_for(cat, "RETROARCH", (!replace).then_some(core))
}

/// Every known emulator the find rules see on this machine: `gu-emu` id → executable.
pub fn present(
    src: &crate::pipeline::Sources,
    env: &dyn gu_launcher::HostEnv,
) -> BTreeMap<String, PathBuf> {
    gu_emu::KNOWN
        .iter()
        .filter_map(|def| {
            let found = def.esde_rules.iter().find_map(|rule| {
                gu_launcher::find_emulator(&src.rules, rule, src.espath(), env).ok()
            })?;
            Some((def.id.to_string(), found.path))
        })
        .collect()
}

/// The folder where a new core goes and the architecture it needs, for the RetroArch the
/// rules find.
fn core_target(
    src: &crate::pipeline::Sources,
    env: &dyn gu_launcher::HostEnv,
) -> anyhow::Result<(PathBuf, Arch)> {
    let exe = gu_launcher::find_emulator(&src.rules, "RETROARCH", src.espath(), env)?.path;
    let dirs = gu_launcher::find::core_dirs(&src.rules, "RETROARCH", &exe, src.espath(), env)?;
    let arch = gu_launcher::find::program_arch(&exe).unwrap_or_else(Arch::host);
    let dir = pick_core_dir(&exe, dirs, env.home().as_deref(), &|p| p.is_dir())
        .ok_or_else(|| anyhow::anyhow!("no folder for RetroArch's cores"))?;
    Ok((dir, arch))
}

/// The first folder that already exists among those the player owns, else the first of them.
/// The Flatpak only sees its own folder, and the other builds do not read it.
fn pick_core_dir(
    exe: &Path,
    dirs: Vec<PathBuf>,
    home: Option<&Path>,
    is_dir: &dyn Fn(&Path) -> bool,
) -> Option<PathBuf> {
    let has = |p: &Path, name: &str| p.components().any(|c| c.as_os_str() == name);
    let flatpak = has(exe, "flatpak");
    let own: Vec<PathBuf> = dirs
        .into_iter()
        .filter(|d| {
            has(d, ".var") == flatpak
                && (home.is_some_and(|h| d.starts_with(h))
                    || exe.parent().is_some_and(|e| d.starts_with(e)))
        })
        .collect();
    own.iter()
        .find(|d| is_dir(d))
        .or_else(|| own.first())
        .cloned()
}

/// Installs a core built for the RetroArch that will load it, where that RetroArch reads it.
pub fn install_core_now(
    src: &crate::pipeline::Sources,
    http: &dyn gu_http::Http,
    core: &str,
) -> anyhow::Result<()> {
    let (dir, arch) = core_target(src, &gu_launcher::RealEnv)?;
    gu_install::cores::install_core(http, core, arch, &dir).map_err(anyhow::Error::msg)?;
    Ok(())
}

/// A RetroArch that loads none of its cores: all of those present have another architecture.
fn cores_unusable(
    src: &crate::pipeline::Sources,
    exe: &Path,
    env: &dyn gu_launcher::HostEnv,
) -> bool {
    let Some(runs) = gu_launcher::find::program_arch(exe) else {
        return false;
    };
    let mut other = false;
    for dir in gu_launcher::find::core_dirs(&src.rules, "RETROARCH", exe, src.espath(), env)
        .unwrap_or_default()
    {
        for f in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let path = f.path();
            let is_core = path
                .file_name()
                .is_some_and(|n| n.to_string_lossy().ends_with(gu_install::cores::CORE_EXT));
            if !is_core {
                continue;
            }
            if gu_core::arch::loads_in(&path, runs) {
                return false;
            }
            other = true;
        }
    }
    other
}

/// Rows of every emulator of the catalogue plus every known emulator found by ES-DE's rules.
/// Android: an emulator is found when its package is installed (apps have no executable
/// path to resolve); `None` for an emulator without an Android build.
fn android_found(e: &gu_install::catalog::Entry, installed: &[String]) -> Option<String> {
    let a = e.android_arm64.as_ref()?;
    installed
        .iter()
        .any(|p| p == &a.package)
        .then(|| a.package.clone())
}

pub fn rows(
    paths: &AppPaths,
    src: &crate::pipeline::Sources,
    systems_with_games: &[String],
    env: &dyn gu_launcher::HostEnv,
) -> Vec<EmulatorRow> {
    rows_on(
        paths,
        src,
        systems_with_games,
        env,
        cfg!(target_os = "android"),
    )
}

fn rows_on(
    paths: &AppPaths,
    src: &crate::pipeline::Sources,
    systems_with_games: &[String],
    env: &dyn gu_launcher::HostEnv,
    android: bool,
) -> Vec<EmulatorRow> {
    let cat = catalog();
    let ins = installed(paths);
    let settings = crate::settings::load_settings(&paths.settings_path()).unwrap_or_default();
    let cached = crate::discover::load(&paths.emulators_config_dir()).unwrap_or_default();
    let state = crate::prepare::Preparer::from_paths(paths, Vec::new()).state();
    let packages = if android {
        env.installed_packages()
    } else {
        Vec::new()
    };
    let found: std::collections::BTreeMap<String, String> = if android {
        cat.emulators()
            .filter_map(|e| Some((e.id.clone(), android_found(e, &packages)?)))
            .collect()
    } else {
        present(src, &gu_launcher::RealEnv)
            .into_iter()
            .map(|(id, exe)| (id, exe.to_string_lossy().into_owned()))
            .collect()
    };
    cat.emulators()
        // A desktop-only emulator cannot be installed on Android: not listed there.
        .filter(|e| !android || e.android_arm64.is_some())
        .map(|e| {
            let m = state.emulators.get(&e.id).cloned().unwrap_or_default();
            let here = found
                .get(&e.id)
                .filter(|_| !android)
                .and_then(|exe| gu_launcher::find::program_arch(Path::new(exe)));
            let installed = ins.emulators.get(&e.id).map(|i| i.version.clone());
            let latest = e
                .download_for(gu_install::catalog::Target::current())
                .map(|a| a.version.clone());
            let list: Vec<gu_emu::discover::Candidate> = cached
                .candidates
                .iter()
                .filter(|c| c.id == e.id)
                .cloned()
                .collect();
            let recommendation =
                gu_emu::discover::pick::pick(&list, None, &crate::discover::user_saves).cloned();
            let chosen = gu_emu::discover::pick::pick(
                &list,
                settings.emulators.paths.get(&e.id).map(PathBuf::as_path),
                &crate::discover::user_saves,
            )
            .cloned();
            let mut candidates: Vec<CandidateRow> = list
                .iter()
                .map(|c| CandidateRow {
                    exe: c.exe.to_string_lossy().into_owned(),
                    version: c.version.clone(),
                    source: serde_json::to_value(c.source)
                        .ok()
                        .and_then(|v| v.as_str().map(String::from))
                        .unwrap_or_default(),
                    portable: c.portable,
                    chosen: chosen.as_ref().is_some_and(|r| r.exe == c.exe),
                    recommended: recommendation.as_ref().is_some_and(|r| r.exe == c.exe),
                })
                .collect();
            candidates.sort_by(|a, b| {
                b.recommended
                    .cmp(&a.recommended)
                    .then_with(|| {
                        let (x, y) = (
                            a.version.as_deref().unwrap_or(""),
                            b.version.as_deref().unwrap_or(""),
                        );
                        if gu_emu::discover::pick::newer(x, y) {
                            std::cmp::Ordering::Less
                        } else if gu_emu::discover::pick::newer(y, x) {
                            std::cmp::Ordering::Greater
                        } else {
                            std::cmp::Ordering::Equal
                        }
                    })
                    .then_with(|| a.exe.cmp(&b.exe))
            });
            EmulatorRow {
                id: e.id.clone(),
                name: e.name.clone(),
                policy: serde_json::to_value(e.policy)
                    .ok()
                    .and_then(|v| v.as_str().map(String::from))
                    .unwrap_or_default(),
                policy_note: e.policy_note.clone(),
                license: e.license.clone(),
                license_url: e.license_url.clone(),
                homepage: e.homepage.clone(),
                donate_url: e.donate_url.clone(),
                update: match (&installed, &latest) {
                    (Some(i), Some(l)) if i != l && i != "guided" => Some(l.clone()),
                    _ => None,
                },
                installed,
                translated: here
                    .filter(|a| *a != Arch::host() && has_native_build(e))
                    .map(Arch::name),
                broken: e.id == "retroarch"
                    && !android
                    && found
                        .get(&e.id)
                        .is_some_and(|exe| cores_unusable(src, Path::new(exe), env)),
                found: found.get(&e.id).cloned(),
                candidates,
                user_choice: settings
                    .emulators
                    .paths
                    .get(&e.id)
                    .map(|p| p.to_string_lossy().into_owned()),
                systems: e
                    .systems
                    .iter()
                    .filter(|s| systems_with_games.contains(s))
                    .cloned()
                    .collect(),
                android: e.android_arm64.as_ref().map(|a| AndroidRow {
                    package: a.package.clone(),
                    play_store: a.play_store,
                    fdroid: a.fdroid.clone(),
                    apk: a.apk.as_ref().map(|apk| apk.version.clone()),
                }),
                android_config: e
                    .android_arm64
                    .as_ref()
                    .and_then(|_| gu_emu::by_id(&e.id))
                    .map(android_config_row),
                pads: m.pads,
                quality: m.quality,
                cheevos: m.cheevos,
            }
        })
        .collect()
}

/// Installs or updates, then turns on every domain for it (spec §5.3 step 5).
pub fn install_now(paths: &AppPaths, http: &dyn gu_http::Http, id: &str) -> anyhow::Result<()> {
    let cat = catalog();
    let e = cat
        .entry(id)
        .ok_or_else(|| anyhow::anyhow!("{id} is not in the catalogue"))?;
    let mut ins = installed(paths);
    gu_install::installs::install(
        http,
        e,
        &paths.emulators_dir(),
        &mut ins,
        gu_core::time::now(),
    )?;
    ins.save(&installs_path(paths))?;
    enable_all(paths, id)?;
    Ok(())
}

/// Waits for the download the user was sent to fetch (up to 15 minutes), then installs it.
pub fn guided_now(paths: &AppPaths, id: &str, since: i64) -> anyhow::Result<()> {
    let cat = catalog();
    let e = cat
        .entry(id)
        .ok_or_else(|| anyhow::anyhow!("{id} is not in the catalogue"))?;
    let pattern = e
        .asset_pattern
        .clone()
        .ok_or_else(|| anyhow::anyhow!("no assetPattern"))?;
    let downloads = dirs::download_dir().ok_or_else(|| anyhow::anyhow!("no Downloads folder"))?;
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(15 * 60);
    let file = loop {
        if let Some(f) = gu_install::installs::find_download(&downloads, &pattern, since) {
            // Wait until the browser has finished writing it (size stable for 2 s).
            let a = std::fs::metadata(&f).map(|m| m.len()).unwrap_or(0);
            std::thread::sleep(std::time::Duration::from_secs(2));
            if std::fs::metadata(&f).map(|m| m.len()).unwrap_or(0) == a && a > 0 {
                break f;
            }
            continue;
        }
        if std::time::Instant::now() > deadline {
            anyhow::bail!(
                "{} : aucun fichier téléchargé trouvé dans {}",
                e.name,
                downloads.display()
            );
        }
        std::thread::sleep(std::time::Duration::from_secs(3));
    };
    let mut ins = installed(paths);
    gu_install::installs::install_guided(
        e,
        &file,
        &paths.emulators_dir(),
        &mut ins,
        gu_core::time::now(),
    )?;
    ins.save(&installs_path(paths))?;
    enable_all(paths, id)?;
    Ok(())
}

pub fn enable_all(paths: &AppPaths, id: &str) -> std::io::Result<()> {
    let p = crate::prepare::Preparer::from_paths(paths, Vec::new());
    let mut s = p.state();
    s.emulators.insert(
        id.to_string(),
        crate::prepare::Managed {
            pads: true,
            quality: true,
            cheevos: true,
            asked: true,
        },
    );
    p.save_state(&s)
}

pub fn uninstall_now(paths: &AppPaths, id: &str, keep_data: bool) -> anyhow::Result<()> {
    let mut ins = installed(paths);
    gu_install::installs::uninstall(id, &paths.emulators_dir(), &mut ins, keep_data)?;
    ins.save(&installs_path(paths))?;
    Ok(())
}

/// Folder of a system's BIOS files: `%RA_SYSTEM%` is RetroArch's `system` folder (its
/// `system_directory` setting, else `<data root>\system`), `%EMU%` the emulator's data root.
pub fn bios_folder(
    sys: &gu_install::bios::SystemBios,
    exe_of: &dyn Fn(&str) -> Option<PathBuf>,
) -> Option<PathBuf> {
    let exe = exe_of(&sys.emulator)?;
    let det = gu_emu::detect(&exe, &gu_emu::RealDirs)?;
    if sys.folder == "%RA_SYSTEM%" {
        let cfg = det.file_path("main")?;
        let text = std::fs::read_to_string(&cfg).unwrap_or_default();
        let doc = gu_emu::open(gu_emu::Format::RetroArchCfg, &text).ok()?;
        let dir = doc
            .get(&gu_emu::KeyPath::new(&["system_directory"]))
            .and_then(|v| v.text())
            .filter(|d| !d.is_empty() && d != "default")
            .map(|d| PathBuf::from(d.replace(":\\", &format!("{}\\", det.root.display()))));
        return Some(dir.unwrap_or_else(|| det.root.join("system")));
    }
    Some(PathBuf::from(
        sys.folder.replace("%EMU%", &det.root.to_string_lossy()),
    ))
}

fn exe_of(src: &crate::pipeline::Sources) -> impl Fn(&str) -> Option<PathBuf> {
    let present = present(src, &gu_launcher::RealEnv);
    move |id: &str| present.get(id).cloned()
}

/// One system file, as Réglages › Fichiers système shows it.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct BiosLine {
    pub system: String,
    /// The console's full name; its id when the catalogue does not know it.
    pub system_name: String,
    pub name: String,
    /// `ok`, `unknown` or `missing`.
    pub state: String,
    /// Folder of the system's files; `None` when its emulator was not found.
    pub folder: Option<String>,
    pub purpose_fr: String,
    pub purpose_en: String,
    pub required: bool,
}

fn state_name(state: gu_install::bios::State) -> &'static str {
    match state {
        gu_install::bios::State::Ok => "ok",
        gu_install::bios::State::Unknown => "unknown",
        gu_install::bios::State::Missing => "missing",
    }
}

pub fn bios_lines(
    paths: &AppPaths,
    settings: &crate::settings::Settings,
    home: &Path,
    only: Option<&str>,
) -> Vec<BiosLine> {
    let src = crate::pipeline::load_sources(settings, home, &paths.systems_dir());
    let src = with_all(src, paths, settings);
    let exe = exe_of(&src);
    let mut out = Vec::new();
    for (sys, def) in gu_install::bios::table_embedded() {
        if only.is_some_and(|o| o != sys) {
            continue;
        }
        let system_name = gu_systems::catalog()
            .get(&sys)
            .map_or_else(|| sys.clone(), |s| s.full_name.clone());
        let Some(folder) = bios_folder(&def, &exe) else {
            out.push(BiosLine {
                system: sys.clone(),
                system_name: system_name.clone(),
                name: gu_emu::by_id(&def.emulator)
                    .map_or_else(|| def.emulator.clone(), |e| e.name.to_string()),
                state: "missing".into(),
                folder: None,
                purpose_fr: String::new(),
                purpose_en: String::new(),
                required: false,
            });
            continue;
        };
        for (name, state) in gu_install::bios::check(&def, &folder) {
            let file = def.files.iter().find(|f| f.name == name);
            out.push(BiosLine {
                system: sys.clone(),
                system_name: system_name.clone(),
                name,
                state: state_name(state).into(),
                folder: Some(folder.display().to_string()),
                purpose_fr: file.map(|f| f.purpose.fr.clone()).unwrap_or_default(),
                purpose_en: file.map(|f| f.purpose.en.clone()).unwrap_or_default(),
                required: file.is_some_and(|f| f.required),
            });
        }
    }
    out
}

/// Android: GameUnite sees no emulator's own folder. The files of the consoles the player has,
/// neither present nor missing: what to copy by hand, as the setup lists them.
pub fn bios_lines_android(systems: &[String]) -> Vec<BiosLine> {
    let mut out = Vec::new();
    for (sys, def) in gu_install::bios::table_embedded() {
        if !systems.contains(&sys) {
            continue;
        }
        let system_name = gu_systems::catalog()
            .get(&sys)
            .map_or_else(|| sys.clone(), |s| s.full_name.clone());
        for file in &def.files {
            out.push(BiosLine {
                system: sys.clone(),
                system_name: system_name.clone(),
                name: file.name.clone(),
                state: "unknown".into(),
                folder: None,
                purpose_fr: file.purpose.fr.clone(),
                purpose_en: file.purpose.en.clone(),
                required: file.required,
            });
        }
    }
    out
}

pub fn bios_report(
    paths: &AppPaths,
    settings: &crate::settings::Settings,
    home: &Path,
    only: Option<&str>,
) -> String {
    let mut out = String::new();
    for line in bios_lines(paths, settings, home, only) {
        match &line.folder {
            Some(folder) => out.push_str(&format!(
                "{}\t{}\t{}\t{folder}\n",
                line.system, line.name, line.state
            )),
            None => out.push_str(&format!("{}: {} not found\n", line.system, line.name)),
        }
    }
    out
}

fn bios_copied(
    paths: &AppPaths,
    settings: &crate::settings::Settings,
    home: &Path,
    from: &Path,
) -> Vec<(String, String)> {
    let src = crate::pipeline::load_sources(settings, home, &paths.systems_dir());
    let src = with_all(src, paths, settings);
    let exe = exe_of(&src);
    let table = gu_install::bios::table_embedded();
    let folder_of = |sys: &str| table.get(sys).and_then(|d| bios_folder(d, &exe));
    gu_install::bios::import(&table, from, &folder_of)
}

pub fn bios_import_lines(
    paths: &AppPaths,
    settings: &crate::settings::Settings,
    home: &Path,
    from: &Path,
) -> Vec<String> {
    bios_copied(paths, settings, home, from)
        .iter()
        .map(|(s, n)| format!("{s}: {n}"))
        .collect()
}

pub fn bios_import(
    paths: &AppPaths,
    settings: &crate::settings::Settings,
    home: &Path,
    from: &Path,
) -> String {
    let copied = bios_copied(paths, settings, home, from);
    let mut out: String = copied.iter().map(|(s, n)| format!("{s}: {n}\n")).collect();
    out.push_str(&format!("{} file(s) copied\n", copied.len()));
    out
}

#[cfg(test)]
mod offer_tests {
    use super::*;

    #[test]
    fn offers_follow_the_policy() {
        let cat = gu_install::Catalog::embedded();
        let pcsx2 = offer_for(&cat, "PCSX2", None).unwrap();
        assert_eq!((pcsx2.id.as_str(), pcsx2.guided), ("pcsx2", false));
        assert!(offer_for(&cat, "EDEN", None).is_none(), "configure-only");
        let duck = offer_for(&cat, "DUCKSTATION", None).unwrap();
        assert!(duck.guided);
        assert!(offer_for(&cat, "NOTHING", None).is_none());
    }

    #[test]
    fn a_missing_core_is_offered_for_any_retroarch() {
        let cat = gu_install::Catalog::embedded();
        let core = |rule| {
            offer_for(&cat, rule, Some("snes9x_libretro.dll"))
                .unwrap()
                .core
        };
        assert_eq!(core("RETROARCH").as_deref(), Some("snes9x_libretro.dll"));
        assert_eq!(core("PCSX2"), None);
    }

    #[test]
    fn mismatched_architectures_offer_the_native_retroarch_then_the_core() {
        let cat = gu_install::Catalog::embedded();
        let mut ins = Installs::default();
        let core = "snes9x_libretro.dylib";
        let (host, other) = match Arch::host() {
            Arch::Arm64 => (Arch::Arm64, Arch::X86_64),
            h => (h, Arch::X86),
        };
        let offer = |ins: &Installs, runs| arch_offer(&cat, ins, runs, host, core).unwrap();
        assert_eq!(offer(&ins, other).core, None, "RetroArch itself");
        assert_eq!(offer(&ins, host).core.as_deref(), Some(core));
        ins.emulators.insert(
            "retroarch".into(),
            gu_install::installs::Installed {
                version: "1".into(),
                files: vec![],
                exe: "retroarch.exe".into(),
                at: 0,
                linux: None,
            },
        );
        assert_eq!(offer(&ins, other).core.as_deref(), Some(core));
    }

    #[test]
    fn a_core_goes_where_that_retroarch_reads_it() {
        let home = Path::new("/home/u");
        let dirs = || {
            [
                "/home/u/.config/retroarch/cores",
                "/home/u/.var/app/org.libretro.RetroArch/config/retroarch/cores",
                "/usr/lib/libretro",
            ]
            .map(PathBuf::from)
            .to_vec()
        };
        let pick = |exe: &str, there: &str| {
            pick_core_dir(Path::new(exe), dirs(), Some(home), &|p| {
                p == Path::new(there)
            })
        };
        assert_eq!(
            pick("/usr/bin/retroarch", "/usr/lib/libretro"),
            Some(dirs()[0].clone())
        );
        assert_eq!(
            pick("/var/lib/flatpak/exports/bin/org.libretro.RetroArch", ""),
            Some(dirs()[1].clone())
        );
        let portable = Path::new("/games/RetroArch/retroarch");
        let beside = PathBuf::from("/games/RetroArch/cores");
        assert_eq!(
            pick_core_dir(portable, vec![beside.clone()], Some(home), &|_| false),
            Some(beside)
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gu_install::installs::Installed;

    #[test]
    fn on_android_an_emulator_is_found_by_its_installed_package() {
        let cat = catalog();
        let dolphin = cat.emulators().find(|e| e.id == "dolphin").unwrap();
        let package = dolphin.android_arm64.as_ref().unwrap().package.clone();
        assert_eq!(
            android_found(dolphin, &["com.other".into(), package.clone()]),
            Some(package)
        );
        assert_eq!(android_found(dolphin, &["com.other".into()]), None);
        let desktop_only = cat.emulators().find(|e| e.android_arm64.is_none()).unwrap();
        assert_eq!(android_found(desktop_only, &["anything".into()]), None);
    }

    #[test]
    fn android_configuration_is_automatic_only_when_gu_emu_says_so() {
        let retro = android_config_row(gu_emu::by_id("retroarch").unwrap());
        assert_eq!(retro.status, "automatic");
        assert_eq!(retro.path.as_deref(), Some("retroarch.cfg"));
        let dolphin = android_config_row(gu_emu::by_id("dolphin").unwrap());
        assert_eq!(dolphin.status, "manual");
        assert_eq!(dolphin.path, None);
    }

    #[test]
    fn installed_emulators_come_first() {
        let mut rules = FindRules::default();
        rules.emulators.insert(
            "PCSX2".into(),
            vec![Rule {
                kind: RuleKind::StaticPath,
                entries: vec![r"C:\old\pcsx2-qt.exe".into()],
            }],
        );
        let mut ins = Installs::default();
        ins.emulators.insert(
            "pcsx2".into(),
            Installed {
                version: "2".into(),
                files: vec![],
                exe: "pcsx2-qt.exe".into(),
                at: 0,
                linux: None,
            },
        );
        ins.emulators.insert(
            "retroarch".into(),
            Installed {
                version: "1".into(),
                files: vec![],
                exe: "retroarch.exe".into(),
                at: 0,
                linux: None,
            },
        );
        add_installed(&mut rules, &ins, Path::new(r"C:\GU\emulators"));
        let first = &rules.emulators["PCSX2"][0];
        assert_eq!(
            first.entries,
            vec![Path::new(r"C:\GU\emulators")
                .join("pcsx2")
                .join("pcsx2-qt.exe")
                .to_string_lossy()
                .into_owned()]
        );
        assert_eq!(
            rules.emulators["PCSX2"].len(),
            2,
            "ES-DE's rules stay after"
        );
        assert_eq!(
            Path::new(&rules.emulators["RETROARCH"][0].entries[0]),
            Path::new(r"C:\GU\emulators")
                .join("retroarch")
                .join("retroarch.exe")
        );
        assert_eq!(
            Path::new(&rules.cores["RETROARCH"][0].entries[0]),
            gu_install::cores::cores_dir(&Path::new(r"C:\GU\emulators").join("retroarch"))
        );
    }

    #[test]
    fn linux_installs_point_at_the_flatpak_export_or_the_appimage() {
        let mut rules = FindRules::default();
        let mut ins = Installs::default();
        ins.emulators.insert(
            "pcsx2".into(),
            Installed {
                version: "flatpak".into(),
                files: vec![],
                exe: "net.pcsx2.PCSX2".into(),
                at: 0,
                linux: Some(LinuxInstall::Flatpak {
                    id: "net.pcsx2.PCSX2".into(),
                }),
            },
        );
        ins.emulators.insert(
            "dolphin".into(),
            Installed {
                version: "1".into(),
                files: vec![],
                exe: "Dolphin.AppImage".into(),
                at: 0,
                linux: Some(LinuxInstall::AppImage {
                    path: PathBuf::from("/home/u/Applications/Dolphin.AppImage"),
                }),
            },
        );
        add_installed(&mut rules, &ins, Path::new("/home/u/.local/gameunite"));
        assert_eq!(
            rules.emulators["PCSX2"][0].entries,
            vec![
                "~/.local/share/flatpak/exports/bin/net.pcsx2.PCSX2".to_string(),
                "/var/lib/flatpak/exports/bin/net.pcsx2.PCSX2".to_string(),
            ]
        );
        assert_eq!(
            rules.emulators["DOLPHIN"][0].entries,
            vec!["/home/u/Applications/Dolphin.AppImage".to_string()]
        );
    }
}
