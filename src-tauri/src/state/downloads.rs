//! The queue of PC games to install, update and remove.

use super::*;
use anyhow::{anyhow, bail};
use gu_core::GameId;
use std::path::PathBuf;
use std::sync::mpsc;

impl AppState {
    pub fn install_store_game(&self, id: GameId) -> anyhow::Result<()> {
        self.install_game(id)
    }

    /// Queues an owned store game and opens its client's install window (or waits for a
    /// client that only opens). S4's `install_store_game` is now an alias of this.
    pub fn install_game(&self, id: GameId) -> anyhow::Result<()> {
        self.queue_game(id, false)
    }

    /// Queues the update of an installed Epic / GOG game (D2).
    pub fn update_game(&self, id: GameId) -> anyhow::Result<()> {
        self.queue_game(id, true)
    }

    pub(super) fn queue_game(&self, id: GameId, update: bool) -> anyhow::Result<()> {
        use gu_downloads::{Backend, State};
        let p = locked(&self.lib)
            .launch_prefs(id)?
            .ok_or_else(|| anyhow!("game {id} is not in the library"))?;
        if p.system_id != gu_app::pipeline::PC_SYSTEM {
            bail!("{} is not a store game", p.name);
        }
        if p.installed && !update {
            return Ok(());
        }
        if update && !p.path.starts_with("epic:") && !p.path.starts_with("gog:") {
            bail!("{} updates through its own store", p.name);
        }
        let prefix = p.path.split(':').next().unwrap_or_default();
        let backend = match prefix {
            "steam" => Backend::Steam,
            "ubisoft" | "ea" | "battlenet" | "xbox" => Backend::Client,
            "epic" => {
                self.store_tool(gu_pcgames::Store::Epic)?;
                Backend::Legendary
            }
            "gog" => {
                self.store_tool(gu_pcgames::Store::Gog)?;
                Backend::Gogdl
            }
            _ => bail!("{} cannot be installed from GameUnite yet", p.name),
        };
        let appid = p.path.split(':').nth(1).unwrap_or_default();
        let install_uri = if update {
            None
        } else {
            p.install_uri
                .clone()
                .or_else(|| (prefix == "steam").then(|| format!("steam://install/{appid}")))
        };
        let spec = crate::downloads::StartSpec {
            key: p.path.clone(),
            name: p.name.clone(),
            backend,
            install_uri,
            update,
        };
        let now = gu_core::time::now();
        let started = {
            let mut m = locked(&self.downloads.manager);
            // A failed entry can be retried; a running one is queued once.
            if matches!(
                m.queue.get(&p.path).map(|d| &d.state),
                Some(State::Failed { .. })
            ) {
                m.remove(&p.path);
            }
            m.start(&spec, now).map_err(anyhow::Error::msg)?
        };
        if started {
            self.save_downloads();
            self.wake_downloads();
        }
        Ok(())
    }

    pub fn downloads(&self) -> gu_downloads::Queue {
        locked(&self.downloads.manager).queue.clone()
    }

    pub fn downloads_active(&self) -> bool {
        !locked(&self.downloads.manager).queue.items.is_empty()
    }

    /// A game is running (the downloads thread pauses tool downloads).
    pub fn is_playing(&self) -> bool {
        locked(&self.playing.active).is_some()
    }

    pub fn pause_tool_downloads_for_game(&self) {
        if locked(&self.downloads.manager).pause_tools_for_game() {
            self.save_downloads();
        }
    }

    pub fn resume_tool_downloads_after_game(&self) {
        if locked(&self.downloads.manager).resume_tools_after_game(gu_core::time::now()) {
            self.save_downloads();
            self.wake_downloads();
        }
    }

    pub fn pause_downloads_while_playing(&self) -> bool {
        self.settings().pc_games.pause_while_playing
    }

    pub fn move_download_to_front(&self, key: &str) {
        locked(&self.downloads.manager).move_to_front(key);
        self.save_downloads();
        self.wake_downloads();
    }

    /// D1: the line goes, the store's own download continues.
    pub fn remove_download(&self, key: &str) {
        locked(&self.downloads.manager).remove(key);
        self.save_downloads();
        self.wake_downloads();
    }

