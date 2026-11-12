//! The little ISO 9660 that PS3 discs need: one file by path from the primary volume descriptor.

const SECTOR: usize = 2048;

/// `(extent LBA, data length, is a directory, name)` of a directory record.
fn record(b: &[u8]) -> Option<(u32, u32, bool, &[u8])> {
    let len = *b.first()? as usize;
    if len < 33 || len > b.len() {
        return None;
    }
    let lba = u32::from_le_bytes(b.get(2..6)?.try_into().ok()?);
    let size = u32::from_le_bytes(b.get(10..14)?.try_into().ok()?);
    let is_dir = b.get(25)? & 2 != 0;
    let n = *b.get(32)? as usize;
    Some((lba, size, is_dir, b.get(33..33 + n)?))
}

/// A record's name without its `;1` version suffix.
fn name(b: &[u8]) -> Option<String> {
    let s = std::str::from_utf8(b).ok()?;
    let s = s.strip_suffix(";1").unwrap_or(s);
    Some(s.trim_end_matches('.').to_string())
}

/// A child by name (case-insensitive) in the directory at `lba`.
fn find(iso: &[u8], lba: u32, size: u32, want: &str) -> Option<(u32, u32, bool)> {
    let start = (lba as usize).checked_mul(SECTOR)?;
    let end = start.checked_add(size as usize)?;
    let dir = iso.get(start..end)?;
    let mut i = 0;
    while i < dir.len() {
        let len = dir[i] as usize;
        if len == 0 {
            // Records do not cross sectors: skip the padding to the next one.
            i = (i / SECTOR + 1) * SECTOR;
            continue;
        }
        let rec = dir.get(i..i.checked_add(len)?)?;
        if let Some((lba, size, is_dir, raw)) = record(rec) {
            if name(raw).is_some_and(|n| n.eq_ignore_ascii_case(want)) {
                return Some((lba, size, is_dir));
            }
        }
        i += len;
    }
    None
}

/// Bytes of the file at `path` (`/` between components) in an ISO image.
pub fn read_file(iso: &[u8], path: &str) -> Option<Vec<u8>> {
    let pvd = iso.get(16 * SECTOR..17 * SECTOR)?;
    if pvd.first() != Some(&1) || pvd.get(1..6)? != b"CD001" {
        return None;
    }
    let (mut lba, mut size, mut is_dir, _) = record(pvd.get(156..)?)?;
    for part in path.split('/').filter(|p| !p.is_empty()) {
        if !is_dir {
            return None;
        }
        let (l, s, d) = find(iso, lba, size, part)?;
        lba = l;
        size = s;
        is_dir = d;
    }
    if is_dir || path.trim_matches('/').is_empty() {
        return None;
    }
    let start = (lba as usize).checked_mul(SECTOR)?;
    let end = start.checked_add(size as usize)?;
    Some(iso.get(start..end)?.to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(extent: u32, size: u32, dir: bool, name: &str) -> Vec<u8> {
        let n = name.as_bytes();
        let mut len = 33 + n.len();
        if len % 2 == 1 {
            len += 1;
        }
        let mut r = vec![0u8; len];
        r[0] = len as u8;
        r[2..6].copy_from_slice(&extent.to_le_bytes());
        r[10..14].copy_from_slice(&size.to_le_bytes());
        r[25] = if dir { 2 } else { 0 };
        r[32] = n.len() as u8;
        r[33..33 + n.len()].copy_from_slice(n);
        r
    }

    /// PVD at 16, root directory at 20 holding `PS3_GAME` at 21, holding `PARAM.SFO` at 22.
    fn iso() -> Vec<u8> {
        let file = b"PARAM.SFO!";
        let ps3 = rec(22, file.len() as u32, false, "PARAM.SFO;1");
        let root = rec(21, ps3.len() as u32, true, "PS3_GAME");
        let mut img = vec![0u8; 23 * SECTOR];
        let pvd = &mut img[16 * SECTOR..17 * SECTOR];
        pvd[0] = 1;
        pvd[1..6].copy_from_slice(b"CD001");
        pvd[6] = 1;
        let root_rec = rec(20, root.len() as u32, true, ".");
        pvd[156..156 + root_rec.len()].copy_from_slice(&root_rec);
        img[20 * SECTOR..20 * SECTOR + root.len()].copy_from_slice(&root);
        img[21 * SECTOR..21 * SECTOR + ps3.len()].copy_from_slice(&ps3);
        img[22 * SECTOR..22 * SECTOR + file.len()].copy_from_slice(file);
        img
    }

    #[test]
    fn reads_a_file_by_path() {
        let img = iso();
        assert_eq!(
            read_file(&img, "PS3_GAME/PARAM.SFO"),
            Some(b"PARAM.SFO!".to_vec())
        );
        assert_eq!(
            read_file(&img, "ps3_game/param.sfo"),
            Some(b"PARAM.SFO!".to_vec())
        );
        assert_eq!(read_file(&img, "PS3_GAME"), None);
        assert_eq!(read_file(&img, "PS3_GAME/MISSING.SFO"), None);
    }

    #[test]
    fn refusals_are_not_panics() {
        assert_eq!(read_file(&[], "PS3_GAME/PARAM.SFO"), None);
        assert_eq!(read_file(&[0u8; 16 * SECTOR], "PS3_GAME/PARAM.SFO"), None);
    }
}
