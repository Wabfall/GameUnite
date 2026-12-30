//! macOS emulators: installing a `.dmg`, a zipped `.app` or a `.tar.xz` bundle, and the
//! Gatekeeper check that follows (macOS plan M2.2 and M2.3).
//!
//! GameUnite never touches the quarantine attribute: a non-notarized app is explained in the
//! interface and the user allows it once in System Settings › Privacy & Security.

use std::path::{Path, PathBuf};
use std::process::Command;

/// What GameUnite installed: the bundle in its final folder and the executable inside it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstalledApp {
    pub bundle: PathBuf,
    pub exe: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum MacError {
    #[error("already installed by you at {}", .0.display())]
    AlreadyInstalled(PathBuf),
    #[error("{0}")]
    Other(String),
}

impl From<std::io::Error> for MacError {
    fn from(e: std::io::Error) -> Self {
        MacError::Other(e.to_string())
    }
}

fn other<E: std::fmt::Display>(e: E) -> MacError {
    MacError::Other(e.to_string())
}

/// What `spctl --assess --type execute` said about a bundle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GatekeeperStatus {
    /// Notarized, or signed by a developer macOS already trusts.
    Accepted,
    /// Blocked until the user allows it once in System Settings › Privacy & Security.
    NeedsApproval,
    /// `spctl` is missing, failed, or said something GameUnite does not understand.
    Unknown,
}

impl GatekeeperStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            GatekeeperStatus::Accepted => "accepted",
            GatekeeperStatus::NeedsApproval => "needsApproval",
            GatekeeperStatus::Unknown => "unknown",
        }
    }
}

/// The decision line of `spctl -a -vv`: `…/App.app: accepted` or `…/App.app: rejected`.
/// A rejected app is one macOS blocks until its user allows it once.
pub fn parse_spctl(output: &str) -> GatekeeperStatus {
    let mut verdict = GatekeeperStatus::Unknown;
    for line in output.lines() {
        let line = line.trim().to_ascii_lowercase();
        match line.split_whitespace().last() {
            // The last decision wins: a bundle that ends accepted is not blocked.
            Some("accepted") if !line.ends_with("not accepted") => {
                verdict = GatekeeperStatus::Accepted
            }
            Some("rejected") => verdict = GatekeeperStatus::NeedsApproval,
            _ => {}
        }
    }
    verdict
}

/// `spctl --assess --type execute -vv <app>`; `Unknown` outside macOS and when the command
/// cannot run. The decision is on stdout or stderr depending on the macOS version.
/// Gatekeeper only assesses an app at launch when it carries `com.apple.quarantine` (set by a
/// browser or another quarantine-aware download). Without it, `spctl` may say "rejected" for any
/// unnotarized app (melonDS, Azahar, Cemu on a Mac) while macOS starts it without a word.
pub fn decide(quarantined: bool, spctl_output: &str) -> GatekeeperStatus {
    if !quarantined {
        return GatekeeperStatus::Accepted;
    }
    parse_spctl(spctl_output)
}

/// Whether the bundle carries the quarantine attribute (read only: GameUnite never removes it).
#[cfg(target_os = "macos")]
fn quarantined(app: &Path) -> bool {
    Command::new("xattr")
        .args(["-p", "com.apple.quarantine"])
        .arg(app)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(true)
}

pub fn gatekeeper_status(app: &Path) -> GatekeeperStatus {
    #[cfg(target_os = "macos")]
    {
        if !quarantined(app) {
            return GatekeeperStatus::Accepted;
        }
        let out = Command::new("spctl")
            .args(["--assess", "--type", "execute", "-vv"])
            .arg(app)
            .output();
        match out {
            Ok(o) => {
                let text = format!(
                    "{}\n{}",
                    String::from_utf8_lossy(&o.stdout),
                    String::from_utf8_lossy(&o.stderr)
                );
                parse_spctl(&text)
            }
            Err(_) => GatekeeperStatus::Unknown,
        }
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = app;
        GatekeeperStatus::Unknown
    }
}

