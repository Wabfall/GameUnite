//! Windows registry and well-known folders.

use std::path::PathBuf;

/// Steam folder used instead of the one in the registry (tests, portable setups).
pub const STEAM_DIR_ENV: &str = "GAMEUNITE_STEAM_DIR";

#[cfg(windows)]
pub fn steam_dir() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os(STEAM_DIR_ENV) {
        return Some(PathBuf::from(dir));
    }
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
    std::env::var_os(STEAM_DIR_ENV).map(PathBuf::from)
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

/// Legendary's metadata folders: Heroic's copy first, then a standalone Legendary.
pub fn legendary_metadata_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(appdata) = std::env::var_os("APPDATA") {
        dirs.push(PathBuf::from(appdata).join(r"heroic\legendaryConfig\legendary\metadata"));
    }
    if let Some(home) = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")) {
        dirs.push(PathBuf::from(home).join(".config/legendary/metadata"));
    }
    dirs
}

/// Heroic's record of installed GOG games (`gog_store/installed.json`).
pub fn heroic_gog_installed() -> PathBuf {
    if cfg!(windows) {
        std::env::var_os("APPDATA")
            .map_or_else(|| PathBuf::from(r"C:\Users"), PathBuf::from)
            .join(r"heroic\gog_store\installed.json")
    } else {
        std::env::var_os("HOME")
            .map_or_else(|| PathBuf::from("."), PathBuf::from)
            .join(".config/heroic/gog_store/installed.json")
    }
}

#[cfg(windows)]
pub fn gog_installs() -> Vec<crate::gog::GogInstall> {
    use winreg::{enums::HKEY_LOCAL_MACHINE, RegKey};
    let Ok(key) =
        RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(r"SOFTWARE\WOW6432Node\GOG.com\Games")
    else {
        return Vec::new();
    };
    key.enum_keys()
        .flatten()
        .filter_map(|id| {
            let k = key.open_subkey(&id).ok()?;
            let name: String = k.get_value("gameName").ok()?;
            let dir: String = k.get_value("path").ok()?;
            let exe: String = k.get_value("exe").ok()?;
            Some(crate::gog::GogInstall {
                id,
                name,
                dir: dir.into(),
                exe: exe.into(),
            })
        })
        .collect()
}

#[cfg(not(windows))]
pub fn gog_installs() -> Vec<crate::gog::GogInstall> {
    Vec::new()
}

pub fn galaxy_db() -> PathBuf {
    let program_data = std::env::var_os("ProgramData")
        .map_or_else(|| PathBuf::from(r"C:\ProgramData"), PathBuf::from);
    program_data.join(r"GOG.com\Galaxy\storage\galaxy-2.0.db")
}

pub fn uninstall_entries() -> Vec<crate::uninstall::UninstallEntry> {
    gu_winreg::uninstall_entries()
        .into_iter()
        .map(|e| crate::uninstall::UninstallEntry {
            display_name: e.display_name,
            install_location: e.install_location,
            uninstall_string: e.uninstall_string,
        })
        .collect()
}

/// `<drive>:\XboxGames` on every fixed drive that has one.
pub fn xbox_roots() -> Vec<PathBuf> {
    ('C'..='Z')
        .map(|d| PathBuf::from(format!(r"{d}:\XboxGames")))
        .filter(|p| p.is_dir())
        .collect()
}

#[cfg(windows)]
pub fn appx_packages() -> Vec<(String, PathBuf)> {
    use winreg::{enums::HKEY_CURRENT_USER, RegKey};
    let Ok(key) = RegKey::predef(HKEY_CURRENT_USER).open_subkey(
        r"Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\Repository\Packages",
    ) else {
        return Vec::new();
    };
    key.enum_keys()
        .flatten()
        .filter_map(|full| {
            let root: String = key
                .open_subkey(&full)
                .ok()?
                .get_value("PackageRootFolder")
                .ok()?;
            Some((full, PathBuf::from(root)))
        })
        .collect()
}

#[cfg(not(windows))]
pub fn appx_packages() -> Vec<(String, PathBuf)> {
    Vec::new()
}
