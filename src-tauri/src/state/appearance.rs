//! The rows of the home, the themes and the screensaver.

use super::*;
use crate::events::Screensaver;
use gu_app::home::{load_home, reset_home, save_home};
use gu_app::settings::ScreensaverKind;
use gu_app::themes::{self, ThemeEntry, ThemeView};
use gu_library::{GameQuery, HomeSpec, SortBy};
use std::path::PathBuf;

impl AppState {
    /// 40 games at random from the screensaver's source: with a video when asked (and if
    /// any), else with an illustration.
    pub fn screensaver(&self) -> anyhow::Result<Screensaver> {
        let cfg = self.settings().screensaver;
        let lib = self.readers.get();
        let mut q = GameQuery {
            sort: SortBy::Random,
            limit: 40,
            ..GameQuery::default()
        };
        if cfg.source == "favorites" {
            q.favorites_only = true;
        } else if let Some(name) = cfg.source.strip_prefix("collection:") {
            q.collection = lib
                .collections(true)?
                .into_iter()
                .find(|c| c.name == name)
                .map(|c| c.id);
        }
        if cfg.kind == ScreensaverKind::Video {
            let games = lib.list_games(&GameQuery {
                with_video: true,
                ..q.clone()
            })?;
            if !games.is_empty() {
                return Ok(Screensaver { video: true, games });
            }
        }
        let games = lib.list_games(&GameQuery {
            with_art: true,
            ..q
        })?;
        Ok(Screensaver {
            video: false,
            games,
        })
    }

    /// `screensaver-start` / `screensaver-end` scripts.
    pub fn screensaver_event(&self, start: bool) {
        let ev = if start {
            gu_events::Event::ScreensaverStart
        } else {
            gu_events::Event::ScreensaverEnd
        };
        for t in self.run_event(ev).toasts() {
            tracing::info!("screensaver script: {t}");
        }
    }

    /// `home.json` as used (the default when absent or broken).
    pub fn home_spec(&self) -> HomeSpec {
        load_home(&self.paths.home_path()).0
    }

    pub fn set_home_spec(&self, spec: &HomeSpec) -> anyhow::Result<()> {
        self.require_full()?;
        save_home(&self.paths.home_path(), spec).map_err(anyhow::Error::msg)
    }

    pub fn reset_home(&self) -> anyhow::Result<()> {
        self.require_full()?;
        Ok(reset_home(&self.paths.home_path())?)
    }

    pub fn themes(&self) -> Vec<ThemeEntry> {
        themes::list(&self.paths.themes_dir())
    }

    pub fn theme_view(&self) -> ThemeView {
        themes::load(&self.paths.themes_dir(), &self.settings().display.theme)
    }

    pub fn duplicate_theme(&self, from: &str, name: &str) -> anyhow::Result<String> {
        self.require_full()?;
        themes::duplicate(&self.paths.themes_dir(), from, name).map_err(anyhow::Error::msg)
    }

    pub fn set_theme_value(
        &self,
        id: &str,
        path: &str,
        value: serde_json::Value,
    ) -> anyhow::Result<ThemeView> {
        self.require_full()?;
        themes::set_value(&self.paths.themes_dir(), id, path, value).map_err(anyhow::Error::msg)
    }

    /// The active theme deleted: back to Salon.
    pub fn delete_theme(&self, id: &str) -> anyhow::Result<()> {
        self.require_full()?;
        themes::delete(&self.paths.themes_dir(), id).map_err(anyhow::Error::msg)?;
        if self.settings().display.theme == id {
            self.update_settings(|s| s.display.theme = themes::SALON.into())?;
        }
        Ok(())
    }

    /// A file of the active theme (fonts), for the media protocol.
    pub fn theme_file(&self, name: &str) -> Option<PathBuf> {
        themes::file(
            &self.paths.themes_dir(),
            &self.settings().display.theme,
            name,
        )
    }

    pub fn theme_preview(&self, id: &str) -> Option<PathBuf> {
        themes::preview_file(&self.paths.themes_dir(), id)
    }
}