/// Opens System Settings on Privacy & Security, where the user allows the app once.
pub fn open_privacy_settings() -> std::io::Result<()> {
    #[cfg(target_os = "macos")]
    {
        let status = Command::new("open")
            .arg("x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension")
            .status()?;
        if status.success() {
            Ok(())
        } else {
            Err(std::io::Error::other(format!("open failed: {status}")))
        }
    }
    #[cfg(not(target_os = "macos"))]
    Err(std::io::Error::new(
        std::io::ErrorKind::Unsupported,
        "System Settings is macOS-only",
    ))
}

/// Launches the bundle once, through Launch Services.
pub fn launch_once(app: &Path) -> std::io::Result<()> {
    #[cfg(target_os = "macos")]
    {
        let status = Command::new("open").arg("-a").arg(app).status()?;
        if status.success() {
            Ok(())
        } else {
            Err(std::io::Error::other(format!("open failed: {status}")))
        }
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = app;
        Err(std::io::Error::new(
            std::io::ErrorKind::Unsupported,
            "opening an .app is macOS-only",
        ))
    }
}

/// The destination folders, in order: `/Applications` when the user may write there, else
/// `~/Applications`.
pub fn default_destinations() -> Vec<PathBuf> {
    let mut out = vec![PathBuf::from("/Applications")];
    if let Some(home) = dirs::home_dir() {
        out.push(home.join("Applications"));
    }
    out
}

/// Installs `app` from `archive` into the first writable folder of `dest_dirs`. An existing
/// bundle is refused: it belongs to the user.
pub fn install_app(
    archive: &Path,
    app: &str,
    dest_dirs: &[PathBuf],
) -> Result<InstalledApp, MacError> {
    install_any(archive, Some(app), dest_dirs, false)
}

/// Same, replacing a bundle GameUnite installed before (its install record says so).
pub fn install_app_replacing(
    archive: &Path,
    app: &str,
    dest_dirs: &[PathBuf],
) -> Result<InstalledApp, MacError> {
    install_any(archive, Some(app), dest_dirs, true)
}

/// Installs the bundle found in `archive`; `app` names it (`Some`) or the single `.app` found
/// in the archive is used. `replace` is only true for a bundle GameUnite installed before.
pub fn install_any(
    archive: &Path,
    app: Option<&str>,
    dest_dirs: &[PathBuf],
    replace: bool,
) -> Result<InstalledApp, MacError> {
    if is_dmg(archive) {
        let mount = tempfile::Builder::new()
            .prefix("gameunite-dmg-")
            .tempdir()
            .map_err(other)?;
        attach(archive, mount.path())?;
        let _guard = Mount {
            point: mount.path().to_path_buf(),
            _temp: mount,
        };
        let source = find_bundle(_guard.point.as_path(), app)?;
        let dest = choose_destination(dest_dirs, source.file_name(), replace)?;
        let bundle = copy_bundle(&source, &dest, replace)?;
        let exe = find_executable(&bundle)?;
        Ok(InstalledApp { bundle, exe })
    } else {
        let staging = tempfile::Builder::new()
            .prefix("gameunite-app-")
            .tempdir()
            .map_err(other)?;
        extract_archive(archive, staging.path())?;
        let source = find_bundle(staging.path(), app)?;
        let dest = choose_destination(dest_dirs, source.file_name(), replace)?;
        let bundle = copy_bundle(&source, &dest, replace)?;
        let exe = find_executable(&bundle)?;
        Ok(InstalledApp { bundle, exe })
    }
}

fn is_dmg(path: &Path) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("dmg"))
}

