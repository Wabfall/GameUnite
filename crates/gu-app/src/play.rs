//! One game session, from the game-start scripts to the game-end scripts (spec §6.2, §6.3).
//! Used by the interface and by the command line alike; no Tauri here.

use crate::android::{IntentEnd, IntentHost, IntentSession};
use crate::resolve::{Plan, Target};
use crate::save_state::LaunchMode;
use crate::settings::Settings;
use gu_core::locked;
use gu_core::{AppPaths, GameId};
use gu_events::{Event, GameArgs};
use gu_launcher::logs::{default_logs, find_log, tail};
use gu_launcher::window::{self, WindowMode, RETROARCH_WINDOW_CFG};
use gu_launcher::{open_uri, LaunchError, Status, Tracked, Watch};
use gu_library::Library;
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum FailureKind {
    EmulatorNotFound,
    /// The game file has no content (an unfinished copy).
    EmptyFile,
    /// The emulator and its core are built for different processors (`arch`).
    Architecture,
    /// Android: RetroArch does not have the core (`tried`; `message` is its name there).
    CoreMissing,
    /// The same, but GameUnite cannot see RetroArch's cores: the player says.
    CoreUnknown,
    /// Android: the emulator came back at once.
    ClosedRightAway,
    /// Android: the emulator opens files by path only, and the game has none.
    NeedsPath,
    /// A game-start script exited with code 2.
    Blocked,
    /// Another game is running; `message` is its name.
    AlreadyRunning,
    Failed,
}

/// An emulator and a core built for different processors; names players know (`Intel`).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ArchMismatch {
    pub emulator: String,
    pub runs: String,
    pub core: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LaunchFailure {
    #[ts(type = "number")]
    pub id: GameId,
    pub name: Box<str>,
    pub kind: FailureKind,
    pub message: Box<str>,
    /// Paths tried for a missing emulator or core; the core alone, as its file is named, when
    /// RetroArch keeps its folder to itself.
    pub tried: Vec<String>,
    /// Other emulators found for this system.
    pub alternatives: Vec<String>,
    /// GameUnite can install what is missing.
    #[ts(as = "Option<crate::emulators::InstallOffer>")]
    pub install: Option<Box<crate::emulators::InstallOffer>>,
    #[ts(as = "Option<ArchMismatch>")]
    pub arch: Option<Box<ArchMismatch>>,
    /// The game was asked of a host: trying again asks it again, never this device.
    #[ts(as = "Option<crate::remote_play::RemoteProblem>")]
    pub remote: Option<Box<crate::remote_play::RemoteProblem>>,
}

