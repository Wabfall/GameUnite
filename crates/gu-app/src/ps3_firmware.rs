//! RPCS3 boots nothing without the PS3 system software (`dev_flash`): a fresh install made
//! by GameUnite has none, and RPCS3 then quits at once with exit code 1. Before a launch,
//! the firmware is copied from another RPCS3 of the machine, else installed from a
//! `PS3UPDAT.PUP` found next to the games (`bios`, `bios\ps3`), through RPCS3's own window.

use std::path::{Path, PathBuf};
use std::time::Duration;

const PUP: &str = "PS3UPDAT.PUP";

/// What `ensure` did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Firmware {
    Present,
    Copied(PathBuf),
    Installed(PathBuf),
    /// Neither another RPCS3 with a firmware nor a `PS3UPDAT.PUP` was found.
    Missing,
}

/// `dev_flash` of an RPCS3 data root, when it holds an installed firmware.
fn firmware_in(root: &Path) -> Option<PathBuf> {
    let d = root.join("dev_flash");
    d.join("vsh")
        .join("etc")
        .join("version.txt")
        .is_file()
        .then_some(d)
}

fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let target = to.join(e.file_name());
        // `metadata` follows links: Scoop's `dev_flash` is a junction into `persist`.
        if std::fs::metadata(e.path())?.is_dir() {
            copy_dir(&e.path(), &target)?;
        } else {
            std::fs::copy(e.path(), &target)?;
        }
    }
    Ok(())
}

/// Folders where a `PS3UPDAT.PUP` is looked for: the emulator's own, and the `bios` folders
/// next to the game's library (`<roms>\ps3\game.iso` → `<roms>\..\bios[\ps3]`, `<roms>\bios`).
pub fn pup_dirs(root: &Path, game: &Path) -> Vec<PathBuf> {
    let mut out = vec![root.to_path_buf(), root.join("firmware")];
    // game → system folder → library root (a `.ps3` folder game has the same depth).
    if let Some(lib) = game.parent().and_then(Path::parent) {
        for b in [
            lib.join("bios"),
            lib.parent().map(|p| p.join("bios")).unwrap_or_default(),
        ] {
            if b.as_os_str().is_empty() {
                continue;
            }
            out.push(b.join("ps3"));
            out.push(b.clone());
        }
    }
    out
}

fn find_pup(dirs: &[PathBuf]) -> Option<PathBuf> {
    dirs.iter().find_map(|d| {
        std::fs::read_dir(d).ok()?.flatten().find_map(|e| {
            let p = e.path();
            (p.is_file()
                && p.file_name()
                    .is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case(PUP)))
            .then_some(p)
        })
    })
}

/// Puts a firmware into `root` (the RPCS3 being launched) if it has none. `others`: data
/// roots of the other RPCS3 installs; `install`: runs `rpcs3 --installfw <pup>`.
pub fn ensure_with(
    root: &Path,
    others: &[PathBuf],
    pup_dirs: &[PathBuf],
    install: &dyn Fn(&Path) -> std::io::Result<()>,
) -> std::io::Result<Firmware> {
    if firmware_in(root).is_some() {
        return Ok(Firmware::Present);
    }
    for o in others.iter().filter(|o| o.as_path() != root) {
        if let Some(src) = firmware_in(o) {
            let dest = root.join("dev_flash");
            copy_dir(&src, &dest)?;
            if firmware_in(root).is_some() {
                return Ok(Firmware::Copied(o.clone()));
            }
        }
    }
    if let Some(pup) = find_pup(pup_dirs) {
        install(&pup)?;
        if firmware_in(root).is_some() {
            return Ok(Firmware::Installed(pup));
        }
    }
    Ok(Firmware::Missing)
}

/// `ensure_with` for the RPCS3 at `exe`, with the installs discovery found. `None` when
/// `exe` is not RPCS3. Messages for the player in `Err`/`Missing` cases.
pub fn ensure(exe: &Path, game: &Path) -> Option<Result<Firmware, String>> {
    let det = gu_emu::detect(exe, &gu_emu::RealDirs)?;
    if det.def.id != "rpcs3" {
        return None;
    }
    let paths = gu_core::AppPaths::detect();
    let others: Vec<PathBuf> = crate::discover::load(&paths.emulators_config_dir())
        .map(|f| {
            f.candidates
                .into_iter()
                .filter(|c| c.id == "rpcs3")
                .map(|c| c.data_root)
                .collect()
        })
        .unwrap_or_default();
    let exe = exe.to_path_buf();
    let install = move |pup: &Path| -> std::io::Result<()> {
        // RPCS3 shows its progress window and a confirmation: up to 10 minutes.
        let mut child = std::process::Command::new(&exe)
            .arg("--installfw")
            .arg(pup)
            .spawn()?;
        let start = std::time::Instant::now();
        while start.elapsed() < Duration::from_secs(600) {
            if child.try_wait()?.is_some() {
                return Ok(());
            }
            if firmware_in(&det_root(&exe)).is_some() {
                // Installed: RPCS3 waits on its "done" message; it is not needed.
                std::thread::sleep(Duration::from_secs(2));
                let _ = child.kill();
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(500));
        }
        let _ = child.kill();
        Ok(())
    };
    let dirs = pup_dirs(&det.root, game);
    Some(ensure_with(&det.root, &others, &dirs, &install).map_err(|e| e.to_string()))
}

