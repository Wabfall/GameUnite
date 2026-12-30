//! Emulators installed by GameUnite (`emulators\installs.json`) and the operations on them
//! (spec emulation §5.3).

use crate::catalog::{Asset, Entry, PortableStep};
use crate::download::{fetch, DownloadError};
use crate::extract::{extract, list_files, safe_join};
use gu_http::Http;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// How GameUnite installed an emulator on Linux.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum LinuxInstall {
    Flatpak { id: String },
    AppImage { path: PathBuf },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Installed {
    pub version: String,
    /// Files of the archive, relative to the install folder (`/` separators).
    pub files: Vec<String>,
    pub exe: String,
    pub at: i64,
    /// Flatpak id or AppImage path on Linux.
    #[serde(default)]
    pub linux: Option<LinuxInstall>,
}

impl Installed {
    /// A Mac app that is there without the right to run: until 0.5.0-rc.12, GameUnite lost it when
    /// the app came as a zip. Installing it again repairs it.
    pub fn cannot_start(&self) -> bool {
        #[cfg(target_os = "macos")]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::metadata(&self.exe).is_ok_and(|m| m.permissions().mode() & 0o111 == 0)
        }
        #[cfg(not(target_os = "macos"))]
        false
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Installs {
    pub emulators: BTreeMap<String, Installed>,
}

#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error("{0} cannot be installed by GameUnite")]
    NotDirect(String),
    #[error(transparent)]
    Download(#[from] DownloadError),
    #[error("{0}")]
    Other(String),
}

impl Installs {
    pub fn load(path: &Path) -> Self {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let text = serde_json::to_string_pretty(self).map_err(std::io::Error::other)?;
        gu_emu::apply::write_atomic(path, &text)
    }

