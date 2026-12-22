//! What a Windows program says about itself: its subsystem (window or console) and the product
//! name of its version resource. Read from the file, so it works on every system.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Program {
    /// Opens a window; false for a command-line tool.
    pub window: bool,
    /// `ProductName` of the version resource.
    pub product: Option<String>,
}

const RT_VERSION: u32 = 16;
/// A version resource is a few hundred bytes; more is not one.
const MAX_VERSION: u32 = 64 * 1024;

fn u16_at(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(
        b.get(at..at.checked_add(2)?)?.try_into().ok()?,
    ))
}

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(
        b.get(at..at.checked_add(4)?)?.try_into().ok()?,
    ))
}

fn read_at(f: &mut File, at: u64, len: usize) -> Option<Vec<u8>> {
    f.seek(SeekFrom::Start(at)).ok()?;
    let mut out = Vec::new();
    f.take(len as u64).read_to_end(&mut out).ok()?;
    Some(out)
}

/// `None` when the file is not a Windows program.
pub fn read(path: &Path) -> Option<Program> {
    let mut f = File::open(path).ok()?;
    let head = read_at(&mut f, 0, 8192)?;
    if !head.starts_with(b"MZ") {
        return None;
    }
    let pe = u32_at(&head, 0x3c)? as usize;
    if head.get(pe..pe.checked_add(4)?)? != b"PE\0\0" {
        return None;
    }
    let sections = u16_at(&head, pe + 6)? as usize;
    let optional = pe + 24;
    let optional_size = u16_at(&head, pe + 20)? as usize;
    let subsystem = u16_at(&head, optional + 68)?;
    // The directories follow the 32-bit or the 64-bit header.
    let directories = optional
        + if u16_at(&head, optional)? == 0x20b {
            112
        } else {
            96
        };
    let resources = u32_at(&head, directories + 16)?;
    let table: Vec<(u32, u32, u32)> = (0..sections)
        .filter_map(|i| {
            let s = optional + optional_size + i * 40;
            let size = u32_at(&head, s + 8)?.max(u32_at(&head, s + 16)?);
            Some((u32_at(&head, s + 12)?, size, u32_at(&head, s + 20)?))
        })
        .collect();
    let offset = |rva: u32| {
        table
            .iter()
            .find(|(start, size, _)| rva >= *start && rva - start < *size)
            .map(|(start, _, raw)| u64::from(rva - start) + u64::from(*raw))
    };
    Some(Program {
        window: subsystem == 2,
        product: (resources != 0)
            .then(|| offset(resources))
            .flatten()
            .and_then(|root| version(&mut f, root, &offset))
            .and_then(|v| product_name(&v)),
    })
}

/// The bytes of the version resource: type 16, its first name, its first language.
fn version(f: &mut File, root: u64, offset: &dyn Fn(u32) -> Option<u64>) -> Option<Vec<u8>> {
    let mut at = root;
    for level in 0..3 {
        let head = read_at(f, at, 16)?;
        let named = u16_at(&head, 12)? as usize;
        let count = named + u16_at(&head, 14)? as usize;
        let list = read_at(f, at + 16, count.min(4096) * 8)?;
        let entry = (0..count).find_map(|i| {
            let id = u32_at(&list, i * 8)?;
            let to = u32_at(&list, i * 8 + 4)?;
            (level > 0 || id == RT_VERSION).then_some(to)
        })?;
        at = root + u64::from(entry & 0x7fff_ffff);
        if entry & 0x8000_0000 == 0 {
            break;
        }
    }
    let data = read_at(f, at, 8)?;
    let size = u32_at(&data, 4)?.min(MAX_VERSION);
    read_at(f, offset(u32_at(&data, 0)?)?, size as usize)
}

