//! Minimal ISO 9660 reader: the root directory and one small file, on a few kilobytes.

use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::Path;

/// Read + Seek without naming the concrete reader (a file, a decompressed CHD…).
pub trait ReadSeek: Read + Seek {}
impl<T: Read + Seek> ReadSeek for T {}

/// A disc image read sector by sector: one every `stride` bytes, 2048 bytes of user data at
/// `offset` in each (raw CD sectors carry a header, those of a CHD their subcode too).
pub struct Image {
    reader: Box<dyn ReadSeek>,
    stride: u64,
    offset: u64,
}

const DATA: usize = 2048;
/// More than any root directory of a console disc.
const MAX_DIR: usize = 64 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entry {
    pub lba: u32,
    pub size: u32,
    pub is_dir: bool,
}

impl Image {
    /// Detect 2048-byte ISO and 2352-byte raw (Mode 1 and Mode 2) layouts.
    pub fn open(path: &Path) -> Option<Image> {
        let file = File::open(path).ok()?;
        Self::detect(
            Box::new(BufReader::new(file)),
            &[(2048, 0), (2352, 16), (2352, 24)],
        )
    }

    /// The first `(stride, offset)` where the volume descriptor is.
    pub fn detect(reader: Box<dyn ReadSeek>, layouts: &[(u64, u64)]) -> Option<Image> {
        let mut img = Image {
            reader,
            stride: 0,
            offset: 0,
        };
        for &(stride, offset) in layouts {
            (img.stride, img.offset) = (stride, offset);
            if img.read(16, 6).is_some_and(|d| &d[1..] == b"CD001") {
                return Some(img);
            }
        }
        None
    }

    /// `len` bytes of user data from sector `lba` on.
    fn read(&mut self, lba: u32, len: usize) -> Option<Vec<u8>> {
        let mut out = vec![0u8; len];
        for (i, part) in out.chunks_mut(DATA).enumerate() {
            let at = (u64::from(lba) + i as u64) * self.stride + self.offset;
            self.reader.seek(SeekFrom::Start(at)).ok()?;
            self.reader.read_exact(part).ok()?;
        }
        Some(out)
    }

    /// A name in the root directory, without its `;1` version.
    pub fn root_entry(&mut self, name: &str) -> Option<Entry> {
        let pvd = self.read(16, DATA)?;
        let root = record(pvd.get(156..)?)?;
        let dir = self.read(root.0.lba, (root.0.size as usize).min(MAX_DIR))?;
        entries(&dir, name)
    }

    /// Reads at most `max` bytes of a file entry.
    pub fn read_file(&mut self, e: &Entry, max: usize) -> Option<Vec<u8>> {
        self.read(e.lba, (e.size as usize).min(max))
    }
}

fn record(data: &[u8]) -> Option<(Entry, usize)> {
    let len = *data.first()? as usize;
    if len < 34 || data.len() < len {
        return None;
    }
    let lba = u32::from_le_bytes(data.get(2..6)?.try_into().ok()?);
    let size = u32::from_le_bytes(data.get(10..14)?.try_into().ok()?);
    let is_dir = data.get(25)? & 0x02 != 0;
    Some((Entry { lba, size, is_dir }, len))
}

fn entries(dir: &[u8], want: &str) -> Option<Entry> {
    let mut at = 0;
    while at < dir.len() {
        let len = *dir.get(at)? as usize;
        if len == 0 {
            // No more records in this sector: go to the next one.
            at = (at / 2048 + 1) * 2048;
            continue;
        }
        let (e, _) = record(dir.get(at..)?)?;
        let name_len = *dir.get(at + 32)? as usize;
        let raw = dir.get(at + 33..at + 33 + name_len)?;
        let name = String::from_utf8_lossy(raw);
        let name = name.split(';').next().unwrap_or("").trim_end_matches('.');
        if name.eq_ignore_ascii_case(want) {
            return Some(e);
        }
        at += len;
    }
    None
}

#[cfg(test)]
pub mod tests {
    /// A tiny ISO: 16 empty sectors, a PVD, a terminator, a root directory and one file per sector.
    pub fn image(files: &[(&str, &[u8])]) -> tempfile::NamedTempFile {
        use std::io::Write;
        const SECTOR: usize = 2048;
        const ROOT_LBA: u32 = 18;
        let mut buf = vec![0u8; SECTOR * 20];
        let pvd = 16 * SECTOR;
        buf[pvd] = 0x01;
        buf[pvd + 1..pvd + 6].copy_from_slice(b"CD001");
        buf[pvd + 6] = 0x01;
        root_record(&mut buf[pvd + 156..], ROOT_LBA, SECTOR as u32);
        buf[17 * SECTOR] = 0xFF;
        let mut dir = Vec::new();
        for (lba, (name, content)) in (19u32..).zip(files.iter()) {
            let mut size = 33 + name.len();
            if size % 2 == 1 {
                size += 1;
            }
            let mut rec = vec![0u8; size];
            rec[0] = size as u8;
            rec[2..6].copy_from_slice(&lba.to_le_bytes());
            rec[6..10].copy_from_slice(&lba.to_be_bytes());
            rec[10..14].copy_from_slice(&(content.len() as u32).to_le_bytes());
            rec[14..18].copy_from_slice(&(content.len() as u32).to_be_bytes());
            rec[32] = name.len() as u8;
            rec[33..33 + name.len()].copy_from_slice(name.as_bytes());
            dir.extend_from_slice(&rec);
            let start = lba as usize * SECTOR;
            buf[start..start + content.len()].copy_from_slice(content);
        }
        let start = ROOT_LBA as usize * SECTOR;
        buf[start..start + dir.len()].copy_from_slice(&dir);
        let mut f = tempfile::Builder::new().suffix(".iso").tempfile().unwrap();
        f.write_all(&buf).unwrap();
        f
    }

    /// The same disc as raw 2352-byte sectors, their data at `offset`.
    pub fn raw_image(files: &[(&str, &[u8])], offset: usize) -> tempfile::NamedTempFile {
        use std::io::Write;
        let iso = std::fs::read(image(files).path()).unwrap();
        let mut f = tempfile::Builder::new().suffix(".bin").tempfile().unwrap();
        for data in iso.chunks(2048) {
            let mut sector = vec![0u8; 2352];
            sector[offset..offset + data.len()].copy_from_slice(data);
            f.write_all(&sector).unwrap();
        }
        f
    }

    fn root_record(rec: &mut [u8], lba: u32, size: u32) {
        rec[0] = 34;
        rec[2..6].copy_from_slice(&lba.to_le_bytes());
        rec[6..10].copy_from_slice(&lba.to_be_bytes());
        rec[10..14].copy_from_slice(&size.to_le_bytes());
        rec[14..18].copy_from_slice(&size.to_be_bytes());
        rec[25] = 0x02;
        rec[32] = 1;
    }
}
