//! The places an emulator can already be installed, one function per source.

use super::DiscoverEnv;
use crate::known::identify;
use std::path::{Path, PathBuf};

fn is_exe(p: &Path) -> bool {
    p.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe"))
}

fn recognised(p: &Path) -> bool {
    is_exe(p) && identify(p).is_some()
}

fn top_level(env: &dyn DiscoverEnv, dir: &Path) -> Vec<PathBuf> {
    env.list_dir(dir)
        .into_iter()
        .filter(|p| recognised(p))
        .collect()
}

/// Uninstall list: the `DisplayIcon` executable, else the ones at the top of
/// `InstallLocation`.
pub fn uninstall(env: &dyn DiscoverEnv) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for (_name, location, icon) in env.uninstall_entries() {
        let from_icon = icon.and_then(|p| {
            let raw = p.to_string_lossy();
            let cut = raw.split(',').next().unwrap_or("").trim().trim_matches('"');
            Some(PathBuf::from(cut))
        });
        if let Some(icon) = from_icon.filter(|p| recognised(p)) {
            out.push(icon);
        } else if let Some(dir) = location {
            out.extend(top_level(env, &dir));
        }
    }
    out
}

/// `<scoop>\apps\<app>\current\`, top level and one level down.
pub fn scoop(env: &dyn DiscoverEnv) -> Vec<PathBuf> {
    let Some(root) = env.scoop_root() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for app in env.list_dir(&root.join("apps")) {
        let current = app.join("current");
        for p in env.list_dir(&current) {
            if recognised(&p) {
                out.push(p);
            } else if env.is_dir(&p) {
                out.extend(top_level(env, &p));
            }
        }
    }
    out
}

pub fn shortcuts(env: &dyn DiscoverEnv) -> Vec<PathBuf> {
    env.shortcut_targets()
        .into_iter()
        .filter(|p| recognised(p))
        .collect()
}

/// Executables at the top of each `PATH` folder.
pub fn path(env: &dyn DiscoverEnv) -> Vec<PathBuf> {
    env.path_dirs()
        .iter()
        .flat_map(|d| top_level(env, d))
        .collect()
}

/// Executables at the top of `steamapps\common\<game>` of every Steam library.
pub fn steam(env: &dyn DiscoverEnv) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for lib in env.steam_libraries() {
        let common = lib.join("steamapps").join("common");
        for game in env.list_dir(&common) {
            out.extend(top_level(env, &game));
        }
    }
    out
}

const SKIPPED: [&str; 7] = [
    "saves", "roms", "bios", "shaders", "cores", "system", "assets",
];

/// Walk of every common emulation folder, depth 3, executables only.
pub fn folders(env: &dyn DiscoverEnv) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for dir in env.common_dirs() {
        walk(env, &dir, 3, &mut out);
    }
    out
}

fn walk(env: &dyn DiscoverEnv, dir: &Path, depth: u8, out: &mut Vec<PathBuf>) {
    if depth == 0 {
        return;
    }
    for p in env.list_dir(dir) {
        if recognised(&p) {
            out.push(p);
        } else if env.is_dir(&p) {
            let name = p
                .file_name()
                .map(|n| n.to_string_lossy().to_lowercase())
                .unwrap_or_default();
            if !SKIPPED.contains(&name.as_str()) {
                walk(env, &p, depth - 1, out);
            }
        }
    }
}
