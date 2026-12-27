//! The emulators: found, installed, updated, and what GameUnite may set in them.

use super::*;
use anyhow::{anyhow, bail};
use gu_scraper::http::Http;
use std::path::Path;
use std::sync::mpsc;

impl AppState {
    pub fn queue_install(&self, job: InstallJob) {
        let mut q = locked(&self.installs.jobs);
        if !q.contains(&job) {
            q.push_back(job);
        }
        drop(q);
        if let Some(w) = locked(&self.installs.waker).as_ref() {
            let _ = w.send(());
        }
    }

    /// Names of the emulators waiting for the permission, once per new request.
    pub fn installs_to_allow(&self) -> Option<Vec<String>> {
        let mut waiting = locked(&self.installs.waiting);
        if waiting.told || waiting.jobs.is_empty() {
            return None;
        }
        waiting.told = true;
        Some(waiting.jobs.iter().map(InstallJob::name).collect())
    }

    /// Back in GameUnite: the installs that waited for the permission start if it was given.
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    pub fn resume_waiting_installs(&self) {
        if !self.android_install_host().is_some_and(|h| h.can_install()) {
            return;
        }
        let jobs = std::mem::take(&mut locked(&self.installs.waiting).jobs);
        for job in jobs {
            self.queue_install(job);
        }
    }

    /// Android: remembers (or forgets) that RetroArch has this core.
    pub fn set_retroarch_core(&self, core: &str, there: bool) -> anyhow::Result<()> {
        self.update_settings(|s| {
            let list = &mut s.emulators.retroarch_cores;
            list.retain(|c| c != core);
            if there {
                list.push(core.to_string());
            }
        })?;
        *locked(&self.sources) = None;
        Ok(())
    }

    pub fn drop_waiting_installs(&self) {
        *locked(&self.installs.waiting) = WaitingInstalls::default();
    }

    /// Installs an emulator the way of this system. Android: its best official channel.
    pub fn install_emulator(&self, id: String) -> anyhow::Result<()> {
        if !cfg!(target_os = "android") {
            self.queue_install(InstallJob::Install { id });
            return Ok(());
        }
        let channel = gu_app::emulators::catalog()
            .entry(&id)
            .and_then(gu_install::android::best_channel)
            .ok_or_else(|| anyhow!("{id} has no official Android app"))?;
        self.queue_install(InstallJob::Android {
            id,
            channel: channel.to_string(),
        });
        Ok(())
    }

    pub fn install_progress(&self) -> InstallProgress {
        locked(&self.installs.status)
            .clone()
            .with_queued(locked(&self.installs.jobs).len() as u32)
    }

    /// The next job, unless a game runs: installs never compete with a game.
    pub fn next_install_job(&self) -> Option<InstallJob> {
        if self.in_game() {
            return None;
        }
        locked(&self.installs.jobs).pop_front()
    }

    pub fn set_install_waker(&self, tx: mpsc::Sender<()>) {
        *locked(&self.installs.waker) = Some(tx);
    }

    pub fn set_install_current(&self, job: Option<InstallJob>) {
        let mut st = locked(&self.installs.status);
        st.job = job;
        st.fraction = None;
    }

    pub fn set_install_fraction(&self, fraction: Option<f32>) {
        locked(&self.installs.status).fraction = fraction;
    }

    pub fn finish_install(&self, error: Option<String>) {
        let mut st = locked(&self.installs.status);
        st.job = None;
        st.fraction = None;
        st.last_error = error;
    }

