//! Linux installs: `flatpak --user` and AppImages in `~/Applications`. No `sudo`, never
//! `--system`.

use crate::catalog::LinuxAppImage;
use crate::download::{fetch, DownloadError};
use gu_http::Http;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const FLATHUB_REPO: &str = "https://dl.flathub.org/repo/flathub.flatpakrepo";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Output {
    pub success: bool,
    pub stdout: String,
    pub stderr: String,
}

/// Runs `flatpak`; faked in tests.
pub trait Runner {
    fn run(&self, program: &str, args: &[&str]) -> Result<Output, std::io::Error>;
}

pub struct CommandRunner;

impl Runner for CommandRunner {
    fn run(&self, program: &str, args: &[&str]) -> Result<Output, std::io::Error> {
        let out = Command::new(program).args(args).output()?;
        Ok(Output {
            success: out.status.success(),
            stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        })
    }
}

#[derive(Debug, thiserror::Error)]
pub enum LinuxError {
    #[error("flatpak: {0}")]
    Flatpak(String),
    #[error(transparent)]
    Download(#[from] DownloadError),
    #[error("{0}")]
    Io(String),
}

fn flatpak_error(out: &Output) -> LinuxError {
    let text = if out.stderr.trim().is_empty() {
        out.stdout.trim()
    } else {
        out.stderr.trim()
    };
    LinuxError::Flatpak(text.lines().last().unwrap_or("failed").to_string())
}

/// `Installing… 45%` in a Flatpak progress line; 0.45.
pub fn percent(line: &str) -> Option<f32> {
    let at = line.find('%')?;
    let digits: String = line[..at]
        .chars()
        .rev()
        .take_while(|c| c.is_ascii_digit())
        .collect::<String>()
        .chars()
        .rev()
        .collect();
    if digits.is_empty() {
        return None;
    }
    let n: f32 = digits.parse().ok()?;
    (n <= 100.0).then_some(n / 100.0)
}

/// Adds Flathub if needed, then installs (or updates) the app for the user. Progress lines
/// of `flatpak install` are turned into 0..1.
pub fn flatpak_install(
    runner: &dyn Runner,
    id: &str,
    mut progress: impl FnMut(f32),
) -> Result<(), LinuxError> {
    let out = runner
        .run(
            "flatpak",
            &[
                "remote-add",
                "--user",
                "--if-not-exists",
                "flathub",
                FLATHUB_REPO,
            ],
        )
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                LinuxError::Flatpak(
                    "flatpak is not installed: install it from your distribution".into(),
                )
            } else {
                LinuxError::Flatpak(e.to_string())
            }
        })?;
    if !out.success {
        return Err(flatpak_error(&out));
    }
    let out = runner
        .run(
            "flatpak",
            &["install", "--user", "--noninteractive", "flathub", id],
        )
        .map_err(|e| LinuxError::Flatpak(e.to_string()))?;
    for line in out.stdout.lines().chain(out.stderr.lines()) {
        if let Some(p) = percent(line) {
            progress(p);
        }
    }
    if !out.success {
        return Err(flatpak_error(&out));
    }
    progress(1.0);
    Ok(())
}

pub fn flatpak_uninstall(runner: &dyn Runner, id: &str) -> Result<(), LinuxError> {
    let out = runner
        .run("flatpak", &["uninstall", "--user", "--noninteractive", id])
        .map_err(|e| LinuxError::Flatpak(e.to_string()))?;
    if !out.success {
        return Err(flatpak_error(&out));
    }
    Ok(())
}

/// Opens the folder of the games to a Flatpak. Most emulators of Flathub only see the home
/// folder, and a Steam Deck's card or a second disk is elsewhere: the game would not open. Several
/// keep the saves beside the game (melonDS, mGBA): they may write there too.
/// Nothing is done for a program that is no Flatpak, nor when it sees the folder already.
/// `true`: the right was added, for this user.
pub fn flatpak_open_folder(
    runner: &dyn Runner,
    exe: &Path,
    folder: &Path,
    home: &Path,
) -> Result<bool, LinuxError> {
    let Some((id, metadata)) = flatpak_of(exe) else {
        return Ok(false);
    };
    let added = home.join(".local/share/flatpak/overrides").join(id);
    let sees = [metadata, added].iter().any(|file| {
        std::fs::read_to_string(file).is_ok_and(|text| flatpak_sees(&text, folder, home))
    });
    if sees {
        return Ok(false);
    }
    let right = format!("--filesystem={}", folder.display());
    let out = runner
        .run("flatpak", &["override", "--user", &right, id])
        .map_err(|e| LinuxError::Flatpak(e.to_string()))?;
    if !out.success {
        return Err(flatpak_error(&out));
    }
    Ok(true)
}

