//! Configuration, cache and log folders.

use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppPaths {
    pub config_dir: PathBuf,
    pub cache_dir: PathBuf,
    pub log_dir: PathBuf,
    pub portable: bool,
}

impl AppPaths {
    /// Portable when `portable.txt` sits next to the executable,
    /// otherwise `%APPDATA%\GameUnite` and `%LOCALAPPDATA%\GameUnite`.
    pub fn detect() -> Self {
        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(Path::to_path_buf));
        if let Some(dir) = exe_dir.filter(|d| d.join("portable.txt").is_file()) {
            return Self::portable(&dir);
        }
        let config = dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("GameUnite");
        let local = dirs::cache_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("GameUnite");
        Self {
            config_dir: config,
            cache_dir: local.join("cache"),
            log_dir: local.join("logs"),
            portable: false,
        }
    }

    pub fn portable(exe_dir: &Path) -> Self {
        let data = exe_dir.join("data");
        Self {
            cache_dir: data.join("cache"),
            log_dir: data.join("logs"),
            config_dir: data,
            portable: true,
        }
    }

    pub fn db_path(&self) -> PathBuf {
        self.config_dir.join("gameunite.db")
    }

    pub fn home_path(&self) -> PathBuf {
        self.config_dir.join("home.json")
    }

    pub fn settings_path(&self) -> PathBuf {
        self.config_dir.join("settings.json")
    }

    pub fn thumbs_dir(&self) -> PathBuf {
        self.cache_dir.join("thumbs")
    }

    /// Event scripts, `scripts\<event>\*` (spec §6.3).
    pub fn scripts_dir(&self) -> PathBuf {
        self.config_dir.join("scripts")
    }

    /// The user's themes, `themes\<id>\theme.json` (spec §10.2).
    pub fn themes_dir(&self) -> PathBuf {
        self.config_dir.join("themes")
    }

    /// Media written by GameUnite when ES-DE does not take them (spec §9).
    pub fn media_dir(&self) -> PathBuf {
        self.config_dir.join("media")
    }

    /// Scraper caches (LaunchBox index, libretro and title lists).
    pub fn scraper_cache_dir(&self) -> PathBuf {
        self.cache_dir.join("scraper")
    }

    pub fn ensure_dirs(&self) -> std::io::Result<()> {
        for dir in [&self.config_dir, &self.cache_dir, &self.log_dir] {
            std::fs::create_dir_all(dir)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn portable_layout_is_next_to_exe() {
        let p = AppPaths::portable(Path::new(r"C:\Apps\GameUnite"));
        assert!(p.portable);
        assert_eq!(p.config_dir, Path::new(r"C:\Apps\GameUnite\data"));
        assert_eq!(
            p.db_path(),
            Path::new(r"C:\Apps\GameUnite\data\gameunite.db")
        );
        assert_eq!(
            p.home_path(),
            Path::new(r"C:\Apps\GameUnite\data\home.json")
        );
        assert_eq!(
            p.thumbs_dir(),
            Path::new(r"C:\Apps\GameUnite\data\cache\thumbs")
        );
        assert_eq!(
            p.scripts_dir(),
            Path::new(r"C:\Apps\GameUnite\data\scripts")
        );
        assert_eq!(p.themes_dir(), Path::new(r"C:\Apps\GameUnite\data\themes"));
        assert_eq!(p.media_dir(), Path::new(r"C:\Apps\GameUnite\data\media"));
    }

    #[test]
    fn ensure_dirs_creates_everything() {
        let tmp = tempfile::tempdir().unwrap();
        let p = AppPaths::portable(tmp.path());
        p.ensure_dirs().unwrap();
        assert!(p.config_dir.is_dir() && p.cache_dir.is_dir() && p.log_dir.is_dir());
    }

    #[test]
    fn installed_layout_uses_gameunite_folders() {
        let p = AppPaths::detect();
        if !p.portable {
            assert!(p.config_dir.ends_with("GameUnite"));
            assert!(p.cache_dir.ends_with(Path::new("GameUnite").join("cache")));
        }
    }
}
