//! Files that cannot start whatever the emulator, told before launching rather than by the
//! emulator's own error: an empty file (an interrupted copy), or a 3DS cartridge dump still
//! encrypted (Azahar and the other current 3DS emulators only run decrypted dumps).

/// Bytes read from the start of a game file: a 3DS cartridge (NCSD) puts its first partition
/// at 0x4000, whose NCCH header ends at 0x4200.
pub const HEAD: usize = 0x4200;

/// Why a game file cannot start; serialised as its kebab-case name for the interface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RomIssue {
    Empty,
    Encrypted3ds,
    /// A 3DS installer: the game must be installed in the emulator first.
    Installer3ds,
}

impl RomIssue {
    pub fn key(self) -> &'static str {
        match self {
            RomIssue::Empty => "empty",
            RomIssue::Encrypted3ds => "encrypted-3ds",
            RomIssue::Installer3ds => "installer-3ds",
        }
    }
}

/// The game file has no content: every emulator would refuse it with its own obscure error.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EmptyFile;

impl std::fmt::Display for EmptyFile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the game file is empty")
    }
}

impl std::error::Error for EmptyFile {}

/// Files whose name alone says what to start: empty ones are fine.
const NAME_ONLY: [&str; 2] = ["scummvm", "svm"];

/// The issue of a file from its first bytes (`head`, up to [`HEAD`]) and its file name.
/// Unknown formats, and headers too short to tell, have none.
pub fn issue(head: &[u8], file_name: &str) -> Option<RomIssue> {
    let ext = file_name
        .rsplit('.')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    if head.is_empty() {
        return (!NAME_ONLY.contains(&ext.as_str())).then_some(RomIssue::Empty);
    }
    if ext == "cia" {
        return Some(RomIssue::Installer3ds);
    }
    if matches!(ext.as_str(), "3ds" | "cci") && encrypted_ncsd(head)? {
        return Some(RomIssue::Encrypted3ds);
    }
    None
}

/// `Some(true)` when the first NCCH partition of an NCSD image is encrypted: its
/// `NoCrypto` flag (bit 2 of flags\[7\], at 0x18F of the NCCH header) is clear.
fn encrypted_ncsd(head: &[u8]) -> Option<bool> {
    if head.get(0x100..0x104)? != b"NCSD" {
        return None;
    }
    let units = u32::from_le_bytes(head.get(0x120..0x124)?.try_into().ok()?) as usize;
    let ncch = units.checked_mul(0x200)?;
    if head.get(ncch + 0x100..ncch + 0x104)? != b"NCCH" {
        return None;
    }
    let flags7 = *head.get(ncch + 0x18F)?;
    Some(flags7 & 0x04 == 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ncsd(no_crypto: bool) -> Vec<u8> {
        let mut b = vec![0u8; HEAD];
        b[0x100..0x104].copy_from_slice(b"NCSD");
        b[0x120..0x124].copy_from_slice(&0x20u32.to_le_bytes()); // 0x20 * 0x200 = 0x4000
        b[0x4100..0x4104].copy_from_slice(b"NCCH");
        b[0x418F] = if no_crypto { 0x04 } else { 0x00 };
        b
    }

    #[test]
    fn an_empty_file_cannot_start() {
        assert_eq!(issue(&[], "Mario Kart 7.3ds"), Some(RomIssue::Empty));
        assert_eq!(issue(&[], "Tetris.gb"), Some(RomIssue::Empty));
        assert_eq!(issue(&[], "tentacle.scummvm"), None);
    }

    #[test]
    fn an_encrypted_3ds_dump_is_told_apart_from_a_decrypted_one() {
        assert_eq!(
            issue(&ncsd(false), "Super Mario 3D Land.3ds"),
            Some(RomIssue::Encrypted3ds)
        );
        assert_eq!(issue(&ncsd(true), "Pokemon X.3DS"), None);
        assert_eq!(
            issue(&ncsd(false), "Pokemon X.cci"),
            Some(RomIssue::Encrypted3ds)
        );
        assert_eq!(
            issue(&[1, 2, 3], "Mario Kart 7.cia"),
            Some(RomIssue::Installer3ds)
        );
        // Another extension is never read as a cartridge.
        assert_eq!(issue(&ncsd(false), "game.bin"), None);
    }

    #[test]
    fn unknown_or_short_headers_have_no_issue() {
        assert_eq!(issue(b"not a cartridge", "a.3ds"), None);
        assert_eq!(issue(&ncsd(false)[..0x200], "a.3ds"), None);
        assert_eq!(RomIssue::Encrypted3ds.key(), "encrypted-3ds");
    }
}
