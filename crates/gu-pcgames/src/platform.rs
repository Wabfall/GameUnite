//! Windows registry and well-known folders.

use std::path::PathBuf;

#[cfg(windows)]
pub fn steam_dir() -> Option<PathBuf> {
    use winreg::{enums::HKEY_CURRENT_USER, RegKey};
    let key = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(r"Software\Valve\Steam")
        .ok()?;
    let path: String = key.get_value("SteamPath").ok()?;
    Some(PathBuf::from(path))
}

#[cfg(windows)]
pub fn ubisoft_installs() -> Vec<(String, PathBuf)> {
    use winreg::{enums::HKEY_LOCAL_MACHINE, RegKey};
    let Ok(key) = RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey(r"SOFTWARE\WOW6432Node\Ubisoft\Launcher\Installs")
    else {
        return Vec::new();
    };
    key.enum_keys()
        .flatten()
        .filter_map(|id| {
            let dir: String = key.open_subkey(&id).ok()?.get_value("InstallDir").ok()?;
            Some((id, PathBuf::from(dir)))
        })
        .collect()
}

#[cfg(not(windows))]
pub fn steam_dir() -> Option<PathBuf> {
    None
}

#[cfg(not(windows))]
pub fn ubisoft_installs() -> Vec<(String, PathBuf)> {
    Vec::new()
}

pub fn epic_manifests_dir() -> PathBuf {
    let program_data = std::env::var_os("ProgramData")
        .map_or_else(|| PathBuf::from(r"C:\ProgramData"), PathBuf::from);
    program_data.join(r"Epic\EpicGamesLauncher\Data\Manifests")
}
