//! What identifies a game for the sources: sizes and sums (64 MiB at most; the single file
//! of a `.zip`, like No-Intro), and internal ids read from disc images and cartridges.

use crate::Identity;
use md5::Md5;
use regex::Regex;
use sha1::{Digest, Sha1};
use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::Path;
use std::sync::OnceLock;

/// Larger files are not hashed (disc images): their name and internal id are used.
pub const HASH_LIMIT: u64 = 64 << 20;

pub struct RomRef<'a> {
    pub system: &'a str,
    pub platforms: &'a [String],
    /// The file on disk; `None` for store games.
    pub file: Option<&'a Path>,
    /// Relative to the system folder, `/` separators.
    pub rel_path: &'a str,
    pub is_dir: bool,
    pub name: &'a str,
}

pub fn identify(r: &RomRef) -> Identity {
    let file_name = r
        .rel_path
        .rsplit('/')
        .next()
        .unwrap_or(r.rel_path)
        .to_string();
    let stem = match file_name.rfind('.') {
        Some(i) if !r.is_dir && i > 0 => file_name[..i].to_string(),
        _ => file_name.clone(),
    };
    let mut id = Identity {
        system: r.system.to_string(),
        platforms: r.platforms.to_vec(),
        file_name,
        stem,
        name: r.name.to_string(),
        ..Identity::default()
    };
    let Some(path) = r.file.filter(|p| p.is_file()) else {
        return id;
    };
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    id.size = std::fs::metadata(path).ok().map(|m| m.len());
    let zipped = ext == "zip" && zip_single(path, &mut id).unwrap_or(false);
    if !zipped && id.size.is_some_and(|s| s <= HASH_LIMIT) {
        if let Ok(f) = File::open(path) {
            if let Ok((c, m, s)) = digests(&mut BufReader::new(f)) {
                id.crc32 = Some(c);
                id.md5 = Some(m);
                id.sha1 = Some(s);
            }
        }
    }
    id.serial = read_serial(path, &ext);
    id
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn digests(r: &mut impl Read) -> std::io::Result<(String, String, String)> {
    let (mut c, mut m, mut s) = (crc32fast::Hasher::new(), Md5::new(), Sha1::new());
    let mut buf = vec![0u8; 1 << 16];
    loop {
        let n = r.read(&mut buf)?;
        if n == 0 {
            break;
        }
        c.update(&buf[..n]);
        m.update(&buf[..n]);
        s.update(&buf[..n]);
    }
    Ok((
        format!("{:08X}", c.finalize()),
        hex(&m.finalize()),
        hex(&s.finalize()),
    ))
}

/// A `.zip` holding one file: its name, size and sums. `false` for other zips.
fn zip_single(path: &Path, id: &mut Identity) -> zip::result::ZipResult<bool> {
    let mut z = zip::ZipArchive::new(BufReader::new(File::open(path)?))?;
    let files: Vec<usize> = (0..z.len())
        .filter(|&i| z.by_index_raw(i).map(|e| e.is_file()).unwrap_or(false))
        .collect();
    let [i] = files[..] else {
        return Ok(false);
    };
    let mut e = z.by_index(i)?;
    let name = e.name()?.into_owned();
    id.inner_name = Some(name.rsplit('/').next().unwrap_or(&name).to_string());
    id.size = Some(e.size());
    id.crc32 = Some(format!("{:08X}", e.crc32()));
    if e.size() <= HASH_LIMIT {
        let (_, m, s) = digests(&mut e)?;
        id.md5 = Some(m);
        id.sha1 = Some(s);
    }
    Ok(true)
}

fn read_at(f: &mut File, pos: u64, n: usize) -> Option<Vec<u8>> {
    f.seek(SeekFrom::Start(pos)).ok()?;
    let mut b = vec![0; n];
    f.read_exact(&mut b).ok()?;
    Some(b)
}

fn ascii_id(b: &[u8]) -> Option<String> {
    b.iter()
        .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
        .then(|| String::from_utf8_lossy(b).into_owned())
}

fn read_serial(path: &Path, ext: &str) -> Option<String> {
    let mut f = File::open(path).ok()?;
    match ext {
        "nds" => ascii_id(&read_at(&mut f, 0x0C, 4)?),
        "gcm" | "iso" | "wbfs" | "rvz" | "wia" => {
            let off = match ext {
                "wbfs" => 0x200,
                "rvz" | "wia" => 0x58,
                _ => 0,
            };
            let head = read_at(&mut f, off, 0x20)?;
            let wii = head[0x18..0x1C] == [0x5D, 0x1C, 0x9E, 0xA3];
            let gc = head[0x1C..0x20] == [0xC2, 0x33, 0x9F, 0x3D];
            if wii || gc || ext != "iso" {
                return ascii_id(&head[..6]);
            }
            iso_serial(&mut f)
        }
        _ => None,
    }
}

fn le32(b: &[u8]) -> u64 {
    u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as u64
}

/// PS2 (or PS1) serial of an ISO 9660 image: `BOOT2` of `SYSTEM.CNF`, else a root file named
/// like a serial (`SLUS_207.76`) → `SLUS-20776`.
fn iso_serial(f: &mut File) -> Option<String> {
    static SERIAL: OnceLock<Regex> = OnceLock::new();
    let re =
        SERIAL.get_or_init(|| Regex::new(r"(?i)([A-Z]{4})[_-](\d{3})\.(\d{2})").expect("regex"));
    let pvd = read_at(f, 16 * 2048, 2048)?;
    if &pvd[1..6] != b"CD001" {
        return None;
    }
    let lba = le32(&pvd[158..162]);
    let size = le32(&pvd[166..170]).min(65_536) as usize;
    let dir = read_at(f, lba * 2048, size)?;
    let mut texts = Vec::new();
    let mut i = 0;
    while i + 33 < dir.len() {
        let n = dir[i] as usize;
        if n == 0 {
            i = (i / 2048 + 1) * 2048;
            continue;
        }
        let len = dir[i + 32] as usize;
        let name = String::from_utf8_lossy(dir.get(i + 33..i + 33 + len)?).to_uppercase();
        if name.starts_with("SYSTEM.CNF") {
            let at = le32(&dir[i + 2..i + 6]);
            let sz = le32(&dir[i + 10..i + 14]).min(4096) as usize;
            if let Some(cnf) = read_at(f, at * 2048, sz) {
                texts.insert(0, String::from_utf8_lossy(&cnf).into_owned());
            }
        }
        texts.push(name);
        i += n;
    }
    texts.iter().find_map(|t| {
        re.captures(t)
            .map(|c| format!("{}-{}{}", c[1].to_uppercase(), &c[2], &c[3]))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn rom<'a>(file: &'a Path, rel: &'a str) -> RomRef<'a> {
        RomRef {
            system: "snes",
            platforms: &[],
            file: Some(file),
            rel_path: rel,
            is_dir: false,
            name: "Hello",
        }
    }

    #[test]
    fn plain_file_sums() {
        let tmp = tempfile::tempdir().unwrap();
        let f = tmp.path().join("Hello (Europe).sfc");
        std::fs::write(&f, "hello").unwrap();
        let id = identify(&rom(&f, "sub/Hello (Europe).sfc"));
        assert_eq!(id.file_name, "Hello (Europe).sfc");
        assert_eq!(id.stem, "Hello (Europe)");
        assert_eq!(id.size, Some(5));
        assert_eq!(id.crc32.as_deref(), Some("3610A686"));
        assert_eq!(id.md5.as_deref(), Some("5d41402abc4b2a76b9719d911017c592"));
        assert_eq!(
            id.sha1.as_deref(),
            Some("aaf4c61ddcc5e8a2dabede0f3b482cd9aea9434d")
        );
        assert_eq!(id.inner_name, None);
    }

    #[test]
    fn single_file_zip_gives_the_inner_rom() {
        let tmp = tempfile::tempdir().unwrap();
        let f = tmp.path().join("Hello.zip");
        let mut z = zip::ZipWriter::new(std::fs::File::create(&f).unwrap());
        z.start_file(
            "Hello (Europe).sfc",
            zip::write::SimpleFileOptions::default(),
        )
        .unwrap();
        z.write_all(b"hello").unwrap();
        z.finish().unwrap();
        let id = identify(&rom(&f, "Hello.zip"));
        assert_eq!(id.inner_name.as_deref(), Some("Hello (Europe).sfc"));
        assert_eq!(id.size, Some(5));
        assert_eq!(id.crc32.as_deref(), Some("3610A686"));
        assert_eq!(id.md5.as_deref(), Some("5d41402abc4b2a76b9719d911017c592"));
    }

    #[test]
    fn disc_ids_and_nds_codes() {
        let tmp = tempfile::tempdir().unwrap();
        let gc = tmp.path().join("melee.iso");
        let mut b = vec![0u8; 0x40];
        b[..6].copy_from_slice(b"GALE01");
        b[0x1C..0x20].copy_from_slice(&[0xC2, 0x33, 0x9F, 0x3D]);
        std::fs::write(&gc, &b).unwrap();
        assert_eq!(
            identify(&rom(&gc, "melee.iso")).serial.as_deref(),
            Some("GALE01")
        );

        let rvz = tmp.path().join("wii.rvz");
        let mut b = vec![0u8; 0x80];
        b[0x58..0x5E].copy_from_slice(b"RZTP01");
        std::fs::write(&rvz, &b).unwrap();
        assert_eq!(
            identify(&rom(&rvz, "wii.rvz")).serial.as_deref(),
            Some("RZTP01")
        );

        let nds = tmp.path().join("p.nds");
        let mut b = vec![0u8; 0x20];
        b[0x0C..0x10].copy_from_slice(b"ADAE");
        std::fs::write(&nds, &b).unwrap();
        assert_eq!(
            identify(&rom(&nds, "p.nds")).serial.as_deref(),
            Some("ADAE")
        );
    }

    /// A tiny ISO 9660 image: PVD at sector 16, root directory at 20, SYSTEM.CNF at 21.
    fn ps2_iso(cnf: &str) -> Vec<u8> {
        let mut img = vec![0u8; 22 * 2048];
        let pvd = 16 * 2048;
        img[pvd] = 1;
        img[pvd + 1..pvd + 6].copy_from_slice(b"CD001");
        img[pvd + 158..pvd + 162].copy_from_slice(&20u32.to_le_bytes());
        img[pvd + 166..pvd + 170].copy_from_slice(&2048u32.to_le_bytes());
        let dir = 20 * 2048;
        let name = b"SYSTEM.CNF;1";
        img[dir] = (33 + name.len()) as u8;
        img[dir + 2..dir + 6].copy_from_slice(&21u32.to_le_bytes());
        img[dir + 10..dir + 14].copy_from_slice(&(cnf.len() as u32).to_le_bytes());
        img[dir + 32] = name.len() as u8;
        img[dir + 33..dir + 33 + name.len()].copy_from_slice(name);
        img[21 * 2048..21 * 2048 + cnf.len()].copy_from_slice(cnf.as_bytes());
        img
    }

    #[test]
    fn ps2_serial_from_system_cnf() {
        let tmp = tempfile::tempdir().unwrap();
        let iso = tmp.path().join("burnout.iso");
        std::fs::write(
            &iso,
            ps2_iso("BOOT2 = cdrom0:\\SLES_525.85;1\r\nVER = 1.00\r\n"),
        )
        .unwrap();
        assert_eq!(
            identify(&rom(&iso, "burnout.iso")).serial.as_deref(),
            Some("SLES-52585")
        );
    }

    #[test]
    fn store_games_have_no_file() {
        let id = identify(&RomRef {
            system: "pcgames",
            platforms: &[],
            file: None,
            rel_path: "steam:400",
            is_dir: true,
            name: "Portal",
        });
        assert_eq!(
            (id.stem.as_str(), id.name.as_str(), id.size),
            ("steam:400", "Portal", None)
        );
    }
}
