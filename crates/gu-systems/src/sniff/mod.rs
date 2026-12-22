//! Header sniffing: which system a file's content belongs to (spec 5.2, step 3).

mod headers;
mod iso9660;

use crate::recognise::Recogniser;
use gu_core::{Loc, Storage};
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
    sniff_file(File::open(path).ok()?, &path.file_name()?.to_string_lossy())
}

fn sniff_file(mut file: File, name: &str) -> Option<&'static str> {
    match name.to_lowercase().rsplit_once('.').map(|(_, e)| e) {
        Some("zip") => sniff_zip(file),
        Some("chd") => sniff_chd(file),
        ext => {
            let mut head = Vec::new();
            file.by_ref().take(64 * 1024).read_to_end(&mut head).ok()?;
            if let Some(id) = headers::by_signature(&head) {
                return Some(id);
            }
            if matches!(ext, Some("rvz" | "wia")) {
                return None;
            }
            file.seek(SeekFrom::Start(0)).ok()?;
            headers::by_iso(&mut iso9660::Image::open(file)?)
        }
    }
}

/// Same through a `Storage`. Android refuses the path of a picked folder but opens its
/// documents; a provider that cannot open one still gives the first kilobytes (spec §7.3).
pub fn sniff_loc(storage: &dyn Storage, loc: &Loc) -> Option<&'static str> {
    if let Some(path) = loc.as_path() {
        return sniff(path);
    }
    let name = loc.file_name()?;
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

/// The disc inside a CHD, after decompressing its first hunks only.
fn sniff_chd(file: File) -> Option<&'static str> {
    let mut chd = chd::Chd::open(BufReader::new(file), None).ok()?;
    let unit = chd.header().unit_bytes() as usize;
    let hunk_count = chd.header().hunk_count();
    let mut cmp = Vec::new();
    let mut hunk = chd.get_hunksized_buffer();

    if unit >= 2352 {
        // A CD: each unit is a 2352-byte sector plus 96 bytes of subcode.
        let mut raw = Vec::new();
        for h in 0..hunk_count {
            chd.hunk(h).ok()?.read_hunk_in(&mut cmp, &mut hunk).ok()?;
            for frame in hunk.chunks_exact(unit) {
                raw.extend_from_slice(&frame[..2352]);
                if raw.len() >= 2352 * 17 {
                    break;
                }
            }
            if raw.len() >= 2352 * 17 {
                break;
            }
        }
        if let Some(id) = headers::by_signature(&raw) {
            return Some(id);
        }
        return iso9660::Image::from_bytes(raw, &[(2352, 16), (2352, 24)])
            .and_then(|mut img| headers::by_iso(&mut img));
    }

    // A DVD or a hard disk: hunks are plain logical sectors.
    let mut data = Vec::new();
    for h in 0..hunk_count {
        chd.hunk(h).ok()?.read_hunk_in(&mut cmp, &mut hunk).ok()?;
        data.extend_from_slice(&hunk);
        if data.len() >= 64 * 1024 {
            break;
        }
    }
    if let Some(id) = headers::by_signature(&data) {
        return Some(id);
    }
    let sector = if unit == 2048 || unit == 2352 {
        unit as u64
    } else {
        2048
    };
    let layouts: &[(u64, u64)] = if sector == 2352 {
        &[(2352, 16), (2352, 24)]
    } else {
        &[(sector, 0)]
    };
    iso9660::Image::from_bytes(data, layouts).and_then(|mut img| headers::by_iso(&mut img))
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
    fn unknown_content() {
        let f = file_with(&[], 0x9000);
        assert_eq!(sniff(f.path()), None);
    }
}