    /// One tick: true when the queue changed, and the keys that just finished with their names.
    /// The tool updated the game: its cache entry no longer reports an update.
    pub fn mark_store_updated(&self, key: &str) {
        gu_app::stores::mark_updated(&self.paths.cache_dir, key);
    }

    pub fn tick_downloads(&self, now: i64) -> (bool, Vec<(String, String)>) {
        let mut m = locked(&self.downloads.manager);
        let before = m.queue.clone();
        let finished = m.tick(now);
        let changed = m.queue != before;
        let names: Vec<(String, String)> = finished
            .iter()
            .map(|key| {
                let name = m
                    .queue
                    .completed
                    .iter()
                    .find(|d| &d.key == key)
                    .map(|d| d.name.clone())
                    .unwrap_or_default();
                (key.clone(), name)
            })
            .collect();
        drop(m);
        if changed {
            self.save_downloads();
        }
        (changed, names)
    }

    pub fn pause_download(&self, key: &str) {
        locked(&self.downloads.manager).pause(key);
        self.save_downloads();
        self.wake_downloads();
    }

    pub fn resume_download(&self, key: &str) {
        locked(&self.downloads.manager).resume_one(key, gu_core::time::now());
        self.save_downloads();
        self.wake_downloads();
    }

    pub(super) fn save_downloads(&self) {
        let path = crate::downloads::queue_path(&self.paths.config_dir);
        if let Err(e) = locked(&self.downloads.manager).queue.save(&path) {
            tracing::warn!("saving the downloads: {e}");
        }
    }

    pub(super) fn resume_downloads(&self) {
        use gu_downloads::State;
        let items = self.downloads().items;
        let mut m = locked(&self.downloads.manager);
        for d in items {
            if matches!(
                d.state,
                State::Queued | State::WaitingForClient | State::Running
            ) {
                m.resume(&d);
            }
        }
    }

    /// `Manage in Steam` opens Steam's downloads page; the other clients have no such page.
    pub fn manage_download(&self, key: &str) -> anyhow::Result<()> {
        match self.downloads().get(key).map(|d| d.backend) {
            Some(gu_downloads::Backend::Steam) => {
                gu_launcher::spawn::open_uri("steam://open/downloads")?;
                Ok(())
            }
            Some(_) => Ok(()),
            None => bail!("unknown download {key}"),
        }
    }

    /// Steam's library with the most free space (size unknown: Steam knows it, not the
    /// manifest before the install); clients choose their own folder.
    pub fn install_target(&self, id: GameId) -> anyhow::Result<crate::downloads::InstallTarget> {
        let p = locked(&self.lib)
            .launch_prefs(id)?
            .ok_or_else(|| anyhow!("game {id} is not in the library"))?;
        if p.system_id != gu_app::pipeline::PC_SYSTEM {
            bail!("{} is not a store game", p.name);
        }
        if p.path.starts_with("steam:") {
            let steam = gu_pcgames::platform::steam_dir()
                .ok_or_else(|| anyhow!("the Steam client was not found"))?;
            let best = gu_pcgames::steam::library_dirs(&steam)
                .into_iter()
                .filter_map(|lib| gu_app::disks::free_space(&lib).map(|free| (lib, free)))
                .max_by_key(|(_, free)| *free);
            let (folder, free) = best.unwrap_or((steam, 0));
            return Ok(crate::downloads::InstallTarget {
                size: None,
                folder: folder.display().to_string(),
                free: Some(free),
            });
        }
        let (store, app) = match p.path.split_once(':') {
            Some(("epic", app)) => (gu_pcgames::Store::Epic, app),
            Some(("gog", app)) => (gu_pcgames::Store::Gog, app),
            _ => {
                return Ok(crate::downloads::InstallTarget {
                    size: None,
                    folder: String::new(),
                    free: None,
                })
            }
        };
        let dirs = self.settings().pc_games.library_dirs;
        let folder = gu_app::pc_library::dir_for(&dirs, store);
        let _ = gu_app::pc_library::ensure_dir(&folder);
        let size = match store {
            gu_pcgames::Store::Epic => {
                let id = Self::tool_id(store)?;
                gu_app::store_auth::tool_exe(&self.paths, id).and_then(|exe| {
                    gu_app::pc_library::epic_size(
                        &exe,
                        &gu_app::store_auth::legendary_config(&self.paths),
                        app,
                    )
                    .ok()
                    .flatten()
                })
            }
            _ => {
                let id = Self::tool_id(store)?;
                gu_app::store_auth::tool_exe(&self.paths, id).and_then(|exe| {
                    gu_app::pc_library::gog_info(
                        &exe,
                        &gu_app::store_auth::gogdl_auth_file(&self.paths),
                        app,
                    )
                    .ok()
                    .and_then(|i| i.size)
                })
            }
        };
        Ok(crate::downloads::InstallTarget {
            size,
            folder: folder.display().to_string(),
            free: gu_app::disks::free_space(&folder),
        })
    }

