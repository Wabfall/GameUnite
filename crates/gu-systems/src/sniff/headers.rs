//! Console signatures in the first sectors of a disc or a cartridge.

use super::iso9660::Image;

const GC: [u8; 4] = [0xC2, 0x33, 0x9F, 0x3D];
const WII: [u8; 4] = [0x5D, 0x1C, 0x9E, 0xA3];

fn has(head: &[u8], sig: &[u8]) -> bool {
    head.windows(sig.len()).any(|w| w == sig)
}

fn at(head: &[u8], off: usize, sig: &[u8]) -> bool {
    head.get(off..off + sig.len()) == Some(sig)
}

/// GameCube/Wii ISO (`gc`, `wii`), Sega discs and 3DS/Switch cartridges.
pub fn by_signature(head: &[u8]) -> Option<&'static str> {
    // The GameCube/Wii header is at 0x1C/0x18 of an ISO and at 0x74/0x70 of an RVZ/WIA
    // (disc header copy at file offset 0x58); search the first kilobytes for it.
    if has(head, &GC) {
        return Some("gc");
    }
    if has(head, &WII) {
        return Some("wii");
    }
    for off in [0, 0x10, 0x18] {
        if at(head, off, b"SEGA SEGASATURN") {
            return Some("saturn");
        }
        if at(head, off, b"SEGADISCSYSTEM") {
            return Some("segacd");
        }
        if at(head, off, b"SEGA SEGAKATANA") {
            return Some("dreamcast");
        }
    }
    if at(head, 0x100, b"NCSD") {
        return Some("n3ds");
    }
    if at(head, 0x100, b"HEAD") {
        return Some("switch");
    }
    if at(head, 0x100, b"SEGA 32X") {
        return Some("sega32x");
    }
    if at(head, 0x100, b"SEGA") || at(head, 0x101, b"SEGA") {
        return Some("megadrive");
    }
    None
}

/// PlayStation 1 to 3 and PSP discs, by the files in their ISO 9660 root directory.
pub fn by_iso(img: &mut Image) -> Option<&'static str> {
    if img.root_entry("PS3_DISC.SFB").is_some() || img.root_entry("PS3_GAME").is_some() {
        return Some("ps3");
    }
    if let Some(e) = img.root_entry("SYSTEM.CNF") {
        let boot = img.read_file(&e, 4096).unwrap_or_default();
        let boot = String::from_utf8_lossy(&boot).to_uppercase();
        if boot.contains("BOOT2") {
            return Some("ps2");
        }
        if boot.contains("BOOT") {
            return Some("psx");
        }
    }
    if img.root_entry("UMD_DATA.BIN").is_some() || img.root_entry("PSP_GAME").is_some() {
        return Some("psp");
    }
    None
}

/// An `EBOOT.PBP`: a PlayStation game converted for the PSP, or a PSP one. What is neither
/// (homebrew) stays unknown.
pub fn by_pbp(read: impl Fn(u64, usize) -> Option<Vec<u8>>) -> Option<&'static str> {
    let head = read(0, 0x28)?;
    if !head.starts_with(b"\0PBP") {
        return None;
    }
    let psar = u32::from_le_bytes(head.get(0x24..0x28)?.try_into().ok()?);
    let kind = read(u64::from(psar), 8)?;
    match kind.as_slice() {
        b"PSISOIMG" | b"PSTITLEI" => Some("psx"),
        b"NPUMDIMG" => Some("psp"),
        _ => None,
    }
}
