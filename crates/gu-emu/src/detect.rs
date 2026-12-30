//! Where an emulator keeps its files, from its executable.

use crate::known::{identify, EmulatorDef, FileDef, Marker};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layout {
    Portable,
    Installed,
}

/// The operating system whose layout discovery follows. Tests on one host can ask for the
/// rules of another (macOS bundles on a Windows CI machine).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostOs {
    Windows,
    MacOs,
    Other,
}

impl HostOs {
    pub const fn current() -> Self {
        if cfg!(windows) {
            Self::Windows
        } else if cfg!(target_os = "macos") {
            Self::MacOs
        } else {
            Self::Other
        }
    }
}

/// The file system and known folders, behind a trait for tests.
pub trait DirEnv {
    fn exists(&self, p: &Path) -> bool;
    fn is_dir(&self, p: &Path) -> bool;
    /// `APPDATA`, `LOCALAPPDATA`, `DOCUMENTS`, `HOME`.
    fn known(&self, name: &str) -> Option<PathBuf>;
    /// `$HOME`, for the Linux XDG and Flatpak roots.
    fn home(&self) -> Option<PathBuf>;
    /// Whose conventions `detect` follows (data roots, portable layouts).
    fn host(&self) -> HostOs {
        HostOs::current()
    }
}

/// The real file system with every known folder (`HOME`, `APPDATA`, `DOCUMENTS`…) inside `root`
/// and the conventions of `host`. Tests use it so that an emulator detected in a temporary folder
/// never resolves to the user's own settings: on macOS, a data root such as
/// `~/Library/Application Support/PCSX2` would otherwise be the real one.
pub struct SandboxDirs {
    pub root: PathBuf,
    pub host: HostOs,
}

impl SandboxDirs {
    pub fn new(root: &Path, host: HostOs) -> Self {
        Self {
            root: root.to_path_buf(),
            host,
        }
    }

    /// Windows conventions (portable layouts next to the executable) on any host.
    pub fn windows(root: &Path) -> Self {
        Self::new(root, HostOs::Windows)
    }
}

impl DirEnv for SandboxDirs {
    fn exists(&self, p: &Path) -> bool {
        p.exists()
    }
    fn is_dir(&self, p: &Path) -> bool {
        p.is_dir()
    }
    fn known(&self, name: &str) -> Option<PathBuf> {
        Some(match name {
            "HOME" => self.root.join("home"),
            other => self.root.join("known").join(other.to_lowercase()),
        })
    }
    fn home(&self) -> Option<PathBuf> {
        Some(self.root.join("home"))
    }
    fn host(&self) -> HostOs {
        self.host
    }
}

pub struct RealDirs;

impl DirEnv for RealDirs {
    fn exists(&self, p: &Path) -> bool {
        p.exists()
    }
    fn is_dir(&self, p: &Path) -> bool {
        p.is_dir()
    }
    fn known(&self, name: &str) -> Option<PathBuf> {
        match name {
            "APPDATA" => dirs::config_dir(),
            "LOCALAPPDATA" => dirs::cache_dir(),
            "DOCUMENTS" => dirs::document_dir(),
            "HOME" => dirs::home_dir(),
            _ => None,
        }
    }

    fn home(&self) -> Option<PathBuf> {
        dirs::home_dir()
    }
}

#[derive(Debug, Clone)]
pub struct Detected {
    pub def: &'static EmulatorDef,
    pub exe: PathBuf,
    pub layout: Layout,
    pub root: PathBuf,
    /// The root is an XDG config folder (`~/.config/<name>`: Linux, Flatpak, the Qt emulators
    /// on macOS). There, Qt emulators keep `qt-config.ini` in the root itself, not in the
    /// `config` folder of their Windows layout.
    pub xdg: bool,
}

