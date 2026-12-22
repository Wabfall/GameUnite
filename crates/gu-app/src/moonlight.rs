//! Finding Moonlight on this client and the arguments that start a stream (R2).

use gu_launcher::{Extra, IntentSpec};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The platform whose install paths apply; tests choose it instead of the build target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    Windows,
    MacOs,
    Linux,
}

impl Platform {
    pub fn current() -> Self {
        if cfg!(target_os = "windows") {
            Self::Windows
        } else if cfg!(target_os = "macos") {
            Self::MacOs
        } else {
            Self::Linux
        }
    }
}

/// A stream's display settings, passed to Moonlight when the client has none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Screen {
    pub width: u32,
    pub height: u32,
    pub fps: u32,
}

/// How Moonlight is installed here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MoonlightKind {
    Exe(PathBuf),
    Flatpak,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Moonlight {
    pub kind: MoonlightKind,
}

/// Moonlight is not installed; `hint` says where to get it on this platform.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotInstalled {
    pub hint: &'static str,
}

impl std::fmt::Display for NotInstalled {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Moonlight is not installed: {}", self.hint)
    }
}

impl std::error::Error for NotInstalled {}

/// What [`find_for`] needs to look at; a fake in tests, the real machine otherwise.
pub trait MoonlightEnv {
    fn exists(&self, path: &Path) -> bool;
    fn which(&self, exe: &str) -> Option<PathBuf>;
    fn home(&self) -> PathBuf;
    /// Files in a folder (AppImage names are not fixed).
    fn entries(&self, dir: &Path) -> Vec<PathBuf> {
        let _ = dir;
        Vec::new()
    }
}

/// The real machine.
pub struct RealMoonlightEnv;

impl MoonlightEnv for RealMoonlightEnv {
    fn exists(&self, path: &Path) -> bool {
        path.exists()
    }

    fn which(&self, exe: &str) -> Option<PathBuf> {
        let paths = std::env::var_os("PATH")?;
        let found = std::env::split_paths(&paths)
            .map(|dir| dir.join(exe))
            .find(|p| p.is_file());
        #[cfg(windows)]
        let found = found.or_else(|| {
            std::env::split_paths(&paths)
                .map(|dir| dir.join(format!("{exe}.exe")))
                .find(|p| p.is_file())
        });
        found
    }

    fn home(&self) -> PathBuf {
        dirs::home_dir().unwrap_or_default()
    }

    fn entries(&self, dir: &Path) -> Vec<PathBuf> {
        std::fs::read_dir(dir)
            .map(|it| it.filter_map(|e| e.ok().map(|e| e.path())).collect())
            .unwrap_or_default()
    }
}

/// Moonlight on this platform, from the usual install places.
pub fn find(env: &dyn MoonlightEnv) -> Result<Moonlight, NotInstalled> {
    find_for(Platform::current(), env)
}

pub fn find_for(platform: Platform, env: &dyn MoonlightEnv) -> Result<Moonlight, NotInstalled> {
    let home = env.home();
    let exe = match platform {
        Platform::Windows => [
            PathBuf::from(r"C:\Program Files\Moonlight Game Streaming\Moonlight.exe"),
            PathBuf::from(r"C:\Program Files (x86)\Moonlight Game Streaming\Moonlight.exe"),
        ]
        .into_iter()
        .find(|p| env.exists(p))
        .or_else(|| env.which("Moonlight")),
        Platform::MacOs => [
            PathBuf::from("/Applications/Moonlight.app/Contents/MacOS/Moonlight"),
            home.join("Applications/Moonlight.app/Contents/MacOS/Moonlight"),
        ]
        .into_iter()
        .find(|p| env.exists(p))
        .or_else(|| env.which("moonlight")),
        Platform::Linux => env.which("moonlight").or_else(|| {
            let dir = home.join("Applications");
            env.entries(&dir).into_iter().find(|p| {
                p.file_name()
                    .map(|n| {
                        n.to_string_lossy()
                            .to_ascii_lowercase()
                            .contains("moonlight")
                    })
                    .unwrap_or(false)
                    && p.extension()
                        .map(|e| e.eq_ignore_ascii_case("appimage"))
                        .unwrap_or(false)
            })
        }),
    };
    if let Some(exe) = exe {
        return Ok(Moonlight {
            kind: MoonlightKind::Exe(exe),
        });
    }
    // The Flatpak itself, per user or system-wide (`flatpak` alone says nothing about it).
    let flatpak_dirs = [
        home.join(".local/share/flatpak/app").join(FLATPAK_ID),
        PathBuf::from("/var/lib/flatpak/app").join(FLATPAK_ID),
    ];
    if platform == Platform::Linux
        && env.which("flatpak").is_some()
        && flatpak_dirs.iter().any(|d| env.exists(d))
    {
        return Ok(Moonlight {
            kind: MoonlightKind::Flatpak,
        });
    }
    Err(NotInstalled {
        hint: match platform {
            Platform::Windows => {
                "install it from https://github.com/moonlight-stream/moonlight-qt/releases"
            }
            Platform::MacOs => "install it with: brew install --cask moonlight",
            Platform::Linux => {
                "install it from Flathub (com.moonlight_stream.Moonlight), your package manager or the GitHub releases (AppImage)"
            }
        },
    })
}

