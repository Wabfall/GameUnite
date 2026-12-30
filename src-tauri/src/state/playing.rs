//! Starting a game, following it and closing it; what a game is started with.

use super::*;
use anyhow::anyhow;
use gu_app::cli::{launch_target, CliCommand};
use gu_app::pipeline::{load_sources_with, Sources};
use gu_app::play::{self, Ended, FailureKind, LaunchFailure, PlayConfig, Running, Started};
use gu_app::resolve::{self, EmulatorChoice};
use gu_core::GameId;
use gu_events::{Event, Outcome};
use gu_library::GameQuality;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

impl AppState {
    /// The consoles, the emulators and the folders, read once and kept until something changes.
    pub fn sources(&self) -> Arc<Sources> {
        locked(&self.sources)
            .read
            .get_or_insert_with(|| self.load_sources())
            .clone()
    }

    /// Reads the folders again. The ones read before serve until then: on a network share this
    /// takes a while.
    pub(super) fn read_sources_again(&self) -> Arc<Sources> {
        let before = locked(&self.sources).forgotten;
        let src = self.load_sources();
        let mut cached = locked(&self.sources);
        // Something changed meanwhile: the next one who needs them reads them again.
        if cached.forgotten == before {
            cached.read = Some(src.clone());
        }
        src
    }

    /// A folder, an emulator or a setting changed: the next one who needs them reads them again.
    pub(super) fn forget_sources(&self) {
        let mut cached = locked(&self.sources);
        cached.read = None;
        cached.forgotten += 1;
    }

    fn load_sources(&self) -> Arc<Sources> {
        let settings = self.settings();
        let src = load_sources_with(
            &settings,
            &self.home,
            &self.paths.systems_dir(),
            self.storage(),
        );
        Arc::new(gu_app::emulators::with_all(src, &self.paths, &settings))
    }

    pub fn play_config(&self) -> PlayConfig {
        let mut cfg =
            PlayConfig::from_settings(&self.settings(), &self.paths, self.platform.secrets.clone());
        cfg.intent_host = locked(&self.platform.intent_host).clone();
        cfg
    }

    /// Prepares and starts a game; one at a time. `emulator`: for this launch only.
    pub fn begin(
        &self,
        id: GameId,
        emulator: Option<&str>,
        mode: gu_app::save_state::LaunchMode,
    ) -> Result<(Running, Started), LaunchFailure> {
        let name = self
            .game(id)
            .ok()
            .flatten()
            .map(|d| d.summary.name)
            .unwrap_or_default();
        {
            let lib = locked(&self.lib);
            if lib.restriction().kid_only && !lib.is_visible(id).unwrap_or(false) {
                return Err(LaunchFailure::new(
                    id,
                    &name,
                    FailureKind::Failed,
                    "game_not_allowed",
                ));
            }
        }
        // Held while the game-start scripts run: a second launch waits for the slot.
        let mut active = locked(&self.playing.active);
        if let Some(a) = active.as_ref() {
            return Err(LaunchFailure::new(
                id,
                &name,
                FailureKind::AlreadyRunning,
                a.name.clone(),
            ));
        }
        let src = self.sources();
        let env = self.host_env();
        let target = {
            let lib = locked(&self.lib);
            resolve::prepare(&src, &lib, id, emulator, env.as_ref()).map_err(|e| {
                let mut f = LaunchFailure::from_error(id, &name, &e);
                // A missing core: `message` is the emulator that was tried.
                let tried = matches!(f.kind, FailureKind::CoreMissing | FailureKind::CoreUnknown)
                    .then(|| f.message.clone());
                f.alternatives =
                    resolve::alternatives(&src, &lib, id, tried.as_deref(), env.as_ref());
                f
            })?
        };
        let mut cfg = self.play_config();
        cfg.mode = mode;
        let (running, started) = play::start(&self.lib, &cfg, target)?;
        *active = Some(Active {
            id,
            name: started.name.clone(),
            stop: running.stop_flag(),
            combo: Some(running.combo_flag()),
            session: running.session(),
            count_playtime: cfg.track_playtime,
            started: gu_core::time::now(),
            intent: running.intent_signal(),
        });
        Ok((running, started))
    }

