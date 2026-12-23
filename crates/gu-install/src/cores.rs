//! RetroArch cores from the libretro buildbot, which publishes no SHA-256: integrity is TLS plus
//! the CRC32 the archive carries. The buildbot's `.index-extended` cannot check a download: it
//! gives the CRC32 of the unpacked core, and lags behind the files (a day on Windows x86_64).

use gu_core::arch::Arch;
use gu_http::Http;
use std::path::{Path, PathBuf};

#[cfg(test)]
const BUILDBOT: &str = "https://buildbot.libretro.com/nightly/windows/x86_64/latest/";

/// The buildbot folder of the cores of an architecture on this platform: the one the RetroArch
/// that loads them runs as.
pub fn buildbot(arch: Arch) -> Option<String> {
    buildbot_on(std::env::consts::OS, arch)
        .map(|path| format!("https://buildbot.libretro.com/nightly/{path}/latest/"))
}

fn buildbot_on(os: &str, arch: Arch) -> Option<&'static str> {
    Some(match (os, arch) {
        ("macos", Arch::Arm64) => "apple/osx/arm64",
        ("macos", Arch::X86_64) => "apple/osx/x86_64",
        ("linux", Arch::X86_64) => "linux/x86_64",
        ("linux", Arch::X86) => "linux/x86",
        ("linux", Arch::Arm64) => "linux/aarch64",
        ("linux", Arch::Arm) => "linux/armv7-neon-hf",
        ("windows", Arch::X86_64) => "windows/x86_64",
        ("windows", Arch::X86) => "windows/x86",
        _ => return None,
    })
}

/// The buildbot folder of the cores for an Android RetroArch, from the name of its library
/// folder (`arm64`), which is also the processor it runs as.
pub fn android_buildbot(library: &str) -> Option<String> {
    let abi = match library {
        "arm64" => "arm64-v8a",
        "arm" => "armeabi-v7a",
        "x86_64" => "x86_64",
        "x86" => "x86",
        _ => return None,
    };
    Some(format!(
        "https://buildbot.libretro.com/nightly/android/latest/{abi}/"
    ))
}

/// Extension of a core on this platform.
pub const CORE_EXT: &str = if cfg!(windows) {
    ".dll"
} else if cfg!(target_os = "macos") {
    ".dylib"
} else {
    ".so"
};

/// `snes9x`, `snes9x_libretro` or any platform's `snes9x_libretro.dll` → this platform's file.
pub fn core_file(name: &str) -> String {
    let mut base = name;
    for ext in [".dll", ".dylib", ".so"] {
        if let Some(b) = base.strip_suffix(ext) {
            base = b;
        }
    }
    let base = base.strip_suffix("_libretro").unwrap_or(base);
    format!("{base}_libretro{CORE_EXT}")
}

/// Where RetroArch reads its cores. On macOS RetroArch lives in `/Applications` and reads
/// `~/Library/Application Support/RetroArch/cores`; elsewhere GameUnite's own RetroArch keeps
/// them next to it (`installed_root/cores`).
pub fn cores_dir(installed_root: &Path) -> PathBuf {
    if cfg!(target_os = "macos") {
        if let Some(home) = dirs::home_dir() {
            return home.join("Library/Application Support/RetroArch/cores");
        }
    }
    installed_root.join("cores")
}

/// Downloads `<core>.zip` from this platform's buildbot into `cores` (`core` in any platform's
/// form: `snes9x_libretro.dll` becomes `snes9x_libretro.dylib` on macOS).
pub fn install_core(
    http: &dyn Http,
    core: &str,
    arch: Arch,
    cores: &Path,
) -> Result<PathBuf, String> {
    let base = buildbot(arch).ok_or_else(|| format!("no cores for {arch} on this system"))?;
    install_core_from(http, &base, &core_file(core), cores)
}

/// `install_core` from a given buildbot folder, with the exact file name.
pub fn install_core_from(
    http: &dyn Http,
    base: &str,
    core: &str,
    cores: &Path,
) -> Result<PathBuf, String> {
    let zip_name = format!("{core}.zip");
    let r = http.get(&format!("{base}{zip_name}"))?;
    if r.status == 404 {
        return Err(format!("{core} is not on the buildbot"));
    }
    if r.status != 200 {
        return Err(format!("{zip_name}: HTTP {}", r.status));
    }
    std::fs::create_dir_all(cores).map_err(|e| e.to_string())?;
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(r.body)).map_err(|e| e.to_string())?;
    let mut f = z.by_name(core).map_err(|e| e.to_string())?;
    let out = cores.join(core);
    let tmp = cores.join(format!("{core}.gu-tmp"));
    let mut w = std::fs::File::create(&tmp).map_err(|e| e.to_string())?;
    // Reading to the end checks the CRC32 of the archive.
    let copied = std::io::copy(&mut f, &mut w);
    drop(w);
    if let Err(e) = copied {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("{zip_name}: {e}"));
    }
    std::fs::rename(&tmp, &out).map_err(|e| e.to_string())?;
    Ok(out)
}

