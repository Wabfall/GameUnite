//! Header sniffing: which system a file's content belongs to (spec 5.2, step 3).

mod headers;
mod iso9660;

use crate::recognise::Recogniser;
use gu_core::{Loc, Storage};
use std::fs::File;
use std::io::{BufReader, Read};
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
    match path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .as_deref()
    {
        Some("zip") => sniff_zip(path),
        Some("chd") => sniff_chd(path),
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

/// The disc inside a CHD, after decompressing its first hunks only.
fn sniff_chd(path: &Path) -> Option<&'static str> {
    let file = BufReader::new(File::open(path).ok()?);
    let mut chd = chd::Chd::open(file, None).ok()?;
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