fn expand(template: &str, env: &dyn DirEnv) -> Option<PathBuf> {
    if let Some(rest) = template.strip_prefix("~/") {
        let mut path = env.known("HOME")?;
        for part in rest.split('/') {
            path.push(part);
        }
        return Some(path);
    }
    let mut s = template.to_string();
    for name in ["APPDATA", "LOCALAPPDATA", "DOCUMENTS"] {
        let token = format!("%{name}%");
        if s.contains(&token) {
            s = s.replace(&token, &env.known(name)?.to_string_lossy());
        }
    }
    Some(PathBuf::from(s))
}

/// Detection for the running system.
/// A Flatpak export (`…/exports/bin/<id>`) keeps its data in the app's sandbox.
fn flatpak_root(exe: &Path, def: &EmulatorDef, env: &dyn DirEnv) -> Option<PathBuf> {
    let id = def.flatpak_id?;
    let text = exe.to_string_lossy();
    if !(text.ends_with(&format!("/exports/bin/{id}"))
        || text.contains(&format!("/.var/app/{id}/")))
    {
        return None;
    }
    let root = def.xdg_root?;
    Some(match root.strip_prefix("~/") {
        Some(in_home) => env.home()?.join(in_home),
        None => env
            .home()?
            .join(".var/app")
            .join(id)
            .join("config")
            .join(root),
    })
}

/// Native and AppImage installs on Linux use `~/.config/<xdg_root>`.
fn xdg_root(exe: &Path, def: &EmulatorDef, env: &dyn DirEnv, host: HostOs) -> Option<PathBuf> {
    let text = exe.to_string_lossy();
    if host != HostOs::Other || !(cfg!(not(windows)) || text.starts_with('/')) {
        return None;
    }
    let root = def.xdg_root?;
    Some(match root.strip_prefix("~/") {
        Some(in_home) => env.home()?.join(in_home),
        None => env.home()?.join(".config").join(root),
    })
}

pub fn detect(exe: &Path, env: &dyn DirEnv) -> Option<Detected> {
    detect_on(exe, env, env.host())
}

/// Detection with the system's conventions chosen by the caller, so a fake macOS layout can be
/// tested on any host.
pub fn detect_on(exe: &Path, env: &dyn DirEnv, host: HostOs) -> Option<Detected> {
    let def = identify(exe)?;
    let dir = exe.parent()?.to_path_buf();
    let installed = match host {
        HostOs::Windows | HostOs::Other => def.installed,
        HostOs::MacOs => def.installed_macos,
    };
    // On macOS a known data root wins over the implicit portable layouts of the Windows zips
    // (`Always`, `UnlessFile`): an app bundle keeps its settings in the user's Library. An
    // explicit marker next to the executable (`portable.ini`, a `User` folder) still makes the
    // emulator portable, as the emulators themselves do. Emulators without a data root fall back
    // to their executable folder.
    let implicit_ignored = host == HostOs::MacOs && installed.is_some();
    let portable = def.portable.iter().find_map(|(m, root)| {
        let hit = match m {
            Marker::Always => !implicit_ignored,
            Marker::File(f) => env.exists(&dir.join(f)),
            Marker::Dir(d) => env.is_dir(&dir.join(d)),
            Marker::UnlessFile(f) => !implicit_ignored && !env.exists(&dir.join(f)),
        };
        hit.then(|| dir.join(root))
    });
    // On Linux an explicit marker next to the executable (`portable.ini` beside a PCSX2 AppImage,
    // a `User` folder) makes the emulator portable, as it does for the emulator itself; without
    // one, the XDG folders below win over the implicit layouts of the Windows zips.
    let marked = def
        .portable
        .iter()
        .find_map(|(m, root)| {
            let hit = match m {
                Marker::File(f) => env.exists(&dir.join(f)),
                Marker::Dir(d) => env.is_dir(&dir.join(d)),
                _ => false,
            };
            hit.then(|| dir.join(root))
        })
        .filter(|_| host == HostOs::Other);
    let (layout, root, xdg) = if let Some(root) = marked {
        (Layout::Portable, root, false)
    } else if let Some(root) = flatpak_root(exe, def, env) {
        (Layout::Installed, root, true)
    } else if let Some(root) = xdg_root(exe, def, env, host) {
        (Layout::Installed, root, true)
    } else {
        match (portable, installed) {
            (Some(root), _) => (Layout::Portable, root, false),
            (None, Some(t)) => (
                Layout::Installed,
                expand(t, env)?,
                t.starts_with("~/.config/"),
            ),
            (None, None) => (Layout::Portable, dir.clone(), false),
        }
    };
    Some(Detected {
        def,
        exe: exe.to_path_buf(),
        layout,
        root,
        xdg,
    })
}