    /// Waits for the game started by `begin`, then frees the slot and wakes the ES-DE writer.
    pub fn finish(&self, running: Running) -> Ended {
        let src = self.sources();
        let env = self.host_env();
        let cfg = self.play_config();
        let id = running.id();
        let core = running.retroarch_core();
        let ended = running.wait(&self.lib, &cfg, |used| {
            let lib = locked(&self.lib);
            resolve::alternatives(&src, &lib, id, used, env.as_ref())
        });
        *locked(&self.playing.last_log) = ended.log_path.as_ref().map(PathBuf::from);
        *locked(&self.playing.last_session) =
            Some((ended.name.clone(), ended.duration_s.max(0) as u64));
        *locked(&self.playing.active) = None;
        self.wake_esde_writer();
        // Back within seconds: the core may not have been there after all, asked again.
        const TOO_SHORT_S: i64 = 20;
        let asked = &self.settings().emulators.retroarch_cores;
        if let Some(core) = core.filter(|c| ended.duration_s < TOO_SHORT_S && asked.contains(c)) {
            if let Err(e) = self.set_retroarch_core(&core, false) {
                tracing::warn!("forgetting the core {core}: {e:#}");
            }
        }
        ended
    }

    /// Quitting GameUnite during a game: close its session now, or its play time is lost.
    pub fn end_active_on_exit(&self) {
        self.close_active(None);
    }

    /// A panic in the game thread: free the slot and close the session.
    pub fn abandon_active(&self) {
        self.close_active(None);
    }

    pub(super) fn close_active(&self, exit_code: Option<i32>) -> bool {
        let Some(active) = locked(&self.playing.active).take() else {
            return false;
        };
        match locked(&self.lib).session_end(
            active.session,
            gu_core::time::now(),
            exit_code,
            active.count_playtime,
        ) {
            Ok(t) => tracing::info!("session of {} closed: {} s", active.name, t.duration_s),
            Err(e) => tracing::warn!("closing the session of {}: {e}", active.name),
        }
        self.wake_esde_writer();
        true
    }

    /// Name of the game running now, if any.
    pub fn running_game(&self) -> Option<(i64, String)> {
        locked(&self.playing.active)
            .as_ref()
            .map(|a| (a.id, a.name.clone()))
    }

    /// `(game name, start)` of the running game.
    pub fn running_info(&self) -> (Option<String>, Option<i64>) {
        match locked(&self.playing.active).as_ref() {
            Some(a) => (Some(a.name.clone()), Some(a.started)),
            None => (None, None),
        }
    }

    pub fn last_session(&self) -> Option<(String, u64)> {
        locked(&self.playing.last_session).clone()
    }

    /// "Close the game" (quick menu, remote client): closes the running game, even under an
    /// emulator that exits by itself on the exit combo. False when no game runs (or one is
    /// still starting).
    pub fn request_stop(&self) -> bool {
        self.raise(|a| &a.stop)
    }

    /// Exit combo: like `request_stop`, but an emulator that exits by itself on the combo
    /// (RetroArch by default) is left to do it.
    #[cfg(desktop)]
    pub fn request_combo_stop(&self) -> bool {
        self.raise(|a| a.combo.as_ref().unwrap_or(&a.stop))
    }

    pub(super) fn raise(&self, flag: impl FnOnce(&Active) -> &Arc<AtomicBool>) -> bool {
        let Ok(active) = self.playing.active.try_lock() else {
            return false;
        };
        match active.as_ref() {
            Some(a) => {
                flag(a).store(true, Ordering::SeqCst);
                true
            }
            None => false,
        }
    }

    /// The state "Continue" would load for this game, if its emulator has one.
    pub fn resume_state(
        &self,
        id: GameId,
    ) -> anyhow::Result<Option<gu_app::save_state::ResumeInfo>> {
        let src = self.sources();
        let env = self.host_env();
        let lib = locked(&self.lib);
        let target = resolve::prepare(&src, &lib, id, None, env.as_ref())?;
        Ok(gu_app::save_state::inspect(&target, &gu_emu::RealDirs))
    }

    pub fn emulator_choice(&self, id: GameId) -> anyhow::Result<Option<EmulatorChoice>> {
        let src = self.sources();
        let env = self.host_env();
        let lib = locked(&self.lib);
        resolve::emulator_choice(&src, &lib, id, env.as_ref())
    }

    pub fn set_game_emulator(&self, id: GameId, label: Option<&str>) -> anyhow::Result<()> {
        self.require_full()?;
        locked(&self.lib).set_game_emulator(id, label)?;
        self.wake_esde_writer();
        Ok(())
    }

    pub fn game_quality(&self, id: GameId) -> anyhow::Result<GameQuality> {
        Ok(locked(&self.lib).game_quality(id)?)
    }

