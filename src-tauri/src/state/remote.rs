//! The paired PCs, seen from both sides: their games here, this library there.

use super::*;
use gu_app::android::IntentSignal;
use gu_app::play::{FailureKind, LaunchFailure};
use gu_app::resolve::{self};
use gu_core::{GameId, MediaKind};
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

impl AppState {
    /// Takes the games of the hosts that are not paired any more out of the library.
    pub fn drop_unpaired_games(&self) {
        let dir = self.paths.config_dir.join("remote");
        let Some(hosts) = gu_app::remote_client::paired_ids(&dir) else {
            return;
        };
        let now = gu_core::time::now();
        match locked(&self.lib).keep_remote_hosts(&hosts, now) {
            Ok(0) => {}
            Ok(n) => tracing::info!("{n} games of hosts not paired any more left the library"),
            Err(e) => tracing::warn!("games of hosts not paired any more: {e:#}"),
        }
    }

    /// Hosts paired from this client: their games enter the library; an unreachable host
    /// changes nothing.
    pub fn sync_remote_hosts(&self) {
        self.drop_unpaired_games();
        let dir = self.paths.config_dir.join("remote");
        let hosts = gu_app::remote_client::load_hosts(&dir);
        if hosts.is_empty() {
            return;
        }
        let now = gu_core::time::now();
        // The library is locked for each write only: held during the downloads, it left the
        // interface without a single game until every image of the host had arrived.
        let mut store = |id: &str, games: &[gu_library::RemoteGame]| {
            let mut lib = locked(&self.lib);
            // Forgotten while its images were on their way.
            if gu_app::remote_client::paired_ids(&dir)
                .is_some_and(|ids| !ids.iter().any(|h| h == id))
            {
                anyhow::bail!("not paired any more");
            }
            Ok(lib.sync_remote(id, games, now)?)
        };
        let networks = self.networks();
        let synced = gu_app::remote_client::sync_hosts(
            &mut store,
            &self.paths.media_dir(),
            &hosts,
            self.platform.secrets.as_ref(),
        );
        for (host, out) in hosts.iter().zip(synced) {
            if let (None, Ok(addr)) = (&out.error, host.socket_addr()) {
                networks.answered(&host.id, addr.ip());
            }
            match out.error {
                Some(e) => tracing::warn!("remote host {}: {e}", out.host),
                None => tracing::info!(
                    "remote host {}: {} added, {} merged, {} updated, {} missing",
                    out.host,
                    out.report.added,
                    out.report.merged,
                    out.report.updated,
                    out.report.missing
                ),
            }
        }
    }

    /// Starts a game on its paired host: no local process, Moonlight fills the slot.
    pub fn begin_remote(
        &self,
        id: GameId,
    ) -> Result<(gu_app::resolve::Target, Arc<AtomicBool>), LaunchFailure> {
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
            resolve::prepare_at(
                &src,
                &lib,
                id,
                None,
                gu_app::resolve::PlayLocation::Remote,
                env.as_ref(),
            )
            .map_err(|e| LaunchFailure::from_error(id, &name, &e))?
        };
        let stop = Arc::new(AtomicBool::new(false));
        // Android: Moonlight is an intent, so `on_app_resumed` must find the session's signal.
        #[cfg(target_os = "android")]
        let intent = Some(Arc::new(IntentSignal::default()));
        #[cfg(not(target_os = "android"))]
        let intent: Option<Arc<IntentSignal>> = None;
        *active = Some(Active {
            id,
            name: target.name.clone(),
            stop: stop.clone(),
            combo: None,
            session: -1,
            count_playtime: false,
            started: gu_core::time::now(),
            intent,
        });
        Ok((target, stop))
    }

    /// The signal that ends the current remote stream when Android resumes this app.
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    pub fn remote_signal(&self) -> Option<Arc<IntentSignal>> {
        locked(&self.playing.active)
            .as_ref()
            .and_then(|active| active.intent.clone())
    }

    /// The remote session ended (or was cancelled): free the game slot.
    pub fn finish_remote(&self) {
        *locked(&self.playing.active) = None;
    }

    /// Games the interface shares with paired clients (Settings › Remote play).
    pub fn shared_items(&self) -> Vec<gu_link::LibraryItem> {
        let settings = self.settings();
        let src = self.sources();
        let env = self.host_env();
        let lib = self.readers.get();
        gu_app::remote_host::shared_items(&lib, &settings.remote, |system| {
            gu_app::resolve::system_emulator_choice(&src, &lib, system, env.as_ref())
                .ok()
                .flatten()
                .is_some_and(|c| c.options.iter().any(|o| o.available))
        })
    }

    /// Media of a game, for the link's image route: only a shared game's own file.
    pub fn shared_media(&self, id: GameId, kind: &str) -> Option<PathBuf> {
        let kind = MediaKind::parse(kind)?;
        let lib = self.readers.get();
        let system = lib.summary(id).ok().flatten()?.system_id;
        if !self.settings().remote.shared_systems.contains(&system) {
            return None;
        }
        lib.media_path(id, kind).ok().flatten()
    }

    /// Stores a play request for the next stream session; refuses an unshared game.
    pub fn request_remote_play(&self, game: &str, now: i64) -> Result<(), String> {
        let id: GameId = game.parse().map_err(|_| "unknown game".to_string())?;
        let detail = self
            .game(id)
            .ok()
            .flatten()
            .ok_or_else(|| "unknown game".to_string())?;
        if !self
            .settings()
            .remote
            .shared_systems
            .contains(&detail.summary.system_id)
        {
            return Err("this game is not shared".into());
        }
        if detail.summary.system_id == gu_app::pipeline::PC_SYSTEM && !detail.summary.installed {
            return Err("this game is not installed".into());
        }
        self.hosting.pending_plays.request(game, now);
        Ok(())
    }

    /// The name clients see: the setting, else the computer name.
    pub fn remote_host_name(&self) -> String {
        self.settings()
            .remote
            .host_name
            .filter(|n| !n.trim().is_empty())
            .unwrap_or_else(crate::remote::computer_name)
    }
}