impl Detected {
    pub fn file_def(&self, role: &str) -> Option<&'static FileDef> {
        self.def.file(role)
    }

    /// A role's relative path under the root. Role paths stay written with `\` (the Windows
    /// sources), so they are split on both separators and joined natively; on macOS a bare
    /// `root.join("Config\\GFX.ini")` would be one strange file name.
    fn join_rel(&self, rel: &str) -> PathBuf {
        let mut path = self.root.clone();
        for part in rel.split(['\\', '/']).filter(|s| !s.is_empty()) {
            path.push(part);
        }
        path
    }

    /// Path of a file role: the first candidate that exists, else the first.
    pub fn file_path_in(&self, role: &str, env: &dyn DirEnv) -> Option<PathBuf> {
        self.file_path_for(role, None, env)
    }

    /// Path of a file role for one game: a `{GAME}` candidate is filled with `game` (and
    /// skipped, never left literal, when there is no game).
    pub fn file_path_for(
        &self,
        role: &str,
        game: Option<&str>,
        env: &dyn DirEnv,
    ) -> Option<PathBuf> {
        let f = self.def.file(role)?;
        let game = game.filter(|g| !g.is_empty());
        let mut all = Vec::with_capacity(f.rel.len() * 2);
        // `mac:` names what the file is called on a Mac, where the others do not exist.
        let mac = f.rel.iter().any(|r| r.starts_with("mac:"))
            && self.root.components().any(|c| c.as_os_str() == "Library");
        for r in f.rel {
            let r = match r.strip_prefix("mac:") {
                Some(name) if mac => name,
                None if !mac => r,
                _ => continue,
            };
            let r = if r.contains("{GAME}") {
                let Some(g) = game else {
                    continue;
                };
                r.replace("{GAME}", g)
            } else {
                r.to_string()
            };
            if self.xdg {
                if let Some(flat) = r
                    .strip_prefix("config\\")
                    .or_else(|| r.strip_prefix("config/"))
                {
                    all.push(self.join_rel(flat));
                }
            }
            all.push(self.join_rel(&r));
        }
        all.iter()
            .find(|p| env.exists(p))
            .cloned()
            .or_else(|| all.first().cloned())
    }

    pub fn file_path(&self, role: &str) -> Option<PathBuf> {
        self.file_path_in(role, &RealDirs)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{HashMap, HashSet};

    #[derive(Default)]
    struct Fake {
        files: HashSet<PathBuf>,
        dirs: HashSet<PathBuf>,
        known: HashMap<String, PathBuf>,
    }

    impl DirEnv for Fake {
        fn exists(&self, p: &Path) -> bool {
            self.files.contains(p) || self.dirs.contains(p)
        }
        fn is_dir(&self, p: &Path) -> bool {
            self.dirs.contains(p)
        }
        fn known(&self, name: &str) -> Option<PathBuf> {
            self.known.get(name).cloned()
        }
        fn home(&self) -> Option<PathBuf> {
            self.known.get("HOME").cloned()
        }
    }

    fn fake() -> Fake {
        let mut f = Fake::default();
        f.known
            .insert("APPDATA".into(), PathBuf::from(r"C:\U\AppData\Roaming"));
        f.known
            .insert("DOCUMENTS".into(), PathBuf::from(r"C:\U\Documents"));
        f
    }

    fn fake_macos() -> Fake {
        let mut f = Fake::default();
        f.known.insert("HOME".into(), PathBuf::from("/Users/u"));
        f
    }

    #[test]
    fn macos_explicit_portable_markers_still_win() {
        let mut f = fake_macos();
        let exe = Path::new("/Users/u/Emus/PCSX2.app/Contents/MacOS/PCSX2");
        let d = detect_on(exe, &f, HostOs::MacOs).unwrap();
        assert_eq!(d.layout, Layout::Installed, "no marker: the Library folder");
        f.files.insert(PathBuf::from(
            "/Users/u/Emus/PCSX2.app/Contents/MacOS/portable.ini",
        ));
        let d = detect_on(exe, &f, HostOs::MacOs).unwrap();
        assert_eq!(
            d.layout,
            Layout::Portable,
            "portable.ini next to the executable"
        );
        assert_eq!(d.root, Path::new("/Users/u/Emus/PCSX2.app/Contents/MacOS"));
        // RetroArch's Windows zips are always portable; a macOS bundle is not.
        let ra = Path::new("/Applications/RetroArch.app/Contents/MacOS/RetroArch");
        let d = detect_on(ra, &f, HostOs::MacOs).unwrap();
        assert_eq!(d.layout, Layout::Installed);
    }

    #[test]
    fn macos_data_roots_come_from_the_fake_home() {
        let f = fake_macos();
        let cases = [
            (
                r"/Applications/RetroArch.app/Contents/MacOS/RetroArch",
                "retroarch",
                "main",
                "/Users/u/Library/Application Support/RetroArch/config/retroarch.cfg",
            ),
            (
                r"/Applications/PCSX2.app/Contents/MacOS/PCSX2",
                "pcsx2",
                "main",
                "/Users/u/Library/Application Support/PCSX2/inis/PCSX2.ini",
            ),
            (
                r"/Applications/Dolphin.app/Contents/MacOS/Dolphin",
                "dolphin",
                "gfx",
                "/Users/u/Library/Application Support/Dolphin/Config/GFX.ini",
            ),
            (
                r"/Applications/PPSSPPSDL.app/Contents/MacOS/PPSSPPSDL",
                "ppsspp",
                "main",
                "/Users/u/.config/ppsspp/PSP/SYSTEM/ppsspp.ini",
            ),
            (
                r"/Applications/Eden.app/Contents/MacOS/eden",
                "eden",
                "main",
                "/Users/u/.config/eden/qt-config.ini",
            ),
            (
                r"/Applications/Azahar.app/Contents/MacOS/azahar",
                "azahar",
                "main",
                "/Users/u/Library/Application Support/Azahar/config/qt-config.ini",
            ),
            (
                r"/Applications/xemu.app/Contents/MacOS/xemu",
                "xemu",
                "main",
                "/Users/u/Library/Application Support/xemu/xemu/xemu.toml",
            ),
        ];
        for (exe, id, role, want) in cases {
            let d = detect_on(Path::new(exe), &f, HostOs::MacOs).unwrap();
            assert_eq!(d.def.id, id);
            assert_eq!(d.layout, Layout::Installed, "{id}");
            assert_eq!(
                d.file_path_in(role, &f).unwrap(),
                PathBuf::from(want),
                "{id}"
            );
        }
    }

    // Windows paths (`C:\\…`): read as one file name on other hosts.
    #[cfg(windows)]
    #[test]
    fn windows_detection_is_unchanged_by_detect_on() {
        let f = fake();
        let d = detect_on(
            Path::new(r"C:\Program Files\PCSX2\pcsx2-qt.exe"),
            &f,
            HostOs::Windows,
        )
        .unwrap();
        assert_eq!(
            d.root,
            PathBuf::from(r"C:\U\Documents\PCSX2"),
            "Windows keeps its %DOCUMENTS% root"
        );
        let mut f = fake();
        f.files
            .insert(PathBuf::from(r"C:\Emu\Dolphin\portable.txt"));
        let d = detect_on(
            Path::new(r"C:\Emu\Dolphin\Dolphin.exe"),
            &f,
            HostOs::Windows,
        )
        .unwrap();
        assert_eq!(d.layout, Layout::Portable, "Windows portable markers stay");
    }

    #[test]
    fn an_emulator_without_a_macos_root_falls_back_to_its_folder() {
        let f = fake_macos();
        let d = detect_on(
            Path::new(r"/Applications/Xenia.app/Contents/MacOS/xenia"),
            &f,
            HostOs::MacOs,
        )
        .unwrap();
        assert_eq!(d.layout, Layout::Portable);
        assert_eq!(
            d.root,
            PathBuf::from(r"/Applications/Xenia.app/Contents/MacOS")
        );
    }

    // Windows paths (`C:\\…`): read as one file name on other hosts.
    #[cfg(windows)]
    #[test]
    fn portable_dolphin_uses_its_user_folder() {
        let mut f = fake();
        f.files
            .insert(PathBuf::from(r"C:\Emu\Dolphin\portable.txt"));
        let d = detect(Path::new(r"C:\Emu\Dolphin\Dolphin.exe"), &f).unwrap();
        assert_eq!(d.layout, Layout::Portable);
        assert_eq!(
            d.file_path_in("gfx", &f).unwrap(),
            PathBuf::from(r"C:\Emu\Dolphin\User\Config\GFX.ini")
        );
    }

    // Windows paths (`C:\\…`): read as one file name on other hosts.
    #[cfg(windows)]
    #[test]
    fn installed_pcsx2_uses_documents() {
        let f = fake();
        let d = detect(Path::new(r"C:\Program Files\PCSX2\pcsx2-qt.exe"), &f).unwrap();
        assert_eq!(d.layout, Layout::Installed);
        assert_eq!(
            d.file_path_in("main", &f).unwrap(),
            PathBuf::from(r"C:\U\Documents\PCSX2\inis\PCSX2.ini")
        );
    }

    // Windows paths (`C:\\…`): read as one file name on other hosts.
    #[cfg(windows)]
    #[test]
    fn ppsspp_is_portable_unless_installed_txt() {
        let f = fake();
        let d = detect(Path::new(r"C:\P\PPSSPPWindows64.exe"), &f).unwrap();
        assert_eq!(d.root, PathBuf::from(r"C:\P\memstick"));
        let mut f = fake();
        f.files.insert(PathBuf::from(r"C:\P\installed.txt"));
        let d = detect(Path::new(r"C:\P\PPSSPPWindows64.exe"), &f).unwrap();
        assert_eq!(d.root, PathBuf::from(r"C:\U\Documents\PPSSPP"));
    }

    // Windows paths (`C:\\…`): read as one file name on other hosts.
    #[cfg(windows)]
    #[test]
    fn the_first_existing_candidate_wins() {
        let mut f = fake();
        f.files.insert(PathBuf::from(r"C:\R\config.yml"));
        let d = detect(Path::new(r"C:\R\rpcs3.exe"), &f).unwrap();
        assert_eq!(
            d.file_path_in("main", &f).unwrap(),
            PathBuf::from(r"C:\R\config.yml")
        );
        let f = fake();
        let d = detect(Path::new(r"C:\R\rpcs3.exe"), &f).unwrap();
        assert_eq!(
            d.file_path_in("main", &f).unwrap(),
            PathBuf::from(r"C:\R\config\config.yml")
        );
    }

    // Windows paths (`C:\\…`): read as one file name on other hosts.
    #[cfg(windows)]
    #[test]
    fn unknown_executables_and_roles() {
        let f = fake();
        assert!(detect(Path::new(r"C:\x\notepad.exe"), &f).is_none());
        let d = detect(Path::new(r"C:\R\rpcs3.exe"), &f).unwrap();
        assert!(d.file_path_in("nope", &f).is_none());
    }

    // Windows paths (`C:\\…`): read as one file name on other hosts.
    #[cfg(windows)]
    #[test]
    fn no_portable_marker_and_no_installed_root_means_portable() {
        let f = fake();
        let d = detect(Path::new(r"C:\M\melonDS.exe"), &f).unwrap();
        assert_eq!(d.layout, Layout::Portable);
        assert_eq!(d.root, PathBuf::from(r"C:\M"));
    }

    // Windows paths (`C:\\…`): read as one file name on other hosts.
    #[cfg(windows)]
    #[test]
    fn a_game_id_fills_the_game_path() {
        let mut f = fake();
        f.dirs.insert(PathBuf::from(r"C:\Emu\Dolphin\User"));
        let d = detect(Path::new(r"C:\Emu\Dolphin\Dolphin.exe"), &f).unwrap();
        assert_eq!(
            d.file_path_for("game", Some("GMSE01"), &f).unwrap(),
            PathBuf::from(r"C:\Emu\Dolphin\User\GameSettings\GMSE01.ini")
        );
        assert!(d.file_path_for("game", None, &f).is_none());
        assert!(d.file_path_for("game", Some(""), &f).is_none());
        assert!(!d
            .file_path_for("game", Some("GMSE01"), &f)
            .unwrap()
            .to_string_lossy()
            .contains("{GAME}"));
    }

    #[test]
    fn flatpak_and_linux_appimage_roots() {
        let mut f = fake();
        f.known.insert("HOME".into(), PathBuf::from("/home/u"));
        let d = detect_on(
            Path::new("/home/u/.local/share/flatpak/exports/bin/net.pcsx2.PCSX2"),
            &f,
            HostOs::Other,
        )
        .unwrap();
        assert_eq!(
            d.root,
            PathBuf::from("/home/u/.var/app/net.pcsx2.PCSX2/config/PCSX2")
        );
        assert_eq!(d.layout, Layout::Installed);

        let d = detect_on(
            Path::new("/home/u/Applications/PCSX2.AppImage"),
            &f,
            HostOs::Other,
        )
        .unwrap();
        assert_eq!(d.root, PathBuf::from("/home/u/.config/PCSX2"));
        assert_eq!(d.layout, Layout::Installed);

        // ScummVM has another file on a Mac.
        let d = detect_on(
            Path::new("/Applications/ScummVM.app/Contents/MacOS/scummvm"),
            &f,
            HostOs::MacOs,
        )
        .unwrap();
        assert_eq!(
            d.file_path_in("main", &f).unwrap(),
            PathBuf::from("/home/u/Library/Preferences/ScummVM Preferences")
        );
        let d = detect_on(Path::new("/usr/bin/scummvm"), &f, HostOs::Other).unwrap();
        assert_eq!(
            d.file_path_in("main", &f).unwrap(),
            PathBuf::from("/home/u/.config/scummvm/scummvm.ini")
        );

        // openMSX has its folder in the home folder, the Flatpak too.
        for exe in [
            "/home/u/.local/share/flatpak/exports/bin/org.openmsx.openMSX",
            "/usr/bin/openmsx",
        ] {
            let d = detect_on(Path::new(exe), &f, HostOs::Other).unwrap();
            assert_eq!(d.root, PathBuf::from("/home/u/.openMSX"), "{exe}");
        }

        let d = detect_on(Path::new("/usr/bin/retroarch"), &f, HostOs::Other).unwrap();
        assert_eq!(d.root, PathBuf::from("/home/u/.config/retroarch"));

        // `portable.ini` beside the AppImage: PCSX2 keeps its settings there.
        f.files
            .insert(PathBuf::from("/home/u/Applications/portable.ini"));
        let d = detect_on(
            Path::new("/home/u/Applications/PCSX2.AppImage"),
            &f,
            HostOs::Other,
        )
        .unwrap();
        assert_eq!(d.root, PathBuf::from("/home/u/Applications"));
        assert_eq!(d.layout, Layout::Portable);
    }

    // Windows paths (`C:\\…`): read as one file name on other hosts.
    #[cfg(windows)]
    #[test]
    fn per_game_candidates_prefer_the_existing_file() {
        let mut f = fake();
        f.files.insert(PathBuf::from(r"C:\R\patch_config.yml"));
        let d = detect(Path::new(r"C:\R\rpcs3.exe"), &f).unwrap();
        assert_eq!(
            d.file_path_for("patches", None, &f).unwrap(),
            PathBuf::from(r"C:\R\patch_config.yml")
        );
    }
}
