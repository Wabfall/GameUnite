//! Windows registry and well-known folders.

use std::path::{Path, PathBuf};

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

#[cfg(target_os = "macos")]
pub fn steam_dir() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os(STEAM_DIR_ENV) {
        return Some(PathBuf::from(dir));
    }
    steam_dir_in(&dirs::home_dir()?)
}

/// macOS Steam folder under a given home (tests pass a temporary one).
#[cfg(target_os = "macos")]
pub fn steam_dir_in(home: &Path) -> Option<PathBuf> {
    let dir = home.join("Library/Application Support/Steam");
    dir.is_dir().then_some(dir)
}

#[cfg(all(not(windows), not(target_os = "macos")))]
pub fn steam_dir() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os(STEAM_DIR_ENV) {
        return Some(PathBuf::from(dir));
    }
    steam_dirs(&dirs::home_dir()?).into_iter().next()
}

/// Linux Steam folders that exist: native, the `~/.steam/steam` symlink and the Flatpak.
/// Symlinks to the same folder are deduplicated by canonical path.
pub fn steam_dirs(home: &Path) -> Vec<PathBuf> {
    let candidates = [
        home.join(".local/share/Steam"),
        home.join(".steam/steam"),
        home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam"),
    ];
    let mut out: Vec<PathBuf> = Vec::new();
    for dir in candidates {
        if !dir.is_dir() {
            continue;
        }
        let canonical = dir.canonicalize().unwrap_or_else(|_| dir.clone());
        if !out
            .iter()
            .any(|d| d.canonicalize().unwrap_or_else(|_| d.clone()) == canonical)
        {
            out.push(dir);
        }
    }
    out
}

/// The Heroic config folder to read: the first existing one.
pub fn heroic_config_dir() -> Option<PathBuf> {
    heroic_config_dirs(&dirs::home_dir()?).into_iter().next()
}

/// Heroic's config folders that exist: native, then the Flatpak.
pub fn heroic_config_dirs(home: &Path) -> Vec<PathBuf> {
    [
        home.join(".config/heroic"),
        home.join(".var/app/com.heroicgameslauncher.hgl/config/heroic"),
    ]
    .into_iter()
    .filter(|d| d.is_dir())
    .collect()
}

#[cfg(not(windows))]
pub fn ubisoft_installs() -> Vec<(String, PathBuf)> {
    Vec::new()
}

#[cfg(windows)]
pub fn epic_manifests_dir() -> PathBuf {
    let program_data = std::env::var_os("ProgramData")
        .map_or_else(|| PathBuf::from(r"C:\ProgramData"), PathBuf::from);
    program_data.join(r"Epic\EpicGamesLauncher\Data\Manifests")
}

#[cfg(target_os = "macos")]
pub fn epic_manifests_dir() -> PathBuf {
    dirs::home_dir()
        .unwrap_or_default()
        .join("Library/Application Support/Epic/EpicGamesLauncher/Data/Manifests")
}