fn det_root(exe: &Path) -> PathBuf {
    gu_emu::detect(exe, &gu_emu::RealDirs)
        .map(|d| d.root)
        .unwrap_or_else(|| exe.parent().map(Path::to_path_buf).unwrap_or_default())
}

/// The toast for a launch, `None` when nothing worth saying happened.
pub fn message(r: &Result<Firmware, String>) -> Option<String> {
    match r {
        Ok(Firmware::Present) => None,
        Ok(Firmware::Copied(_)) | Ok(Firmware::Installed(_)) => {
            Some("Firmware PS3 installé dans RPCS3".into())
        }
        Ok(Firmware::Missing) => Some(
            "RPCS3 n'a pas de firmware PS3 : placez PS3UPDAT.PUP (site de Sony) dans le dossier bios".into(),
        ),
        Err(e) => Some(format!("Firmware PS3 : {e}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with_firmware(root: &Path) {
        let v = root.join("dev_flash").join("vsh").join("etc");
        std::fs::create_dir_all(&v).unwrap();
        std::fs::write(v.join("version.txt"), "release:04.9200:").unwrap();
        std::fs::create_dir_all(root.join("dev_flash").join("sys")).unwrap();
        std::fs::write(root.join("dev_flash").join("sys").join("x.sprx"), "x").unwrap();
    }

    fn never(_: &Path) -> std::io::Result<()> {
        panic!("no install expected")
    }

    #[test]
    fn a_present_firmware_is_left_alone() {
        let t = tempfile::tempdir().unwrap();
        with_firmware(t.path());
        assert_eq!(
            ensure_with(t.path(), &[], &[], &never).unwrap(),
            Firmware::Present
        );
    }

    #[test]
    fn copies_the_firmware_of_another_rpcs3() {
        let t = tempfile::tempdir().unwrap();
        let (mine, other) = (t.path().join("gu"), t.path().join("scoop"));
        std::fs::create_dir_all(&mine).unwrap();
        with_firmware(&other);
        let r = ensure_with(
            &mine,
            &[mine.clone(), t.path().join("none"), other.clone()],
            &[],
            &never,
        )
        .unwrap();
        assert_eq!(r, Firmware::Copied(other));
        assert!(mine.join("dev_flash/sys/x.sprx").is_file());
    }

    #[test]
    fn installs_a_pup_found_in_the_bios_folder() {
        let t = tempfile::tempdir().unwrap();
        let root = t.path().join("rpcs3");
        let game = t.path().join("Games/roms/ps3/FIFA 13.iso");
        let bios = t.path().join("Games/bios");
        std::fs::create_dir_all(&bios).unwrap();
        std::fs::write(bios.join("ps3updat.pup"), "pup").unwrap();
        let dirs = pup_dirs(&root, &game);
        let root2 = root.clone();
        let install = move |pup: &Path| {
            assert!(pup.ends_with("ps3updat.pup"));
            with_firmware(&root2);
            Ok(())
        };
        match ensure_with(&root, &[], &dirs, &install).unwrap() {
            Firmware::Installed(p) => assert!(p.ends_with("ps3updat.pup")),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn nothing_found_is_missing() {
        let t = tempfile::tempdir().unwrap();
        let dirs = pup_dirs(t.path(), &t.path().join("roms/ps3/x.iso"));
        assert_eq!(
            ensure_with(t.path(), &[], &dirs, &never).unwrap(),
            Firmware::Missing
        );
        assert!(message(&Ok(Firmware::Missing))
            .unwrap()
            .contains("PS3UPDAT.PUP"));
        assert!(message(&Ok(Firmware::Present)).is_none());
    }

    #[test]
    #[cfg(windows)]
    fn pup_dirs_cover_the_bios_next_to_the_library() {
        let d = pup_dirs(Path::new(r"C:\E"), Path::new(r"D:\Games\roms\ps3\x.iso"));
        assert!(d.contains(&PathBuf::from(r"D:\Games\bios")), "{d:?}");
        assert!(d.contains(&PathBuf::from(r"D:\Games\bios\ps3")), "{d:?}");
        assert!(d.contains(&PathBuf::from(r"D:\Games\roms\bios")), "{d:?}");
    }
}
