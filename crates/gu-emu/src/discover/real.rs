//! The real machine: file system, registry, environment (Windows), app bundles and `PATH`
//! (macOS).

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

    fn home(&self) -> Option<PathBuf> {
        RealDirs.home()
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

    #[cfg(windows)]
    fn uninstall_entries(&self) -> Vec<(String, Option<PathBuf>, Option<PathBuf>)> {
        gu_winreg::uninstall_entries()
            .into_iter()
            .map(|e| (e.display_name, e.install_location, e.display_icon))
            .collect()
    }

    #[cfg(not(windows))]
    fn uninstall_entries(&self) -> Vec<(String, Option<PathBuf>, Option<PathBuf>)> {
        Vec::new()
    }

    #[cfg(windows)]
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

    #[cfg(not(windows))]
    fn scoop_root(&self) -> Option<PathBuf> {
        None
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

    #[cfg(windows)]
    fn shortcut_targets(&self) -> Vec<PathBuf> {
        let mut roots = Vec::new();
        if let Some(appdata) = std::env::var_os("APPDATA").filter(|d| !d.is_empty()) {
            roots.push(PathBuf::from(appdata).join(r"Microsoft\Windows\Start Menu\Programs"));
        }
        if let Some(program_data) = std::env::var_os("ProgramData").filter(|d| !d.is_empty()) {
            roots.push(PathBuf::from(program_data).join(r"Microsoft\Windows\Start Menu\Programs"));
        }
        let computer = std::env::var("COMPUTERNAME")
            .unwrap_or_default()
            .to_lowercase();
        let mut out = Vec::new();
        for root in roots {
            shortcuts_in(&root, &mut out);
        }
        // A redirected profile makes shortcuts point back at this machine through its
        // network name; the local paths are found by the other sources already.
        out.retain(|p| {
            let path = p.to_string_lossy().to_lowercase();
            let Some(rest) = path.strip_prefix(r"\\") else {
                return true;
            };
            let host = rest.split('\\').next().unwrap_or("");
            computer.is_empty() || host != computer
        });
        out
    }

    #[cfg(not(windows))]
    fn shortcut_targets(&self) -> Vec<PathBuf> {
        Vec::new()
    }

    fn steam_libraries(&self) -> Vec<PathBuf> {
        gu_pcgames::platform::steam_dir()
            .map(|dir| gu_pcgames::steam::library_dirs(&dir))
            .unwrap_or_default()
    }

    #[cfg(windows)]
    fn same_file(&self, a: &Path, b: &Path) -> bool {
        let norm = |p: &Path| p.to_string_lossy().replace('/', "\\").to_lowercase();
        if norm(a) == norm(b) {
            return true;
        }
        // Opening a network path can block for seconds when the share is away: keep the
        // identity check for local files only.
        let unc = |p: &Path| p.to_string_lossy().starts_with(r"\\");
        if unc(a) || unc(b) {
            return false;
        }
        matches!((file_id(a), file_id(b)), (Some(x), Some(y)) if x == y)
    }

    #[cfg(not(windows))]
    fn same_file(&self, a: &Path, b: &Path) -> bool {
        a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase()
    }

    #[cfg(windows)]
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
        for root in fixed_drives() {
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

    #[cfg(target_os = "macos")]
    fn common_dirs(&self) -> Vec<PathBuf> {
        let mut dirs: Vec<PathBuf> = Vec::new();
        let mut add = |p: PathBuf| {
            if p.is_dir() && !dirs.contains(&p) {
                dirs.push(p);
            }
        };
        add(PathBuf::from("/Applications"));
        if let Some(home) = self.known("HOME") {
            add(home.join("Applications"));
        }
        // Homebrew casks: `<root>/<cask>/<version>/<App>.app`.
        add(PathBuf::from("/opt/homebrew/Caskroom"));
        add(PathBuf::from("/usr/local/Caskroom"));
        for extra in &self.extra_dirs {
            add(extra.clone());
        }
        dirs
    }

    #[cfg(not(any(windows, target_os = "macos")))]
    fn common_dirs(&self) -> Vec<PathBuf> {
        self.extra_dirs
            .iter()
            .filter(|p| p.is_dir())
            .cloned()
            .collect()
    }
}

/// Fixed drives only: `is_dir` on a disconnected network drive can block for seconds.
#[cfg(windows)]
fn fixed_drives() -> Vec<PathBuf> {
    use windows::core::PCWSTR;
    use windows::Win32::Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives};
    const DRIVE_FIXED: u32 = 3;
    let mask = unsafe { GetLogicalDrives() };
    (0..26u32)
        .filter(|i| mask & (1 << i) != 0)
        .filter_map(|i| {
            let letter = char::from(b'A' + i as u8);
            let root = format!("{letter}:\\");
            let wide: Vec<u16> = root.encode_utf16().chain(Some(0)).collect();
            (unsafe { GetDriveTypeW(PCWSTR(wide.as_ptr())) } == DRIVE_FIXED)
                .then(|| PathBuf::from(root))
        })
        .collect()
}

/// Volume serial and file index: two paths, local or through a shared name, that reach the
/// same file give the same pair.
#[cfg(windows)]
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

#[cfg(windows)]
fn is_scoop_shims(p: &Path) -> bool {
    p.file_name()
        .is_some_and(|n| n.eq_ignore_ascii_case("shims"))
        && p.parent()
            .and_then(Path::file_name)
            .is_some_and(|n| n.eq_ignore_ascii_case("scoop"))
}

#[cfg(not(windows))]
fn is_scoop_shims(_p: &Path) -> bool {
    false
}

#[cfg(windows)]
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
        let env = RealDiscoverEnv::default();
        let started = std::time::Instant::now();
        let mut found = super::super::discover(&env, &[]);
        println!("discover: {:?}", started.elapsed());
        found.sort_by(|a, b| a.id.cmp(&b.id).then_with(|| a.exe.cmp(&b.exe)));
        for c in &found {
            println!(
                "{} {:?} {:?} {:?} {:?}",
                c.id, c.exe, c.version, c.source, c.portable
            );
        }
    }

    #[test]
    #[ignore = "times each source on the dev PC"]
    fn real_sources() {
        use crate::detect::HostOs;
        let env = RealDiscoverEnv::default();
        let host = HostOs::current();
        let time = |name: &str, f: &dyn Fn() -> usize| {
            let started = std::time::Instant::now();
            let n = f();
            println!("{name}: {n} in {:?}", started.elapsed());
        };
        time("uninstall", &|| {
            super::super::sources::uninstall(&env, host).len()
        });
        time("scoop", &|| super::super::sources::scoop(&env, host).len());
        time("shortcuts", &|| {
            super::super::sources::shortcuts(&env, host).len()
        });
        time("path", &|| super::super::sources::path(&env, host).len());
        time("steam", &|| super::super::sources::steam(&env, host).len());
        time("folders", &|| {
            super::super::sources::folders(&env, host).len()
        });
    }
}
