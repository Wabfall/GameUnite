//! The PC stores: their accounts, their tools and the games owned there.

use super::*;
use anyhow::anyhow;
use gu_app::credentials::{self as creds};
use std::path::PathBuf;

impl AppState {
    pub fn stores_status(&self) -> crate::commands::stores::StoresStatus {
        let s = self.settings();
        let cache = &self.paths.cache_dir;
        let steam_dir = gu_pcgames::platform::steam_dir().unwrap_or_default();
        crate::commands::stores::StoresStatus {
            steam_connected: creds::steam_key(self.platform.secrets.as_ref()).is_some(),
            steam_id: gu_app::stores::steam_id(s.pc_games.steam_id.as_deref()),
            steam_refreshed_at: gu_app::stores::refreshed_at(cache),
            steam_owned: gu_app::stores::owned_cached(cache, &steam_dir).len(),
            gog_galaxy: gu_pcgames::platform::galaxy_db().is_file(),
            legendary: gu_pcgames::platform::legendary_metadata_dirs()
                .iter()
                .any(|d| d.is_dir()),
            epic_connected: gu_app::store_auth::epic_connected(&self.paths),
            gog_connected: gu_app::store_auth::gog_connected(&self.paths),
        }
    }

    /// Saves the key, asks Steam once; a wrong key or a private profile is not kept.
    /// Connects Steam with a Web API key. `account` (a profile link, a SteamID64 or a custom
    /// name) is needed only when no Steam client is signed in on this machine; it is kept as
    /// `pcGames.steamId`.
    pub fn steam_connect(&self, key: &str, account: Option<&str>) -> anyhow::Result<usize> {
        if let Some(account) = account.map(str::trim).filter(|a| !a.is_empty()) {
            let http = self.http()?;
            let id = gu_app::stores::resolve_steam_account(http.as_ref(), key, account)?;
            self.update_settings(|s| s.pc_games.steam_id = Some(id))?;
        }
        let id = gu_app::stores::steam_id(self.settings().pc_games.steam_id.as_deref())
            .ok_or_else(|| {
                anyhow!("no Steam account found: sign in to Steam on this computer, or give your Steam profile")
            })?;
        creds::set_steam_key(self.platform.secrets.as_ref(), key)?;
        let http = self.http()?;
        match gu_app::stores::refresh_steam(
            &self.paths.cache_dir,
            self.platform.secrets.as_ref(),
            http.as_ref(),
            &id,
            gu_core::time::now(),
        ) {
            Ok(n) => {
                *locked(&self.sources) = None;
                Ok(n)
            }
            Err(e) => {
                let _ = creds::set_steam_key(self.platform.secrets.as_ref(), "");
                Err(e)
            }
        }
    }

    pub fn steam_disconnect(&self) -> anyhow::Result<()> {
        gu_app::stores::disconnect_steam(&self.paths.cache_dir, self.platform.secrets.as_ref())?;
        *locked(&self.sources) = None;
        Ok(())
    }

    pub(super) fn tool_id(store: gu_pcgames::Store) -> anyhow::Result<&'static str> {
        match store {
            gu_pcgames::Store::Epic => Ok("legendary"),
            gu_pcgames::Store::Gog => Ok("gogdl"),
            _ => anyhow::bail!("sign-in is for Epic and GOG only"),
        }
    }

    /// The tool of a store, installed from the catalogue when needed.
    pub fn store_tool(&self, store: gu_pcgames::Store) -> anyhow::Result<PathBuf> {
        let id = Self::tool_id(store)?;
        let http = self.http()?;
        gu_app::store_auth::ensure_tool(&self.paths, http.as_ref(), id)
    }

    /// Exchanges an authorization code for the tool's tokens. The tools answer with the
    /// tokens: only their error text (never the tokens) is passed on.
    pub fn store_connect_code(&self, store: gu_pcgames::Store, code: &str) -> anyhow::Result<()> {
        let code = gu_app::store_auth::clean_code(code);
        if code.len() < 8 {
            anyhow::bail!("that authorization code looks too short");
        }
        let tool = self.store_tool(store)?;
        let out = gu_app::store_auth::auth_command(store, &tool, &code, &self.paths)
            .output()
            .map_err(|e| anyhow::anyhow!("running {}: {e}", tool.display()))?;
        if !out.status.success() {
            let stderr = String::from_utf8_lossy(&out.stderr);
            let stdout = String::from_utf8_lossy(&out.stdout);
            let text: String = stdout
                .lines()
                .chain(stderr.lines())
                .filter(|l| !l.trim().is_empty())
                .rev()
                .take(3)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect::<Vec<_>>()
                .join("\n");
            anyhow::bail!("sign-in failed: {text}");
        }
        *locked(&self.sources) = None;
        gu_app::stores::forget_tools(&self.paths.cache_dir);
        gu_app::stores::forget_updates(&self.paths.cache_dir);
        self.refresh_tool_lists();
        Ok(())
    }

    pub fn store_disconnect(&self, store: gu_pcgames::Store) -> anyhow::Result<()> {
        let id = Self::tool_id(store)?;
        let tool = gu_app::store_auth::tool_exe(&self.paths, id);
        gu_app::store_auth::disconnect(store, tool.as_deref(), &self.paths)?;
        *locked(&self.sources) = None;
        Ok(())
    }

    /// Refreshes the cached Legendary / Heroic answers (same lifetime as the Steam list).
    /// Best effort: the import still runs on the last cache.
    pub fn refresh_tool_lists(&self) {
        let now = gu_core::time::now();
        let cache = &self.paths.cache_dir;
        if !gu_app::stores::tools_need_refresh(cache, now) {
            return;
        }
        let pc = self.settings().pc_games;
        if pc.epic {
            if let Some(exe) = gu_app::store_auth::tool_exe(&self.paths, "legendary") {
                let config = gu_app::store_auth::legendary_config(&self.paths);
                if let Err(e) = gu_app::stores::refresh_legendary(cache, &exe, &config, now) {
                    tracing::warn!("Legendary library: {e}");
                    return;
                }
            }
        }
        if pc.gog {
            if let Err(e) = gu_app::stores::cache_heroic_gog(cache) {
                tracing::debug!("Heroic GOG installs: {e}");
            }
        }
        if let Err(e) = gu_app::stores::stamp_tools(cache, now) {
            tracing::warn!("saving the tools stamp: {e}");
        }
        if gu_app::stores::updates_need_refresh(cache, now) {
            if pc.epic {
                if let Some(exe) = gu_app::store_auth::tool_exe(&self.paths, "legendary") {
                    let config = gu_app::store_auth::legendary_config(&self.paths);
                    if let Err(e) =
                        gu_app::stores::refresh_legendary_updates(cache, &exe, &config, now)
                    {
                        tracing::warn!("Legendary updates: {e}");
                    }
                }
            }
            if pc.gog {
                if let Some(exe) = gu_app::store_auth::tool_exe(&self.paths, "gogdl") {
                    let auth = gu_app::store_auth::gogdl_auth_file(&self.paths);
                    if let Err(e) = gu_app::stores::refresh_gog_updates(cache, &exe, &auth, now) {
                        tracing::warn!("gogdl updates: {e}");
                    }
                }
            }
        }
    }
}