/// The first writable folder. The user's own copy is never replaced: when it is built for
/// another processor (an Intel app on Apple Silicon), the next folder takes the native one.
fn choose_destination(
    dest_dirs: &[PathBuf],
    bundle: Option<&std::ffi::OsStr>,
    replace: bool,
) -> Result<PathBuf, MacError> {
    let foreign = |dir: &Path| {
        !replace
            && bundle
                .and_then(|name| gu_core::arch::program_arch(&dir.join(name)))
                .is_some_and(|a| a != gu_core::arch::Arch::host())
    };
    for dir in dest_dirs {
        if foreign(dir) {
            continue;
        }
        if !dir.exists() && std::fs::create_dir_all(dir).is_err() {
            continue;
        }
        if writable(dir) {
            return Ok(dir.clone());
        }
    }
    Err(MacError::Other(
        "no writable Applications folder (/Applications or ~/Applications)".into(),
    ))
}

#[cfg(target_os = "macos")]
fn writable(dir: &Path) -> bool {
    use std::os::unix::ffi::OsStrExt;
    let Ok(c) = std::ffi::CString::new(dir.as_os_str().as_bytes()) else {
        return false;
    };
    // The plan asks for access(W_OK), not a trial write.
    unsafe { libc::access(c.as_ptr(), libc::W_OK) == 0 }
}

#[cfg(not(target_os = "macos"))]
fn writable(dir: &Path) -> bool {
    dir.is_dir()
}

/// Unpacks with the `tar` of macOS, which reads zip, 7z and xz alike, and refuses names that leave
/// `dest`. It keeps what an app cannot start without: the right to run, and the links of its
/// frameworks.
fn extract_archive(archive: &Path, dest: &Path) -> Result<(), MacError> {
    let out = Command::new("tar")
        .arg("-xf")
        .arg(archive)
        .arg("-C")
        .arg(dest)
        .output()
        .map_err(other)?;
    if !out.status.success() {
        return Err(MacError::Other(format!(
            "tar failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        )));
    }
    Ok(())
}

/// The `.app` asked for, or the only one in `root` (a DMG or archive usually holds one).
fn find_bundle(root: &Path, app: Option<&str>) -> Result<PathBuf, MacError> {
    let mut found = Vec::new();
    find_bundles(root, 0, &mut found);
    let pick = match app {
        Some(want) => found
            .into_iter()
            .find(|p| p.file_name().is_some_and(|n| n.to_string_lossy() == want))
            .ok_or_else(|| MacError::Other(format!("{want} not found in the archive")))?,
        None => match found.as_slice() {
            [only] => only.clone(),
            [] => return Err(MacError::Other("no .app bundle in the archive".into())),
            _ => {
                return Err(MacError::Other(
                    "several .app bundles in the archive".into(),
                ))
            }
        },
    };
    Ok(pick)
}

fn find_bundles(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    if depth > 4 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let is_bundle = path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("app"));
        if is_bundle {
            out.push(path);
        } else {
            find_bundles(&path, depth + 1, out);
        }
    }
}

/// Copies the bundle with `ditto`, which keeps extended attributes and code signatures.
fn copy_bundle(source: &Path, dest_dir: &Path, replace: bool) -> Result<PathBuf, MacError> {
    let name = source
        .file_name()
        .ok_or_else(|| MacError::Other("bundle without a name".into()))?;
    let target = dest_dir.join(name);
    if target.exists() {
        if !replace {
            return Err(MacError::AlreadyInstalled(target));
        }
        std::fs::remove_dir_all(&target).map_err(other)?;
    }
    std::fs::create_dir_all(dest_dir).map_err(other)?;
    let status = Command::new("ditto")
        .arg(source)
        .arg(&target)
        .status()
        .map_err(other)?;
    if !status.success() {
        return Err(MacError::Other(format!("ditto failed: {status}")));
    }
    Ok(target)
}

/// `Foo.app/Contents/MacOS/Foo`, else the first executable of `Contents/MacOS`.
fn find_executable(bundle: &Path) -> Result<PathBuf, MacError> {
    let macos = bundle.join("Contents").join("MacOS");
    if let Some(stem) = bundle.file_stem() {
        let preferred = macos.join(stem);
        if preferred.is_file() {
            return Ok(preferred);
        }
    }
    let mut entries: Vec<PathBuf> = std::fs::read_dir(&macos)
        .map_err(|_| MacError::Other(format!("{} has no Contents/MacOS", bundle.display())))?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file())
        .collect();
    entries.sort();
    entries
        .into_iter()
        .next()
        .ok_or_else(|| MacError::Other(format!("{} has no executable", bundle.display())))
}

