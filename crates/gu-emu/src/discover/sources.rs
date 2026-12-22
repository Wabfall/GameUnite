//! The places an emulator can already be installed, one function per source.

use super::DiscoverEnv;
use crate::detect::HostOs;
use crate::known::{identify, is_tool};
use std::path::{Path, PathBuf};

fn is_exe(p: &Path, host: HostOs) -> bool {
    let unix = host != HostOs::Windows;
    match p.extension() {
        Some(e) if e.eq_ignore_ascii_case("exe") => true,
        // Linux AppImages and the extensionless binaries of `PATH` and EmuDeck.
        Some(e) if e.eq_ignore_ascii_case("AppImage") => unix,
        // macOS executables inside a bundle, and the CLI tools on `PATH`, have no extension.
        None => unix,
        // Flatpak exports are named by their reverse-DNS id: `net.pcsx2.PCSX2`.
        _ => {
            unix && p
                .file_name()
                .map(|n| n.to_string_lossy().matches('.').count() >= 2)
                .unwrap_or(false)
        }
    }
}

/// The executable that identifies an emulator: a `.exe`, an extensionless macOS binary, or
/// the executable inside a `.app` bundle (`Contents/MacOS`).
fn emulator_exe(env: &dyn DiscoverEnv, p: &Path, host: HostOs) -> Option<PathBuf> {
    if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("app")) && env.is_dir(p) {
        return app_executable(env, p);
    }
    if !env.is_dir(p) && is_exe(p, host) && !is_tool(p) && identify(p).is_some() {
        return Some(p.to_path_buf());
    }
    None
}

/// The bundle's main executable: the one named like the bundle, else the first file of
/// `Contents/MacOS` that names a known emulator.
fn app_executable(env: &dyn DiscoverEnv, bundle: &Path) -> Option<PathBuf> {
    let stem = bundle.file_stem()?.to_string_lossy().to_lowercase();
    let files: Vec<PathBuf> = env
        .list_dir(&bundle.join("Contents").join("MacOS"))
        .into_iter()
        .filter(|p| !env.is_dir(p))
        .collect();
    files
        .iter()
        .find(|p| {
            p.file_stem()
                .is_some_and(|s| s.to_string_lossy().to_lowercase() == stem)
                && identify(p).is_some()
        })
        .or_else(|| files.iter().find(|p| identify(p).is_some()))
        .cloned()
}

fn recognised(env: &dyn DiscoverEnv, p: &Path, host: HostOs) -> Option<PathBuf> {
    emulator_exe(env, p, host)
}

fn top_level(env: &dyn DiscoverEnv, dir: &Path, host: HostOs) -> Vec<PathBuf> {
    env.list_dir(dir)
        .into_iter()
        .filter_map(|p| recognised(env, &p, host))
        .collect()
}

/// Uninstall list: the `DisplayIcon` executable, else the ones at the top of
/// `InstallLocation`.
pub fn uninstall(env: &dyn DiscoverEnv, host: HostOs) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for (_name, location, icon) in env.uninstall_entries() {
        let from_icon = icon.map(|p| {
            let raw = p.to_string_lossy();
            let cut = raw.split(',').next().unwrap_or("").trim().trim_matches('"');
            PathBuf::from(cut)
        });
        if let Some(icon) = from_icon.filter(|p| recognised(env, p, host).is_some()) {
            out.push(icon);
        } else if let Some(dir) = location {
            out.extend(top_level(env, &dir, host));
        }
    }
    out
}

/// `<scoop>\apps\<app>\current\`, top level and one level down.
pub fn scoop(env: &dyn DiscoverEnv, host: HostOs) -> Vec<PathBuf> {
    let Some(root) = env.scoop_root() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for app in env.list_dir(&root.join("apps")) {
        let current = app.join("current");
        for p in env.list_dir(&current) {
            if let Some(exe) = recognised(env, &p, host) {
                out.push(exe);
            } else if env.is_dir(&p) {
                out.extend(top_level(env, &p, host));
            }
        }
    }
    out
}

pub fn shortcuts(env: &dyn DiscoverEnv, host: HostOs) -> Vec<PathBuf> {
    env.shortcut_targets()
        .into_iter()
        .filter_map(|p| recognised(env, &p, host))
        .collect()
}

/// Executables at the top of each `PATH` folder.
pub fn path(env: &dyn DiscoverEnv, host: HostOs) -> Vec<PathBuf> {
    env.path_dirs()
        .iter()
        .flat_map(|d| top_level(env, d, host))
        .collect()
}

/// Executables at the top of `steamapps\common\<game>` of every Steam library.
pub fn steam(env: &dyn DiscoverEnv, host: HostOs) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for lib in env.steam_libraries() {
        let common = lib.join("steamapps").join("common");
        for game in env.list_dir(&common) {
            out.extend(top_level(env, &game, host));
        }
    }
    out
}

const SKIPPED: [&str; 7] = [
    "saves", "roms", "bios", "shaders", "cores", "system", "assets",
];

/// Walk of every common emulation folder, depth 3, executables only.
pub fn folders(env: &dyn DiscoverEnv, host: HostOs) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for dir in env.common_dirs() {
        walk(env, &dir, 3, host, &mut out);
    }
    out
}

fn walk(env: &dyn DiscoverEnv, dir: &Path, depth: u8, host: HostOs, out: &mut Vec<PathBuf>) {
    if depth == 0 {
        return;
    }
    for p in env.list_dir(dir) {
        if let Some(exe) = recognised(env, &p, host) {
            out.push(exe);
        } else if env.is_dir(&p) {
            let name = p
                .file_name()
                .map(|n| n.to_string_lossy().to_lowercase())
                .unwrap_or_default();
            if !SKIPPED.contains(&name.as_str()) {
                walk(env, &p, depth - 1, host, out);
            }
        }
    }
}
