//! RetroAchievements: the account, a game's progress and its badges.

use super::*;
use anyhow::{anyhow, bail};
use gu_app::credentials::{self as creds};
use gu_app::resolve::{self};
use gu_core::GameId;
use gu_library::HomeRow;
use std::path::{Path, PathBuf};

impl AppState {
    /// The "achievements in progress" row: started, unfinished games known locally.
    pub(super) fn cheevos_home_row(&self, row: &HomeRow) -> Option<HomeRow> {
        let (user, key) = creds::get_ra_account(self.platform.secrets.as_ref())?;
        let http = self.http().ok()?;
        let cache = gu_cheevos::cache::Cache::new(self.paths.cache_dir.join("cheevos"));
        let progress = cache.completion(http.as_ref(), &user, &key, false).ok()?;
        let show_hidden = self.settings().library.show_hidden_games;
        let lib = self.readers.get();
        let local = lib.ra_games().ok()?;
        let ids = gu_app::home::cheevos_rows(&progress, &local);
        let mut out = row.clone();
        out.games = ids
            .into_iter()
            .filter_map(|id| lib.summary(id).ok().flatten())
            .filter(|g| show_hidden || !g.hidden)
            .collect();
        (!out.games.is_empty()).then_some(out)
    }

    /// The RetroAchievements user name, when the account is set.
    pub fn cheevos_account(&self) -> Option<String> {
        creds::get_ra_account(self.platform.secrets.as_ref()).map(|(user, _)| user)
    }

    /// Logs in with the password (never stored), keeps the token and the web API key.
    pub fn cheevos_login(&self, user: &str, key: &str, password: &str) -> anyhow::Result<()> {
        let http = self.http()?;
        gu_app::cheevos::login(
            self.platform.secrets.as_ref(),
            http.as_ref(),
            user,
            key,
            password,
        )
    }

    pub fn cheevos_logout(&self) -> anyhow::Result<()> {
        creds::clear_ra(self.platform.secrets.as_ref())
    }

    /// Achievements of a library game; `None` when no emulator is configured for it.
    pub fn game_cheevos(
        &self,
        id: GameId,
        force: bool,
    ) -> anyhow::Result<Option<gu_cheevos::api::GameProgress>> {
        if creds::get_ra_account(self.platform.secrets.as_ref()).is_none() {
            return Ok(None);
        }
        let src = self.sources();
        let env = self.host_env();
        let target = {
            let lib = locked(&self.lib);
            match resolve::prepare(&src, &lib, id, None, env.as_ref()) {
                Ok(t) => t,
                Err(_) => {
                    return Ok(None);
                }
            }
        };
        let mut file = PathBuf::from(&target.script_path);
        if file
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("m3u"))
        {
            let parent = file.parent().unwrap_or(Path::new("")).to_path_buf();
            if let Ok(text) = std::fs::read_to_string(&file) {
                if let Some(first) = text
                    .lines()
                    .map(str::trim)
                    .find(|l| !l.is_empty() && !l.starts_with('#'))
                {
                    file = parent.join(first);
                }
            }
        }
        let cache = gu_cheevos::cache::Cache::new(self.paths.cache_dir.join("cheevos"));
        let http = self.http()?;
        let lib = locked(&self.lib);
        gu_app::cheevos::game_cheevos(
            &lib,
            self.platform.secrets.as_ref(),
            http.as_ref(),
            &cache,
            id,
            &target.system_id,
            &file,
            force,
        )
    }

    /// Downloads a badge (only from the achievements media site) and returns its file name.
    pub fn cheevos_badge(&self, url: &str) -> anyhow::Result<String> {
        let prefix = format!("{}/Badge/", gu_cheevos::api::media_site());
        let name = url
            .strip_prefix(&prefix)
            .ok_or_else(|| anyhow!("bad badge URL"))?;
        if !valid_badge_name(name) {
            bail!("bad badge name");
        }
        let dir = self.paths.cache_dir.join("cheevos").join("badges");
        std::fs::create_dir_all(&dir)?;
        let dest = dir.join(name);
        if dest.is_file() {
            return Ok(name.to_string());
        }
        let status = self.http()?.download(url, &dest).map_err(|e| anyhow!(e))?;
        if status != 200 {
            let _ = std::fs::remove_file(&dest);
            bail!("RetroAchievements: badge HTTP {status}");
        }
        Ok(name.to_string())
    }
}
