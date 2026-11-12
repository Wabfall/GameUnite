//! The real machine: file system, registry, environment (Windows).

use super::DiscoverEnv;
use crate::detect::{DirEnv, RealDirs};
use std::path::{Path, PathBuf};

/// Real folders and registry, plus the user's extra folders from the settings.
#[derive(Debug, Clone, Default)]
pub struct RealDiscoverEnv {
    pub extra_dirs: Vec<PathBuf>,
}

impl RealDiscoverEnv {
    pub fn new(extra_dirs: Vec<PathBuf>) -> Self {
        Self { extra_dirs }
    }
}

impl DirEnv for RealDiscoverEnv {
    fn exists(&self, p: &Path) -> bool {
        RealDirs.exists(p)
    }

    fn is_dir(&self, p: &Path) -> bool {
        RealDirs.is_dir(p)
    }

    fn known(&self, name: &str) -> Option<PathBuf> {
        RealDirs.known(name)
    }
}

impl DiscoverEnv for RealDiscoverEnv {
    fn list_dir(&self, dir: &Path) -> Vec<PathBuf> {
        std::fs::read_dir(dir)
            .map(|rd| rd.flatten().map(|e| e.path()).collect())
            .unwrap_or_default()
    }

    fn file_version(&self, exe: &Path) -> Option<String> {
        crate::version::file_version(exe)
    }

    fn uninstall_entries(&self) -> Vec<(String, Option<PathBuf>, Option<PathBuf>)> {
        gu_winreg::uninstall_entries()
            .into_iter()
            .map(|e| (e.display_name, e.install_location, e.display_icon))
            .collect()
    }

    fn scoop_root(&self) -> Option<PathBuf> {
        std::env::var_os("SCOOP")
            .filter(|d| !d.is_empty())
            .map(PathBuf::from)
            .or_else(|| {
                std::env::var_os("USERPROFILE")
                    .filter(|d| !d.is_empty())
                    .map(|home| PathBuf::from(home).join("scoop"))
            })
    }

    fn path_dirs(&self) -> Vec<PathBuf> {
        std::env::var_os("PATH")
            .map(|path| {
                std::env::split_paths(&path)
                    // Scoop's shims launch the app but are not its folder: the app itself
                    // is found under `scoop\apps`.
                    .filter(|p| !is_scoop_shims(p))
                    .filter(|p| !p.as_os_str().is_empty())
                    .collect()
            })
            .unwrap_or_default()
    }

    fn shortcut_targets(&self) -> Vec<PathBuf> {
        let mut roots = Vec::new();
        if let Some(appdata) = std::env::var_os("APPDATA").filter(|d| !d.is_empty()) {
            roots.push(PathBuf::from(appdata).join(r"Microsoft\Windows\Start Menu\Programs"));
        }
        if let Some(program_data) = std::env::var_os("ProgramData").filter(|d| !d.is_empty()) {
            roots.push(PathBuf::from(program_data).join(r"Microsoft\Windows\Start Menu\Programs"));
        }
        let mut out = Vec::new();
        for root in roots {
            shortcuts_in(&root, &mut out);
        }
        out
    }

    fn steam_libraries(&self) -> Vec<PathBuf> {
        gu_pcgames::platform::steam_dir()
            .map(|dir| gu_pcgames::steam::library_dirs(&dir))
            .unwrap_or_default()
    }

    fn same_file(&self, a: &Path, b: &Path) -> bool {
        let norm = |p: &Path| p.to_string_lossy().replace('/', "\\").to_lowercase();
        if norm(a) == norm(b) {
            return true;
        }
        matches!((file_id(a), file_id(b)), (Some(x), Some(y)) if x == y)
    }

    fn common_dirs(&self) -> Vec<PathBuf> {
        let mut dirs: Vec<PathBuf> = Vec::new();
        let mut add = |p: PathBuf| {
            if p.is_dir() && !dirs.contains(&p) {
                dirs.push(p);
            }
        };
        if let Some(home) = std::env::var_os("USERPROFILE").filter(|d| !d.is_empty()) {
            let home = PathBuf::from(home);
            add(home.join("Emulation"));
            add(home.join("Games"));
            add(home.join(r"LaunchBox\Emulators"));
            add(home.join(r"EmuDeck\EmulationStation-DE\emulators"));
            add(home.join(r"EmuDeck\EmulationStationDE\Emulators"));
        }
        if let Some(appdata) = std::env::var_os("APPDATA").filter(|d| !d.is_empty()) {
            add(PathBuf::from(appdata).join(r"EmuDeck\Emulators"));
        }
        for drive in 'C'..='Z' {
            let root = PathBuf::from(format!("{drive}:\\"));
            add(root.join("Emulators"));
            add(root.join("Emulation"));
            add(root.join(r"RetroBat\emulators"));
            add(root.join(r"LaunchBox\Emulators"));
        }
        for extra in &self.extra_dirs {
            add(extra.clone());
        }
        dirs
    }
}

/// Volume serial and file index: two paths, local or through a shared name, that reach the
/// same file give the same pair.
fn file_id(p: &Path) -> Option<(u32, u32, u32)> {
    use std::os::windows::io::AsRawHandle;
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::Storage::FileSystem::{
        GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION,
    };
    let file = std::fs::File::open(p).ok()?;
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    unsafe { GetFileInformationByHandle(HANDLE(file.as_raw_handle()), &mut info) }.ok()?;
    Some((
        info.dwVolumeSerialNumber,
        info.nFileIndexHigh,
        info.nFileIndexLow,
    ))
}

fn is_scoop_shims(p: &Path) -> bool {
    p.file_name()
        .is_some_and(|n| n.eq_ignore_ascii_case("shims"))
        && p.parent()
            .and_then(Path::file_name)
            .is_some_and(|n| n.eq_ignore_ascii_case("scoop"))
}

fn shortcuts_in(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in rd.flatten() {
        let path = entry.path();
        if path.is_dir() {
            shortcuts_in(&path, out);
        } else if path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("lnk"))
        {
            if let Ok(link) = lnk::ShellLink::open(&path, lnk::encoding::WINDOWS_1252) {
                if let Some(target) = link.link_target() {
                    out.push(PathBuf::from(target));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn real_environment_reads_the_path_without_panicking() {
        let env = RealDiscoverEnv::default();
        let _ = env.path_dirs();
        let _ = env.scoop_root();
        let _ = env.common_dirs();
    }

    #[test]
    #[ignore = "reads the dev PC's uninstall list"]
    fn real_machine() {
        let found = super::super::discover(&RealDiscoverEnv::default(), &[]);
        for c in &found {
            println!(
                "{} {:?} {:?} {:?} {:?}",
                c.id, c.exe, c.version, c.source, c.portable
            );
        }
    }
}