/// `<root>/exports/bin/<id>`: the id, and the file that says what the app may do.
fn flatpak_of(exe: &Path) -> Option<(&str, PathBuf)> {
    let id = exe.file_name()?.to_str()?;
    let bin = exe.parent()?;
    let exports = bin.parent()?;
    if !bin.ends_with("bin") || !exports.ends_with("exports") {
        return None;
    }
    let app = exports.parent()?.join("app").join(id);
    let metadata = app.join("current/active/metadata");
    metadata.is_file().then_some((id, metadata))
}

/// Reads the `filesystems=` line of a Flatpak's metadata or of what the user added to it.
fn flatpak_sees(metadata: &str, folder: &Path, home: &Path) -> bool {
    metadata
        .lines()
        .filter_map(|l| l.strip_prefix("filesystems="))
        .flat_map(|l| l.split(';'))
        .map(|entry| entry.split(':').next().unwrap_or(entry))
        .any(|entry| match entry {
            "host" => true,
            "home" | "~" => folder.starts_with(home),
            _ => match entry.strip_prefix("~/") {
                Some(under) => folder.starts_with(home.join(under)),
                None => entry.starts_with('/') && folder.starts_with(entry),
            },
        })
}

#[cfg(unix)]
fn make_executable(path: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let mut perms = std::fs::metadata(path)?.permissions();
    perms.set_mode(perms.mode() | 0o755);
    std::fs::set_permissions(path, perms)
}

#[cfg(not(unix))]
fn make_executable(_path: &Path) -> std::io::Result<()> {
    Ok(())
}

/// Downloads the AppImage, checks its SHA-256, puts it in `dir` and makes it executable.
pub fn appimage_install(
    http: &dyn Http,
    asset: &LinuxAppImage,
    dir: &Path,
) -> Result<PathBuf, LinuxError> {
    if asset.file.contains("..")
        || asset.file.contains('/')
        || asset.file.contains('\\')
        || !asset.file.ends_with(".AppImage")
    {
        return Err(LinuxError::Io("bad AppImage file name".into()));
    }
    let path = fetch(http, &asset.url, &asset.sha256, dir, &asset.file)?;
    make_executable(&path).map_err(|e| LinuxError::Io(e.to_string()))?;
    Ok(path)
}

/// Only the AppImage GameUnite installed (its path is in `installs.json`).
pub fn appimage_uninstall(path: &Path) -> Result<(), LinuxError> {
    match std::fs::remove_file(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(LinuxError::Io(e.to_string())),
        _ => Ok(()),
    }
}

