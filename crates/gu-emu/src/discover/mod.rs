//! Emulators already on the machine (standalone spec section 6).

#[cfg(target_os = "linux")]
pub mod linux;
pub mod pick;
#[cfg(any(windows, target_os = "macos"))]
pub mod real;
pub mod sources;

use crate::detect::{detect, DirEnv, HostOs, Layout};
use gu_core::arch::Arch;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, PartialOrd, Ord)]
#[serde(rename_all = "camelCase")]
pub enum Source {
    GameUnite,
    Uninstall,
    Scoop,
    Shortcut,
    Path,
    Steam,
    Folder,
    Frontend,
    EsdeRules,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Candidate {
    /// `gu-emu` id.
    pub id: String,
    pub exe: PathBuf,
    pub version: Option<String>,
    pub portable: bool,
    /// Data root (saves, settings), from E0's detection.
    pub data_root: PathBuf,
    pub source: Source,
    /// Built for this machine's processor (`false`: it runs translated, an Intel app on
    /// Apple Silicon).
    #[serde(default = "yes")]
    pub native: bool,
}

fn yes() -> bool {
    true
}

/// The machine, behind a trait for tests.
pub trait DiscoverEnv: DirEnv {
    fn list_dir(&self, dir: &Path) -> Vec<PathBuf>;
    fn file_version(&self, exe: &Path) -> Option<String>;
    /// What a program runs as here; `None` when its header says nothing.
    fn arch(&self, exe: &Path) -> Option<Arch> {
        gu_core::arch::program_arch(exe)
    }
    /// `(DisplayName, InstallLocation, DisplayIcon)` of the uninstall list.
    fn uninstall_entries(&self) -> Vec<(String, Option<PathBuf>, Option<PathBuf>)>;
    fn scoop_root(&self) -> Option<PathBuf>;
    fn path_dirs(&self) -> Vec<PathBuf>;
    /// Targets of the Start menu shortcuts (user and all users).
    fn shortcut_targets(&self) -> Vec<PathBuf>;
    fn steam_libraries(&self) -> Vec<PathBuf>;
    /// Common emulation folders and other frontends' emulator folders that exist.
    fn common_dirs(&self) -> Vec<PathBuf>;

