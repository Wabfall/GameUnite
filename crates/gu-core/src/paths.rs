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
    /// Emulators and tools GameUnite installs (see `emulators_dir`).
    installs_dir: PathBuf,
    /// Where versions before 0.5 put them on macOS and Linux, moved by `migrate_emulators`.
    legacy_installs_dir: Option<PathBuf>,
    pub portable: bool,
}

/// The XDG base folders (Linux), `None` when the variable is unset or empty.
#[derive(Debug, Clone, Default)]
pub struct Xdg {
    pub config: Option<PathBuf>,
    pub data: Option<PathBuf>,
    pub cache: Option<PathBuf>,
}

impl Xdg {
    pub fn from_env() -> Self {
        let var = |name: &str| {
            std::env::var_os(name)
                .filter(|d| !d.is_empty())
                .map(PathBuf::from)
        };
        Self {
            config: var("XDG_CONFIG_HOME"),
            data: var("XDG_DATA_HOME"),
            cache: var("XDG_CACHE_HOME"),
        }
    }
}

impl AppPaths {
    /// Portable when `portable.txt` sits next to the executable,
    /// otherwise `%APPDATA%\GameUnite` and `%LOCALAPPDATA%\GameUnite` on Windows,
    /// `~/Library/Application Support/GameUnite` and `~/Library/Caches/GameUnite` on macOS,
    /// `$XDG_CONFIG_HOME/gameunite`, `$XDG_CACHE_HOME/gameunite` and `$XDG_DATA_HOME/gameunite`
    /// on Linux.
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
        Self::for_platform(platform::current(), &home, &Xdg::from_env())
    }

    /// The folders of `platform`, with the XDG base folders for Linux. Android is given the
    /// app's files folder through `in_dir` (A0).
    pub fn for_platform(platform: Platform, home: &Path, xdg: &Xdg) -> Self {
        match platform {
            Platform::Windows => Self::detect_windows(),
            Platform::MacOs => {
                let support = home.join("Library/Application Support/GameUnite");
                let caches = home.join("Library/Caches");
                Self {
                    installs_dir: support.join("installed-emulators"),
                    legacy_installs_dir: Some(caches.join("emulators")),
                    ..Self::from_dirs(support, caches.join("GameUnite"))
                }
            }
            Platform::Linux => {
                let base = |v: &Option<PathBuf>, default: &str| {
                    v.clone().unwrap_or_else(|| home.join(default))
                };
                // Before 0.5 the cache went to `$XDG_DATA_HOME` when set, and the emulators
                // next to it, outside GameUnite's folder.
                let legacy = xdg.data.clone().unwrap_or_else(|| home.join(".cache"));
                Self {
                    installs_dir: base(&xdg.data, ".local/share")
                        .join("gameunite")
                        .join("emulators"),
                    legacy_installs_dir: Some(legacy.join("emulators")),
                    ..Self::from_dirs(
                        base(&xdg.config, ".config").join("gameunite"),
                        base(&xdg.cache, ".cache").join("gameunite"),
                    )
                }
            }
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
            installs_dir: local.join("emulators"),
            legacy_installs_dir: None,
            portable: false,
        }
    }

    /// Emulators next to the cache folder (Android: `gameunite/emulators`).
    fn from_dirs(config_dir: PathBuf, cache_dir: PathBuf) -> Self {
        let installs_dir = cache_dir
            .parent()
            .map(|p| p.join("emulators"))
            .unwrap_or_else(|| cache_dir.join("emulators"));
        Self {
            log_dir: cache_dir.join("logs"),
            installs_dir,
            legacy_installs_dir: None,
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
            installs_dir: data.join("emulators"),
            legacy_installs_dir: None,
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

    /// Emulators and tools installed by GameUnite, with `installs.json` and the downloads:
    /// `%LOCALAPPDATA%\GameUnite\emulators` on Windows, `data\emulators` in portable mode,
    /// `~/Library/Application Support/GameUnite/installed-emulators` on macOS,
    /// `$XDG_DATA_HOME/gameunite/emulators` on Linux. Never under a cache folder: the system
    /// may empty it, and GameUnite would forget what it installed.
    pub fn emulators_dir(&self) -> PathBuf {
        self.installs_dir.clone()
    }

    /// Moves the emulators folder of versions before 0.5 (`~/Library/Caches/emulators`,
    /// `~/.cache/emulators`) to `emulators_dir`. Only a folder holding GameUnite's
    /// `installs.json` is moved (the name is generic), and only when the new one has none.
    /// Returns the folder moved.
    pub fn migrate_emulators(&self) -> std::io::Result<Option<PathBuf>> {
        let Some(old) = &self.legacy_installs_dir else {
            return Ok(None);
        };
        if old == &self.installs_dir
            || !old.join("installs.json").is_file()
            || self.installs_dir.join("installs.json").exists()
        {
            return Ok(None);
        }
        if let Some(parent) = self.installs_dir.parent() {
            std::fs::create_dir_all(parent)?;
        }
        // An empty folder made in between would stop the rename.
        let _ = std::fs::remove_dir(&self.installs_dir);
        if std::fs::rename(old, &self.installs_dir).is_err() {
            // Another disk: copy, then remove the old one.
            copy_tree(old, &self.installs_dir)?;
            std::fs::remove_dir_all(old)?;
        }
        Ok(Some(old.clone()))
    }

    pub fn ensure_dirs(&self) -> std::io::Result<()> {
        for dir in [&self.config_dir, &self.cache_dir, &self.log_dir] {
            std::fs::create_dir_all(dir)?;
        }
        Ok(())
    }
}

fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let dest = to.join(entry.file_name());
        let kind = entry.file_type()?;
        if kind.is_dir() {
            copy_tree(&entry.path(), &dest)?;
        } else if kind.is_symlink() {
            #[cfg(unix)]
            std::os::unix::fs::symlink(std::fs::read_link(entry.path())?, &dest)?;
        } else {
            std::fs::copy(entry.path(), &dest)?;
        }
    }
    Ok(())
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
        let p = AppPaths::for_platform(Platform::Linux, home, &Xdg::default());
        assert_eq!(p.config_dir, home.join(".config/gameunite"));
        assert_eq!(p.cache_dir, home.join(".cache/gameunite"));
        assert_eq!(
            p.emulators_dir(),
            home.join(".local/share/gameunite/emulators")
        );
        let xdg = Xdg {
            config: Some("/x/conf".into()),
            data: Some("/x/data".into()),
            cache: Some("/x/cache".into()),
        };
        let p = AppPaths::for_platform(Platform::Linux, home, &xdg);
        assert_eq!(p.config_dir, Path::new("/x/conf/gameunite"));
        assert_eq!(p.cache_dir, Path::new("/x/cache/gameunite"));
        assert_eq!(p.emulators_dir(), Path::new("/x/data/gameunite/emulators"));
        let p = AppPaths::for_platform(Platform::MacOs, Path::new("/Users/u"), &Xdg::default());
        assert_eq!(
            p.config_dir,
            Path::new("/Users/u/Library/Application Support/GameUnite")
        );
        assert_eq!(p.cache_dir, Path::new("/Users/u/Library/Caches/GameUnite"));
        assert_eq!(
            p.log_dir,
            Path::new("/Users/u/Library/Caches/GameUnite/logs")
        );
        assert_eq!(
            p.emulators_dir(),
            Path::new("/Users/u/Library/Application Support/GameUnite/installed-emulators")
        );
        let p = AppPaths::for_platform(Platform::Android, Path::new("/files"), &Xdg::default());
        assert_eq!(p.emulators_dir(), Path::new("/files/gameunite/emulators"));
    }

    /// A macOS layout under `home`, with an emulators folder of an older version.
    fn mac_with_old_installs(home: &Path) -> (AppPaths, PathBuf) {
        let p = AppPaths::for_platform(Platform::MacOs, home, &Xdg::default());
        let old = home.join("Library/Caches/emulators");
        std::fs::create_dir_all(old.join("_telechargements")).unwrap();
        std::fs::create_dir_all(old.join("legendary")).unwrap();
        std::fs::write(old.join("installs.json"), r#"{"emulators":{}}"#).unwrap();
        std::fs::write(old.join("_telechargements/a.zip"), b"zip").unwrap();
        std::fs::write(old.join("legendary/legendary"), b"bin").unwrap();
        (p, old)
    }

    #[test]
    fn the_old_emulators_folder_moves_out_of_the_caches() {
        let tmp = tempfile::tempdir().unwrap();
        let (p, old) = mac_with_old_installs(tmp.path());
        p.ensure_dirs().unwrap();
        assert_eq!(p.migrate_emulators().unwrap(), Some(old.clone()));
        let new = p.emulators_dir();
        assert!(new.join("installs.json").is_file());
        assert_eq!(
            std::fs::read(new.join("_telechargements/a.zip")).unwrap(),
            b"zip"
        );
        assert_eq!(
            std::fs::read(new.join("legendary/legendary")).unwrap(),
            b"bin"
        );
        assert!(!old.exists());
        // Done once: nothing left to move.
        assert_eq!(p.migrate_emulators().unwrap(), None);
    }

    #[test]
    fn a_folder_without_installs_json_or_a_newer_one_is_left_alone() {
        let tmp = tempfile::tempdir().unwrap();
        // Another program's `emulators` folder in the caches.
        let p = AppPaths::for_platform(Platform::MacOs, tmp.path(), &Xdg::default());
        let other = tmp.path().join("Library/Caches/emulators");
        std::fs::create_dir_all(&other).unwrap();
        std::fs::write(other.join("theirs.txt"), b"x").unwrap();
        assert_eq!(p.migrate_emulators().unwrap(), None);
        assert!(other.join("theirs.txt").is_file());

        // Both exist: the new folder wins, the old one stays for the user to look at.
        let tmp = tempfile::tempdir().unwrap();
        let (p, old) = mac_with_old_installs(tmp.path());
        std::fs::create_dir_all(p.emulators_dir()).unwrap();
        std::fs::write(p.emulators_dir().join("installs.json"), b"{}").unwrap();
        assert_eq!(p.migrate_emulators().unwrap(), None);
        assert!(old.join("installs.json").is_file());
        assert_eq!(
            std::fs::read(p.emulators_dir().join("installs.json")).unwrap(),
            b"{}"
        );
    }

    #[test]
    fn windows_and_portable_have_nothing_to_move() {
        let tmp = tempfile::tempdir().unwrap();
        let p = AppPaths::portable(tmp.path());
        assert_eq!(p.emulators_dir(), tmp.path().join("data").join("emulators"));
        assert_eq!(p.migrate_emulators().unwrap(), None);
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
