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

/// The part of a screen a full-screen window gets, as stream resolution.
///
/// A MacBook's screen is 16:10 plus the band around the camera, which full-screen windows leave
/// out; a stream with that band would be squeezed. Video encoders want even numbers.
pub fn full_screen(platform: Platform, width: u32, height: u32) -> (u32, u32) {
    let sixteen_ten = width * 10 / 16;
    let band = height.saturating_sub(sixteen_ten);
    let height = if platform == Platform::MacOs && band > 0 && band * 100 <= height * 5 {
        sixteen_ten
    } else {
        height
    };
    (width & !1, height & !1)
}

/// `stream <host> <app>`, plus the resolution and frame rate when GameUnite passes them.
/// Moonlight then forgets the saved bitrate and computes one, so the user's goes with them
/// ([`crate::moonlight_settings`]).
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
        self.with(stream_args(host, app, screen, pass_resolution, bitrate))
    }

    /// Program and arguments that print the applications of a paired host.
    pub fn list_command(&self, host: &str) -> (PathBuf, Vec<String>) {
        self.with(vec!["list".into(), host.into(), "--csv".into()])
    }

    /// Program and arguments of `moonlight pair <host> --pin <pin>`: Moonlight waits until the
    /// host accepts the PIN (GameUnite sends it to the host's streamer, R1), then exits.
    pub fn pair_command(&self, host: &str, pin: &str) -> (PathBuf, Vec<String>) {
        self.with(vec!["pair".into(), host.into(), "--pin".into(), pin.into()])
    }

    fn with(&self, args: Vec<String>) -> (PathBuf, Vec<String>) {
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
    // The end-to-end tests stream with a program of theirs, never with the player's Moonlight.
    #[cfg(debug_assertions)]
    if let Some(exe) = std::env::var_os("GU_TEST_MOONLIGHT") {
        let kind = MoonlightKind::Exe(PathBuf::from(exe));
        return Ok((Moonlight { kind }, Origin::Found));
    }
    let ours = || gu_install::tools::tool_exe(paths, CATALOG_ID);
    if let Ok(m) = find_or_installed(&RealMoonlightEnv, ours()) {
        return Ok((m, Origin::Found));
    }
    gu_install::tools::install_tool(paths, http, CATALOG_ID)?;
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
// - With `AppName` alone, Moonlight and Artemis look the app up in the list they cached when the
//   PC was last opened in them: a "GameUnite" app added since is "not valid". The host therefore
//   says its number (`AppId`, a string) and, on Apollo, its UUID (`AppUUID`, which only Artemis
//   reads, and prefers). An older host says neither: the name is left.
// - Artemis (`com.limelight.noir`, a fork made for Apollo) has the same activity, by the same
//   class name.
// - Decision: Android uses R2's `gu_link` unchanged, and the stream ends at the next
//   `app-resumed`, exactly like an emulator intent.

/// Where to get Moonlight Android when neither it nor Artemis is there.
pub const MOONLIGHT_ANDROID_HINT: &str = "install Moonlight from the Play Store, or from GitHub with Obtainium: https://github.com/moonlight-stream/moonlight-android";

/// The intent Moonlight Android's own app shortcuts send: component, host UUID/name and app.
/// `ShortcutTrampoline` starts the app directly, or opens its app list without one.
pub fn android_intent(package: &str, host: &MoonlightHost, app: &StreamApp) -> IntentSpec {
    let mut extras = BTreeMap::from([
        ("UUID".to_string(), Extra::Str(host.uuid.clone())),
        ("Name".to_string(), Extra::Str(host.name.clone())),
        ("AppName".to_string(), Extra::Str(app.name.clone())),
    ]);
    if let Some(id) = app.id {
        extras.insert("AppId".into(), Extra::Str(id.to_string()));
    }
    if let Some(uuid) = &app.uuid {
        extras.insert("AppUUID".into(), Extra::Str(uuid.clone()));
    }
    IntentSpec {
        package: package.into(),
        activity: Some(MOONLIGHT_SHORTCUT.into()),
        action: Some("android.intent.action.VIEW".into()),
        category: None,
        mime: None,
        data: None,
        extras,
        flags: Vec::new(),
        grant_read: false,
    }
}

/// Exported by Moonlight Android and its forks, under this class name in all of them (see the
/// Android section of `moonlight.rs`).
pub const MOONLIGHT_SHORTCUT: &str = "com.limelight.ShortcutTrampoline";

/// The app the host's streamer opens, as far as the host said.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamApp {
    pub name: String,
    pub id: Option<i64>,
    pub uuid: Option<String>,
}

impl StreamApp {
    pub fn named(name: &str) -> Self {
        Self {
            name: name.into(),
            id: None,
            uuid: None,
        }
    }
}

/// A streaming host as Sunshine/Apollo's plain-HTTP `/serverinfo` describes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MoonlightHost {
    /// `root.uniqueid`: the UUID Moonlight stores for this PC.
    pub uuid: String,
    /// `root.hostname`: the name Moonlight shows for this PC.
    pub name: String,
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
    fn a_macbooks_camera_band_is_left_out_of_the_stream() {
        use Platform::*;
        for (w, h, usable) in [
            (3024, 1964, 1890),
            (3456, 2234, 2160),
            (2560, 1664, 1600),
            (2880, 1864, 1800),
        ] {
            assert_eq!(full_screen(MacOs, w, h), (w, usable));
        }
        // Other screens, and the same ones elsewhere, are taken whole.
        assert_eq!(full_screen(MacOs, 2560, 1600), (2560, 1600));
        assert_eq!(full_screen(MacOs, 3440, 1440), (3440, 1440));
        assert_eq!(full_screen(MacOs, 2256, 1504), (2256, 1504), "3:2");
        assert_eq!(full_screen(Windows, 3024, 1964), (3024, 1964));
        assert_eq!(full_screen(Linux, 1367, 769), (1366, 768), "even");
    }

    #[test]
    fn the_list_command_prints_csv() {
        let m = Moonlight {
            kind: MoonlightKind::Flatpak,
        };
        let (_, args) = m.list_command("pc");
        assert_eq!(args, ["run", FLATPAK_ID, "list", "pc", "--csv"]);
    }

    #[test]
    fn android_intent_matches_moonlight_androids_shortcut_trampoline() {
        let host = MoonlightHost {
            uuid: "5D829413-FE2B-470A-DF0A-38C93E35FCA0".into(),
            name: "Wabfall-PC".into(),
        };
        let mut app = StreamApp::named("GameUnite");
        let spec = android_intent("com.limelight", &host, &app);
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

        app.id = Some(1575735289);
        app.uuid = Some("3E91F70B-DE04-4991-A8D8-4E42E6A712F1".into());
        let spec = android_intent("com.limelight.noir", &host, &app);
        assert_eq!(spec.package, "com.limelight.noir");
        assert_eq!(
            spec.activity.as_deref(),
            Some("com.limelight.ShortcutTrampoline")
        );
        assert_eq!(
            spec.extras.get("AppId"),
            Some(&Extra::Str("1575735289".into())),
            "both applications read it as text"
        );
        assert_eq!(
            spec.extras.get("AppUUID"),
            Some(&Extra::Str("3E91F70B-DE04-4991-A8D8-4E42E6A712F1".into()))
        );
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
