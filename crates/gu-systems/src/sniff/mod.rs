//! Header sniffing: which system a file's content belongs to (spec 5.2, step 3).

mod headers;
mod iso9660;

use crate::recognise::Recogniser;
use chd::read::ChdReader;
use gu_core::{Loc, Storage};
use gu_esde::extras::sheet_files;
use gu_esde::m3u::m3u_discs;
use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

/// The system id a file's content gives away, or `None`.
pub fn sniff(path: &Path) -> Option<&'static str> {
    if path.is_dir() {
        return path
            .join("PS3_GAME")
            .join("PARAM.SFO")
            .is_file()
            .then_some("ps3");
    }
    match path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .as_deref()
    {
        Some("zip") => sniff_zip(path),
        Some("chd") => sniff_chd(path),
        Some("cue" | "ccd" | "mds" | "m3u") => sniff(&first_part(path)?),
        Some("pbp") => headers::by_pbp(|at, len| read_at(path, at, len)),
        Some("rvz" | "wia") => read_head(path, 64 * 1024).and_then(|h| headers::by_signature(&h)),
        _ => {
            let head = read_head(path, 64 * 1024)?;
            if let Some(id) = headers::by_signature(&head) {
                return Some(id);
            }
            let mut img = iso9660::Image::open(path)?;
            headers::by_iso(&mut img)
        }
    }
}

fn read_head(path: &Path, max: usize) -> Option<Vec<u8>> {
    let mut buf = Vec::new();
    File::open(path)
        .ok()?
        .take(max as u64)
        .read_to_end(&mut buf)
        .ok()?;
    Some(buf)
}

/// A SAF file, by its first kilobytes: zip, CHD and ISO need random access, so a document
/// provider that is not local only gives the console signatures (spec §7.3).
pub fn sniff_loc(storage: &dyn Storage, loc: &Loc) -> Option<&'static str> {
    if let Some(path) = storage.file_path(loc) {
        return sniff(&path);
    }
    loc.file_name()?;
    let head = storage.read_head(loc, 64 * 1024)?;
    headers::by_signature(&head)
}

/// A zip is its first entry whose extension only one system uses.
fn sniff_zip(path: &Path) -> Option<&'static str> {
    let mut archive = zip::ZipArchive::new(File::open(path).ok()?).ok()?;
    let recogniser = Recogniser::new(crate::catalog());
    for i in 0..archive.len() {
        let name = archive.by_index(i).ok()?.name().ok()?.into_owned();
        if name.ends_with('/') {
            continue;
        }
        if let Some(id) = recogniser.extension(&name) {
            return Some(id);
        }
    }
    None
}

/// The image a sheet describes, or the first disc of a playlist: never another sheet of the
/// same kind, so a file that names itself ends here.
fn first_part(sheet: &Path) -> Option<PathBuf> {
    let ext = sheet.extension()?.to_string_lossy().to_lowercase();
    let part = match ext.as_str() {
        "ccd" => return existing(sheet, &["img", "IMG"]),
        "mds" => return existing(sheet, &["mdf", "MDF"]),
        "cue" => {
            let text = read_head(sheet, 64 * 1024)?;
            sheet_files(&String::from_utf8_lossy(&text), "", false)
        }
        _ => {
            let text = read_head(sheet, 64 * 1024)?;
            m3u_discs(&String::from_utf8_lossy(&text), "")
        }
    };
    let file = sheet.with_file_name("").join(part.first()?);
    let same = file
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(ext.as_str()));
    (!same && file.is_file()).then_some(file)
}

fn existing(sheet: &Path, exts: &[&str]) -> Option<PathBuf> {
    exts.iter()
        .map(|e| sheet.with_extension(e))
        .find(|p| p.is_file())
}

fn read_at(path: &Path, at: u64, len: usize) -> Option<Vec<u8>> {
    let mut file = File::open(path).ok()?;
    file.seek(SeekFrom::Start(at)).ok()?;
    let mut buf = vec![0u8; len];
    file.read_exact(&mut buf).ok()?;
    Some(buf)
}

/// The disc inside a CHD, decompressing only the hunks read.
fn sniff_chd(path: &Path) -> Option<&'static str> {
    let chd = chd::Chd::open(BufReader::new(File::open(path).ok()?), None).ok()?;
    let unit = u64::from(chd.header().unit_bytes());
    let mut reader = ChdReader::new(chd);
    let mut head = vec![0u8; 64 * 1024];
    let read = read_up_to(&mut reader, &mut head);
    if let Some(id) = headers::by_signature(&head[..read]) {
        return Some(id);
    }
    // A CD keeps its raw sectors (2352 bytes, then the subcode), a DVD plain ones.
    let layouts: &[(u64, u64)] = if unit >= 2352 {
        &[(unit, 16), (unit, 24), (unit, 0)]
    } else {
        &[(2048, 0)]
    };
    headers::by_iso(&mut iso9660::Image::detect(Box::new(reader), layouts)?)
}

