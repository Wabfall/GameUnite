//! settings.json: its values and what a change sets off, the modes and their code, About.

use super::*;
use crate::events::{
    About, EventScripts, ModeChange, ModeView, ScriptReport, SettingsChanged, UiSettings,
};
use anyhow::{anyhow, bail};
use gu_app::credentials::Secrets;
use gu_app::modes::{self, valid_code, CodeCheck};
use gu_app::settings::{save_settings, Settings, UiMode};
use gu_app::settings_edit::{apply_setting, reset, Effect};
use gu_events::Event;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

impl AppState {
    pub fn settings(&self) -> Settings {
        self.settings
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    pub fn ui_settings(&self) -> UiSettings {
        let s = self.settings();
        UiSettings {
            language: s.language,
            nintendo_confirm_east: s.input.nintendo_confirm_east,
            start_hidden: self.playing.start_hidden.load(Ordering::SeqCst),
            pause_interface: s.launch.pause_interface,
            mode: s.interface.mode.as_str().into(),
            screensaver_delay_min: s.screensaver.delay_min,
            show_hidden_games: s.library.show_hidden_games,
        }
    }

    /// Changes settings and forgets the cached sources (roots, systems, aliases).
    pub(crate) fn change_settings(
        &self,
        f: impl FnOnce(&mut Settings),
    ) -> anyhow::Result<Settings> {
        self.require_full()?;
        let next = self.update_settings(f)?;
        *locked(&self.sources) = None;
        Ok(next)
    }

    /// Edits are refused in Kiosk and Kid modes.
    pub(crate) fn require_full(&self) -> anyhow::Result<()> {
        if self.settings().interface.mode != UiMode::Full {
            anyhow::bail!("mode_locked");
        }
        Ok(())
    }

    /// Changes `settings.json` (saved first, then used).
    pub(super) fn update_settings(
        &self,
        f: impl FnOnce(&mut Settings),
    ) -> anyhow::Result<Settings> {
        let mut guard = self.settings.write().unwrap_or_else(|e| e.into_inner());
        let mut next = guard.clone();
        f(&mut next);
        save_settings(&self.paths.settings_path(), &next)?;
        *guard = next.clone();
        self.scraping.engine_stale.store(true, Ordering::SeqCst);
        Ok(next)
    }

    pub fn mode_view(&self) -> ModeView {
        let s = self.settings();
        ModeView {
            mode: s.interface.mode.as_str().into(),
            has_code: !s.interface.code.is_empty(),
            locked_s: locked(&self.gate).locked_for(Instant::now()).unwrap_or(0),
        }
    }

    /// Leaving Kiosk or Kid mode needs the code; entering one without a code sets it.
    pub fn set_mode(&self, mode: UiMode, code: Option<Vec<String>>) -> anyhow::Result<ModeChange> {
        let s = self.settings();
        if s.interface.mode == mode {
            return Ok(ModeChange::Ok);
        }
        if s.interface.mode != UiMode::Full && !s.interface.code.is_empty() {
            let Some(given) = code.as_deref() else {
                return Ok(ModeChange::CodeRequired);
            };
            match locked(&self.gate).check(&s.interface.code, given, Instant::now()) {
                CodeCheck::Ok => {}
                CodeCheck::Wrong { left } => return Ok(ModeChange::Wrong { left }),
                CodeCheck::Locked { seconds } => return Ok(ModeChange::Locked { seconds }),
            }
        }
        let mut new_code = None;
        if mode != UiMode::Full && s.interface.code.is_empty() {
            match code {
                Some(c) if valid_code(&c) => new_code = Some(c),
                _ => return Ok(ModeChange::NewCode),
            }
        }
        let next = self.update_settings(|st| {
            st.interface.mode = mode;
            if let Some(c) = new_code {
                st.interface.code = c;
            }
        })?;
        self.restrict(modes::restriction(&next));
        tracing::info!("mode: {}", mode.as_str());
        Ok(ModeChange::Ok)
    }

    /// A new code (Full mode only).
    pub fn set_code(&self, code: Vec<String>) -> anyhow::Result<()> {
        self.require_full()?;
        if !valid_code(&code) {
            anyhow::bail!("code_invalid");
        }
        self.update_settings(|s| s.interface.code = code)?;
        Ok(())
    }

    /// "Start with Windows" follows the setting; also at startup (the executable may have moved).
    /// Android has its own way (the home app).
    #[cfg(not(desktop))]
    pub fn sync_autostart(&self) {}

    /// "Start with Windows" follows the setting; also at startup (the executable may have moved).
    #[cfg(desktop)]
    pub fn sync_autostart(&self) {
        // A test library never touches the user's start entry.
        if std::env::var_os(gu_core::paths::DATA_DIR_ENV).is_some_and(|d| !d.is_empty()) {
            return;
        }
        #[cfg(windows)]
        {
            let want = self.settings().interface.start_with_windows;
            let r = std::env::current_exe().and_then(|exe| {
                gu_app::autostart::sync(&gu_app::autostart::UserRunKey, want, &exe)
            });
            if let Err(e) = r {
                tracing::warn!("start with Windows: {e}");
            }
        }
        #[cfg(target_os = "macos")]
        {
            let want = self.settings().interface.start_with_windows;
            if let Err(e) = gu_app::autostart::sync_login(&gu_app::autostart::AppLoginItem, want) {
                tracing::warn!("start with macOS: {e}");
            }
        }
        #[cfg(target_os = "linux")]
        {
            let want = self.settings().interface.start_with_windows;
            match gu_app::autostart::XdgAutostart::for_current_exe() {
                Some(item) => {
                    if let Err(e) = gu_app::autostart::sync_login(&item, want) {
                        tracing::warn!("start with Linux: {e}");
                    }
                }
                None => tracing::warn!("start with Linux: no config folder or executable"),
            }
        }
    }

    /// Redoes what a change needs; true when an import must run.
    pub(super) fn apply_effects(&self, effects: &[Effect]) -> bool {
        let mut reimport = false;
        for e in effects {
            match e {
                Effect::Input => self.apply_input(),
                Effect::Autostart => self.sync_autostart(),
                Effect::Restriction => self.restrict(modes::restriction(&self.settings())),
                Effect::Reimport => {
                    *locked(&self.sources) = None;
                    reimport = true;
                }
                // The commands call `remote::sync` once the settings are saved.
                Effect::Remote => {}
            }
        }
        reimport
    }

    /// One setting by its path in `settings.json` (Full mode only).
    pub fn settings_set(
        &self,
        path: &str,
        value: serde_json::Value,
    ) -> anyhow::Result<SettingsChanged> {
        self.require_full()?;
        let (next, effects) =
            apply_setting(&self.settings(), path, value).map_err(anyhow::Error::msg)?;
        let saved = self.update_settings(|s| *s = next)?;
        self.platform
            .secrets
            .set_file_fallback(saved.secrets.allow_file_fallback);
        let reimport = self.apply_effects(&effects);
        tracing::info!("setting {path} changed");
        Ok(SettingsChanged {
            settings: saved,
            reimport,
        })
    }

    /// Default settings, mode and code kept.
    pub fn settings_reset(&self) -> anyhow::Result<SettingsChanged> {
        self.require_full()?;
        let saved = self.update_settings(|s| {
            let r = reset(s);
            *s = r;
        })?;
        self.platform
            .secrets
            .set_file_fallback(saved.secrets.allow_file_fallback);
        let reimport = self.apply_effects(&[
            Effect::Input,
            Effect::Autostart,
            Effect::Restriction,
            Effect::Reimport,
        ]);
        Ok(SettingsChanged {
            settings: saved,
            reimport,
        })
    }

    /// Opens a folder shown by `system_files` (and nothing else).
    pub fn open_path(&self, path: &str) -> anyhow::Result<()> {
        let allowed = self
            .system_files()?
            .iter()
            .filter_map(|l| l.folder.as_deref())
            .any(|folder| folder == path);
        if !allowed {
            bail!("unknown folder {path}");
        }
        gu_launcher::open_uri(path)?;
        Ok(())
    }

    pub fn event_scripts(&self) -> Vec<EventScripts> {
        let root = self.paths.scripts_dir();
        Event::ALL
            .iter()
            .map(|e| EventScripts {
                event: e.dir_name().into(),
                scripts: gu_events::scripts(&root, *e)
                    .iter()
                    .filter_map(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
                    .collect(),
            })
            .collect()
    }

    /// Runs the scripts of an event now, without a game (`GU_TEST=1`).
    pub fn test_event(&self, name: &str) -> anyhow::Result<Vec<ScriptReport>> {
        self.require_full()?;
        let ev = Event::parse(name).ok_or_else(|| anyhow!("unknown event {name}"))?;
        let timeout = Duration::from_secs(self.settings().events.timeout_s);
        let env = [("GU_TEST".to_string(), "1".to_string())];
        let out = gu_events::run(&self.paths.scripts_dir(), ev, None, &env, timeout);
        Ok(out
            .runs
            .into_iter()
            .map(|r| ScriptReport {
                script: r
                    .script
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                exit_code: r.exit_code,
                timed_out: r.timed_out,
                error: r.error,
                toasts: r.toasts,
            })
            .collect())
    }

    pub fn about(&self) -> About {
        let u = self.settings().updates;
        About {
            version: env!("CARGO_PKG_VERSION").into(),
            config_dir: self.paths.config_dir.display().to_string(),
            log_dir: self.paths.log_dir.display().to_string(),
            portable: self.paths.portable,
            // Android reads the GitHub release directly (A3.3), without an updater endpoint.
            updates_ready: cfg!(target_os = "android") || u.enabled,
        }
    }

    /// `config`, `logs`, `scripts` or `themes`, created when missing.
    pub fn folder(&self, which: &str) -> anyhow::Result<PathBuf> {
        let p = match which {
            "config" => self.paths.config_dir.clone(),
            "logs" => self.paths.log_dir.clone(),
            "scripts" => self.paths.scripts_dir(),
            "themes" => self.paths.themes_dir(),
            _ => bail!("unknown folder {which}"),
        };
        std::fs::create_dir_all(&p)?;
        Ok(p)
    }
}