    /// Whether two paths are the same file; the real environment also follows shortcuts
    /// pointing at the machine through a network name.
    fn same_file(&self, a: &Path, b: &Path) -> bool {
        same_file(a, b)
    }
}

/// `already`: candidates known from elsewhere (GameUnite installs, ES-DE rules), kept first.
pub fn discover(env: &dyn DiscoverEnv, already: &[Candidate]) -> Vec<Candidate> {
    discover_on(env, already, HostOs::current())
}

/// `discover` with the layout rules of `host`, so macOS bundles can be tested elsewhere.
pub fn discover_on(env: &dyn DiscoverEnv, already: &[Candidate], host: HostOs) -> Vec<Candidate> {
    let mut out: Vec<Candidate> = already.to_vec();
    let push = |exe: PathBuf, source: Source, out: &mut Vec<Candidate>| {
        if out.iter().any(|c| env.same_file(&c.exe, &exe)) {
            return;
        }
        let Some(d) = detect(&exe, env as &dyn DirEnv) else {
            return;
        };
        let arch = env.arch(&exe);
        // A build for another processor cannot start: not an install of this machine.
        if arch.is_some_and(|a| !a.runs_here()) {
            return;
        }
        out.push(Candidate {
            native: arch.is_none_or(|a| a == Arch::host()),
            id: d.def.id.to_string(),
            version: env.file_version(&exe),
            portable: d.layout == Layout::Portable,
            data_root: d.root,
            exe,
            source,
        });
    };
    for exe in sources::uninstall(env, host) {
        push(exe, Source::Uninstall, &mut out);
    }
    for exe in sources::scoop(env, host) {
        push(exe, Source::Scoop, &mut out);
    }
    for exe in sources::shortcuts(env, host) {
        push(exe, Source::Shortcut, &mut out);
    }
    for exe in sources::path(env, host) {
        push(exe, Source::Path, &mut out);
    }
    for exe in sources::steam(env, host) {
        push(exe, Source::Steam, &mut out);
    }
    for exe in sources::folders(env, host) {
        push(exe, Source::Folder, &mut out);
    }
    one_build_per_folder(out)
}

/// An emulator that ships one program per architecture in the same folder
/// (`PPSSPPWindows.exe` and `PPSSPPWindows64.exe`) is one install: the native one.
fn one_build_per_folder(list: Vec<Candidate>) -> Vec<Candidate> {
    let native: Vec<(String, PathBuf)> = list
        .iter()
        .filter(|c| c.native)
        .filter_map(|c| Some((c.id.clone(), c.exe.parent()?.to_path_buf())))
        .collect();
    list.into_iter()
        .filter(|c| {
            c.native
                || !native
                    .iter()
                    .any(|(id, dir)| *id == c.id && c.exe.parent() == Some(dir))
        })
        .collect()
}

fn same_file(a: &Path, b: &Path) -> bool {
    let n = |p: &Path| p.to_string_lossy().replace('/', "\\").to_lowercase();
    n(a) == n(b)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::collections::{BTreeMap, HashMap};

    /// In-memory machine: files, uninstall entries, Scoop root, PATH, shortcuts, Steam libraries.
    #[derive(Default)]
    pub struct FakeEnv {
        pub files: HashMap<PathBuf, String>, // path -> version ("" = no version)
        pub uninstall: Vec<(String, Option<PathBuf>, Option<PathBuf>)>, // name, InstallLocation, DisplayIcon
        pub scoop: Option<PathBuf>,
        pub path: Vec<PathBuf>,
        pub shortcuts: Vec<PathBuf>, // targets
        pub steam_libraries: Vec<PathBuf>,
        pub common: Vec<PathBuf>,
        pub known: BTreeMap<String, PathBuf>,
        pub archs: HashMap<PathBuf, Arch>,
    }

    impl DirEnv for FakeEnv {
        fn exists(&self, p: &Path) -> bool {
            self.files.contains_key(p) || self.files.keys().any(|k| k.starts_with(p))
        }

        fn is_dir(&self, p: &Path) -> bool {
            !self.files.contains_key(p) && self.files.keys().any(|k| k.starts_with(p))
        }

        fn known(&self, name: &str) -> Option<PathBuf> {
            self.known.get(name).cloned().or_else(|| {
                Some(match name {
                    "APPDATA" => PathBuf::from(r"C:\Users\u\AppData\Roaming"),
                    "LOCALAPPDATA" => PathBuf::from(r"C:\Users\u\AppData\Local"),
                    "DOCUMENTS" => PathBuf::from(r"C:\Users\u\Documents"),
                    "HOME" => PathBuf::from(r"C:\Users\u"),
                    _ => return None,
                })
            })
        }

        fn home(&self) -> Option<PathBuf> {
            self.known("HOME")
        }
    }

    impl DiscoverEnv for FakeEnv {
        fn list_dir(&self, dir: &Path) -> Vec<PathBuf> {
            let mut out: Vec<PathBuf> = Vec::new();
            for key in self.files.keys() {
                let Ok(rel) = key.strip_prefix(dir) else {
                    continue;
                };
                if let Some(first) = rel.components().next() {
                    let child = dir.join(first.as_os_str());
                    if !out.contains(&child) {
                        out.push(child);
                    }
                }
            }
            out
        }

        fn arch(&self, exe: &Path) -> Option<Arch> {
            self.archs.get(exe).copied()
        }

        fn file_version(&self, exe: &Path) -> Option<String> {
            self.files.get(exe).filter(|v| !v.is_empty()).cloned()
        }

        fn uninstall_entries(&self) -> Vec<(String, Option<PathBuf>, Option<PathBuf>)> {
            self.uninstall.clone()
        }

        fn scoop_root(&self) -> Option<PathBuf> {
            self.scoop.clone()
        }

        fn path_dirs(&self) -> Vec<PathBuf> {
            self.path.clone()
        }

        fn shortcut_targets(&self) -> Vec<PathBuf> {
            self.shortcuts.clone()
        }

        fn steam_libraries(&self) -> Vec<PathBuf> {
            self.steam_libraries.clone()
        }

        fn common_dirs(&self) -> Vec<PathBuf> {
            self.common.clone()
        }
    }

    // Scoop and Windows folders: `discover` follows the host (macOS: the test below).
    #[cfg(windows)]
    #[test]
    fn finds_a_portable_folder_and_a_scoop_install() {
        let mut env = FakeEnv {
            common: vec![PathBuf::from(r"D:\Emulation")],
            scoop: Some(PathBuf::from(r"C:\Users\u\scoop")),
            ..FakeEnv::default()
        };
        env.files.insert(
            PathBuf::from(r"D:\Emulation\PCSX2\pcsx2-qt.exe"),
            "2.2.0".into(),
        );
        env.files
            .insert(PathBuf::from(r"D:\Emulation\PCSX2\portable.ini"), "".into());
        env.files.insert(
            PathBuf::from(r"C:\Users\u\scoop\apps\dolphin\current\Dolphin.exe"),
            "2412".into(),
        );
        let found = discover(&env, &[]);
        let pcsx2 = found.iter().find(|c| c.id == "pcsx2").unwrap();
        assert_eq!(pcsx2.source, Source::Folder);
        assert_eq!(pcsx2.version.as_deref(), Some("2.2.0"));
        let dolphin = found.iter().find(|c| c.id == "dolphin").unwrap();
        assert_eq!(dolphin.source, Source::Scoop);
    }

    #[test]
    fn linux_flatpaks_appimages_and_path_binaries_are_found() {
        let mut env = FakeEnv {
            common: vec![
                PathBuf::from("/home/u/.local/share/flatpak/exports/bin"),
                PathBuf::from("/home/u/Applications"),
            ],
            path: vec![PathBuf::from("/usr/bin")],
            ..FakeEnv::default()
        };
        env.files.insert(
            PathBuf::from("/home/u/.local/share/flatpak/exports/bin/net.pcsx2.PCSX2"),
            "".into(),
        );
        env.files.insert(
            PathBuf::from("/home/u/Applications/RetroArch.AppImage"),
            "".into(),
        );
        env.files
            .insert(PathBuf::from("/usr/bin/dolphin-emu"), "".into());
        let found = discover_on(&env, &[], HostOs::Other);
        let ids: Vec<&str> = found.iter().map(|c| c.id.as_str()).collect();
        assert!(ids.contains(&"pcsx2"), "{ids:?}");
        assert!(ids.contains(&"retroarch"), "{ids:?}");
        assert!(ids.contains(&"dolphin"), "{ids:?}");
    }

    // Scoop and Windows folders: `discover` follows the host (macOS: the test below).
    #[cfg(windows)]
    #[test]
    fn the_same_executable_is_listed_once() {
        let mut env = FakeEnv::default();
        let exe = PathBuf::from(r"C:\RetroArch-Win64\retroarch.exe");
        env.files.insert(exe.clone(), "1.20.0".into());
        env.path = vec![PathBuf::from(r"C:\RetroArch-Win64")];
        env.shortcuts = vec![exe.clone()];
        let found = discover(&env, &[]);
        assert_eq!(found.iter().filter(|c| c.id == "retroarch").count(), 1);
    }

    #[test]
    fn tools_and_foreign_builds_are_not_installs() {
        let (native, other) = match Arch::host() {
            Arch::Arm64 => (Arch::Arm64, Arch::X86_64),
            _ => (Arch::X86_64, Arch::X86),
        };
        let bin = PathBuf::from("/usr/bin");
        let mut env = FakeEnv {
            path: vec![bin.clone()],
            ..FakeEnv::default()
        };
        for name in [
            "eden",
            "eden-cli",
            "azahar",
            "azahar-room",
            "dolphin-emu",
            "dolphin-tool",
            "dolphin-emu-nogui",
            "PPSSPP",
            "PPSSPP64",
        ] {
            env.files.insert(bin.join(name), "".into());
        }
        env.archs.insert(bin.join("PPSSPP"), other);
        env.archs.insert(bin.join("PPSSPP64"), native);
        env.files.insert(bin.join("pcsx2-qt"), "".into());
        let found = discover_on(&env, &[], HostOs::Other);
        let mut names: Vec<String> = found
            .iter()
            .map(|c| c.exe.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        names.sort();
        assert_eq!(
            names,
            ["PPSSPP64", "azahar", "dolphin-emu", "eden", "pcsx2-qt"]
        );
        assert!(found.iter().all(|c| c.native));
    }

    #[test]
    fn macos_bundles_in_applications_and_the_caskroom_are_found() {
        let home = PathBuf::from("/Users/u");
        let mut env = FakeEnv {
            common: vec![
                PathBuf::from("/Applications"),
                home.join("Applications"),
                PathBuf::from("/opt/homebrew/Caskroom"),
            ],
            ..FakeEnv::default()
        };
        env.known.insert("HOME".into(), home.clone());
        let dolphin = PathBuf::from("/Applications/Dolphin.app/Contents/MacOS/Dolphin");
        let retroarch = home.join("Applications/RetroArch.app/Contents/MacOS/RetroArch");
        let pcsx2 =
            PathBuf::from("/opt/homebrew/Caskroom/pcsx2/2.2.0/PCSX2.app/Contents/MacOS/PCSX2");
        env.files.insert(dolphin.clone(), "2412".into());
        env.files.insert(retroarch.clone(), "".into());
        env.files.insert(pcsx2.clone(), "2.2.0".into());

        let found = discover_on(&env, &[], HostOs::MacOs);

        let get = |id: &str| found.iter().find(|c| c.id == id).unwrap();
        assert_eq!(get("dolphin").exe, dolphin);
        assert_eq!(get("dolphin").source, Source::Folder);
        assert_eq!(get("retroarch").exe, retroarch);
        assert_eq!(get("retroarch").source, Source::Folder);
        assert_eq!(get("pcsx2").exe, pcsx2);
        assert_eq!(get("pcsx2").source, Source::Folder);
    }

    #[test]
    fn macos_path_entries_without_an_extension_are_recognised() {
        let mut env = FakeEnv {
            path: vec![PathBuf::from("/opt/homebrew/bin")],
            ..FakeEnv::default()
        };
        let retroarch = PathBuf::from("/opt/homebrew/bin/retroarch");
        env.files.insert(retroarch.clone(), "".into());

        let found = discover_on(&env, &[], HostOs::MacOs);

        assert_eq!(found.len(), 1);
        assert_eq!(found[0].id, "retroarch");
        assert_eq!(found[0].exe, retroarch);
        assert_eq!(found[0].source, Source::Path);
    }
}