/// `license` of a core `.info` file (RetroArch's `info` folder).
pub fn core_license(info: &str) -> Option<String> {
    info.lines().find_map(|l| {
        let (k, v) = l.split_once('=')?;
        (k.trim() == "license").then(|| v.trim().trim_matches('"').to_string())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use gu_http::FakeHttp;
    use std::io::Write;

    fn zipped_dll() -> Vec<u8> {
        let mut buf = std::io::Cursor::new(Vec::new());
        let mut z = zip::ZipWriter::new(&mut buf);
        z.start_file(
            "snes9x_libretro.dll",
            zip::write::SimpleFileOptions::default(),
        )
        .unwrap();
        z.write_all(b"dll").unwrap();
        z.finish().unwrap();
        buf.into_inner()
    }

    #[test]
    fn android_cores_match_the_processor_retroarch_runs_as() {
        let url = |l| android_buildbot(l);
        assert_eq!(
            url("arm64").unwrap(),
            "https://buildbot.libretro.com/nightly/android/latest/arm64-v8a/"
        );
        assert!(url("arm").unwrap().ends_with("/armeabi-v7a/"));
        assert_eq!(url("mips"), None);
    }

    #[test]
    fn installs_a_core() {
        let d = tempfile::tempdir().unwrap();
        let h = FakeHttp::new();
        h.on("snes9x_libretro.dll.zip", 200, zipped_dll());
        let p = install_core_from(&h, BUILDBOT, "snes9x_libretro.dll", &d.path().join("cores"))
            .unwrap();
        assert_eq!(std::fs::read(p).unwrap(), b"dll");
    }

    #[test]
    fn a_damaged_download_installs_nothing() {
        let d = tempfile::tempdir().unwrap();
        let cores = d.path().join("cores");
        let mut body = zipped_dll();
        // The core itself, stored right after its name.
        let name = b"snes9x_libretro.dll";
        let at = body.windows(name.len()).position(|w| w == name).unwrap() + name.len();
        body[at + 1] ^= 0x10;
        let h = FakeHttp::new();
        h.on("snes9x_libretro.dll.zip", 200, body);
        assert!(install_core_from(&h, BUILDBOT, "snes9x_libretro.dll", &cores).is_err());
        assert_eq!(std::fs::read_dir(&cores).unwrap().count(), 0);
        // A core that does not exist there.
        let h = FakeHttp::new();
        h.on("nope_libretro.dll.zip", 404, "");
        let e = install_core_from(&h, BUILDBOT, "nope_libretro.dll", &cores).unwrap_err();
        assert!(e.contains("not on the buildbot"), "{e}");
    }

    /// The real buildbot, for every kind of computer: `cargo test -- --ignored buildbot`.
    #[test]
    #[ignore = "downloads from buildbot.libretro.com"]
    fn the_real_buildbot_serves_every_platform() {
        let http = gu_http::ReqwestHttp::new().unwrap();
        let on = |os, arch| {
            let path = buildbot_on(os, arch).unwrap();
            format!("https://buildbot.libretro.com/nightly/{path}/latest/")
        };
        for (base, file) in [
            (on("windows", Arch::X86_64), "gambatte_libretro.dll"),
            (on("macos", Arch::Arm64), "gambatte_libretro.dylib"),
            (on("linux", Arch::X86_64), "gambatte_libretro.so"),
            (
                android_buildbot("arm64").unwrap(),
                "gambatte_libretro_android.so",
            ),
        ] {
            let d = tempfile::tempdir().unwrap();
            let p = install_core_from(&http, &base, file, d.path()).unwrap();
            assert!(std::fs::metadata(p).unwrap().len() > 100_000, "{base}");
        }
    }

    #[test]
    fn licence_from_the_info_file() {
        let info = "display_name = \"Nintendo - SNES (Snes9x)\"\nlicense = \"Non-commercial\"\n";
        assert_eq!(core_license(info).as_deref(), Some("Non-commercial"));
    }

    #[test]
    fn cores_follow_the_architecture_of_retroarch() {
        for (os, arch, want) in [
            ("macos", Arch::Arm64, Some("apple/osx/arm64")),
            ("macos", Arch::X86_64, Some("apple/osx/x86_64")),
            ("windows", Arch::X86, Some("windows/x86")),
            ("windows", Arch::X86_64, Some("windows/x86_64")),
            ("windows", Arch::Arm64, None),
            ("linux", Arch::Arm64, Some("linux/aarch64")),
        ] {
            assert_eq!(buildbot_on(os, arch), want, "{os} {arch:?}");
        }
        assert!(buildbot(Arch::host())
            .is_some_and(|u| u.starts_with("https://buildbot.libretro.com/nightly/")));
    }

    #[test]
    fn core_files_follow_the_platform() {
        let want = format!("snes9x_libretro{CORE_EXT}");
        for name in [
            "snes9x",
            "snes9x_libretro",
            "snes9x_libretro.dll",
            "snes9x_libretro.dylib",
        ] {
            assert_eq!(core_file(name), want, "{name}");
        }
        if cfg!(target_os = "macos") {
            assert!(
                cores_dir(Path::new("/x")).ends_with("Library/Application Support/RetroArch/cores")
            );
        }
    }
}
