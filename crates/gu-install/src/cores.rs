//! RetroArch cores from the libretro buildbot. The buildbot publishes no SHA-256: integrity
//! is TLS plus the CRC32 of its `.index-extended` (spec emulation §5.5).

use gu_http::Http;
use std::path::{Path, PathBuf};

pub const BUILDBOT: &str = "https://buildbot.libretro.com/nightly/windows/x86_64/latest/";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoreFile {
    pub file: String,
    pub crc32: u32,
}

/// Lines `date crc32 file` of the buildbot's `.index-extended`.
pub fn parse_index(text: &str) -> Vec<CoreFile> {
    text.lines()
        .filter_map(|l| {
            let mut it = l.split_whitespace();
            let _date = it.next()?;
            let crc = u32::from_str_radix(it.next()?, 16).ok()?;
            Some(CoreFile {
                file: it.next()?.to_string(),
                crc32: crc,
            })
        })
        .collect()
}

/// Downloads `<core>.zip` (`core` is the dll name, like `snes9x_libretro.dll`) into `cores`.
pub fn install_core(http: &dyn Http, core: &str, cores: &Path) -> Result<PathBuf, String> {
    let index = http.get(&format!("{BUILDBOT}.index-extended"))?;
    if index.status != 200 {
        return Err(format!("buildbot index: HTTP {}", index.status));
    }
    let zip_name = format!("{core}.zip");
    let expected = parse_index(&String::from_utf8_lossy(&index.body))
        .into_iter()
        .find(|c| c.file == zip_name)
        .ok_or_else(|| format!("{core} is not on the buildbot"))?;
    let r = http.get(&format!("{BUILDBOT}{zip_name}"))?;
    if r.status != 200 {
        return Err(format!("{zip_name}: HTTP {}", r.status));
    }
    if crc32fast::hash(&r.body) != expected.crc32 {
        return Err(format!("{zip_name}: CRC32 differs from the buildbot index"));
    }
    std::fs::create_dir_all(cores).map_err(|e| e.to_string())?;
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(r.body)).map_err(|e| e.to_string())?;
    let mut f = z.by_name(core).map_err(|e| e.to_string())?;
    let out = cores.join(core);
    let tmp = cores.join(format!("{core}.gu-tmp"));
    let mut w = std::fs::File::create(&tmp).map_err(|e| e.to_string())?;
    std::io::copy(&mut f, &mut w).map_err(|e| e.to_string())?;
    drop(w);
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
    fn parses_the_index() {
        let idx = "2026-11-01 7b3a2c1f snes9x_libretro.dll.zip\n2026-11-01 00000001 mesen_libretro.dll.zip\n";
        let list = parse_index(idx);
        assert_eq!(
            list[0],
            CoreFile {
                file: "snes9x_libretro.dll.zip".into(),
                crc32: 0x7b3a2c1f
            }
        );
        assert_eq!(list.len(), 2);
    }

    #[test]
    fn installs_a_core_after_checking_its_crc() {
        let d = tempfile::tempdir().unwrap();
        let body = zipped_dll();
        let crc = crc32fast::hash(&body);
        let h = FakeHttp::new();
        h.on(
            ".index-extended",
            200,
            format!("2026-11-01 {crc:08x} snes9x_libretro.dll.zip\n"),
        );
        h.on("snes9x_libretro.dll.zip", 200, body);
        let p = install_core(&h, "snes9x_libretro.dll", &d.path().join("cores")).unwrap();
        assert_eq!(std::fs::read(p).unwrap(), b"dll");
    }

    #[test]
    fn a_bad_crc_installs_nothing() {
        let d = tempfile::tempdir().unwrap();
        let h = FakeHttp::new();
        h.on(
            ".index-extended",
            200,
            "2026-11-01 00000000 snes9x_libretro.dll.zip\n",
        );
        h.on("snes9x_libretro.dll.zip", 200, zipped_dll());
        assert!(install_core(&h, "snes9x_libretro.dll", &d.path().join("cores")).is_err());
        assert!(!d.path().join("cores").join("snes9x_libretro.dll").exists());
    }

    #[test]
    fn licence_from_the_info_file() {
        let info = "display_name = \"Nintendo - SNES (Snes9x)\"\nlicense = \"Non-commercial\"\n";
        assert_eq!(core_license(info).as_deref(), Some("Non-commercial"));
    }
}
