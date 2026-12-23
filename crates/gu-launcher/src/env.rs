//! What the launcher needs from the machine, behind a trait so tests can fake it.

use std::path::{Path, PathBuf};

/// What Android tells of an installed app before a game is sent to it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AppAccess {
    /// It can open the player's files by path.
    pub reads_files: bool,
    /// Play Store version of RetroArch: the cores it has. `None`: it does not say.
    pub cores: Option<Vec<String>>,
}

pub trait HostEnv: Send + Sync {
    /// `HKCU`/`HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\<exe>` default value.
    fn registry_app_path(&self, exe: &str) -> Option<PathBuf>;
    /// `<key>\<value name>` in `HKCU` then `HKLM`.
    fn registry_value(&self, entry: &str) -> Option<String>;
    /// First match in `PATH`.
    fn which(&self, exe: &str) -> Option<PathBuf>;
    /// The user's home folder, for `~` in the macOS and Linux find rules.
    fn home(&self) -> Option<PathBuf>;
    fn exists(&self, path: &Path) -> bool;
    /// Matches of a pattern with `*`, sorted.
    fn glob(&self, pattern: &str) -> Vec<PathBuf>;
    /// Packages installed on Android, for `androidpackage` find rules; empty elsewhere.
    fn installed_packages(&self) -> Vec<String> {
        Vec::new()
    }

    /// Android only.
    fn app_access(&self, _package: &str) -> Option<AppAccess> {
        None
    }
}

pub struct RealEnv;

impl HostEnv for RealEnv {
    fn registry_app_path(&self, exe: &str) -> Option<PathBuf> {
        registry::app_path(exe)
    }

    fn registry_value(&self, entry: &str) -> Option<String> {
        registry::value(entry)
    }

    fn which(&self, exe: &str) -> Option<PathBuf> {
        let path = std::env::var_os("PATH")?;
        std::env::split_paths(&path)
            .map(|d| d.join(exe))
            .find(|p| p.is_file())
    }

    fn home(&self) -> Option<PathBuf> {
        dirs::home_dir()
    }

    fn exists(&self, path: &Path) -> bool {
        path.is_file()
    }

    fn glob(&self, pattern: &str) -> Vec<PathBuf> {
        let mut v: Vec<PathBuf> = glob::glob(pattern)
            .map(|it| it.flatten().filter(|p| p.is_file()).collect())
            .unwrap_or_default();
        v.sort();
        v
    }
}

#[cfg(windows)]
mod registry {
    use std::path::PathBuf;
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
    use winreg::RegKey;

    const ROOTS: [winreg::HKEY; 2] = [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE];

    pub fn app_path(exe: &str) -> Option<PathBuf> {
        let sub = format!(r"SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\{exe}");
        ROOTS.into_iter().find_map(|root| {
            let v: String = RegKey::predef(root)
                .open_subkey(&sub)
                .ok()?
                .get_value("")
                .ok()?;
            Some(PathBuf::from(v.trim_matches('"')))
        })
    }

    pub fn value(entry: &str) -> Option<String> {
        let entry = entry
            .trim_start_matches(r"HKEY_CURRENT_USER\")
            .trim_start_matches(r"HKEY_LOCAL_MACHINE\");
        let (key, name) = entry.rsplit_once('\\')?;
        ROOTS.into_iter().find_map(|root| {
            RegKey::predef(root)
                .open_subkey(key)
                .ok()?
                .get_value::<String, _>(name)
                .ok()
        })
    }
}

#[cfg(not(windows))]
mod registry {
    use std::path::PathBuf;

    pub fn app_path(_exe: &str) -> Option<PathBuf> {
        None
    }

    pub fn value(_entry: &str) -> Option<String> {
        None
    }
}