/// `~/Applications`, created when missing.
pub fn applications_dir() -> std::io::Result<PathBuf> {
    let dir = dirs::home_dir()
        .ok_or_else(|| std::io::Error::other("no home folder"))?
        .join("Applications");
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

#[cfg(test)]
mod tests {
    use super::*;
    use gu_http::FakeHttp;
    use sha2::{Digest, Sha256};
    use std::cell::RefCell;

    #[derive(Default)]
    struct FakeRunner {
        calls: RefCell<Vec<(String, Vec<String>)>>,
        fail_install: bool,
    }

    impl Runner for FakeRunner {
        fn run(&self, program: &str, args: &[&str]) -> Result<Output, std::io::Error> {
            self.calls.borrow_mut().push((
                program.to_string(),
                args.iter().map(|a| a.to_string()).collect(),
            ));
            if args.first().is_some_and(|a| *a == "install") && self.fail_install {
                return Ok(Output {
                    success: false,
                    stdout: String::new(),
                    stderr: "error: app not found\n".into(),
                });
            }
            let stdout = if args.first().is_some_and(|a| *a == "install") {
                "Installing… 40%\nInstalling… 100%\n"
            } else {
                ""
            };
            Ok(Output {
                success: true,
                stdout: stdout.into(),
                stderr: String::new(),
            })
        }
    }

    #[test]
    fn flatpak_adds_flathub_then_installs_for_the_user() {
        let r = FakeRunner::default();
        let mut seen = Vec::new();
        flatpak_install(&r, "org.libretro.RetroArch", |p| seen.push(p)).unwrap();
        let calls = r.calls.borrow();
        assert_eq!(calls.len(), 2);
        assert_eq!(calls[0].0, "flatpak");
        assert_eq!(
            calls[0].1,
            vec![
                "remote-add",
                "--user",
                "--if-not-exists",
                "flathub",
                FLATHUB_REPO
            ]
        );
        assert_eq!(
            calls[1].1,
            vec![
                "install",
                "--user",
                "--noninteractive",
                "flathub",
                "org.libretro.RetroArch"
            ]
        );
        assert!(!calls.iter().any(|(_, a)| a.iter().any(|x| x == "--system")));
        assert_eq!(seen, vec![0.4, 1.0, 1.0]);
    }

    #[test]
    fn a_flatpak_is_let_into_a_card_it_does_not_see_and_nowhere_else() {
        let d = tempfile::tempdir().unwrap();
        let home = d.path().join("home");
        let flatpak = home.join(".local/share/flatpak");
        let id = "io.github.stella_emu.Stella";
        let app = flatpak.join("app").join(id).join("current/active");
        std::fs::create_dir_all(&app).unwrap();
        std::fs::write(
            app.join("metadata"),
            "[Context]\nshared=ipc;\nfilesystems=home;xdg-run/gamescope-0:ro;\n",
        )
        .unwrap();
        let exe = flatpak.join("exports/bin").join(id);
        let card = Path::new("/run/media/deck/card/roms");
        let open =
            |r: &FakeRunner, folder: &Path| flatpak_open_folder(r, &exe, folder, &home).unwrap();

        let r = FakeRunner::default();
        assert!(!open(&r, &home.join("roms")), "its own home is seen");
        assert!(open(&r, card));
        assert_eq!(
            r.calls.borrow().as_slice(),
            [(
                "flatpak".to_string(),
                vec![
                    "override".to_string(),
                    "--user".into(),
                    "--filesystem=/run/media/deck/card/roms".into(),
                    id.into()
                ]
            )]
        );

        // What `flatpak override` writes: the next game asks nothing.
        std::fs::create_dir_all(flatpak.join("overrides")).unwrap();
        std::fs::write(
            flatpak.join("overrides").join(id),
            "[Context]\nfilesystems=/run/media/deck/card/roms;\n",
        )
        .unwrap();
        let r = FakeRunner::default();
        assert!(!open(&r, &card.join("atari2600")));
        assert!(open(&r, Path::new("/mnt/games")), "another disk");

        std::fs::write(app.join("metadata"), "[Context]\nfilesystems=host;\n").unwrap();
        let r = FakeRunner::default();
        assert!(!open(&r, Path::new("/mnt/games")));
        let native = flatpak_open_folder(&r, Path::new("/usr/bin/stella"), card, &home).unwrap();
        assert!(!native && r.calls.borrow().is_empty());
    }

    #[test]
    fn a_flatpak_failure_keeps_the_message() {
        let r = FakeRunner {
            fail_install: true,
            ..FakeRunner::default()
        };
        let err = flatpak_install(&r, "x", |_| {}).unwrap_err();
        assert!(format!("{err}").contains("app not found"), "{err}");
    }

    #[test]
    fn progress_percentages() {
        assert_eq!(percent("Installing… 45%"), Some(0.45));
        assert_eq!(percent("100%"), Some(1.0));
        assert_eq!(percent("nothing"), None);
        assert_eq!(percent("%"), None);
        assert_eq!(percent("200%"), None);
    }

    #[test]
    fn an_appimage_is_checked_put_in_place_and_executable() {
        let tmp = tempfile::tempdir().unwrap();
        let app_dir = tmp.path().join("Applications");
        let body = b"AppImage body".to_vec();
        let h = FakeHttp::new();
        h.on("https://x/RetroArch.AppImage", 200, body.clone());
        let asset = LinuxAppImage {
            version: "1".into(),
            url: "https://x/RetroArch.AppImage".into(),
            sha256: hex::encode(Sha256::digest(&body)),
            size: body.len() as u64,
            archive: crate::catalog::Archive::AppImage,
            file: "RetroArch.AppImage".into(),
        };
        let path = appimage_install(&h, &asset, &app_dir).unwrap();
        assert_eq!(path, app_dir.join("RetroArch.AppImage"));
        assert_eq!(std::fs::read(&path).unwrap(), body);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                std::fs::metadata(&path).unwrap().permissions().mode() & 0o111,
                0o111
            );
        }
        appimage_uninstall(&path).unwrap();
        assert!(!path.exists());
    }

    #[test]
    fn a_bad_appimage_name_is_refused() {
        let tmp = tempfile::tempdir().unwrap();
        let asset = LinuxAppImage {
            version: "1".into(),
            url: "https://x/a.AppImage".into(),
            sha256: "a".repeat(64),
            size: 1,
            archive: crate::catalog::Archive::AppImage,
            file: "../a.AppImage".into(),
        };
        assert!(appimage_install(&FakeHttp::new(), &asset, tmp.path()).is_err());
    }
}
