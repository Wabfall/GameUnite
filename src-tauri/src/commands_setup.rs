//! First-run setup commands (standalone S3): state, per-step information and actions.

use crate::state::AppState;
use gu_app::setup::probe;
use gu_app::setup::scratch;
use gu_app::setup::steps::{
    self, ExistingFrontend, HostInfo, ProfileInfo, StoresInfo, SummaryFacts, WelcomeInfo,
};
use gu_app::setup::{load, save, SetupState, Step, StepStatus, PROFILE_KEY};
use gu_library::GameQuery;
use gu_library::SystemRow;
use std::collections::BTreeSet;
use std::path::Path;
use std::time::{Duration, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager};

type CmdResult<T> = Result<T, String>;

fn err(e: anyhow::Error) -> String {
    tracing::warn!("{e:#}");
    format!("{e:#}")
}

fn now() -> i64 {
    chrono::Utc::now().timestamp()
}

fn systems_with_games(state: &AppState) -> Vec<String> {
    state
        .systems()
        .unwrap_or_default()
        .into_iter()
        .filter(|s: &SystemRow| s.game_count > 0)
        .map(|s| s.id)
        .collect()
}

/// Emulator ids present on the machine, by any of the three ways GameUnite finds them.
fn present_emulators(state: &AppState) -> BTreeSet<String> {
    let mut out: BTreeSet<String> = gu_app::emulators::installed(&state.paths)
        .emulators
        .keys()
        .cloned()
        .collect();
    let settings = state.settings();
    for c in gu_app::discover::chosen(&state.paths, &settings) {
        out.insert(c.id);
    }
    let mut src = gu_app::pipeline::load_sources(
        &settings,
        &std::env::var_os("GAMEUNITE_HOME")
            .map(std::path::PathBuf::from)
            .or_else(dirs::home_dir)
            .unwrap_or_else(|| std::path::PathBuf::from(".")),
        &state.paths.systems_dir(),
    );
    gu_app::emulators::add_installed(
        &mut src.rules,
        &gu_app::emulators::installed(&state.paths),
        &state.paths.emulators_dir(),
    );
    gu_app::discover::add_found(
        &mut src.rules,
        &gu_app::discover::chosen(&state.paths, &settings),
    );
    let env = state.host_env();
    out.extend(steps::android_present(
        &gu_app::emulators::catalog(),
        &env.installed_packages(),
    ));
    for (_, exe) in gu_app::resolve::default_programs(&src, env.as_ref()) {
        if let Some(d) = gu_emu::identify(&exe) {
            out.insert(d.id.to_string());
        }
    }
    out
}

/// At start-up: an existing install is not sent to the setup, and a step whose result got
/// worse is asked again.
pub fn ensure_state(state: &AppState, had_settings: bool) {
    let path = state.paths.setup_path();
    if !path.is_file() {
        let games = state
            .systems()
            .map(|rows| rows.iter().any(|s| s.game_count > 0))
            .unwrap_or(false);
        if had_settings || games {
            if let Err(e) = save(&path, &SetupState::for_existing_install()) {
                tracing::warn!("setup.json: {e}");
            }
        }
        return;
    }
    let mut setup = load(&path);
    if setup
        .answers
        .get("existingInstall")
        .and_then(|v| v.as_bool())
        == Some(true)
    {
        return;
    }
    if setup.status(Step::Roms).is_some()
        && state
            .library_roots()
            .iter()
            .any(|r| !gu_app::watch::is_network(&r.path) && !r.path.is_dir())
    {
        setup.reopen(Step::Roms);
    }
    if setup.status(Step::Emulators).is_some() {
        let systems = systems_with_games(state);
        if !systems.is_empty() {
            let info = steps::emulators_info(
                &systems,
                &present_emulators(state),
                &gu_app::emulators::catalog(),
            );
            if info
                .systems
                .iter()
                .any(|s| !s.present && (s.install || s.guided))
            {
                setup.reopen(Step::Emulators);
            }
        }
    }
    if let Err(e) = save(&path, &setup) {
        tracing::warn!("setup.json: {e}");
    }
}