impl LaunchFailure {
    pub fn new(id: GameId, name: &str, kind: FailureKind, message: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
            kind,
            message: message.into().into_boxed_str(),
            tried: Vec::new(),
            alternatives: Vec::new(),
            install: None,
            arch: None,
            remote: None,
        }
    }

    pub fn on_host(mut self, problem: crate::remote_play::RemoteProblem) -> Self {
        self.remote = Some(Box::new(problem));
        self
    }

    /// From a resolution error: a missing emulator or core gives the paths tried.
    pub fn from_error(id: GameId, name: &str, e: &anyhow::Error) -> Self {
        let mut f = Self::new(id, name, FailureKind::Failed, format!("{e:#}"));
        match e.downcast_ref::<LaunchError>() {
            Some(LaunchError::EmulatorNotFound { name, tried }) => {
                f.kind = FailureKind::EmulatorNotFound;
                f.tried = tried.clone();
                f.install = crate::emulators::offer(name, None).map(Box::new);
            }
            Some(LaunchError::CoreNotFound { file, tried, .. }) => {
                f.kind = FailureKind::EmulatorNotFound;
                f.tried = tried.clone();
                let core = gu_install::cores::core_file(file);
                f.install = crate::emulators::offer("RETROARCH", Some(&core)).map(Box::new);
            }
            // An Intel RetroArch with Apple Silicon cores, a 32-bit one with 64-bit cores: the
            // screen says which, and offers the right build.
            Some(LaunchError::CoreArchitecture {
                file,
                core,
                emulator,
                runs,
            }) => {
                f.kind = FailureKind::Architecture;
                f.arch = Some(Box::new(ArchMismatch {
                    emulator: emulator.clone(),
                    runs: runs.name(),
                    core: core.clone(),
                }));
                let file = gu_install::cores::core_file(file);
                f.install = crate::emulators::arch_offer(
                    &crate::emulators::catalog(),
                    &crate::emulators::installed(&AppPaths::detect()),
                    *runs,
                    gu_core::arch::Arch::host(),
                    &file,
                )
                .map(Box::new);
            }
            Some(LaunchError::NoRuleForEmulator(_)) | Some(LaunchError::NoRuleForCore(_)) => {
                f.kind = FailureKind::EmulatorNotFound;
            }
            _ => {}
        }
        if let Some(m) = e.downcast_ref::<crate::retroarch_android::CoreMissing>() {
            f.kind = if m.known {
                FailureKind::CoreMissing
            } else {
                FailureKind::CoreUnknown
            };
            f.message = m.label.clone().into();
            f.tried = vec![m.core.clone()];
        }
        if e.is::<crate::rom_check::EmptyFile>() {
            f.kind = FailureKind::EmptyFile;
        }
        if let Some(gu_launcher::IntentError::NeedsFilePath) =
            e.downcast_ref::<gu_launcher::IntentError>()
        {
            f.kind = FailureKind::NeedsPath;
        }
        f
    }
}

/// Launch settings, read once per game.
#[derive(Clone)]
pub struct PlayConfig {
    pub scripts_dir: PathBuf,
    pub script_timeout: Duration,
    pub track_playtime: bool,
    /// Lower-case starts of executable names.
    pub self_exit: Vec<String>,
    pub close_grace: Duration,
    pub pc_close_grace: Duration,
    pub logs: BTreeMap<String, Vec<String>>,
    pub quick_exit: Duration,
    pub appear_timeout: Duration,
    pub poll: Duration,
    /// Full screen or window for the emulator; `None`: left to the emulator.
    pub window: Option<WindowMode>,
    /// File RetroArch appends to its configuration for a window.
    pub retroarch_window_cfg: PathBuf,
    /// Continue / New game for this launch.
    pub mode: LaunchMode,
    /// Cache folder for the resume configuration files.
    pub cache_dir: PathBuf,
    /// Emulator settings applied before the launch; `None` in tests and old callers.
    pub prepare: Option<std::sync::Arc<crate::prepare::Preparer>>,
    /// Legendary (D2): installed games launch through `legendary launch <app>`.
    pub legendary: Option<PathBuf>,
    pub legendary_config: PathBuf,
    /// The player's game folders.
    pub rom_roots: Vec<PathBuf>,
    /// Android: starts intents and reads usage stats; `None` on desktop.
    pub intent_host: Option<Arc<dyn IntentHost>>,
}

