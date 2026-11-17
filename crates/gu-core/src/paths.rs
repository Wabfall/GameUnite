//! Configuration, cache and log folders.

use crate::platform::{self, Platform};
use std::path::{Path, PathBuf};

/// Environment variable: data folder used instead of the usual ones.
pub const DATA_DIR_ENV: &str = "GAMEUNITE_DATA_DIR";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppPaths {
    pub config_dir: PathBuf,
    pub cache_dir: PathBuf,
    pub log_dir: PathBuf,
    pub portable: bool,
}

impl AppPaths {
    /// Portable when `portable.txt` sits next to the executable,
    /// otherwise `%APPDATA%\GameUnite` and `%LOCALAPPDATA%\GameUnite` on Windows,
    /// `~/Library/Application Support/GameUnite` on macOS and
    /// `$XDG_CONFIG_HOME/gameunite` and `$XDG_DATA_HOME/gameunite` on Linux.
    ///
    /// `GAMEUNITE_DATA_DIR` puts everything in that folder instead (end-to-end tests, a second
    /// library beside the usual one).
    pub fn detect() -> Self {
        if let Some(dir) = std::env::var_os(DATA_DIR_ENV).filter(|d| !d.is_empty()) {
            return Self::in_dir(Path::new(&dir));
        }
        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(Path::to_path_buf));
        if let Some(dir) = exe_dir.filter(|d| d.join("portable.txt").is_file()) {
            return Self::portable(&dir);
        }
        if cfg!(windows) {
            return Self::detect_windows();
        }
        let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("."));
        let xdg_config = std::env::var_os("XDG_CONFIG_HOME")
            .filter(|d| !d.is_empty())
            .map(PathBuf::from);
        let xdg_data = std::env::var_os("XDG_DATA_HOME")
            .filter(|d| !d.is_empty())
            .map(PathBuf::from);
        Self::for_platform(
            platform::current(),
            &home,
            xdg_config.as_deref(),
            xdg_data.as_deref(),
        )
    }

    /// The folders of `platform`, with `XDG_CONFIG_HOME` and `XDG_DATA_HOME` for Linux. Android
    /// is given the app's files folder through `in_dir` (A0).
    pub fn for_platform(
        platform: Platform,
        home: &Path,
        xdg_config: Option<&Path>,
        xdg_data: Option<&Path>,
    ) -> Self {
        match platform {
            Platform::Windows => Self::detect_windows(),
            Platform::MacOs => Self::from_dirs(
                home.join("Library/Application Support/GameUnite"),
                home.join("Library/Caches/GameUnite"),
            ),
            Platform::Linux => Self::from_dirs(
                xdg_config
                    .map(Path::to_path_buf)
                    .unwrap_or_else(|| home.join(".config"))
                    .join("gameunite"),
                xdg_data
                    .map(Path::to_path_buf)
                    .unwrap_or_else(|| home.join(".cache"))
                    .join("gameunite"),
            ),
            Platform::Android => {
                Self::from_dirs(home.join("gameunite"), home.join("gameunite").join("cache"))
            }
        }
    }

    fn detect_windows() -> Self {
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

    fn from_dirs(config_dir: PathBuf, cache_dir: PathBuf) -> Self {
        Self {
            log_dir: cache_dir.join("logs"),
            config_dir,
            cache_dir,
            portable: false,
        }
    }

    pub fn portable(exe_dir: &Path) -> Self {
        Self::in_dir(&exe_dir.join("data"))
    }

    /// Configuration, cache and logs all inside `data`.
    pub fn in_dir(data: &Path) -> Self {
        Self {
            cache_dir: data.join("cache"),
            log_dir: data.join("logs"),
            config_dir: data.to_path_buf(),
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

    /// First-run setup progress (`S3`).
    pub fn setup_path(&self) -> PathBuf {
        self.config_dir.join("setup.json")
    }

    pub fn thumbs_dir(&self) -> PathBuf {
        self.cache_dir.join("thumbs")
    }

    /// Event scripts, `scripts\<event>\*` (spec §6.3).
    pub fn scripts_dir(&self) -> PathBuf {
        self.config_dir.join("scripts")
    }

    /// User system overrides, `systems\*.json` (S0).
    pub fn systems_dir(&self) -> PathBuf {
        self.config_dir.join("systems")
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
    /// Store images and `appdetails` answers (safe to delete).
    pub fn steam_cache_dir(&self) -> PathBuf {
        self.cache_dir.join("steam")
    }

    pub fn scraper_cache_dir(&self) -> PathBuf {
        self.cache_dir.join("scraper")
    }

    /// Per-emulator registries and the domains' state (`emulators\<id>\registre.json`,
    /// `emulators\etat.json`).
    pub fn emulators_config_dir(&self) -> PathBuf {
        self.config_dir.join("emulators")
    }

    /// Emulators installed by GameUnite: `%LOCALAPPDATA%\GameUnite\emulators` (next to
    /// `cache` and `logs`), or `data\emulators` in portable mode.
    pub fn emulators_dir(&self) -> PathBuf {
        self.cache_dir
            .parent()
            .map(|p| p.join("emulators"))
            .unwrap_or_else(|| self.cache_dir.join("emulators"))
    }

    pub fn ensure_dirs(&self) -> std::io::Result<()> {
        for dir in [&self.config_dir, &self.cache_dir, &self.log_dir] {
            std::fs::create_dir_all(dir)?;
        }
        Ok(())
    }
}

/// Where the games are when nothing else says: `~/ROMs`, as in ES-DE (Windows keeps its
/// current rule too).
pub fn default_rom_root(_platform: Platform, home: &Path) -> PathBuf {
    home.join("ROMs")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_folders_per_platform() {
        let home = Path::new("/home/u");
        let p = AppPaths::for_platform(Platform::Linux, home, None, None);
        assert_eq!(p.config_dir, home.join(".config/gameunite"));
        assert_eq!(p.cache_dir, home.join(".cache/gameunite"));
        let p = AppPaths::for_platform(
            Platform::Linux,
            home,
            Some(Path::new("/x/conf")),
            Some(Path::new("/x/data")),
        );
        assert_eq!(p.config_dir, Path::new("/x/conf/gameunite"));
        let p = AppPaths::for_platform(Platform::MacOs, Path::new("/Users/u"), None, None);
        assert_eq!(
            p.config_dir,
            Path::new("/Users/u/Library/Application Support/GameUnite")
        );
        assert_eq!(p.cache_dir, Path::new("/Users/u/Library/Caches/GameUnite"));
        assert_eq!(
            p.log_dir,
            Path::new("/Users/u/Library/Caches/GameUnite/logs")
        );
    }

    #[test]
    fn default_rom_root_is_roms_in_home_outside_windows() {
        assert_eq!(
            default_rom_root(Platform::MacOs, Path::new("/Users/u")),
            Path::new("/Users/u/ROMs")
        );
        assert_eq!(
            default_rom_root(Platform::Linux, Path::new("/home/u")),
            Path::new("/home/u/ROMs")
        );
    }

    #[test]
    fn portable_layout_is_next_to_exe() {
        let exe = Path::new("Apps").join("GameUnite");
        let data = exe.join("data");
        let p = AppPaths::portable(&exe);
        assert!(p.portable);
        assert_eq!(p.config_dir, data);
        assert_eq!(p.db_path(), data.join("gameunite.db"));
        assert_eq!(p.home_path(), data.join("home.json"));
        assert_eq!(p.thumbs_dir(), data.join("cache").join("thumbs"));
        assert_eq!(p.scripts_dir(), data.join("scripts"));
        assert_eq!(p.systems_dir(), data.join("systems"));
        assert_eq!(p.themes_dir(), data.join("themes"));
        assert_eq!(p.media_dir(), data.join("media"));
    }

    #[test]
    fn emulators_live_next_to_the_cache() {
        let p = AppPaths::portable(Path::new("GU"));
        assert_eq!(
            p.emulators_dir(),
            Path::new("GU").join("data").join("emulators")
        );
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
            // Linux folders are lower case (`~/.config/gameunite`), as XDG applications do.
            let name = if cfg!(target_os = "linux") {
                "gameunite"
            } else {
                "GameUnite"
            };
            assert!(p.config_dir.ends_with(name));
            let cache = if cfg!(windows) {
                Path::new(name).join("cache")
            } else {
                PathBuf::from(name)
            };
            assert!(p.cache_dir.ends_with(cache));
        }
    }
}
