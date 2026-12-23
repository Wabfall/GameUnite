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
use std::path::Path;

/// The system id a file's content gives away, or `None`.
pub fn sniff(path: &Path) -> Option<&'static str> {
    if path.is_dir() {
        return path
            .join("PS3_GAME")
            .join("PARAM.SFO")
            .is_file()
            .then_some("ps3");
    }
    let name = path.file_name()?.to_string_lossy();
    if let Some(parts) = first_part(&name, || read_head(File::open(path).ok()?)) {
        return parts.iter().find_map(|p| sniff(&path.with_file_name(p)));
    }
    sniff_file(File::open(path).ok()?, &name)
}

fn sniff_file(mut file: File, name: &str) -> Option<&'static str> {
    match extension(name).as_str() {
        "zip" => sniff_zip(file),
        "chd" => sniff_chd(file),
        "pbp" => headers::by_pbp(|at, len| read_at(&file, at, len)),
        ext => {
            let head = read_head(&mut file)?;
            if let Some(id) = headers::by_signature(&head) {
                return Some(id);
            }
            if matches!(ext, "rvz" | "wia") {
                return None;
            }
            headers::by_iso(&mut iso9660::Image::open(file)?)
        }
    }
}

fn extension(name: &str) -> String {
    name.rsplit_once('.')
        .map(|(_, e)| e.to_lowercase())
        .unwrap_or_default()
}

fn read_head(file: impl Read) -> Option<Vec<u8>> {
    let mut buf = Vec::new();
    file.take(64 * 1024).read_to_end(&mut buf).ok()?;
    Some(buf)
}

/// Same through a `Storage`. Android refuses the path of a picked folder but opens its
/// documents; a provider that cannot open one still gives the first kilobytes (spec §7.3).
pub fn sniff_loc(storage: &dyn Storage, loc: &Loc) -> Option<&'static str> {
    if let Some(path) = loc.as_path() {
        return sniff(path);
    }
    let name = loc.file_name()?;
    if let Some(parts) = first_part(&name, || storage.read_head(loc, 64 * 1024)) {
        let dir = loc.parent()?;
        return parts.iter().find_map(|p| sniff_loc(storage, &dir.join(p)));
    }
    if let Some(file) = storage.open(loc) {
        return sniff_file(file, &name);
    }
    headers::by_signature(&storage.read_head(loc, 64 * 1024)?)
}

/// A zip is its first entry whose extension only one system uses.
fn sniff_zip(file: File) -> Option<&'static str> {
    let mut archive = zip::ZipArchive::new(BufReader::new(file)).ok()?;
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

/// For a sheet or a playlist, the names its image may have, or its first disc. A playlist leads
/// to a sheet or an image, a sheet only to an image: files that name each other end here.
/// `None`: not a sheet.
fn first_part(name: &str, text: impl Fn() -> Option<Vec<u8>>) -> Option<Vec<String>> {
    let ext = extension(name);
    let stem = &name[..name.len().saturating_sub(ext.len())];
    let images = |exts: [&str; 2]| Some(exts.iter().map(|e| format!("{stem}{e}")).collect());
    let listed = match ext.as_str() {
        "ccd" => return images(["img", "IMG"]),
        "mds" => return images(["mdf", "MDF"]),
        "cue" => text().map(|t| sheet_files(&String::from_utf8_lossy(&t), "", false)),
        "m3u" => text().map(|t| m3u_discs(&String::from_utf8_lossy(&t), "")),
        _ => return None,
    };
    let first = listed.unwrap_or_default().into_iter().next();
    let onward = |f: &String| match extension(f).as_str() {
        "m3u" => false,
        "cue" | "ccd" | "mds" => ext == "m3u",
        _ => true,
    };
    Some(first.filter(onward).into_iter().collect())
}

fn read_at(mut file: &File, at: u64, len: usize) -> Option<Vec<u8>> {
    file.seek(SeekFrom::Start(at)).ok()?;
    let mut buf = vec![0u8; len];
    file.read_exact(&mut buf).ok()?;
    Some(buf)
}

/// The disc inside a CHD, decompressing only the hunks read.
fn sniff_chd(file: File) -> Option<&'static str> {
    let chd = chd::Chd::open(BufReader::new(file), None).ok()?;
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