fn value_at<'a>(answers: &'a serde_json::Value, key: &str) -> Option<&'a serde_json::Value> {
    answers.get(key)
}

fn strings_at(answers: &serde_json::Value, key: &str) -> Vec<String> {
    value_at(answers, key)
        .and_then(|v| v.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default()
}

fn bool_at(answers: &serde_json::Value, key: &str) -> Option<bool> {
    value_at(answers, key).and_then(|v| v.as_bool())
}

/// Last modification of `es_settings.xml`, in Unix seconds.
fn last_used(data_dir: &Path) -> Option<i64> {
    let modified = std::fs::metadata(data_dir.join("settings").join("es_settings.xml"))
        .ok()?
        .modified()
        .ok()?;
    modified
        .duration_since(UNIX_EPOCH)
        .ok()
        .map(|d| d.as_secs() as i64)
}

/// What the library, the stores and remote play hold now, for the last screen.
fn summary_facts(app: &AppHandle) -> SummaryFacts {
    let state = app.state::<AppState>();
    let settings = state.settings();
    let systems = state.systems().unwrap_or_default();
    let p = &settings.pc_games;
    let stores = [
        ("steam", p.steam),
        ("epic", p.epic),
        ("ubisoft", p.ubisoft),
        ("gog", p.gog),
        ("ea", p.ea),
        ("battlenet", p.battlenet),
        ("xbox", p.xbox),
    ]
    .into_iter()
    .filter(|(_, on)| *on)
    .map(|(k, _)| k.to_string())
    .collect();
    SummaryFacts {
        games: state.count_games(&GameQuery::default()).unwrap_or(0) as u32,
        systems: systems
            .iter()
            .filter(|s| s.game_count > 0 && s.id != "pcgames")
            .count() as u32,
        stores,
        installing: state.install_progress().job.is_some(),
        hosts: crate::commands_remote_client::remote_hosts(app.clone())
            .into_iter()
            .map(|h| h.name)
            .collect(),
        sharing: settings.remote.host_enabled,
    }
}

/// The ways of playing the profile step accepts.
const WAYS: [&str; 5] = ["pc", "emulation", "android", "remote", "host"];

fn step_info(app: &AppHandle, step: Step) -> anyhow::Result<serde_json::Value> {
    let state = &*app.state::<AppState>();
    let settings = state.settings();
    let src = gu_app::pipeline::load_sources(
        &settings,
        &std::env::var_os("GAMEUNITE_HOME")
            .map(std::path::PathBuf::from)
            .or_else(dirs::home_dir)
            .unwrap_or_else(|| std::path::PathBuf::from(".")),
        &state.paths.systems_dir(),
    );
    Ok(match step {
        Step::Welcome => {
            let pad = state.pad_state();
            serde_json::to_value(WelcomeInfo {
                language: settings.language.clone(),
                pad: pad.as_ref().map(|p| p.name.clone()),
                pad_kind: pad.as_ref().map(|p| p.kind.as_str().to_string()),
            })?
        }
        Step::Profile => serde_json::to_value(ProfileInfo {
            chosen: load(&state.paths.setup_path()).profile(),
        })?,
        Step::Existing => {
            let location = src.location.as_ref().map(|l| l.data_dir.clone());
            let games = state.count_games(&GameQuery::default()).unwrap_or(0) as u32;
            let used = location.as_deref().and_then(last_used);
            let frontends = crate::commands_frontends::detect_frontends(state)
                .into_iter()
                .map(|row| ExistingFrontend {
                    kind: row.kind,
                    dir: row.dir,
                    games: row.games,
                    modified: row.modified,
                })
                .collect();
            serde_json::to_value(steps::existing_info(
                location.as_deref(),
                games,
                used,
                now(),
                frontends,
            ))?
        }
        Step::Stores => {
            let st = state.stores_status();
            let mut detected = std::collections::BTreeMap::new();
            detected.insert(
                "steam".to_string(),
                gu_pcgames::platform::steam_dir().is_some(),
            );
            detected.insert("gog".to_string(), st.gog_galaxy);
            detected.insert("epic".to_string(), st.legendary);
            serde_json::to_value(StoresInfo {
                steam_installed: gu_pcgames::platform::steam_dir().is_some(),
                gog_galaxy: st.gog_galaxy,
                heroic: st.legendary,
                steam_connected: st.steam_connected,
                steam_id: st.steam_id.clone(),
                steam_owned: st.steam_owned as u32,
                detected,
            })?
        }
        Step::Roms => {
            let scratch_systems = scratch::default_systems(&gu_install::Catalog::embedded());
            // Android cannot scan storage without a SAF grant, and the step asks for the
            // folder first instead of probing (spec §7.3).
            let candidates = if cfg!(target_os = "android") {
                Vec::new()
            } else {
                probe::probe_from(
                    &probe::default_starts_from(),
                    gu_systems::catalog(),
                    Duration::from_secs(3),
                )
            };
            serde_json::to_value(steps::roms_info(
                cfg!(target_os = "android"),
                candidates,
                scratch_systems,
            ))?
        }
        Step::Emulators => {
            let systems = systems_with_games(state);
            serde_json::to_value(steps::emulators_info(
                &systems,
                &present_emulators(state),
                &gu_app::emulators::catalog(),
            ))?
        }
        Step::Bios => {
            let systems = systems_with_games(state);
            let table = gu_install::bios::table_embedded();
            // Android apps cannot write into another app's private folder (spec §7.5):
            // the step only lists the missing files for a by-hand copy.
            let info = if cfg!(target_os = "android") {
                steps::bios_info(&systems, &table, &|_| None)
            } else {
                let mut src = src;
                gu_app::emulators::add_installed(
                    &mut src.rules,
                    &gu_app::emulators::installed(&state.paths),
                    &state.paths.emulators_dir(),
                );
                gu_app::discover::add_found(
                    &mut src.rules,
                    &gu_app::discover::chosen(&state.paths, &settings),
                );
                let folder = |system: &str| {
                    let def = table.get(system)?;
                    let exe = gu_app::resolve::default_programs(&src, state.host_env().as_ref())
                        .into_iter()
                        .map(|(_, exe)| exe)
                        .find(|exe| gu_emu::identify(exe).is_some_and(|d| d.id == def.emulator));
                    gu_app::emulators::bios_folder(def, &|id| {
                        if id == def.emulator {
                            exe.clone()
                        } else {
                            None
                        }
                    })
                };
                steps::bios_info(&systems, &table, &folder)
            };
            serde_json::to_value(info)?
        }
        // Hosts on the network (two seconds of mDNS) and the ones already paired.
        Step::Remote => serde_json::json!({
            "found": crate::commands_remote_client::remote_discovered(app.clone()),
            "paired": crate::commands_remote_client::remote_hosts(app.clone()),
        }),
        Step::Host => serde_json::to_value(HostInfo {
            enabled: settings.remote.host_enabled,
            apollo: gu_app::apollo::status(),
        })?,
        Step::Startup => serde_json::to_value(steps::StartupInfo {
            start_with_windows: settings.interface.start_with_windows,
            fullscreen: settings.interface.start_fullscreen,
        })?,
        Step::Summary => {
            let mut running = Vec::new();
            if state.install_progress().job.is_some() {
                running.push(Step::Emulators);
            }
            let setup = load(&state.paths.setup_path());
            serde_json::to_value(steps::summary(
                &setup,
                &running,
                summary_facts(app),
                gu_app::steam_shortcut::steam_dir().is_some(),
            ))?
        }
    })
}

fn apply_step(app: &AppHandle, step: Step, answers: &serde_json::Value) -> anyhow::Result<()> {
    let state = app.state::<AppState>();
    match step {
        Step::Welcome => {
            if let Some(language) = value_at(answers, "language").and_then(|v| v.as_str()) {
                state.settings_set("language", serde_json::json!(language))?;
            }
            if let Some(density) = value_at(answers, "density").and_then(|v| v.as_str()) {
                state.settings_set("display.density", serde_json::json!(density))?;
            }
            if let Some(fullscreen) = bool_at(answers, "fullscreen") {
                state.settings_set("interface.startFullscreen", serde_json::json!(fullscreen))?;
            }
        }
        Step::Profile => {
            let chosen: Vec<String> = strings_at(answers, "ways")
                .into_iter()
                .filter(|w| WAYS.contains(&w.as_str()))
                .collect();
            // Android only: "Android games" is the way that lists the installed games.
            if cfg!(target_os = "android") {
                state.settings_set(
                    "androidApps.games",
                    serde_json::json!(chosen.iter().any(|w| w == "android")),
                )?;
            }
            gu_app::setup::remember(
                &state.paths.setup_path(),
                PROFILE_KEY,
                serde_json::json!(chosen),
            )?;
        }
        Step::Existing => {
            if bool_at(answers, "import").unwrap_or(true) {
                if let Some(sync) = bool_at(answers, "sync") {
                    state.settings_set("esde.writeBack", serde_json::json!(sync))?;
                }
                crate::commands::start_import(app.clone());
            }
            // Other frontends picked in the setup: same import as the Import screen, after
            // the ES-DE import. A failure is reported once and never blocks the setup.
            let mut warned = false;
            for frontend in value_at(answers, "frontends")
                .and_then(|v| v.as_array())
                .into_iter()
                .flatten()
            {
                if frontend.get("import").and_then(|v| v.as_bool()) != Some(true) {
                    continue;
                }
                let (Some(kind), Some(dir)) = (
                    frontend.get("kind").and_then(|v| v.as_str()),
                    frontend.get("dir").and_then(|v| v.as_str()),
                ) else {
                    continue;
                };
                let Ok(kind) =
                    serde_json::from_value::<gu_frontends::Kind>(serde_json::json!(kind))
                else {
                    continue;
                };
                if let Err(e) = crate::commands_frontends::import(app, kind, dir, false) {
                    tracing::warn!("frontend import: {e:#}");
                    if !warned {
                        warned = true;
                        let _ = app.emit("toast", format!("Import from {kind:?} failed: {e:#}"));
                    }
                }
            }
        }
        Step::Stores => {
            if let Some(map) = value_at(answers, "stores").and_then(|v| v.as_object()) {
                for key in ["steam", "epic", "ubisoft", "gog", "ea", "battlenet", "xbox"] {
                    if let Some(on) = map.get(key).and_then(|v| v.as_bool()) {
                        state.settings_set(&format!("pcGames.{key}"), serde_json::json!(on))?;
                    }
                }
            }
        }
        Step::Roms => {
            if bool_at(answers, "scratch").unwrap_or(false) {
                if let Some(drive) = value_at(answers, "scratchDrive").and_then(|v| v.as_str()) {
                    let systems = strings_at(answers, "scratchSystems");
                    let systems = if systems.is_empty() {
                        scratch::default_systems(&gu_install::Catalog::embedded())
                    } else {
                        systems
                    };
                    let root = scratch::create(Path::new(drive), &systems, gu_systems::catalog())?;
                    state.change_settings(|s| {
                        gu_app::roots::add_root(&mut s.library, root, None);
                    })?;
                }
            }
            if let Some(roots) = value_at(answers, "roots").and_then(|v| v.as_array()) {
                for root in roots {
                    let Some(path) = root.get("path").and_then(|v| v.as_str()) else {
                        continue;
                    };
                    let system = root
                        .get("system")
                        .and_then(|v| v.as_str())
                        .map(String::from);
                    state.change_settings(|s| {
                        gu_app::roots::add_root(
                            &mut s.library,
                            std::path::PathBuf::from(path),
                            system.clone(),
                        );
                    })?;
                }
            }
            // Android: folders picked through SAF keep their tree URI, never a plain path.
            if let Some(roots) = value_at(answers, "rootsSaf").and_then(|v| v.as_array()) {
                for root in roots {
                    let (Some(path), Some(tree)) = (
                        root.get("path").and_then(|v| v.as_str()),
                        root.get("tree").and_then(|v| v.as_str()),
                    ) else {
                        continue;
                    };
                    let system = root
                        .get("system")
                        .and_then(|v| v.as_str())
                        .map(String::from);
                    state.change_settings(|s| {
                        gu_app::roots::add_saf_root(
                            &mut s.library,
                            std::path::PathBuf::from(path),
                            tree.to_string(),
                            system.clone(),
                        );
                    })?;
                }
            }
            for path in strings_at(answers, "extraPaths") {
                state.change_settings(|s| {
                    gu_app::roots::add_root(&mut s.library, std::path::PathBuf::from(path), None);
                })?;
            }
            crate::rom_watch::restart(app);
            crate::commands::start_import(app.clone());
        }
        Step::Emulators => {
            state.run_discovery()?;
            let wanted: BTreeSet<String> = strings_at(answers, "install").into_iter().collect();
            if !wanted.is_empty() {
                for id in wanted {
                    state.queue_install(crate::state::InstallJob::Install { id });
                }
            }
            // Android: the catalogue's official channel, queued through the system installer
            // or the store page (A2.2); desktop answers never carry this key.
            if let Some(installs) = value_at(answers, "androidInstalls").and_then(|v| v.as_array())
            {
                for install in installs {
                    let (Some(id), Some(channel)) = (
                        install.get("id").and_then(|v| v.as_str()),
                        install.get("channel").and_then(|v| v.as_str()),
                    ) else {
                        continue;
                    };
                    if !matches!(channel, "playStore" | "fdroid" | "apk") {
                        continue;
                    }
                    state.queue_install(crate::state::InstallJob::Android {
                        id: id.to_string(),
                        channel: channel.to_string(),
                    });
                }
            }
        }
        Step::Bios => {
            // Android never downloads BIOS and cannot write into another app's private
            // folder: the step is a by-hand checklist (spec §7.5).
            if !cfg!(target_os = "android") {
                if let Some(folder) = value_at(answers, "folder").and_then(|v| v.as_str()) {
                    if !folder.is_empty() {
                        state.import_system_files(Path::new(folder))?;
                    }
                }
            }
        }
        // Pairing happens on the step itself (the host shows a code): nothing left to do.
        Step::Remote | Step::Summary => {}
        Step::Host => {
            if let Some(on) = bool_at(answers, "enabled") {
                state.settings_set("remote.hostEnabled", serde_json::json!(on))?;
                crate::remote::sync(app);
            }
        }
        Step::Startup => {
            if let Some(on) = bool_at(answers, "startWithWindows") {
                state.settings_set("interface.startWithWindows", serde_json::json!(on))?;
            }
            if let Some(on) = bool_at(answers, "fullscreen") {
                state.settings_set("interface.startFullscreen", serde_json::json!(on))?;
            }
            // Android: choose GameUnite as the home app; Android itself asks the user to
            // confirm (A0.3). Turning it off stays in Settings › Interface.
            if cfg!(target_os = "android") && bool_at(answers, "homeApp") == Some(true) {
                crate::commands_android::set_home_app(app.clone(), true)
                    .map_err(anyhow::Error::msg)?;
            }
            state.sync_autostart();
        }
    }
    Ok(())
}

fn record(app: &AppHandle, step: Step, status: StepStatus) -> CmdResult<()> {
    let state = app.state::<AppState>();
    let path = state.paths.setup_path();
    gu_app::setup::record(&path, step, status, now()).map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub fn setup_state(app: AppHandle) -> SetupState {
    load(&app.state::<AppState>().paths.setup_path())
}

#[tauri::command(async)]
pub fn setup_step_info(app: AppHandle, step: Step) -> CmdResult<serde_json::Value> {
    step_info(&app, step).map_err(err)
}

#[tauri::command(async)]
pub fn setup_step_apply(app: AppHandle, step: Step, answers: serde_json::Value) -> CmdResult<()> {
    match apply_step(&app, step, &answers) {
        Ok(()) => record(&app, step, StepStatus::Done),
        Err(e) => {
            let _ = record(&app, step, StepStatus::Failed);
            Err(err(e))
        }
    }
}

#[tauri::command(async)]
pub fn setup_step_skip(app: AppHandle, step: Step) -> CmdResult<()> {
    record(&app, step, StepStatus::Skipped)
}

#[tauri::command(async)]
pub fn setup_reset(app: AppHandle) -> CmdResult<()> {
    let path = app.state::<AppState>().paths.setup_path();
    match std::fs::remove_file(&path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.to_string()),
    }
}