    pub fn exe_path(&self, root: &Path, id: &str) -> Option<PathBuf> {
        let i = self.emulators.get(id)?;
        if let Some(LinuxInstall::AppImage { path }) = &i.linux {
            return Some(path.clone());
        }
        if let Some(LinuxInstall::Flatpak { .. }) = &i.linux {
            return None;
        }
        let exe = Path::new(&i.exe);
        // macOS records the full path: `/Applications/Foo.app/Contents/MacOS/Foo`.
        if exe.is_absolute() {
            return Some(exe.to_path_buf());
        }
        safe_join(&root.join(id), &i.exe)
    }
}

fn other<E: std::fmt::Display>(e: E) -> InstallError {
    InstallError::Other(e.to_string())
}

/// Installs or updates `entry` into `root\<id>`. The user's files are never deleted.
pub fn install(
    http: &dyn Http,
    entry: &Entry,
    root: &Path,
    installs: &mut Installs,
    now: i64,
) -> Result<(), InstallError> {
    #[cfg(target_os = "linux")]
    if let Some(linux) = entry.linux_x64.as_ref().filter(|l| l.runs_here()) {
        use crate::catalog::LinuxAsset;
        match linux {
            LinuxAsset::Flatpak { flatpak } => {
                crate::linux::flatpak_install(&crate::linux::CommandRunner, flatpak, |_| {})
                    .map_err(other)?;
                installs.emulators.insert(
                    entry.id.clone(),
                    Installed {
                        version: "flatpak".into(),
                        files: Vec::new(),
                        exe: flatpak.clone(),
                        at: now,
                        linux: Some(LinuxInstall::Flatpak {
                            id: flatpak.clone(),
                        }),
                    },
                );
                return Ok(());
            }
            LinuxAsset::AppImage(asset) => {
                let dir = crate::linux::applications_dir().map_err(other)?;
                let path = crate::linux::appimage_install(http, asset, &dir).map_err(other)?;
                installs.emulators.insert(
                    entry.id.clone(),
                    Installed {
                        version: asset.version.clone(),
                        files: Vec::new(),
                        exe: asset.file.clone(),
                        at: now,
                        linux: Some(LinuxInstall::AppImage { path }),
                    },
                );
                return Ok(());
            }
        }
    }
    let asset: &Asset = match (
        &entry.policy,
        entry.download_for(crate::catalog::Target::current()),
    ) {
        (crate::catalog::Policy::Direct, Some(a)) => a,
        _ => return Err(InstallError::NotDirect(entry.name.clone())),
    };
    let downloads = root.join("_telechargements");
    let ext = match asset.archive {
        crate::catalog::Archive::Zip => "zip",
        crate::catalog::Archive::SevenZ => "7z",
        crate::catalog::Archive::Sfx => "exe",
        crate::catalog::Archive::Exe => "exe",
        crate::catalog::Archive::Dmg => "dmg",
        crate::catalog::Archive::TarXz => "tar.xz",
        crate::catalog::Archive::AppImage => "AppImage",
    };
    let file = fetch(
        http,
        &asset.url,
        &asset.sha256,
        &downloads,
        &format!("{}-{}.{ext}", entry.id, asset.version),
    )?;
    install_archive(entry.id.as_str(), asset, &file, root, installs, now)?;
    let _ = std::fs::remove_file(&file);
    Ok(())
}

/// Second half of `install`, also used by the guided installation (Task 7).
pub fn install_archive(
    id: &str,
    asset: &Asset,
    archive: &Path,
    root: &Path,
    installs: &mut Installs,
    now: i64,
) -> Result<(), InstallError> {
    // On macOS an emulator is an `.app` bundle, wherever the archive puts it (M2.2).
    #[cfg(target_os = "macos")]
    if asset.app.is_some()
        || matches!(
            asset.archive,
            crate::catalog::Archive::Dmg | crate::catalog::Archive::TarXz
        )
    {
        return install_macos(
            id,
            asset.app.as_deref(),
            archive,
            &asset.version,
            &crate::macos::default_destinations(),
            installs,
            now,
        );
    }
    let staging = root
        .join("_telechargements")
        .join(format!("{id}-{}", asset.version));
    let _ = std::fs::remove_dir_all(&staging);
    if asset.archive == crate::catalog::Archive::Exe {
        // A single executable: installed under the name the catalogue gives it.
        let to = safe_join(&staging, &asset.exe).ok_or_else(|| other("bad exe"))?;
        if let Some(p) = to.parent() {
            std::fs::create_dir_all(p).map_err(other)?;
        }
        std::fs::copy(archive, &to).map_err(other)?;
    } else {
        extract(asset.archive, archive, &staging).map_err(InstallError::Other)?;
    }
    let source = if asset.root.is_empty() {
        staging.clone()
    } else {
        safe_join(&staging, &asset.root).ok_or_else(|| other("bad root"))?
    };
    if !source.join(&asset.exe).is_file() {
        return Err(other(format!("{} not found in the archive", asset.exe)));
    }
    let dest = root.join(id);
    let new_files = list_files(&source).map_err(InstallError::Other)?;
    for rel in &new_files {
        let to = safe_join(&dest, rel).ok_or_else(|| other("bad path"))?;
        if let Some(p) = to.parent() {
            std::fs::create_dir_all(p).map_err(other)?;
        }
        std::fs::copy(source.join(rel), &to).map_err(other)?;
    }
    if let Some(old) = installs.emulators.get(id) {
        for rel in old.files.iter().filter(|f| !new_files.contains(f)) {
            if let Some(p) = safe_join(&dest, rel) {
                let _ = std::fs::remove_file(p);
            }
        }
    }
    for step in &asset.portable {
        match step {
            PortableStep::Touch { touch } => {
                let p = safe_join(&dest, touch).ok_or_else(|| other("bad marker"))?;
                if !p.exists() {
                    std::fs::write(p, b"").map_err(other)?;
                }
            }
            PortableStep::Dir { dir } => {
                let p = safe_join(&dest, dir).ok_or_else(|| other("bad marker"))?;
                std::fs::create_dir_all(p).map_err(other)?;
            }
        }
    }
    let _ = std::fs::remove_dir_all(&staging);
    installs.emulators.insert(
        id.to_string(),
        Installed {
            version: asset.version.clone(),
            files: new_files,
            exe: asset.exe.clone(),
            at: now,
            linux: None,
        },
    );
    Ok(())
}

/// Installs a macOS `.app` bundle from `archive` (`dmg`, `zip`, `7z` or `tar.xz`). The record
/// stores the full executable path, which `gu-app`'s find rules use as it is. Replacing a
/// bundle is allowed only when the record says GameUnite installed it.
#[cfg(target_os = "macos")]
pub fn install_macos(
    id: &str,
    app: Option<&str>,
    archive: &Path,
    version: &str,
    dest_dirs: &[PathBuf],
    installs: &mut Installs,
    now: i64,
) -> Result<(), InstallError> {
    let owned = installs
        .emulators
        .get(id)
        .and_then(|i| bundle_of_exe(Path::new(&i.exe)));
    let mut dirs: Vec<PathBuf> = owned
        .as_ref()
        .and_then(|b| b.parent())
        .map(Path::to_path_buf)
        .into_iter()
        .collect();
    dirs.extend(dest_dirs.iter().cloned());
    let replace = owned.as_ref().is_some_and(|b| b.exists());
    let installed =
        crate::macos::install_any(archive, app, &dirs, replace).map_err(|e| match e {
            crate::macos::MacError::AlreadyInstalled(at) => {
                InstallError::Other(format!("already installed by you at {}", at.display()))
            }
            crate::macos::MacError::Other(message) => InstallError::Other(message),
        })?;
    installs.emulators.insert(
        id.to_string(),
        Installed {
            version: version.to_string(),
            files: Vec::new(),
            exe: installed.exe.to_string_lossy().into_owned(),
            at: now,
            linux: None,
        },
    );
    Ok(())
}

/// The `.app` folder holding `exe`, when the record stores a full macOS path.
#[cfg(target_os = "macos")]
fn bundle_of_exe(exe: &Path) -> Option<PathBuf> {
    exe.ancestors()
        .find(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("app")))
        .map(Path::to_path_buf)
}