/// The bitrate (kbps) the user chose in Moonlight; `None` when Moonlight picks it itself.
///
/// Moonlight keeps its settings with Qt's `QSettings`: the registry on Windows, a preferences
/// domain on macOS, an ini file on Linux (inside the sandbox for Flatpak).
pub fn saved_bitrate(kind: &MoonlightKind) -> Option<u32> {
    let _ = kind;
    #[cfg(windows)]
    {
        use winreg::enums::HKEY_CURRENT_USER;
        let key = winreg::RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey(r"Software\Moonlight Game Streaming Project\Moonlight")
            .ok()?;
        // Qt writes an int as a DWORD and a bool as a string.
        let auto: Option<String> = key.get_value("autoadjustbitrate").ok();
        let bitrate: Option<u32> = key.get_value("bitrate").ok();
        chosen_bitrate(auto.as_deref(), bitrate.map(|b| b.to_string()).as_deref())
    }
    #[cfg(target_os = "macos")]
    {
        let read = |name: &str| {
            let out = std::process::Command::new("/usr/bin/defaults")
                .args(["read", "com.moonlight-stream.Moonlight", name])
                .output()
                .ok()?;
            out.status
                .success()
                .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
        };
        chosen_bitrate(
            read("autoadjustbitrate").as_deref(),
            read("bitrate").as_deref(),
        )
    }
    #[cfg(target_os = "linux")]
    {
        let config = match kind {
            MoonlightKind::Flatpak => {
                dirs::home_dir()?.join(".var/app/com.moonlight_stream.Moonlight/config")
            }
            MoonlightKind::Exe(_) => dirs::config_dir()?,
        };
        let ini =
            std::fs::read_to_string(config.join("Moonlight Game Streaming Project/Moonlight.conf"))
                .ok()?;
        let read = |name: &str| {
            ini.lines()
                .filter_map(|l| l.split_once('='))
                .find(|(k, _)| k.trim() == name)
                .map(|(_, v)| v.trim())
        };
        chosen_bitrate(read("autoadjustbitrate"), read("bitrate"))
    }
    #[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
    None
}

/// Only a bitrate set by hand counts: with the automatic one on (or unknown), Moonlight's own
/// choice follows the resolution of the stream.
#[cfg_attr(target_os = "android", allow(dead_code))]
fn chosen_bitrate(auto: Option<&str>, bitrate: Option<&str>) -> Option<u32> {
    if !matches!(auto?, "0" | "false") {
        return None;
    }
    // The range Moonlight accepts.
    bitrate?
        .parse()
        .ok()
        .filter(|b| (500..=500_000).contains(b))
}

