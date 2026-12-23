//! Linux: Flatpak exports, AppImages, `~/.local/bin`, EmuDeck's tools and `PATH`.

use super::DiscoverEnv;
use crate::detect::{DirEnv, RealDirs};
use std::path::{Path, PathBuf};

pub struct LinuxDiscoverEnv {
    extra_dirs: Vec<PathBuf>,
}

impl LinuxDiscoverEnv {
    pub fn new(extra_dirs: Vec<PathBuf>) -> Self {
        Self { extra_dirs }
    }
}

impl DirEnv for LinuxDiscoverEnv {
    fn exists(&self, p: &Path) -> bool {
        RealDirs.exists(p)
    }

    fn is_dir(&self, p: &Path) -> bool {
        RealDirs.is_dir(p)
    }

    fn known(&self, name: &str) -> Option<PathBuf> {
        RealDirs.known(name)
    }

    fn home(&self) -> Option<PathBuf> {
        RealDirs.home()
    }
}

/// SD cards and USB disks mounted by the desktop (`/run/media/<label>` or
/// `/run/media/<user>/<label>`).
fn mounts() -> Vec<PathBuf> {
    let mut out = Vec::new();
    let Ok(users) = std::fs::read_dir("/run/media") else {
        return out;
    };
    for entry in users.flatten() {
        let path = entry.path();
        let Ok(inner) = std::fs::read_dir(&path) else {
            continue;
        };
        let labels: Vec<PathBuf> = inner
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .collect();
        if labels.is_empty() {
            out.push(path);
        } else {
            out.extend(labels);
        }
    }
    out
}

/// `Exec=` of the `.desktop` files of the user's menu.
fn desktop_targets(home: &Path) -> Vec<PathBuf> {
    let dir = home.join(".local/share/applications");
    let Ok(rd) = std::fs::read_dir(&dir) else {
        return Vec::new();
    };
    rd.flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "desktop"))
        .filter_map(|e| std::fs::read_to_string(e.path()).ok())
        .filter_map(|text| {
            let exec = text.lines().find_map(|l| l.strip_prefix("Exec="))?.trim();
            let first = if let Some(rest) = exec.strip_prefix('"') {
                rest.split('"').next()?
            } else {
                exec.split_whitespace().next()?
            };
            Some(PathBuf::from(first))
        })
        .collect()
}

impl DiscoverEnv for LinuxDiscoverEnv {
    fn list_dir(&self, dir: &Path) -> Vec<PathBuf> {
        std::fs::read_dir(dir)
            .map(|rd| rd.flatten().map(|e| e.path()).collect())
            .unwrap_or_default()
    }

    fn file_version(&self, exe: &Path) -> Option<String> {
        crate::version::file_version(exe)
    }

    fn uninstall_entries(&self) -> Vec<(String, Option<PathBuf>, Option<PathBuf>)> {
        Vec::new()
    }

    fn scoop_root(&self) -> Option<PathBuf> {
        None
    }

    fn path_dirs(&self) -> Vec<PathBuf> {
        std::env::var_os("PATH")
            .map(|p| std::env::split_paths(&p).collect())
            .unwrap_or_default()
    }

    fn shortcut_targets(&self) -> Vec<PathBuf> {
        self.home().map(|h| desktop_targets(&h)).unwrap_or_default()
    }

    fn steam_libraries(&self) -> Vec<PathBuf> {
        Vec::new()
    }

    fn common_dirs(&self) -> Vec<PathBuf> {
        let mut out = self.extra_dirs.clone();
        if let Some(home) = self.home() {
            out.extend([
                home.join(".local/share/flatpak/exports/bin"),
                home.join("Applications"),
                home.join("AppImages"),
                home.join(".local/bin"),
                home.join("bin"),
            ]);
            for mount in mounts() {
                out.push(mount.join("Emulation/tools"));
            }
        }
        out.push(PathBuf::from("/var/lib/flatpak/exports/bin"));
        out.retain(|p| p.is_dir());
        out
    }
}