/// The newest file of `dir` whose name matches `pattern` and that was modified after
/// `since` (Unix seconds): the user's download of a guided emulator.
pub fn find_download(dir: &Path, pattern: &str, since: i64) -> Option<PathBuf> {
    let re = regex::Regex::new(pattern).ok()?;
    std::fs::read_dir(dir)
        .ok()?
        .filter_map(|e| e.ok())
        .filter(|e| re.is_match(&e.file_name().to_string_lossy()))
        .filter_map(|e| {
            let t = e
                .metadata()
                .ok()?
                .modified()
                .ok()?
                .duration_since(std::time::UNIX_EPOCH)
                .ok()?
                .as_secs() as i64;
            (t >= since).then(|| (t, e.path()))
        })
        .max_by_key(|(t, _)| *t)
        .map(|(_, p)| p)
}

/// Installs a guided emulator from the file the user downloaded. Its exe is found in the
/// archive by the start of its name (`gu-emu`'s table).
pub fn install_guided(
    entry: &Entry,
    file: &Path,
    root: &Path,
    installs: &mut Installs,
    now: i64,
) -> Result<(), InstallError> {
    let staging = root
        .join("_telechargements")
        .join(format!("{}-guide", entry.id));
    let _ = std::fs::remove_dir_all(&staging);
    let kind = if file
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("7z"))
    {
        crate::catalog::Archive::SevenZ
    } else {
        crate::catalog::Archive::Zip
    };
    let files = extract(kind, file, &staging).map_err(InstallError::Other)?;
    let def = gu_emu::by_id(&entry.id).ok_or_else(|| other("unknown emulator"))?;
    let exe = files
        .iter()
        .find(|f| {
            let name = f.rsplit('/').next().unwrap_or(f).to_lowercase();
            name.ends_with(".exe") && def.exe_starts.iter().any(|s| name.starts_with(s))
        })
        .ok_or_else(|| other("no executable of this emulator in the file"))?
        .clone();
    let (root_in, exe_name) = match exe.rsplit_once('/') {
        Some((r, e)) => (r.to_string(), e.to_string()),
        None => (String::new(), exe.clone()),
    };
    let asset = Asset {
        version: "guided".into(),
        url: String::new(),
        sha256: String::new(),
        size: 0,
        archive: kind,
        root: root_in,
        exe: exe_name,
        app: None,
        portable: vec![PortableStep::Touch {
            touch: "portable.txt".into(),
        }],
    };
    let _ = std::fs::remove_dir_all(&staging);
    install_archive(&entry.id, &asset, file, root, installs, now)
}