/// `stream <host> <app>`, plus the resolution and frame rate when GameUnite passes them.
/// Moonlight then forgets the saved bitrate and computes one, so the user's goes with them.
pub fn stream_args(
    host: &str,
    app: &str,
    screen: Option<Screen>,
    pass_resolution: bool,
    bitrate: Option<u32>,
) -> Vec<String> {
    let mut out = vec!["stream".into(), host.into(), app.into()];
    if pass_resolution {
        if let Some(s) = screen {
            out.push("--resolution".into());
            out.push(format!("{}x{}", s.width, s.height));
            out.push("--fps".into());
            out.push(s.fps.to_string());
            if let Some(kbps) = bitrate {
                out.push("--bitrate".into());
                out.push(kbps.to_string());
            }
        }
    }
    out
}

impl Moonlight {
    /// Program and arguments that open the stream; Flatpak adds `run <app id>`.
    pub fn command(
        &self,
        host: &str,
        app: &str,
        screen: Option<Screen>,
        pass_resolution: bool,
        bitrate: Option<u32>,
    ) -> (PathBuf, Vec<String>) {
        let args = stream_args(host, app, screen, pass_resolution, bitrate);
        match &self.kind {
            MoonlightKind::Exe(exe) => (exe.clone(), args),
            MoonlightKind::Flatpak => {
                let mut full = vec!["run".to_string(), FLATPAK_ID.to_string()];
                full.extend(args);
                (PathBuf::from("flatpak"), full)
            }
        }
    }
}

impl Moonlight {
    /// Program and arguments of `moonlight pair <host> --pin <pin>`: Moonlight waits until the
    /// host accepts the PIN (GameUnite sends it to the host's streamer, R1), then exits.
    pub fn pair_command(&self, host: &str, pin: &str) -> (PathBuf, Vec<String>) {
        let args = vec![
            "pair".to_string(),
            host.to_string(),
            "--pin".to_string(),
            pin.to_string(),
        ];
        match &self.kind {
            MoonlightKind::Exe(exe) => (exe.clone(), args),
            MoonlightKind::Flatpak => {
                let mut full = vec!["run".to_string(), FLATPAK_ID.to_string()];
                full.extend(args);
                (PathBuf::from("flatpak"), full)
            }
        }
    }
}

/// Flathub id of Moonlight, also the `moonlight` catalogue entry's Linux install.
pub const FLATPAK_ID: &str = "com.moonlight_stream.Moonlight";
/// Catalogue id of Moonlight (a `tool`, installed only when none is found).
pub const CATALOG_ID: &str = "moonlight";

/// Moonlight found on the machine, or else the copy GameUnite installed (`installed`: the
/// executable of the catalogue's `moonlight` install, if any). A user's own Moonlight wins:
/// GameUnite adapts to what is there.
pub fn find_or_installed(
    env: &dyn MoonlightEnv,
    installed: Option<PathBuf>,
) -> Result<Moonlight, NotInstalled> {
    find(env).or_else(|e| {
        installed
            .filter(|p| env.exists(p))
            .map(|p| Moonlight {
                kind: MoonlightKind::Exe(p),
            })
            .ok_or(e)
    })
}

/// Whether [`ensure`] found Moonlight or had to install it (the client step says which).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    Found,
    Installed,
}

/// Moonlight on this desktop: the user's own, else GameUnite's copy, else installed now from
/// the catalogue (portable zip on Windows, DMG on macOS, Flathub on Linux).
pub fn ensure(
    paths: &gu_core::AppPaths,
    http: &dyn gu_http::Http,
) -> anyhow::Result<(Moonlight, Origin)> {
    let ours = || crate::store_auth::tool_exe(paths, CATALOG_ID);
    if let Ok(m) = find_or_installed(&RealMoonlightEnv, ours()) {
        return Ok((m, Origin::Found));
    }
    crate::emulators::install_tool(paths, http, CATALOG_ID)?;
    let m = find_or_installed(&RealMoonlightEnv, ours()).map_err(anyhow::Error::new)?;
    Ok((m, Origin::Installed))
}

/// A random 4-digit pairing PIN, as Moonlight expects (`0000`–`9999`).
pub fn new_pin() -> String {
    use rand::Rng;
    format!("{:04}", rand::rng().next_u32() % 10_000)
}