    /// Changes the folder the next installs of a store go to.
    pub fn set_library_dir(&self, store: gu_pcgames::Store, folder: &str) -> anyhow::Result<()> {
        let dir = PathBuf::from(folder);
        gu_app::pc_library::ensure_dir(&dir)?;
        self.change_settings(|s| s.pc_games.library_dirs.set(store, dir))?;
        Ok(())
    }

    /// Uninstalls from GameUnite: Steam's own uninstaller, Legendary/gogdl for tool installs,
    /// else the store's page.
    pub fn uninstall_game(&self, id: GameId) -> anyhow::Result<()> {
        let p = locked(&self.lib)
            .launch_prefs(id)?
            .ok_or_else(|| anyhow!("game {id} is not in the library"))?;
        let appid = p.path.split(':').nth(1).unwrap_or_default();
        if let Some(app) = p.path.strip_prefix("epic:") {
            self.tool_uninstall(gu_pcgames::Store::Epic, app)?;
            *locked(&self.sources) = None;
            return Ok(());
        }
        if let Some(app) = p.path.strip_prefix("gog:") {
            self.tool_uninstall(gu_pcgames::Store::Gog, app)?;
            *locked(&self.sources) = None;
            return Ok(());
        }
        let uri = if p.path.starts_with("steam:") {
            format!("steam://uninstall/{appid}")
        } else {
            p.install_uri
                .clone()
                .or_else(|| p.launch_uri.clone())
                .ok_or_else(|| anyhow!("uninstall {} from its store", p.name))?
        };
        gu_launcher::spawn::open_uri(&uri)?;
        Ok(())
    }

    /// `legendary uninstall <app> -y`, or the gogdl install folder removed.
    pub(super) fn tool_uninstall(&self, store: gu_pcgames::Store, app: &str) -> anyhow::Result<()> {
        let id = Self::tool_id(store)?;
        let exe = gu_app::store_auth::tool_exe(&self.paths, id)
            .ok_or_else(|| anyhow!("{id} is not installed"))?;
        match store {
            gu_pcgames::Store::Epic => {
                let out = std::process::Command::new(&exe)
                    .args(["uninstall", app, "-y"])
                    .env(
                        "LEGENDARY_CONFIG_PATH",
                        gu_app::store_auth::legendary_config(&self.paths),
                    )
                    .output()?;
                if !out.status.success() {
                    anyhow::bail!("{}", String::from_utf8_lossy(&out.stderr).trim());
                }
                Ok(())
            }
            _ => {
                let auth = gu_app::store_auth::gogdl_auth_file(&self.paths);
                let info = gu_app::pc_library::gog_info(&exe, &auth, app)?;
                let dirs = self.settings().pc_games.library_dirs;
                let library = gu_app::pc_library::dir_for(&dirs, store);
                let folder = info
                    .folder
                    .ok_or_else(|| anyhow!("gogdl does not know where {app} is installed"))?;
                let dir = library.join(folder);
                if dir.parent() != Some(library.as_path()) {
                    anyhow::bail!("refusing to delete {}", dir.display());
                }
                std::fs::remove_dir_all(&dir)?;
                Ok(())
            }
        }
    }

    pub fn set_downloads_waker(&self, tx: mpsc::Sender<()>) {
        *locked(&self.downloads.waker) = Some(tx);
    }

    pub fn wake_downloads(&self) {
        if let Some(tx) = locked(&self.downloads.waker).as_ref() {
            let _ = tx.send(());
        }
    }
}