    pub fn run_install_job(&self, job: &InstallJob) -> anyhow::Result<()> {
        let http = gu_http::ReqwestHttp::new().map_err(anyhow::Error::msg)?;
        // Read before: an update keeps the player's choice, a new install becomes it.
        let new = match job {
            InstallJob::Install { id } | InstallJob::Guided { id, .. } => {
                let had = gu_app::emulators::installed(&self.paths);
                (!had.emulators.contains_key(id)).then_some(id.as_str())
            }
            _ => None,
        };
        match job {
            InstallJob::Install { id } => gu_app::emulators::install_now(&self.paths, &http, id),
            InstallJob::Uninstall { id, keep_data } => {
                gu_app::emulators::uninstall_now(&self.paths, id, *keep_data)
            }
            InstallJob::Guided { id, since } => {
                gu_app::emulators::guided_now(&self.paths, id, *since)
            }
            InstallJob::Core { core } => {
                gu_app::emulators::install_core_now(&self.sources(), &http, core)
            }
            InstallJob::Android { id, channel } => self.run_android_install(&http, id, channel),
        }?;
        self.after_install(job, new)
    }

    /// The new install (or its absence) is what the next launch uses, without a restart.
    pub(super) fn after_install(&self, job: &InstallJob, new: Option<&str>) -> anyhow::Result<()> {
        if matches!(job, InstallJob::Android { .. } | InstallJob::Core { .. }) {
            return Ok(());
        }
        if let Some(id) = new.filter(|id| self.settings().emulators.paths.contains_key(*id)) {
            self.update_settings(|s| {
                s.emulators.paths.remove(id);
            })?;
        }
        *locked(&self.sources) = None;
        self.run_discovery().map(|_| ())
    }

    /// Android: downloads and checks the official APK, or opens the Play Store or F-Droid page.
    pub(super) fn run_android_install(
        &self,
        http: &dyn Http,
        id: &str,
        channel: &str,
    ) -> anyhow::Result<()> {
        let entry = gu_app::emulators::catalog()
            .entry(id)
            .cloned()
            .ok_or_else(|| anyhow!("{id} is not in the catalogue"))?;
        let host = self
            .android_install_host()
            .ok_or_else(|| anyhow!("Android installs are not available on this platform"))?;
        let downloads = self.paths.emulators_dir().join("_telechargements");
        let start = gu_install::android::run(http, host.as_ref(), &entry, channel, &downloads)?;
        if start == gu_install::android::AndroidInstallStart::NeedsPermission {
            let mut waiting = locked(&self.installs.waiting);
            let job = InstallJob::Android {
                id: id.to_string(),
                channel: channel.to_string(),
            };
            if !waiting.jobs.contains(&job) {
                waiting.jobs.push(job);
                waiting.told = false;
            }
        }
        Ok(())
    }

    /// S2: the cache is missing or older than a week.
    pub fn discovery_stale(&self) -> bool {
        let now = gu_core::time::now();
        gu_app::discover::load(&self.paths.emulators_config_dir())
            .is_none_or(|f| now - f.at > 7 * 86_400)
    }

    /// S2: finds the emulators already on the machine and refreshes the rules.
    pub fn run_discovery(&self) -> anyhow::Result<usize> {
        let src = self.sources();
        let found = gu_app::discover::run(&self.paths, &self.settings(), &src.rules, src.espath());
        let n = found.candidates.len();
        gu_app::discover::save(&self.paths.emulators_config_dir(), &found)?;
        *locked(&self.sources) = None;
        Ok(n)
    }

    /// S2: the start-up run, only when the cache is stale.
    pub fn refresh_discovery_if_stale(&self) -> anyhow::Result<Option<usize>> {
        if !self.discovery_stale() {
            return Ok(None);
        }
        self.run_discovery().map(Some)
    }

    /// S2: the user's install for one emulator (`None`: back to the recommendation).
    pub fn choose_emulator_path(&self, id: &str, path: Option<&Path>) -> anyhow::Result<()> {
        self.require_full()?;
        self.update_settings(|s| match path {
            Some(p) => {
                s.emulators.paths.insert(id.to_string(), p.to_path_buf());
            }
            None => {
                s.emulators.paths.remove(id);
            }
        })?;
        *locked(&self.sources) = None;
        Ok(())
    }