// ---------------------------------------------------------------------------
// Android
// ---------------------------------------------------------------------------
//
// A1.4 spike (13 November 2026), Moonlight Android `master`:
//
// - Sunshine/Apollo serve `/serverinfo` over plain HTTP (default port 47989) before any
//   pairing: `root.uniqueid` is the persistent host UUID and `root.hostname` the name Moonlight
//   shows. The UUID belongs to the host, not to Moonlight's private data.
// - Moonlight Android's `com.limelight.ShortcutTrampoline` activity is exported (`noHistory`).
//   It reads the host from `UUID` / `Name` and the application from `AppId` / `AppName` /
//   `HDR`; an explicit PC UUID wins over its stored name.
// - `AppView.java` defines `NAME_EXTRA = "Name"` and `UUID_EXTRA = "UUID"`; `Game.java` defines
//   `EXTRA_APP_ID = "AppId"`, `EXTRA_APP_NAME = "AppName"` and `EXTRA_APP_HDR = "HDR"`.
// - `ServerHelper.createAppShortcutIntent` is the reference payload Moonlight uses for its own
//   pinned shortcuts.
// - Sunshine/Apollo compute application ids as a CRC32 of name, image and index, so GameUnite
//   does not reproduce them: it passes `AppName`, and Moonlight resolves it from its own cached
//   app list. Moonlight must therefore be paired with the PC and the PC opened once in
//   Moonlight.
// - Decision: Android uses R2's `gu_link` unchanged, and the stream ends at the next
//   `app-resumed`, exactly like an emulator intent.

/// Where to get Moonlight Android when its intent cannot be started.
pub const MOONLIGHT_ANDROID_HINT: &str = "install Moonlight from the Play Store, or from GitHub with Obtainium: https://github.com/moonlight-stream/moonlight-android";