/// Removes the program files; with `keep_data`, everything else (settings, saves) stays.
pub fn uninstall(
    id: &str,
    root: &Path,
    installs: &mut Installs,
    keep_data: bool,
) -> Result<(), InstallError> {
    let dest = root.join(id);
    if let Some(i) = installs.emulators.remove(id) {
        #[cfg(target_os = "linux")]
        if let Some(linux) = &i.linux {
            return match linux {
                LinuxInstall::Flatpak { id } => {
                    crate::linux::flatpak_uninstall(&crate::linux::CommandRunner, id).map_err(other)
                }
                LinuxInstall::AppImage { path } => {
                    crate::linux::appimage_uninstall(path).map_err(other)
                }
            };
        }
        #[cfg(target_os = "linux")]
        if let Some(linux) = &i.linux {
            return match linux {
                LinuxInstall::Flatpak { id } => {
                    crate::linux::flatpak_uninstall(&crate::linux::CommandRunner, id).map_err(other)
                }
                LinuxInstall::AppImage { path } => {
                    crate::linux::appimage_uninstall(path).map_err(other)
                }
            };
        }
        // macOS: the record points at the bundle itself, outside `root`.
        #[cfg(target_os = "macos")]
        if let Some(bundle) = bundle_of_exe(Path::new(&i.exe)) {
            if !keep_data {
                std::fs::remove_dir_all(&bundle).map_err(other)?;
            }
            return Ok(());
        }
        if keep_data {
            for rel in &i.files {
                if let Some(p) = safe_join(&dest, rel) {
                    let _ = std::fs::remove_file(p);
                }
            }
        } else {
            std::fs::remove_dir_all(&dest).map_err(other)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::{Archive, Policy};
    use gu_http::FakeHttp;
    use sha2::{Digest, Sha256};
    use std::io::Write;

    #[cfg(target_os = "macos")]
    #[test]
    fn an_app_without_the_right_to_run_is_to_install_again() {
        use std::os::unix::fs::PermissionsExt;
        let d = tempfile::tempdir().unwrap();
        let exe = d.path().join("PPSSPP");
        std::fs::write(&exe, b"").unwrap();
        let i = Installed {
            version: "1".into(),
            files: Vec::new(),
            exe: exe.to_string_lossy().into_owned(),
            at: 0,
            linux: None,
        };
        assert!(i.cannot_start());
        std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert!(!i.cannot_start());
        std::fs::remove_file(&exe).unwrap();
        assert!(!i.cannot_start(), "gone: another matter");
    }

    fn zip(files: &[(&str, &str)]) -> Vec<u8> {
        let mut buf = std::io::Cursor::new(Vec::new());
        let mut z = zip::ZipWriter::new(&mut buf);
        for (n, b) in files {
            z.start_file(*n, zip::write::SimpleFileOptions::default())
                .unwrap();
            z.write_all(b.as_bytes()).unwrap();
        }
        z.finish().unwrap();
        buf.into_inner()
    }

    fn entry(version: &str, body: &[u8]) -> Entry {
        Entry {
            id: "xemu".into(),
            name: "xemu".into(),
            kind: crate::catalog::Kind::Emulator,
            systems: vec!["xbox".into()],
            license: "GPL-2.0-only".into(),
            license_url: "https://l".into(),
            homepage: "https://h".into(),
            donate_url: None,
            policy: Policy::Direct,
            policy_note: String::new(),
            download_page: None,
            asset_pattern: None,
            windows_x64: Some(Asset {
                version: version.into(),
                url: format!("https://s/xemu-{version}.zip"),
                sha256: hex::encode(Sha256::digest(body)),
                size: body.len() as u64,
                archive: Archive::Zip,
                root: "xemu".into(),
                exe: "xemu.exe".into(),
                app: None,
                portable: vec![PortableStep::Touch {
                    touch: "xemu.toml".into(),
                }],
            }),
            macos_arm64: None,
            macos_x64: None,
            linux_x64: None,
            android_arm64: None,
        }
    }

    // Windows zips (`windows-x64` downloads); macOS bundles: `crate::macos` tests.
    #[cfg(windows)]
    #[test]
    fn install_update_uninstall() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path().join("emulators");
        let h = FakeHttp::new();
        let v1 = zip(&[("xemu/xemu.exe", "1"), ("xemu/old.dll", "o")]);
        h.on("xemu-1.0.zip", 200, v1.clone());
        let mut ins = Installs::default();
        install(&h, &entry("1.0", &v1), &root, &mut ins, 1).unwrap();
        let dir = root.join("xemu");
        assert_eq!(std::fs::read_to_string(dir.join("xemu.exe")).unwrap(), "1");
        assert!(dir.join("xemu.toml").exists(), "portable marker");
        assert_eq!(ins.emulators["xemu"].version, "1.0");

        // The user's files survive an update; files gone from the new version are removed.
        std::fs::write(dir.join("xemu.toml"), "user settings").unwrap();
        std::fs::write(dir.join("save.bin"), "save").unwrap();
        let v2 = zip(&[("xemu/xemu.exe", "2"), ("xemu/new.dll", "n")]);
        h.on("xemu-2.0.zip", 200, v2.clone());
        install(&h, &entry("2.0", &v2), &root, &mut ins, 2).unwrap();
        assert_eq!(std::fs::read_to_string(dir.join("xemu.exe")).unwrap(), "2");
        assert!(dir.join("new.dll").exists() && !dir.join("old.dll").exists());
        assert_eq!(
            std::fs::read_to_string(dir.join("xemu.toml")).unwrap(),
            "user settings"
        );
        assert!(dir.join("save.bin").exists());

        uninstall("xemu", &root, &mut ins, true).unwrap();
        assert!(!dir.join("xemu.exe").exists());
        assert!(dir.join("save.bin").exists(), "kept data");
        assert!(!ins.emulators.contains_key("xemu"));
    }

    // Windows zips (`windows-x64` downloads); macOS bundles: `crate::macos` tests.
    #[cfg(windows)]
    #[test]
    fn uninstall_without_keeping_data_removes_the_folder() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path().join("emulators");
        let h = FakeHttp::new();
        let v1 = zip(&[("xemu/xemu.exe", "1")]);
        h.on("xemu-1.0.zip", 200, v1.clone());
        let mut ins = Installs::default();
        install(&h, &entry("1.0", &v1), &root, &mut ins, 1).unwrap();
        uninstall("xemu", &root, &mut ins, false).unwrap();
        assert!(!root.join("xemu").exists());
    }

    #[test]
    fn guided_finds_the_users_download() {
        let d = tempfile::tempdir().unwrap();
        let downloads = d.path().join("Downloads");
        std::fs::create_dir_all(&downloads).unwrap();
        std::fs::write(downloads.join("other.zip"), b"x").unwrap();
        std::fs::write(
            downloads.join("duckstation-windows-x64-release.zip"),
            zip(&[("duckstation-qt-x64-ReleaseLTCG.exe", "d")]),
        )
        .unwrap();
        let found =
            find_download(&downloads, r"^duckstation-windows-x64-release\.zip$", 0).unwrap();
        assert!(found.ends_with("duckstation-windows-x64-release.zip"));
        assert!(find_download(&downloads, r"^nope\.zip$", 0).is_none());
    }

    #[test]
    fn guided_installs_the_executable_of_the_emulator() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path().join("emulators");
        let file = d.path().join("duckstation-windows-x64-release.zip");
        std::fs::write(&file, zip(&[("duckstation-qt-x64-ReleaseLTCG.exe", "d")])).unwrap();
        let mut e = entry("1.0", b"x");
        e.id = "duckstation".into();
        e.name = "DuckStation".into();
        e.policy = Policy::Guided;
        e.windows_x64 = None;
        let mut ins = Installs::default();
        install_guided(&e, &file, &root, &mut ins, 1).unwrap();
        assert_eq!(
            ins.emulators["duckstation"].exe,
            "duckstation-qt-x64-ReleaseLTCG.exe"
        );
        assert!(root
            .join("duckstation")
            .join("duckstation-qt-x64-ReleaseLTCG.exe")
            .is_file());
    }

    #[test]
    fn only_direct_entries_install() {
        let d = tempfile::tempdir().unwrap();
        let mut e = entry("1.0", b"x");
        e.policy = Policy::Guided;
        let mut ins = Installs::default();
        assert!(matches!(
            install(&FakeHttp::new(), &e, d.path(), &mut ins, 1),
            Err(InstallError::NotDirect(_))
        ));
    }

    // Windows zips (`windows-x64` downloads); macOS bundles: `crate::macos` tests.
    #[cfg(windows)]
    #[test]
    fn a_single_executable_asset_is_installed_as_is() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path().join("tools");
        let body = b"MZ legendary".to_vec();
        let h = FakeHttp::new();
        h.on("legendary-0.21.1.exe", 200, body.clone());
        let mut e = entry("0.21.1", &body);
        e.id = "legendary".into();
        e.name = "Legendary".into();
        e.kind = crate::catalog::Kind::Tool;
        e.systems = Vec::new();
        e.windows_x64 = Some(Asset {
            version: "0.21.1".into(),
            url: "https://s/legendary-0.21.1.exe".into(),
            sha256: hex::encode(Sha256::digest(&body)),
            size: body.len() as u64,
            archive: Archive::Exe,
            root: String::new(),
            exe: "legendary.exe".into(),
            app: None,
            portable: Vec::new(),
        });
        let mut ins = Installs::default();
        install(&h, &e, &root, &mut ins, 1).unwrap();
        assert_eq!(
            std::fs::read(root.join("legendary").join("legendary.exe")).unwrap(),
            body
        );
        assert_eq!(ins.emulators["legendary"].exe, "legendary.exe");
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_macos_bundle_records_its_full_executable_path() {
        let d = tempfile::tempdir().unwrap();
        let archive = d.path().join("Test.zip");
        std::fs::write(
            &archive,
            zip(&[
                ("Test.app/Contents/Info.plist", "<plist/>"),
                ("Test.app/Contents/MacOS/Test", "#!/bin/sh\nexit 0\n"),
            ]),
        )
        .unwrap();
        let apps = d.path().join("Applications");
        let mut ins = Installs::default();
        install_macos(
            "test",
            Some("Test.app"),
            &archive,
            "1.0",
            std::slice::from_ref(&apps),
            &mut ins,
            1,
        )
        .unwrap();
        assert_eq!(
            ins.emulators["test"].exe,
            apps.join("Test.app/Contents/MacOS/Test")
                .to_string_lossy()
                .to_string()
        );
        assert!(ins
            .exe_path(Path::new("/unused"), "test")
            .is_some_and(|p| p.is_file()));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn an_existing_bundle_of_the_user_is_refused() {
        let d = tempfile::tempdir().unwrap();
        let archive = d.path().join("Test.zip");
        std::fs::write(
            &archive,
            zip(&[("Test.app/Contents/MacOS/Test", "#!/bin/sh\n")]),
        )
        .unwrap();
        let apps = d.path().join("Applications");
        std::fs::create_dir_all(apps.join("Test.app")).unwrap();
        let mut ins = Installs::default();
        let err = install_macos(
            "test",
            Some("Test.app"),
            &archive,
            "1.0",
            std::slice::from_ref(&apps),
            &mut ins,
            1,
        )
        .unwrap_err();
        assert!(err.to_string().contains("already installed by you at"));
        assert!(!ins.emulators.contains_key("test"));
    }

    #[test]
    fn saves_and_loads() {
        let d = tempfile::tempdir().unwrap();
        let mut ins = Installs::default();
        ins.emulators.insert(
            "x".into(),
            Installed {
                version: "1".into(),
                files: vec![],
                exe: "x.exe".into(),
                at: 0,
                linux: None,
            },
        );
        ins.save(&d.path().join("installs.json")).unwrap();
        assert_eq!(Installs::load(&d.path().join("installs.json")), ins);
    }
}