/// `ProductName` of a version resource: the key in UTF-16, then its value on 4 bytes.
fn product_name(version: &[u8]) -> Option<String> {
    let units: Vec<u16> = version
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| u16::from_le_bytes(*c))
        .collect();
    let key: Vec<u16> = "ProductName\0".encode_utf16().collect();
    let start = units.windows(key.len()).position(|w| w == key)? + key.len();
    let value: Vec<u16> = units[start..]
        .iter()
        .copied()
        // Padding up to the next multiple of 4 bytes.
        .skip_while(|u| *u == 0)
        .take_while(|u| *u != 0)
        .collect();
    // An empty value is followed by the header of the next string: its length, not a letter.
    let text = String::from_utf16_lossy(&value);
    let text = text.trim();
    (!text.is_empty() && !text.contains(char::is_control)).then(|| text.to_string())
}

/// A tiny Windows program for tests: enough of one for [`read`].
#[cfg(any(test, feature = "testing"))]
pub fn sample(window: bool, product: Option<&str>, size: usize) -> Vec<u8> {
    let mut b = vec![0u8; 0x400];
    let put = |b: &mut Vec<u8>, at: usize, v: &[u8]| b[at..at + v.len()].copy_from_slice(v);
    put(&mut b, 0, b"MZ");
    put(&mut b, 0x3c, &0x80u32.to_le_bytes());
    put(&mut b, 0x80, b"PE\0\0");
    put(&mut b, 0x86, &1u16.to_le_bytes()); // one section
    put(&mut b, 0x94, &240u16.to_le_bytes()); // optional header size
    let optional = 0x98;
    put(&mut b, optional, &0x20bu16.to_le_bytes());
    let subsystem: u16 = if window { 2 } else { 3 };
    put(&mut b, optional + 68, &subsystem.to_le_bytes());
    if let Some(product) = product {
        put(&mut b, optional + 112 + 16, &0x1000u32.to_le_bytes());
        let section = optional + 240;
        put(&mut b, section + 8, &0x1000u32.to_le_bytes());
        put(&mut b, section + 12, &0x1000u32.to_le_bytes());
        put(&mut b, section + 16, &0x400u32.to_le_bytes());
        put(&mut b, section + 20, &0x400u32.to_le_bytes());
        let mut r = vec![0u8; 0x400];
        for (at, id, to) in [
            (0usize, 16u32, 0x8000_0020u32),
            (0x20, 1, 0x8000_0040),
            (0x40, 1033, 0x60),
        ] {
            put(&mut r, at + 14, &1u16.to_le_bytes());
            put(&mut r, at + 16, &id.to_le_bytes());
            put(&mut r, at + 20, &to.to_le_bytes());
        }
        put(&mut r, 0x60, &0x1080u32.to_le_bytes());
        put(&mut r, 0x64, &0x200u32.to_le_bytes());
        let text: Vec<u8> = format!("ProductName\0\0{product}\0")
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect();
        put(&mut r, 0x86, &text);
        b.extend(r);
    }
    b.resize(b.len().max(size), 0);
    b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_says_its_name_and_whether_it_opens_a_window() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("a.exe");
        let read_sample = |bytes: Vec<u8>| {
            std::fs::write(&path, bytes).unwrap();
            read(&path)
        };
        assert_eq!(
            read_sample(sample(true, Some("Sekiro™: Shadows Die Twice"), 0)),
            Some(Program {
                window: true,
                product: Some("Sekiro™: Shadows Die Twice".into())
            })
        );
        assert_eq!(
            read_sample(sample(false, None, 0)),
            Some(Program::default()),
            "a command-line tool without a version"
        );
        assert_eq!(read_sample(b"not a program".to_vec()), None);
        // Cut or absurd files never panic.
        let whole = sample(true, Some("X"), 0);
        for cut in [1, 0x3d, 0x81, 0x99, 0x120, 0x401, 0x465, 0x490] {
            read_sample(whole[..cut].to_vec());
        }
        let mut wild = whole;
        wild[0x3c..0x40].copy_from_slice(&u32::MAX.to_le_bytes());
        assert_eq!(read_sample(wild), None);
    }
}