/// The intent Moonlight Android's own app shortcuts send: component, host UUID/name and app
/// name. `ShortcutTrampoline` starts the app directly, or opens its app list without one.
pub fn android_intent(host: &crate::android::MoonlightHost, app: &str) -> IntentSpec {
    IntentSpec {
        package: crate::android::MOONLIGHT_PACKAGE.into(),
        activity: Some(crate::android::MOONLIGHT_SHORTCUT.into()),
        action: Some("android.intent.action.VIEW".into()),
        category: None,
        mime: None,
        data: None,
        extras: BTreeMap::from([
            ("UUID".to_string(), Extra::Str(host.uuid.clone())),
            ("Name".to_string(), Extra::Str(host.name.clone())),
            ("AppName".to_string(), Extra::Str(app.to_string())),
        ]),
        flags: Vec::new(),
        grant_read: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{HashMap, HashSet};

    #[test]
    fn pair_command_passes_the_pin() {
        let m = Moonlight {
            kind: MoonlightKind::Exe(PathBuf::from("Moonlight.exe")),
        };
        let (exe, args) = m.pair_command("192.168.1.4", "0420");
        assert_eq!(exe, PathBuf::from("Moonlight.exe"));
        assert_eq!(args, ["pair", "192.168.1.4", "--pin", "0420"]);
        let (exe, args) = Moonlight {
            kind: MoonlightKind::Flatpak,
        }
        .pair_command("pc", "1234");
        assert_eq!(exe, PathBuf::from("flatpak"));
        assert_eq!(&args[..2], ["run", FLATPAK_ID]);
    }

    #[test]
    fn pins_are_four_digits() {
        for _ in 0..200 {
            let p = new_pin();
            assert_eq!(p.len(), 4);
            assert!(p.chars().all(|c| c.is_ascii_digit()));
        }
    }

    #[derive(Default)]
    struct FakeEnv {
        files: HashSet<PathBuf>,
        which: HashMap<String, PathBuf>,
        home: PathBuf,
        dirs: HashMap<PathBuf, Vec<PathBuf>>,
    }

    impl MoonlightEnv for FakeEnv {
        fn exists(&self, path: &Path) -> bool {
            self.files.contains(path)
        }

        fn which(&self, exe: &str) -> Option<PathBuf> {
            self.which.get(exe).cloned()
        }

        fn home(&self) -> PathBuf {
            self.home.clone()
        }

        fn entries(&self, dir: &Path) -> Vec<PathBuf> {
            self.dirs.get(dir).cloned().unwrap_or_default()
        }
    }

    #[test]
    fn the_users_moonlight_wins_over_the_installed_copy() {
        let ours = PathBuf::from("/gu/emulators/moonlight/Moonlight.exe");
        let none = FakeEnv::default();
        assert!(
            find_or_installed(&none, Some(ours.clone())).is_err(),
            "file gone"
        );
        let env = FakeEnv {
            files: [ours.clone()].into(),
            ..FakeEnv::default()
        };
        assert_eq!(
            find_or_installed(&env, Some(ours.clone())).unwrap().kind,
            MoonlightKind::Exe(ours.clone())
        );
        let theirs = PathBuf::from("/usr/bin/moonlight");
        let env = FakeEnv {
            files: [ours.clone()].into(),
            which: [
                ("moonlight".to_string(), theirs.clone()),
                ("Moonlight".to_string(), theirs.clone()),
            ]
            .into(),
            ..FakeEnv::default()
        };
        assert_eq!(
            find_or_installed(&env, Some(ours)).unwrap().kind,
            MoonlightKind::Exe(theirs)
        );
    }

    #[test]
    fn windows_installs_are_found() {
        let exe = PathBuf::from(r"C:\Program Files\Moonlight Game Streaming\Moonlight.exe");
        let env = FakeEnv {
            files: [exe.clone()].into(),
            ..FakeEnv::default()
        };
        assert_eq!(
            find_for(Platform::Windows, &env).unwrap().kind,
            MoonlightKind::Exe(exe)
        );
    }

    #[test]
    fn macos_finds_the_app_in_applications_and_at_home() {
        let global = PathBuf::from("/Applications/Moonlight.app/Contents/MacOS/Moonlight");
        let local = PathBuf::from("/Users/E/Applications/Moonlight.app/Contents/MacOS/Moonlight");
        let env = FakeEnv {
            files: [global.clone()].into(),
            home: PathBuf::from("/Users/E"),
            ..FakeEnv::default()
        };
        assert_eq!(
            find_for(Platform::MacOs, &env).unwrap().kind,
            MoonlightKind::Exe(global)
        );
        let env = FakeEnv {
            files: [local.clone()].into(),
            home: PathBuf::from("/Users/E"),
            ..FakeEnv::default()
        };
        assert_eq!(
            find_for(Platform::MacOs, &env).unwrap().kind,
            MoonlightKind::Exe(local)
        );
    }

    #[test]
    fn linux_finds_path_flatpak_and_appimage() {
        let env = FakeEnv {
            which: [("moonlight".into(), PathBuf::from("/usr/bin/moonlight"))].into(),
            ..FakeEnv::default()
        };
        assert_eq!(
            find_for(Platform::Linux, &env).unwrap().kind,
            MoonlightKind::Exe(PathBuf::from("/usr/bin/moonlight"))
        );
        let mut env = FakeEnv {
            which: [("flatpak".into(), PathBuf::from("/usr/bin/flatpak"))].into(),
            home: PathBuf::from("/home/e"),
            ..FakeEnv::default()
        };
        assert!(
            find_for(Platform::Linux, &env).is_err(),
            "flatpak without the Moonlight Flatpak"
        );
        env.files
            .insert(PathBuf::from("/home/e/.local/share/flatpak/app").join(FLATPAK_ID));
        assert_eq!(
            find_for(Platform::Linux, &env).unwrap().kind,
            MoonlightKind::Flatpak
        );
        let home = PathBuf::from("/home/e");
        let appimage = home.join("Applications/Moonlight-6.1.0-x86_64.AppImage");
        let mut dirs = HashMap::new();
        dirs.insert(home.join("Applications"), vec![appimage.clone()]);
        let env = FakeEnv {
            home,
            dirs,
            ..FakeEnv::default()
        };
        assert_eq!(
            find_for(Platform::Linux, &env).unwrap().kind,
            MoonlightKind::Exe(appimage)
        );
    }

    #[test]
    fn a_missing_moonlight_says_where_to_get_it() {
        let err = find_for(Platform::Windows, &FakeEnv::default()).unwrap_err();
        assert!(err.hint.contains("github.com/moonlight-stream"));
        assert!(err.to_string().contains("not installed"));
    }

    #[test]
    fn stream_arguments_pass_resolution_and_fps_only_when_asked() {
        let screen = Screen {
            width: 1920,
            height: 1080,
            fps: 60,
        };
        assert_eq!(
            stream_args("pc", "GameUnite", Some(screen), true, None),
            vec![
                "stream",
                "pc",
                "GameUnite",
                "--resolution",
                "1920x1080",
                "--fps",
                "60"
            ]
        );
        assert_eq!(
            stream_args("pc", "GameUnite", Some(screen), false, Some(30_000)),
            vec!["stream", "pc", "GameUnite"],
            "Moonlight keeps its own settings, bitrate included"
        );
    }

    #[test]
    fn the_bitrate_chosen_in_moonlight_goes_with_the_resolution() {
        let screen = Screen {
            width: 1920,
            height: 1080,
            fps: 60,
        };
        let args = stream_args("pc", "GameUnite", Some(screen), true, Some(30_000));
        assert_eq!(args[args.len() - 2..], ["--bitrate", "30000"]);
    }

    #[test]
    fn only_a_bitrate_set_by_hand_is_passed() {
        assert_eq!(chosen_bitrate(Some("0"), Some("30000")), Some(30_000));
        assert_eq!(chosen_bitrate(Some("false"), Some("30000")), Some(30_000));
        assert_eq!(chosen_bitrate(Some("1"), Some("30000")), None);
        assert_eq!(chosen_bitrate(Some("true"), Some("30000")), None);
        assert_eq!(chosen_bitrate(None, Some("30000")), None);
        assert_eq!(chosen_bitrate(Some("0"), None), None);
        assert_eq!(chosen_bitrate(Some("0"), Some("7")), None);
    }

    #[test]
    fn android_intent_matches_moonlight_androids_shortcut_trampoline() {
        let host = crate::android::MoonlightHost {
            uuid: "5D829413-FE2B-470A-DF0A-38C93E35FCA0".into(),
            name: "Wabfall-PC".into(),
        };
        let spec = android_intent(&host, "GameUnite");
        assert_eq!(spec.package, "com.limelight");
        assert_eq!(
            spec.activity.as_deref(),
            Some("com.limelight.ShortcutTrampoline")
        );
        assert_eq!(spec.action.as_deref(), Some("android.intent.action.VIEW"));
        assert_eq!(spec.category, None);
        assert_eq!(spec.mime, None);
        assert_eq!(spec.data, None);
        assert_eq!(
            spec.extras,
            BTreeMap::from([
                (
                    "UUID".to_string(),
                    Extra::Str("5D829413-FE2B-470A-DF0A-38C93E35FCA0".into())
                ),
                ("Name".to_string(), Extra::Str("Wabfall-PC".into())),
                ("AppName".to_string(), Extra::Str("GameUnite".into())),
            ])
        );
        assert!(spec.flags.is_empty());
        assert!(!spec.grant_read);
    }

    #[test]
    fn the_android_hint_offers_the_play_store_obtainium_and_github() {
        assert!(MOONLIGHT_ANDROID_HINT.contains("Play Store"));
        assert!(MOONLIGHT_ANDROID_HINT.contains("Obtainium"));
        assert!(MOONLIGHT_ANDROID_HINT
            .contains("https://github.com/moonlight-stream/moonlight-android"));
    }

    #[test]
    fn flatpak_runs_the_app_id_before_the_stream_command() {
        let m = Moonlight {
            kind: MoonlightKind::Flatpak,
        };
        let (program, args) = m.command("pc", "GameUnite", None, false, None);
        assert_eq!(program, PathBuf::from("flatpak"));
        assert_eq!(
            args,
            vec![
                "run",
                "com.moonlight_stream.Moonlight",
                "stream",
                "pc",
                "GameUnite"
            ]
        );
    }
}
