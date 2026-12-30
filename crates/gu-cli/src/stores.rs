//! The PC stores, on the console.

use super::*;

impl Console<'_> {
    pub(super) fn steam_connect(&self, key: &str) -> anyhow::Result<String> {
        let id = gu_app::stores::steam_id(self.settings.pc_games.steam_id.as_deref()).ok_or_else(
            || anyhow!("no Steam account found: sign in to Steam or set the SteamID"),
        )?;
        credentials::set_steam_key(&KeyringSecrets, key)?;
        let http = http()?;
        match gu_app::stores::refresh_steam(
            &self.paths.cache_dir,
            &KeyringSecrets,
            &http,
            &id,
            gu_core::time::now(),
        ) {
            Ok(n) => Ok(format!("Steam connected: {n} games owned\n")),
            Err(e) => {
                // A wrong key or a private profile never stays in the credential store.
                let _ = credentials::set_steam_key(&KeyringSecrets, "");
                Err(e)
            }
        }
    }

    pub(super) fn steam_disconnect(&self) -> anyhow::Result<String> {
        gu_app::stores::disconnect_steam(&self.paths.cache_dir, &KeyringSecrets)?;
        Ok("Steam disconnected\n".into())
    }

    pub(super) fn stores_refresh(&self) -> anyhow::Result<String> {
        let mut out = String::new();
        if credentials::steam_key(&KeyringSecrets).is_some() {
            if let Some(id) = gu_app::stores::steam_id(self.settings.pc_games.steam_id.as_deref()) {
                let http = http()?;
                match gu_app::stores::refresh_steam(
                    &self.paths.cache_dir,
                    &KeyringSecrets,
                    &http,
                    &id,
                    gu_core::time::now(),
                ) {
                    Ok(n) => out.push_str(&format!("Steam: {n} owned\n")),
                    Err(e) => out.push_str(&format!("Steam: {e}\n")),
                }
            }
        }
        let steam_dir = gu_pcgames::platform::steam_dir().unwrap_or_default();
        let owned = gu_app::stores::owned_cached(&self.paths.cache_dir, &steam_dir);
        let games = gu_pcgames::detect_all(self.settings.pc_games.pc_sources(), &owned);
        for store in [
            gu_pcgames::Store::Steam,
            gu_pcgames::Store::Epic,
            gu_pcgames::Store::Ubisoft,
            gu_pcgames::Store::Gog,
            gu_pcgames::Store::Ea,
            gu_pcgames::Store::Battlenet,
            gu_pcgames::Store::Xbox,
            gu_pcgames::Store::Riot,
            gu_pcgames::Store::Ankama,
            gu_pcgames::Store::Minecraft,
            gu_pcgames::Store::Amazon,
            gu_pcgames::Store::Itch,
            gu_pcgames::Store::Rockstar,
            gu_pcgames::Store::Hoyoverse,
            gu_pcgames::Store::Wargaming,
            gu_pcgames::Store::Roblox,
            gu_pcgames::Store::Lutris,
            gu_pcgames::Store::Launcher,
        ] {
            let n = games.iter().filter(|g| g.store == store).count();
            out.push_str(&format!("{}: {n}\n", store.label()));
        }
        let (r, warnings) = run_import(self.paths, self.settings, self.home)?;
        for w in warnings {
            out.push_str(&format!("warning: {w}\n"));
        }
        out.push_str(&format!(
            "import: +{} ~{} -{}\n",
            r.added, r.updated, r.removed
        ));
        Ok(out)
    }
}