    /// GameUnite only: the ES-DE writer never carries quality preferences.
    pub fn set_game_quality(&self, id: GameId, q: &GameQuality) -> anyhow::Result<()> {
        self.require_full()?;
        Ok(locked(&self.lib).set_game_quality(id, q)?)
    }

    /// Enhancements the game's emulator base offers (no file is written).
    pub fn game_quality_options(
        &self,
        id: GameId,
    ) -> anyhow::Result<gu_app::quality::GameQualityOptions> {
        let src = self.sources();
        let env = self.host_env();
        let lib = locked(&self.lib);
        let t = resolve::prepare(&src, &lib, id, None, env.as_ref())?;
        let resolve::Plan::Command(r) = t.plan else {
            return Ok(gu_app::quality::GameQualityOptions {
                widescreen: false,
                fps60: false,
            });
        };
        let det = gu_emu::detect(&r.program, &gu_emu::RealDirs)
            .ok_or_else(|| anyhow!("{} is not an emulator GameUnite knows", r.program.display()))?;
        Ok(gu_app::quality::game_options_for(
            &det,
            &t.system_id,
            std::path::Path::new(&t.script_path),
            &self.paths.cache_dir.join("quality"),
        ))
    }

    pub fn system_emulator_choice(&self, system: &str) -> anyhow::Result<Option<EmulatorChoice>> {
        let src = self.sources();
        let env = self.host_env();
        let lib = locked(&self.lib);
        resolve::system_emulator_choice(&src, &lib, system, env.as_ref())
    }

    pub fn set_system_emulator(&self, system: &str, label: Option<&str>) -> anyhow::Result<()> {
        self.require_full()?;
        locked(&self.lib).set_system_emulator(system, label)?;
        self.wake_esde_writer();
        Ok(())
    }

    pub fn discs(&self, id: GameId) -> anyhow::Result<Vec<String>> {
        let src = self.sources();
        let lib = locked(&self.lib);
        resolve::discs(&src, &lib, id)
    }

    pub fn set_disc(&self, id: GameId, disc: Option<&str>) -> anyhow::Result<()> {
        self.require_full()?;
        Ok(locked(&self.lib).set_disc_choice(id, disc)?)
    }

    pub fn set_play_from(
        &self,
        id: GameId,
        location: Option<resolve::PlayLocation>,
    ) -> anyhow::Result<()> {
        self.require_full()?;
        let mut lib = locked(&self.lib);
        lib.set_play_from(id, location.map(resolve::PlayLocation::key))?;
        // Of several copies, this one is played, and stands for the game in the lists.
        Ok(lib.choose_copy(id, gu_core::time::now())?)
    }

    pub fn in_game(&self) -> bool {
        locked(&self.playing.active).is_some()
    }

    /// Log of the last game that closed at once (launch error screen).
    pub fn last_log(&self) -> Option<PathBuf> {
        locked(&self.playing.last_log).clone()
    }

    /// Scripts of an event without a game (startup, quit, library-updated).
    pub fn run_event(&self, ev: Event) -> Outcome {
        let timeout = Duration::from_secs(self.settings().events.timeout_s);
        gu_events::run(&self.paths.scripts_dir(), ev, None, &[], timeout)
    }

    /// The game of `--launch` / `--continue`.
    pub fn launch_id_for(&self, cmd: &CliCommand) -> anyhow::Result<GameId> {
        let lib = locked(&self.lib);
        let id = launch_target(&lib, cmd)?;
        // `--launch` and a second instance may name a game the Kid mode hides.
        if lib.restriction().kid_only && !lib.is_visible(id)? {
            anyhow::bail!("game_not_allowed");
        }
        Ok(id)
    }

    /// `--launch` / `--continue` given at startup: the window stays hidden until the game ends.
    #[cfg(desktop)]
    pub fn set_startup(&self, cmd: Option<CliCommand>) {
        self.playing
            .start_hidden
            .store(cmd.is_some(), Ordering::SeqCst);
        *locked(&self.playing.startup) = cmd;
    }

    /// `--hidden`: the window waits for the interface to be asked for (stream session).
    #[cfg(desktop)]
    pub fn set_start_hidden(&self, hidden: bool) {
        self.playing.start_hidden.store(hidden, Ordering::SeqCst);
    }

    pub fn take_startup(&self) -> Option<CliCommand> {
        locked(&self.playing.startup).take()
    }
}