/// Attaches the image read-only, without showing it in Finder.
fn attach(dmg: &Path, mount: &Path) -> Result<(), MacError> {
    let out = Command::new("hdiutil")
        .args(["attach", "-nobrowse", "-readonly", "-mountpoint"])
        .arg(mount)
        .arg(dmg)
        .output()
        .map_err(other)?;
    if !out.status.success() {
        return Err(MacError::Other(format!(
            "hdiutil attach failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        )));
    }
    Ok(())
}

/// Detaches the image whatever happened after the mount.
struct Mount {
    point: PathBuf,
    _temp: tempfile::TempDir,
}

impl Drop for Mount {
    fn drop(&mut self) {
        let _ = Command::new("hdiutil")
            .arg("detach")
            .arg(&self.point)
            .status();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(target_os = "macos")]
    use std::io::Write;

    // Captured on a Mac (macOS 27, `spctl --assess --type execute -vv`, stdout and stderr).
    fn spctl_notarized() -> &'static str {
        "/Applications/RetroArch.app: accepted\n\
         source=Notarized Developer ID\n\
         origin=Developer ID Application: Daniel De Matteis (UK699V5ZS8)\n"
    }

    // Captured: melonDS 1.1 (ad-hoc signed), the decision line alone.
    fn spctl_not_notarized() -> &'static str {
        "/Applications/melonDS.app: rejected\n"
    }

    // Captured: Cemu 2.6, no signature at all.
    fn spctl_unsigned() -> &'static str {
        "/Applications/Cemu.app: rejected\nsource=no usable signature\n"
    }

    // Captured: Eden, whose bundle was changed after signing.
    fn spctl_broken_seal() -> &'static str {
        "/Applications/Eden.app: a sealed resource is missing or invalid\n"
    }

    #[test]
    fn captured_outputs() {
        assert_eq!(
            parse_spctl(spctl_unsigned()),
            GatekeeperStatus::NeedsApproval
        );
        assert_eq!(parse_spctl(spctl_broken_seal()), GatekeeperStatus::Unknown);
    }

    #[test]
    fn without_quarantine_macos_does_not_ask() {
        assert_eq!(
            decide(false, spctl_not_notarized()),
            GatekeeperStatus::Accepted
        );
        assert_eq!(
            decide(true, spctl_not_notarized()),
            GatekeeperStatus::NeedsApproval
        );
        assert_eq!(decide(true, spctl_notarized()), GatekeeperStatus::Accepted);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn real_bundles_of_this_mac_start() {
        // Every app installed here starts: none may be reported as blocked.
        for app in ["RetroArch", "Dolphin", "melonDS", "Azahar", "Cemu", "Eden"] {
            let path = Path::new("/Applications").join(format!("{app}.app"));
            if path.is_dir() {
                assert_ne!(
                    gatekeeper_status(&path),
                    GatekeeperStatus::NeedsApproval,
                    "{app}"
                );
            }
        }
    }

    #[test]
    fn a_notarized_app_is_accepted() {
        assert_eq!(parse_spctl(spctl_notarized()), GatekeeperStatus::Accepted);
    }

    #[test]
    fn a_non_notarized_app_needs_approval() {
        assert_eq!(
            parse_spctl(spctl_not_notarized()),
            GatekeeperStatus::NeedsApproval
        );
    }

    #[test]
    fn no_decision_is_unknown() {
        assert_eq!(
            parse_spctl("spctl: command not found"),
            GatekeeperStatus::Unknown
        );
        assert_eq!(parse_spctl(""), GatekeeperStatus::Unknown);
    }

    #[cfg(target_os = "macos")]
    fn tiny_app(dir: &Path, name: &str) -> PathBuf {
        let bundle = dir.join(name);
        let macos = bundle.join("Contents").join("MacOS");
        std::fs::create_dir_all(&macos).unwrap();
        std::fs::write(bundle.join("Contents/Info.plist"), "<plist/>").unwrap();
        let stem = name.trim_end_matches(".app");
        let exe = macos.join(stem);
        std::fs::write(&exe, "#!/bin/sh\nexit 0\n").unwrap();
        bundle
    }

    #[cfg(target_os = "macos")]
    fn zip_dir(src: &Path, out: &Path) {
        let file = std::fs::File::create(out).unwrap();
        let mut z = zip::ZipWriter::new(file);
        fn walk(z: &mut zip::ZipWriter<std::fs::File>, base: &Path, dir: &Path) {
            for e in std::fs::read_dir(dir).unwrap().flatten() {
                let p = e.path();
                let rel = p
                    .strip_prefix(base)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                if p.is_dir() {
                    z.add_directory(format!("{rel}/"), zip::write::SimpleFileOptions::default())
                        .unwrap();
                    walk(z, base, &p);
                } else {
                    z.start_file(rel, zip::write::SimpleFileOptions::default())
                        .unwrap();
                    z.write_all(&std::fs::read(&p).unwrap()).unwrap();
                }
            }
        }
        walk(&mut z, src, src);
        z.finish().unwrap();
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_zipped_app_lands_in_the_first_writable_applications_folder() {
        let d = tempfile::tempdir().unwrap();
        let build = d.path().join("build");
        std::fs::create_dir_all(&build).unwrap();
        tiny_app(&build, "Test.app");
        let zip = d.path().join("Test.zip");
        zip_dir(&build, &zip);
        let apps = d.path().join("Applications");
        let installed = install_app(
            &zip,
            "Test.app",
            &[PathBuf::from("/nonexistent-not-writable"), apps.clone()],
        )
        .unwrap();
        assert_eq!(installed.bundle, apps.join("Test.app"));
        assert!(apps.join("Test.app/Contents/MacOS/Test").is_file());
        assert_eq!(installed.exe, apps.join("Test.app/Contents/MacOS/Test"));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_zipped_app_can_start_and_keeps_its_links() {
        use std::os::unix::fs::PermissionsExt;
        let d = tempfile::tempdir().unwrap();
        let app = tiny_app(d.path(), "Test.app");
        let exe = app.join("Contents/MacOS/Test");
        std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).unwrap();
        let framework = app.join("Contents/Frameworks/Lib.framework");
        std::fs::create_dir_all(framework.join("Versions/A")).unwrap();
        std::os::unix::fs::symlink("A", framework.join("Versions/Current")).unwrap();
        let zip = d.path().join("Test.zip");
        let made = Command::new("ditto")
            .args(["-c", "-k", "--keepParent"])
            .args([&app, &zip])
            .status()
            .unwrap();
        assert!(made.success());

        let apps = d.path().join("Applications");
        let installed = install_app(&zip, "Test.app", std::slice::from_ref(&apps)).unwrap();
        let ran = Command::new(&installed.exe).status().unwrap();
        assert!(ran.success(), "{ran}");
        let link = "Contents/Frameworks/Lib.framework/Versions/Current";
        assert!(installed.bundle.join(link).is_symlink());
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_dmg_is_detached_after_the_install() {
        let d = tempfile::tempdir().unwrap();
        let build = d.path().join("build");
        std::fs::create_dir_all(&build).unwrap();
        let bundle = tiny_app(&build, "Test.app");
        let dmg = d.path().join("Test.dmg");
        // `hdiutil create` sometimes fails while other images are attached and detached by
        // parallel tests: retry the test setup, the install itself is what is checked.
        let created = (0..3).any(|attempt| {
            if attempt > 0 {
                std::thread::sleep(std::time::Duration::from_secs(2));
            }
            let _ = std::fs::remove_file(&dmg);
            Command::new("hdiutil")
                .args(["create", "-srcfolder"])
                .arg(&bundle)
                .args(["-format", "UDZO"])
                .arg(&dmg)
                .status()
                .is_ok_and(|s| s.success())
        });
        assert!(created, "hdiutil create failed");
        let apps = d.path().join("Applications");
        let installed = install_app(&dmg, "Test.app", std::slice::from_ref(&apps)).unwrap();
        assert_eq!(installed.bundle, apps.join("Test.app"));
        let info = Command::new("hdiutil").arg("info").output().unwrap();
        let text = String::from_utf8_lossy(&info.stdout).to_string();
        assert!(
            !text.contains(&dmg.to_string_lossy().to_string()),
            "the image is still attached:\n{text}"
        );
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn an_existing_bundle_of_the_user_is_refused() {
        let d = tempfile::tempdir().unwrap();
        let build = d.path().join("build");
        std::fs::create_dir_all(&build).unwrap();
        tiny_app(&build, "Test.app");
        let zip = d.path().join("Test.zip");
        zip_dir(&build, &zip);
        let apps = d.path().join("Applications");
        std::fs::create_dir_all(apps.join("Test.app")).unwrap();
        let err = install_app(&zip, "Test.app", std::slice::from_ref(&apps)).unwrap_err();
        assert_eq!(err, MacError::AlreadyInstalled(apps.join("Test.app")));
        assert!(err.to_string().contains("already installed by you at"));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_bundle_gameunite_installed_is_replaced() {
        let d = tempfile::tempdir().unwrap();
        let build = d.path().join("build");
        std::fs::create_dir_all(&build).unwrap();
        tiny_app(&build, "Test.app");
        let zip = d.path().join("Test.zip");
        zip_dir(&build, &zip);
        let apps = d.path().join("Applications");
        let first = install_app(&zip, "Test.app", std::slice::from_ref(&apps)).unwrap();
        let second = install_app_replacing(&zip, "Test.app", std::slice::from_ref(&apps)).unwrap();
        assert_eq!(first.bundle, second.bundle);
        assert!(second.exe.is_file());
    }

    /// A bundle whose program is a 64-bit Mach-O for `cputype`.
    #[cfg(target_os = "macos")]
    fn bundle(dir: &Path, cputype: u32) {
        let bin = dir.join("RetroArch.app/Contents/MacOS");
        std::fs::create_dir_all(&bin).unwrap();
        let mut program = 0xfeed_facfu32.to_le_bytes().to_vec();
        program.extend(cputype.to_le_bytes());
        program.extend([0u8; 24]);
        std::fs::write(bin.join("RetroArch"), program).unwrap();
    }

    #[test]
    #[cfg(target_os = "macos")]
    fn the_users_app_for_another_processor_is_left_alone() {
        const INTEL: u32 = 0x0100_0007;
        const APPLE: u32 = 0x0100_000c;
        let (own, foreign) = match gu_core::arch::Arch::host() {
            gu_core::arch::Arch::Arm64 => (APPLE, INTEL),
            _ => (INTEL, APPLE),
        };
        let d = tempfile::tempdir().unwrap();
        let (system, home) = (d.path().join("system"), d.path().join("home"));
        let dirs = [system.clone(), home.clone()];
        let name = Some(std::ffi::OsStr::new("RetroArch.app"));

        bundle(&system, foreign);
        assert_eq!(choose_destination(&dirs, name, false).unwrap(), home);
        assert_eq!(choose_destination(&dirs, name, true).unwrap(), system);
        bundle(&system, own);
        assert_eq!(choose_destination(&dirs, name, false).unwrap(), system);
        assert_eq!(choose_destination(&dirs, None, false).unwrap(), system);
    }
}