    /// S2: one more folder to search, then a new discovery.
    pub fn add_emulator_dir(&self, path: &Path) -> anyhow::Result<usize> {
        self.require_full()?;
        if !path.is_dir() {
            anyhow::bail!("not a folder: {}", path.display());
        }
        self.update_settings(|s| {
            if !s.emulators.extra_dirs.iter().any(|d| d == path) {
                s.emulators.extra_dirs.push(path.to_path_buf());
            }
        })?;
        self.run_discovery()
    }

    /// Réglages › Émulateurs: every catalogued emulator, with the systems that have games.
    /// Newer releases of the installed emulators (once a day unless `force`).
    pub fn check_emulator_updates(
        &self,
        force: bool,
    ) -> anyhow::Result<Vec<gu_app::emulators::EmulatorUpdate>> {
        let http = self.http()?;
        gu_app::emulators::check_updates(&self.paths, http.as_ref(), force)
    }

    /// Queues the update of every installed emulator that has one; returns how many.
    pub fn update_all_emulators(&self) -> usize {
        let list = gu_app::emulators::updates(&self.paths);
        for u in &list {
            self.queue_install(InstallJob::Install { id: u.id.clone() });
        }
        list.len()
    }

    pub fn emulator_rows(&self) -> anyhow::Result<Vec<gu_app::emulators::EmulatorRow>> {
        let systems: Vec<String> = self
            .systems()?
            .into_iter()
            .filter(|s| s.game_count > 0)
            .map(|s| s.id)
            .collect();
        Ok(gu_app::emulators::rows(
            &self.paths,
            &self.sources(),
            &systems,
            self.host_env().as_ref(),
        ))
    }

    /// Turns a domain of an emulator on or off (Full mode only).
    pub fn set_emulator_domain(&self, id: &str, domain: &str, on: bool) -> anyhow::Result<()> {
        self.require_full()?;
        let p = gu_app::prepare::Preparer::from_paths(&self.paths, Vec::new());
        let mut state = p.state();
        let m = state.emulators.entry(id.to_string()).or_default();
        match domain {
            "pads" => m.pads = on,
            "quality" => m.quality = on,
            "cheevos" => m.cheevos = on,
            _ => bail!("unknown domain {domain}"),
        }
        m.asked = true;
        p.save_state(&state)?;
        Ok(())
    }

    /// `--release` from the interface: finds the executable and gives back the report text.
    pub fn release_emulator(&self, id: &str) -> anyhow::Result<String> {
        self.require_full()?;
        let src = self.sources();
        let exe = gu_app::emulators::present(&src, self.host_env().as_ref())
            .remove(id)
            .ok_or_else(|| anyhow!("{id} was not found"))?;
        let p = gu_app::prepare::Preparer::from_paths(&self.paths, Vec::new());
        let report = p.release(id, None, &exe)?;
        Ok(gu_app::prepare::report_text(&report))
    }

    pub fn system_files(&self) -> anyhow::Result<Vec<gu_app::emulators::BiosLine>> {
        if cfg!(target_os = "android") {
            let local = self.local_systems().unwrap_or_default();
            let systems: Vec<String> = self
                .systems()?
                .into_iter()
                .filter(|s| s.game_count > 0 && local.contains(&s.id))
                .map(|s| s.id)
                .collect();
            return Ok(gu_app::emulators::bios_lines_android(&systems));
        }
        let s = self.settings();
        Ok(gu_app::emulators::bios_lines(
            &self.paths,
            &s,
            &self.home,
            None,
        ))
    }

    /// Copies recognised system files from `from`; returns `"<system>: <name>"` lines.
    pub fn import_system_files(&self, from: &std::path::Path) -> anyhow::Result<Vec<String>> {
        self.require_full()?;
        let s = self.settings();
        Ok(gu_app::emulators::bios_import_lines(
            &self.paths,
            &s,
            &self.home,
            from,
        ))
    }
}