fn read_up_to(reader: &mut impl Read, buf: &mut [u8]) -> usize {
    let mut n = 0;
    while n < buf.len() {
        match reader.read(&mut buf[n..]) {
            Ok(0) | Err(_) => break,
            Ok(k) => n += k,
        }
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn file_with(bytes: &[(usize, &[u8])], len: usize) -> tempfile::NamedTempFile {
        let mut buf = vec![0u8; len];
        for (at, b) in bytes {
            buf[*at..*at + b.len()].copy_from_slice(b);
        }
        let mut f = tempfile::Builder::new().suffix(".iso").tempfile().unwrap();
        f.write_all(&buf).unwrap();
        f
    }

    #[test]
    fn gamecube_and_wii_discs() {
        let gc = file_with(&[(0x1C, &[0xC2, 0x33, 0x9F, 0x3D])], 0x100);
        let wii = file_with(&[(0x18, &[0x5D, 0x1C, 0x9E, 0xA3])], 0x100);
        assert_eq!(sniff(gc.path()), Some("gc"));
        assert_eq!(sniff(wii.path()), Some("wii"));
    }

    #[test]
    fn sega_discs_iso_and_raw() {
        let iso = file_with(&[(0, b"SEGA SEGASATURN ")], 0x1000);
        let raw = file_with(&[(0x10, b"SEGA SEGAKATANA ")], 0x1000);
        assert_eq!(sniff(iso.path()), Some("saturn"));
        assert_eq!(sniff(raw.path()), Some("dreamcast"));
    }

    #[test]
    fn playstation_by_system_cnf() {
        let ps2 = iso9660::tests::image(&[("SYSTEM.CNF;1", b"BOOT2 = cdrom0:\\SLES_123.45;1\r\n")]);
        let ps1 = iso9660::tests::image(&[("SYSTEM.CNF;1", b"BOOT = cdrom:\\SLUS_000.01;1\r\n")]);
        let psp = iso9660::tests::image(&[("UMD_DATA.BIN;1", b"ULES-00001|")]);
        assert_eq!(sniff(ps2.path()), Some("ps2"));
        assert_eq!(sniff(ps1.path()), Some("psx"));
        assert_eq!(sniff(psp.path()), Some("psp"));
    }

    #[test]
    fn raw_sectors_and_the_sheets_that_name_them() {
        let boot: &[(&str, &[u8])] = &[("SYSTEM.CNF;1", b"BOOT = cdrom:\\SLUS_000.01;1\r\n")];
        for offset in [16, 24] {
            let bin = iso9660::tests::raw_image(boot, offset);
            assert_eq!(sniff(bin.path()), Some("psx"), "data at {offset}");
        }
        let tmp = tempfile::tempdir().unwrap();
        let bin = iso9660::tests::raw_image(boot, 24);
        std::fs::copy(bin.path(), tmp.path().join("Game.bin")).unwrap();
        std::fs::copy(bin.path(), tmp.path().join("Clone.img")).unwrap();
        let write = |f: &str, text: &str| std::fs::write(tmp.path().join(f), text).unwrap();
        write(
            "Game.cue",
            "FILE \"Game.bin\" BINARY\r\n  TRACK 01 MODE2/2352\r\n",
        );
        write("Clone.ccd", "[CloneCD]");
        write("Game.m3u", "Game.cue\n");
        write("Loop.m3u", "Loop.m3u\n");
        write("Lost.cue", "FILE \"gone.bin\" BINARY\n");
        for (f, system) in [
            ("Game.cue", Some("psx")),
            ("Clone.ccd", Some("psx")),
            ("Game.m3u", Some("psx")),
            ("Loop.m3u", None),
            ("Lost.cue", None),
        ] {
            assert_eq!(sniff(&tmp.path().join(f)), system, "{f}");
        }
    }

    #[test]
    fn ps3_discs_and_psp_packages() {
        let ps3 = iso9660::tests::image(&[("PS3_DISC.SFB;1", b".SFB")]);
        assert_eq!(sniff(ps3.path()), Some("ps3"));
        let pbp = |kind: &[u8]| {
            let mut b = vec![0u8; 0x28];
            b[..4].copy_from_slice(b"\0PBP");
            b[0x24..].copy_from_slice(&0x28u32.to_le_bytes());
            b.extend_from_slice(kind);
            let mut f = tempfile::Builder::new().suffix(".PBP").tempfile().unwrap();
            f.write_all(&b).unwrap();
            f
        };
        assert_eq!(sniff(pbp(b"PSISOIMG").path()), Some("psx"));
        assert_eq!(sniff(pbp(b"NPUMDIMG").path()), Some("psp"));
        assert_eq!(sniff(pbp(b"homebrew").path()), None);
    }

    #[test]
    fn unknown_content() {
        let f = file_with(&[], 0x9000);
        assert_eq!(sniff(f.path()), None);
    }
}