impl PlayConfig {
    pub fn from_settings(
        s: &Settings,
        paths: &AppPaths,
        secrets: Arc<dyn crate::credentials::Secrets>,
    ) -> Self {
        let mut logs = default_logs();
        logs.extend(s.launch.emulator_logs.clone());
        Self {
            scripts_dir: paths.scripts_dir(),
            script_timeout: Duration::from_secs(s.events.timeout_s),
            track_playtime: s.launch.track_playtime,
            self_exit: s
                .launch
                .self_exit_emulators
                .iter()
                .map(|e| e.to_lowercase())
                .collect(),
            close_grace: Duration::from_secs(s.launch.kill_after_s),
            pc_close_grace: Duration::from_secs(s.launch.pc_kill_after_s),
            logs,
            quick_exit: Duration::from_secs(3),
            // A launcher's update or sign-in can take a while; 2 minutes, not 3.
            appear_timeout: Duration::from_secs(120),
            poll: Duration::from_secs(2),
            window: s.launch.emulator_window.mode(),
            retroarch_window_cfg: paths.cache_dir.join("retroarch-fenetre.cfg"),
            mode: LaunchMode::Play,
            cache_dir: paths.cache_dir.clone(),
            prepare: Some(Arc::new(crate::prepare::Preparer::from_paths(
                paths,
                crate::prepare::sources(s, paths, secrets),
            ))),
            legendary: crate::store_auth::tool_exe(paths, "legendary"),
            legendary_config: crate::store_auth::legendary_config(paths),
            rom_roots: s
                .library
                .roots
                .iter()
                .map(|r| r.path.clone())
                .chain(s.rom_dir.clone())
                .collect(),
            intent_host: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Started {
    #[ts(type = "number")]
    pub id: GameId,
    pub name: String,
    /// Label of the emulator command; `None` for a store game.
    pub emulator: Option<String>,
    /// `%RUNINBACKGROUND%`: the interface stays active.
    pub background: bool,
    /// Messages of the game-start scripts.
    pub messages: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Ended {
    #[ts(type = "number")]
    pub id: GameId,
    pub name: String,
    pub emulator: Option<String>,
    #[ts(type = "number")]
    pub duration_s: i64,
    /// Total play time of the game.
    #[ts(type = "number")]
    pub playtime_s: i64,
    pub exit_code: Option<i32>,
    /// Closed by itself within 3 s: the launch error screen opens.
    pub quick_exit: bool,
    pub log_tail: Vec<String>,
    pub log_path: Option<String>,
    /// Messages of the game-end scripts.
    pub messages: Vec<String>,
    pub alternatives: Vec<String>,
}

fn script_env(t: &Target, label: Option<&str>) -> Vec<(String, String)> {
    vec![
        ("GU_GAME_ID".into(), t.id.to_string()),
        ("GU_SYSTEM".into(), t.system_id.clone()),
        ("GU_EMULATOR".into(), label.unwrap_or_default().to_string()),
    ]
}

fn game_args(t: &Target) -> GameArgs {
    GameArgs {
        path: t.script_path.clone(),
        name: t.name.clone(),
        system: t.system_id.clone(),
        system_full: t.system_full.clone(),
    }
}

/// A started game, until `wait` returns.
pub struct Running {
    target: Target,
    watch: Option<Watch>,
    intent: Option<IntentSession>,
    session: i64,
    started: Instant,
    emulator: Option<PathBuf>,
    label: Option<String>,
    /// "Close the game" (quick menu, remote client): always closes.
    stop: Arc<AtomicBool>,
    /// The exit combo: left to an emulator that exits by itself on it.
    combo: Arc<AtomicBool>,
}

/// Runs the game-start scripts, starts the game and opens its session.
/// Options of the full screen or window setting added to the emulator command.
fn apply_window(cfg: &PlayConfig, target: &mut Target) {
    let (Some(mode), Plan::Command(r)) = (cfg.window, &mut target.plan) else {
        return;
    };
    let cfg_file = (mode == WindowMode::Windowed)
        .then(|| {
            let ok = std::fs::read_to_string(&cfg.retroarch_window_cfg)
                .is_ok_and(|c| c == RETROARCH_WINDOW_CFG)
                || std::fs::write(&cfg.retroarch_window_cfg, RETROARCH_WINDOW_CFG).is_ok();
            ok.then_some(cfg.retroarch_window_cfg.as_path())
        })
        .flatten();
    window::apply(r, mode, cfg_file);
}

/// Toasts for a preparation report: only what the player must know.
pub fn prepare_messages(r: &gu_emu::Report) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(why) = &r.refused {
        out.push(format!("Réglages de l'émulateur non appliqués : {why}"));
    }
    if !r.errors.is_empty() {
        out.push(format!(
            "Réglages de l'émulateur : {} erreur(s), voir le journal",
            r.errors.len()
        ));
    }
    out
}

/// A Flatpak only opens games in the folders it may see (a Steam Deck's card is not one).
#[cfg(target_os = "linux")]
fn open_game_folder(cfg: &PlayConfig, program: &std::path::Path, game: &std::path::Path) {
    use gu_install::linux::{flatpak_open_folder, CommandRunner};
    let root = cfg.rom_roots.iter().find(|r| game.starts_with(r));
    let folder = root.map(PathBuf::as_path).or_else(|| game.parent());
    let (Some(folder), Some(home)) = (folder, dirs::home_dir()) else {
        return;
    };
    match flatpak_open_folder(&CommandRunner, program, folder, &home) {
        Ok(true) => tracing::info!("{} may now read {}", program.display(), folder.display()),
        Ok(false) => {}
        Err(e) => tracing::warn!("{} for {}: {e}", folder.display(), program.display()),
    }
}

pub fn start(
    lib: &Mutex<Library>,
    cfg: &PlayConfig,
    mut target: Target,
) -> Result<(Running, Started), LaunchFailure> {
    crate::save_state::apply(&mut target, cfg.mode, &cfg.cache_dir, &gu_emu::RealDirs);
    apply_window(cfg, &mut target);
    #[cfg(target_os = "linux")]
    if let Plan::Command(r) = &target.plan {
        open_game_folder(cfg, &r.program, std::path::Path::new(&target.script_path));
    }
    let mut prep_messages = Vec::new();
    if let (Some(_), Plan::Command(r)) = (&cfg.prepare, &target.plan) {
        let game = std::path::Path::new(&target.script_path);
        if let Some(fw) = crate::ps3_firmware::ensure(&r.program, game) {
            tracing::info!("PS3 firmware: {fw:?}");
            prep_messages.extend(crate::ps3_firmware::message(&fw));
        }
    }
    if let (Some(p), Plan::Command(r)) = (&cfg.prepare, &target.plan) {
        if let Some(report) = p.run(
            &r.program,
            &target.system_id,
            std::path::Path::new(&target.script_path),
            target.id,
            false,
        ) {
            for e in &report.errors {
                tracing::warn!("prepare: {e}");
            }
            prep_messages = prepare_messages(&report);
            if let Some(id) = &report.ask {
                let name = gu_emu::by_id(id).map(|d| d.name).unwrap_or(id.as_str());
                prep_messages.push(format!(
                    "« GameUnite peut régler les manettes de {name} : Réglages › Émulateurs »"
                ));
                p.mark_asked(id);
            }
        }
    }
    let (id, name) = (target.id, target.name.clone());
    let fail = move |kind, msg: String| LaunchFailure::new(id, &name, kind, msg);
    let (label, emulator, background) = match &target.plan {
        Plan::Command(r) => (
            r.label.clone(),
            Some(r.program.clone()),
            r.run_in_background,
        ),
        Plan::Intent(spec) => (Some(spec.package.clone()), None, false),
        Plan::Store { .. } => (None, None, false),
        Plan::Remote { .. } => {
            return Err(fail(
                FailureKind::Failed,
                "a remote game opens a stream, not a process".into(),
            ))
        }
    };
    let pre = gu_events::run(
        &cfg.scripts_dir,
        Event::GameStart,
        Some(&game_args(&target)),
        &script_env(&target, label.as_deref()),
        cfg.script_timeout,
    );
    if let Some(msg) = pre.blocked.clone() {
        return Err(fail(FailureKind::Blocked, msg));
    }
    // From here the game-start scripts have run: a failure runs the game-end scripts too, so
    // what they set up (game mode, paused sync…) is undone.
    let undo = |f: LaunchFailure| {
        let mut env = script_env(&target, label.as_deref());
        env.push(("GU_PLAYTIME_S".into(), "0".into()));
        gu_events::run(
            &cfg.scripts_dir,
            Event::GameEnd,
            Some(&game_args(&target)),
            &env,
            cfg.script_timeout,
        );
        f
    };
    let mut intent = None;
    let watch = match &target.plan {
        Plan::Command(r) => Some(Watch::Process(Tracked::spawn(r).map_err(|e| {
            undo(fail(
                FailureKind::Failed,
                format!("starting {}: {e}", r.program.display()),
            ))
        })?)),
        Plan::Intent(spec) => {
            let host = cfg.intent_host.as_deref().ok_or_else(|| {
                undo(fail(
                    FailureKind::Failed,
                    "Android intents are not available on this platform".into(),
                ))
            })?;
            intent = Some(
                IntentSession::start(host, spec).map_err(|e| undo(fail(FailureKind::Failed, e)))?,
            );
            None
        }
        Plan::Store { uri, install_dir } => {
            if let Some(app) = uri.strip_prefix("legendary:") {
                let exe = cfg.legendary.as_ref().ok_or_else(|| {
                    undo(fail(
                        FailureKind::Failed,
                        "Legendary is not installed (Réglages › Magasins)".into(),
                    ))
                })?;
                let mut c = std::process::Command::new(exe);
                c.args(["launch", app])
                    .env("LEGENDARY_CONFIG_PATH", &cfg.legendary_config);
                #[cfg(windows)]
                {
                    use std::os::windows::process::CommandExt;
                    c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
                }
                c.spawn().map_err(|e| {
                    undo(fail(
                        FailureKind::Failed,
                        format!("starting Legendary: {e}"),
                    ))
                })?;
            } else if let Some(spec) = gu_pcgames::parse_exec_uri(uri) {
                start_program(&spec).map_err(|e| {
                    undo(fail(
                        FailureKind::Failed,
                        format!("starting {}: {e}", spec.program.display()),
                    ))
                })?;
            } else {
                open_uri(uri)
                    .map_err(|e| undo(fail(FailureKind::Failed, format!("opening {uri}: {e}"))))?;
            }
            install_dir
                .clone()
                .map(|d| Watch::folder(d, cfg.appear_timeout))
        }
        Plan::Remote { .. } => None,
    };
    let now = gu_core::time::now();
    let session = locked(lib)
        .session_start(target.id, label.as_deref(), now)
        .map_err(|e| undo(fail(FailureKind::Failed, e.to_string())))?;
    let started = Started {
        id: target.id,
        name: target.name.clone(),
        emulator: label.clone(),
        background,
        messages: prep_messages.into_iter().chain(pre.toasts()).collect(),
    };
    Ok((
        Running {
            target,
            watch,
            intent,
            session,
            started: Instant::now(),
            emulator,
            label,
            stop: Arc::new(AtomicBool::new(false)),
            combo: Arc::new(AtomicBool::new(false)),
        },
        started,
    ))
}

impl Running {
    pub fn id(&self) -> GameId {
        self.target.id
    }

    /// Database session opened by this launch (closed by `wait`).
    pub fn session(&self) -> i64 {
        self.session
    }

    /// Set it ("Close the game") to close the game: its windows first, then its processes.
    pub fn stop_flag(&self) -> Arc<AtomicBool> {
        self.stop.clone()
    }

    /// Set it (exit combo) to close the game, unless its emulator exits by itself on the combo
    /// (`launch.selfExitEmulators`, RetroArch by default): closing it too would skip its save.
    pub fn combo_flag(&self) -> Arc<AtomicBool> {
        self.combo.clone()
    }

    /// Android: the signal the app state sets when the app comes back to the front.
    pub fn intent_signal(&self) -> Option<Arc<crate::android::IntentSignal>> {
        self.intent.as_ref().map(IntentSession::signal)
    }

    /// Android: the RetroArch core this game was sent to.
    pub fn retroarch_core(&self) -> Option<String> {
        let Plan::Intent(spec) = &self.target.plan else {
            return None;
        };
        let gu_launcher::Extra::Str(path) = spec.extras.get("LIBRETRO")? else {
            return None;
        };
        let file = path.rsplit('/').next()?;
        Some(file.trim_end_matches("_libretro_android.so").to_string())
    }

    fn exits_by_itself(&self, cfg: &PlayConfig) -> bool {
        let Some(exe) = &self.emulator else {
            return false;
        };
        let stem = exe
            .file_stem()
            .map(|s| s.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        cfg.self_exit.iter().any(|k| stem.starts_with(k.as_str()))
    }

    /// Waits for the end of the game, records the session and runs the game-end scripts.
    /// `alternatives(used label)` is called only after a quick exit.
    pub fn wait(
        mut self,
        lib: &Mutex<Library>,
        cfg: &PlayConfig,
        alternatives: impl FnOnce(Option<&str>) -> Vec<String>,
    ) -> Ended {
        if self.intent.is_some() {
            return self.wait_intent(lib, cfg);
        }
        let grace = match self.target.plan {
            Plan::Store { .. } => cfg.pc_close_grace,
            Plan::Command(_) | Plan::Intent(_) | Plan::Remote { .. } => cfg.close_grace,
        };
        let self_exit = self.exits_by_itself(cfg);
        let mut stopping: Option<Instant> = None;
        let mut killed = false;
        let mut next_poll = Instant::now();
        let status = loop {
            let Some(watch) = self.watch.as_mut() else {
                break Status::NeverStarted;
            };
            if stopping.is_none() {
                let asked = self.stop.swap(false, Ordering::SeqCst);
                let combo = self.combo.swap(false, Ordering::SeqCst) && !self_exit;
                if asked || combo {
                    watch.close();
                    stopping = Some(Instant::now());
                }
            }
            if let Some(t) = stopping {
                if !killed && t.elapsed() >= grace {
                    watch.kill();
                    killed = true;
                }
            }
            if Instant::now() >= next_poll {
                match watch.status() {
                    Status::Running => {}
                    s => break s,
                }
                next_poll = Instant::now()
                    + if stopping.is_some() {
                        Duration::from_millis(200)
                    } else {
                        cfg.poll
                    };
            }
            std::thread::sleep(Duration::from_millis(100));
        };
        let exit_code = match status {
            Status::Ended { exit_code } => exit_code,
            _ => None,
        };
        let elapsed = self.started.elapsed();
        let count = cfg.track_playtime && !matches!(status, Status::NeverStarted);
        let totals = locked(lib)
            .session_end(self.session, gu_core::time::now(), exit_code, count)
            .ok();
        let quick = matches!(self.target.plan, Plan::Command(_))
            && stopping.is_none()
            && elapsed < cfg.quick_exit;
        let (log_tail, log_path) = match (&self.emulator, quick) {
            (Some(exe), true) => match find_log(&cfg.logs, exe) {
                Some(p) => (tail(&p, 12), Some(p.to_string_lossy().into_owned())),
                None => (Vec::new(), None),
            },
            _ => (Vec::new(), None),
        };
        let alternatives = if quick {
            alternatives(self.label.as_deref())
        } else {
            Vec::new()
        };
        let duration = totals.map(|t| t.duration_s).unwrap_or(0);
        let mut env = script_env(&self.target, self.label.as_deref());
        env.push(("GU_PLAYTIME_S".into(), duration.to_string()));
        let post = gu_events::run(
            &cfg.scripts_dir,
            Event::GameEnd,
            Some(&game_args(&self.target)),
            &env,
            cfg.script_timeout,
        );
        Ended {
            id: self.target.id,
            name: self.target.name.clone(),
            emulator: self.label.clone(),
            duration_s: duration,
            playtime_s: totals.map(|t| t.playtime_s).unwrap_or(0),
            exit_code,
            quick_exit: quick,
            log_tail,
            log_path,
            messages: post.toasts(),
            alternatives,
        }
    }

    /// Android: blocks until the app resumes, then counts the interval (or usage stats).
    fn wait_intent(mut self, lib: &Mutex<Library>, cfg: &PlayConfig) -> Ended {
        let session = self.intent.take().expect("an intent session");
        session.wait();
        let now = gu_core::time::now();
        let end = session.outcome(cfg.intent_host.as_deref(), session.elapsed(), now);
        let quick = end == IntentEnd::ClosedRightAway;
        let expected = match end {
            IntentEnd::ClosedRightAway => 0,
            IntentEnd::Played { duration_s } => duration_s,
        };
        let count = cfg.track_playtime && !quick;
        let totals = locked(lib)
            .session_end_with_duration(self.session, now, None, Some(expected), count)
            .ok();
        let duration = totals.map(|t| t.duration_s).unwrap_or(expected);
        let mut env = script_env(&self.target, self.label.as_deref());
        env.push(("GU_PLAYTIME_S".into(), duration.to_string()));
        let post = gu_events::run(
            &cfg.scripts_dir,
            Event::GameEnd,
            Some(&game_args(&self.target)),
            &env,
            cfg.script_timeout,
        );
        Ended {
            id: self.target.id,
            name: self.target.name.clone(),
            emulator: self.label.clone(),
            duration_s: duration,
            playtime_s: totals.map(|t| t.playtime_s).unwrap_or(0),
            exit_code: None,
            quick_exit: quick,
            log_tail: Vec::new(),
            log_path: None,
            messages: post.toasts(),
            alternatives: Vec::new(),
        }
    }
}

/// Starts a program of an `exec:` launch URI (Riot Client, Prism Launcher, a game added by
/// hand). A macOS `.app` bundle opens through `open`, its arguments after `--args`. The working
/// folder is the chosen one, else the program's own (many games load their files from there).
fn start_program(spec: &gu_pcgames::ExecSpec) -> std::io::Result<()> {
    let (program, args) = (spec.program.as_path(), spec.args.as_slice());
    let mut c = if cfg!(target_os = "macos") && program.extension().is_some_and(|e| e == "app") {
        let mut c = std::process::Command::new("open");
        c.arg("-a").arg(program);
        if !args.is_empty() {
            c.arg("--args");
        }
        c
    } else {
        std::process::Command::new(program)
    };
    c.args(args);
    if let Some(dir) = spec
        .dir
        .as_deref()
        .or_else(|| program.parent())
        .filter(|d| d.is_dir())
    {
        c.current_dir(dir);
    }
    match c.spawn() {
        // The program asks for administrator rights: Windows shows its question.
        #[cfg(windows)]
        Err(e) if e.raw_os_error() == Some(740) => {
            let dir = spec.dir.as_deref().or_else(|| program.parent());
            gu_launcher::spawn::open_elevated(program, args, dir)
        }
        r => r.map(|_| ()),
    }
}

#[cfg(test)]
mod prepare_tests {
    use super::*;

    #[test]
    fn an_intent_that_needs_a_path_explains_it() {
        let error = anyhow::anyhow!(gu_launcher::IntentError::NeedsFilePath)
            .context("snes/A.zip with \"ePSXe\"");
        let failure = LaunchFailure::from_error(1, "A", &error);
        assert_eq!(failure.kind, FailureKind::NeedsPath);
    }

    #[test]
    fn prepare_messages_are_toasted_and_never_block() {
        let msgs = prepare_messages(&gu_emu::Report {
            refused: Some("PCSX2 is running".into()),
            ..Default::default()
        });
        assert_eq!(
            msgs,
            vec!["Réglages de l'émulateur non appliqués : PCSX2 is running".to_string()]
        );
        let msgs = prepare_messages(&gu_emu::Report {
            by_hand: vec![gu_emu::Change {
                role: "main".into(),
                key: "k".into(),
                from: None,
                to: None,
                reason: String::new(),
            }],
            ..Default::default()
        });
        assert!(msgs.is_empty(), "hand changes are normal: no toast");
    }
}