#[cfg(all(not(windows), not(target_os = "macos")))]
pub fn epic_manifests_dir() -> PathBuf {
    PathBuf::from(".")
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
        let home = std::env::var_os("HOME").map_or_else(|| PathBuf::from("."), PathBuf::from);
        heroic_config_dirs(&home)
            .into_iter()
            .next()
            .unwrap_or_else(|| home.join(".config/heroic"))
            .join("gog_store/installed.json")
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

#[cfg(windows)]
pub fn galaxy_db() -> PathBuf {
    let program_data = std::env::var_os("ProgramData")
        .map_or_else(|| PathBuf::from(r"C:\ProgramData"), PathBuf::from);
    program_data.join(r"GOG.com\Galaxy\storage\galaxy-2.0.db")
}

/// GOG Galaxy's database on macOS (verify on a Mac with Galaxy installed: M1 step 3).
#[cfg(target_os = "macos")]
pub fn galaxy_db() -> PathBuf {
    PathBuf::from("/Users/Shared/GOG.com/Galaxy/Storage/galaxy-2.0.db")
}

#[cfg(all(not(windows), not(target_os = "macos")))]
pub fn galaxy_db() -> PathBuf {
    PathBuf::from(".")
}

#[cfg(windows)]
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

#[cfg(not(windows))]
pub fn uninstall_entries() -> Vec<crate::uninstall::UninstallEntry> {
    Vec::new()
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

/// Riot Client data folder (`RiotClientInstalls.json`, `Metadata/`).
pub fn riot_data_dir() -> Option<PathBuf> {
    let dir = if cfg!(windows) {
        PathBuf::from(std::env::var_os("ProgramData").unwrap_or_else(|| r"C:\ProgramData".into()))
            .join("Riot Games")
    } else if cfg!(target_os = "macos") {
        PathBuf::from("/Users/Shared/Riot Games")
    } else {
        return None;
    };
    dir.is_dir().then_some(dir)
}

fn local_app_data() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
}

fn program_files() -> Vec<PathBuf> {
    ["ProgramFiles", "ProgramFiles(x86)"]
        .iter()
        .filter_map(|k| std::env::var_os(k).map(PathBuf::from))
        .collect()
}

/// Where the Ankama Launcher may be installed.
pub fn ankama_candidates() -> Vec<PathBuf> {
    let mut v = Vec::new();
    if cfg!(windows) {
        if let Some(l) = local_app_data() {
            v.push(l.join(r"Programs\Ankama Launcher\Ankama Launcher.exe"));
            v.push(l.join(r"Programs\zaap\Ankama Launcher.exe"));
        }
        for p in program_files() {
            v.push(p.join(r"Ankama\Ankama Launcher\Ankama Launcher.exe"));
        }
    } else if cfg!(target_os = "macos") {
        v.push(PathBuf::from("/Applications/Ankama Launcher.app"));
        if let Some(h) = dirs::home_dir() {
            v.push(h.join("Applications/Ankama Launcher.app"));
        }
    } else if let Some(h) = dirs::home_dir() {
        v.push(h.join("Applications/Ankama-Launcher-x86_64.AppImage"));
        v.push(PathBuf::from("/opt/ankama-launcher/ankama-launcher"));
        v.push(PathBuf::from("/usr/bin/ankama-launcher"));
    }
    v
}

/// What the Ankama Launcher knows of each of its games (`<game>/<release>/release.json`).
pub fn ankama_repositories() -> Vec<PathBuf> {
    dirs::config_dir()
        .into_iter()
        .map(|d| d.join("zaap").join("repositories").join("production"))
        .collect()
}

/// Where games of no store may be. `known`: the games found already, whose stores install in
/// folders others share (`E:\Library`).
pub fn local_places(known: &[crate::PcGame]) -> crate::local::Places {
    use crate::local::{games_dirs_in, Places};
    let mut places = Places::default();
    let home = dirs::home_dir();
    if let Some(home) = &home {
        places.games.extend(games_dirs_in(home));
    }
    if cfg!(target_os = "macos") {
        places.apps.push(PathBuf::from("/Applications"));
        if let Some(home) = &home {
            places.apps.push(home.join("Applications"));
        }
        places.apps.append(&mut places.games);
        return places;
    }
    if !cfg!(windows) {
        let data = |d: PathBuf| d.join("applications");
        places.menus.extend(dirs::data_dir().map(data));
        if let Some(home) = &home {
            places
                .menus
                .push(home.join(".local/share/flatpak/exports/share/applications"));
        }
        for dir in [
            "/usr/local/share/applications",
            "/usr/share/applications",
            "/var/lib/flatpak/exports/share/applications",
            "/var/lib/snapd/desktop/applications",
        ] {
            places.menus.push(PathBuf::from(dir));
        }
        return places;
    }
    for drive in 'C'..='Z' {
        places
            .games
            .extend(games_dirs_in(Path::new(&format!(r"{drive}:\"))));
    }
    let system = |p: &Path| {
        let p = p.to_string_lossy().replace('/', "\\").to_lowercase();
        [
            r"\program files",
            r"\programdata",
            r"\appdata\",
            r":\windows\",
            r"\xboxgames",
            r"\steamapps\",
        ]
        .iter()
        .any(|s| p.contains(s))
    };
    for g in known.iter().filter(|g| g.installed) {
        let Some(parent) = g.install_dir.as_deref().and_then(Path::parent) else {
            continue;
        };
        if parent.parent().is_some()
            && !system(parent)
            && !places
                .games
                .iter()
                .chain(&places.shared)
                .any(|d| crate::same_dir(d, parent))
        {
            places.shared.push(parent.to_path_buf());
        }
    }
    let shared = |p: &Path| {
        p.parent().is_none()
            || program_files().iter().any(|d| crate::same_dir(d, p))
            || std::env::var_os("SystemRoot").is_some_and(|w| p.starts_with(w))
    };
    places.installs = uninstall_entries()
        .into_iter()
        .filter_map(|e| Some((e.display_name, e.install_location?)))
        .filter(|(_, dir)| !shared(dir))
        .collect();
    places.shortcuts.extend(dirs::desktop_dir());
    if let Some(public) = std::env::var_os("PUBLIC") {
        places.shortcuts.push(PathBuf::from(public).join("Desktop"));
    }
    for var in ["APPDATA", "ProgramData"] {
        if let Some(dir) = std::env::var_os(var) {
            places
                .shortcuts
                .push(PathBuf::from(dir).join(r"Microsoft\Windows\Start Menu\Programs"));
        }
    }
    places
}

/// Where the official Minecraft Launcher may be installed.
pub fn minecraft_candidates() -> Vec<PathBuf> {
    let mut v = Vec::new();
    if cfg!(windows) {
        for p in program_files() {
            v.push(p.join(r"Minecraft Launcher\MinecraftLauncher.exe"));
        }
        for root in xbox_roots() {
            v.push(root.join(r"Minecraft Launcher\Content\Minecraft.exe"));
        }
    } else if cfg!(target_os = "macos") {
        v.push(PathBuf::from("/Applications/Minecraft.app"));
    } else {
        v.push(PathBuf::from("/usr/bin/minecraft-launcher"));
        v.push(PathBuf::from("/opt/minecraft-launcher/minecraft-launcher"));
    }
    v
}

/// Prism Launcher installs: (data folder, program, arguments before `--launch`).
pub fn prism_installs() -> Vec<(PathBuf, PathBuf, Vec<String>)> {
    let mut out = Vec::new();
    let Some(home) = dirs::home_dir() else {
        return out;
    };
    if cfg!(windows) {
        let data = std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("PrismLauncher"));
        let exe = local_app_data().map(|l| l.join(r"Programs\PrismLauncher\prismlauncher.exe"));
        if let (Some(d), Some(e)) = (data, exe) {
            if d.is_dir() && e.exists() {
                out.push((d, e, Vec::new()));
            }
        }
    } else if cfg!(target_os = "macos") {
        let d = home.join("Library/Application Support/PrismLauncher");
        let e = PathBuf::from("/Applications/Prism Launcher.app/Contents/MacOS/prismlauncher");
        if d.is_dir() && e.exists() {
            out.push((d, e, Vec::new()));
        }
    } else {
        let native = home.join(".local/share/PrismLauncher");
        if native.is_dir() {
            out.push((native, PathBuf::from("prismlauncher"), Vec::new()));
        }
        let flatpak = home.join(".var/app/org.prismlauncher.PrismLauncher/data/PrismLauncher");
        if flatpak.is_dir() {
            out.push((
                flatpak,
                PathBuf::from("flatpak"),
                vec!["run".into(), "org.prismlauncher.PrismLauncher".into()],
            ));
        }
    }
    out
}

/// Amazon Games' install database (Windows).
pub fn amazon_db() -> Option<PathBuf> {
    let db = local_app_data()?.join(r"Amazon Games\Data\Games\Sql\GameInstallInfo.sqlite");
    (cfg!(windows) && db.is_file()).then_some(db)
}

/// butler databases of the itch.io app (and of its Flatpak on Linux).
pub fn itch_dbs() -> Vec<PathBuf> {
    let mut v = Vec::new();
    if cfg!(windows) {
        if let Some(a) = std::env::var_os("APPDATA") {
            v.push(PathBuf::from(a).join(r"itch\db\butler.db"));
        }
    } else if let Some(h) = dirs::home_dir() {
        if cfg!(target_os = "macos") {
            v.push(h.join("Library/Application Support/itch/db/butler.db"));
        } else {
            v.push(h.join(".config/itch/db/butler.db"));
            v.push(h.join(".var/app/io.itch.itch/config/itch/db/butler.db"));
        }
    }
    v.retain(|p| p.is_file());
    v
}

/// The Rockstar Games Launcher (Windows), opened for a game without its own `Play*.exe`.
pub fn rockstar_launcher() -> Option<PathBuf> {
    program_files()
        .into_iter()
        .map(|p| p.join(r"Rockstar Games\Launcher\Launcher.exe"))
        .find(|p| p.is_file())
}

/// HoYoPlay (Genshin Impact, Honkai: Star Rail, Zenless Zone Zero), Windows.
pub fn hoyoplay_candidates() -> Vec<PathBuf> {
    if !cfg!(windows) {
        return Vec::new();
    }
    program_files()
        .into_iter()
        .map(|p| p.join(r"HoYoPlay\launcher.exe"))
        .collect()
}

/// Wargaming Game Center (World of Tanks, World of Warships), Windows.
pub fn wargaming_candidates() -> Vec<PathBuf> {
    if !cfg!(windows) {
        return Vec::new();
    }
    let mut v: Vec<PathBuf> = std::env::var_os("ProgramData")
        .map(|d| vec![PathBuf::from(d).join(r"Wargaming.net\GameCenter\wgc.exe")])
        .unwrap_or_default();
    v.extend(
        program_files()
            .into_iter()
            .map(|p| p.join(r"Wargaming.net\GameCenter\wgc.exe")),
    );
    v
}

/// Roblox: the newest `Versions\<v>\RobloxPlayerBeta.exe` on Windows, the app on macOS.
pub fn roblox_candidates() -> Vec<PathBuf> {
    if cfg!(target_os = "macos") {
        return vec![PathBuf::from("/Applications/Roblox.app")];
    }
    if !cfg!(windows) {
        return Vec::new();
    }
    let Some(versions) = local_app_data().map(|l| l.join(r"Roblox\Versions")) else {
        return Vec::new();
    };
    let mut found: Vec<(std::time::SystemTime, PathBuf)> = std::fs::read_dir(versions)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path().join("RobloxPlayerBeta.exe"))
        .filter_map(|p| Some((p.metadata().ok()?.modified().ok()?, p)))
        .collect();
    found.sort();
    found.pop().map(|(_, p)| vec![p]).unwrap_or_default()
}

/// Lutris databases (native and Flatpak): (pga.db, program, arguments before the game URI).
pub fn lutris_installs() -> Vec<(PathBuf, PathBuf, Vec<String>)> {
    let mut out = Vec::new();
    if cfg!(windows) || cfg!(target_os = "macos") {
        return out;
    }
    let Some(home) = dirs::home_dir() else {
        return out;
    };
    let native = home.join(".local/share/lutris/pga.db");
    if native.is_file() {
        out.push((native, PathBuf::from("lutris"), Vec::new()));
    }
    let flatpak = home.join(".var/app/net.lutris.Lutris/data/lutris/pga.db");
    if flatpak.is_file() {
        out.push((
            flatpak,
            PathBuf::from("flatpak"),
            vec!["run".into(), "net.lutris.Lutris".into()],
        ));
    }
    out
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;

    #[test]
    fn finds_steam_in_the_mac_library() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("Library/Application Support/Steam");
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(steam_dir_in(tmp.path()), Some(dir));
        let empty = tempfile::tempdir().unwrap();
        assert_eq!(steam_dir_in(empty.path()), None);
    }
}

#[cfg(test)]
mod linux_path_tests {
    use super::*;

    #[test]
    fn finds_native_and_flatpak_steam_folders() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path();
        assert!(steam_dirs(home).is_empty());
        let native = home.join(".local/share/Steam");
        let flatpak = home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam");
        std::fs::create_dir_all(&native).unwrap();
        std::fs::create_dir_all(&flatpak).unwrap();
        std::fs::create_dir_all(home.join(".steam/steam")).unwrap();
        let dirs = steam_dirs(home);
        assert_eq!(dirs.len(), 3);
        assert!(dirs.contains(&native));
        assert!(dirs.contains(&flatpak));
    }

    #[cfg(unix)]
    #[test]
    fn the_steam_symlink_is_not_listed_twice() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path();
        let real = home.join(".local/share/Steam");
        std::fs::create_dir_all(&real).unwrap();
        std::fs::create_dir_all(home.join(".steam")).unwrap();
        std::os::unix::fs::symlink(&real, home.join(".steam/steam")).unwrap();
        assert_eq!(steam_dirs(home), vec![real]);
    }

    #[test]
    fn finds_heroic_native_and_flatpak_folders() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path();
        assert!(heroic_config_dirs(home).is_empty());
        let native = home.join(".config/heroic");
        let flatpak = home.join(".var/app/com.heroicgameslauncher.hgl/config/heroic");
        std::fs::create_dir_all(&native).unwrap();
        assert_eq!(heroic_config_dirs(home), vec![native.clone()]);
        std::fs::create_dir_all(&flatpak).unwrap();
        assert_eq!(heroic_config_dirs(home), vec![native, flatpak]);
    }
}
