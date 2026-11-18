//! Architectures of a macOS executable or library, read from its Mach-O header (thin or
//! universal). RetroArch cannot load a core of another architecture: an Intel RetroArch under
//! Rosetta with Apple Silicon cores crashes at once (`dlopen` fails, then a segfault).

use std::io::Read;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arch {
    X86_64,
    Arm64,
    Other(u32),
}

impl Arch {
    fn from_cputype(t: u32) -> Self {
        match t {
            0x0100_0007 => Arch::X86_64,
            0x0100_000c => Arch::Arm64,
            other => Arch::Other(other),
        }
    }

    pub fn name(self) -> String {
        match self {
            Arch::X86_64 => "x86_64 (Intel)".into(),
            Arch::Arm64 => "arm64 (Apple Silicon)".into(),
            Arch::Other(t) => format!("CPU type {t:#x}"),
        }
    }

    /// The architecture of this Mac (GameUnite's own build).
    pub fn host() -> Self {
        if std::env::consts::ARCH == "aarch64" {
            Arch::Arm64
        } else {
            Arch::X86_64
        }
    }
}

/// Architectures in a Mach-O header; `None` when the file is not Mach-O (or unreadable).
pub fn parse(head: &[u8]) -> Option<Vec<Arch>> {
    let be = |i: usize| -> Option<u32> {
        Some(u32::from_be_bytes(head.get(i..i + 4)?.try_into().ok()?))
    };
    let le = |i: usize| -> Option<u32> {
        Some(u32::from_le_bytes(head.get(i..i + 4)?.try_into().ok()?))
    };
    match be(0)? {
        // Universal binary: big-endian header, 20-byte (or 32-byte, fat64) entries.
        m @ (0xcafe_babe | 0xcafe_babf) => {
            let n = be(4)? as usize;
            let size = if m == 0xcafe_babe { 20 } else { 32 };
            // 0xcafebabe is also a Java class file: those have a large "count" (version).
            if n == 0 || n > 16 {
                return None;
            }
            (0..n)
                .map(|k| be(8 + k * size).map(Arch::from_cputype))
                .collect()
        }
        _ => match le(0)? {
            0xfeed_facf | 0xfeed_face => Some(vec![Arch::from_cputype(le(4)?)]),
            _ => None,
        },
    }
}

pub fn archs(path: &Path) -> Option<Vec<Arch>> {
    let mut head = vec![0u8; 4096];
    let mut f = std::fs::File::open(path).ok()?;
    let n = f.read(&mut head).ok()?;
    head.truncate(n);
    parse(&head)
}

/// What an executable runs as on this Mac: natively when it has the host's architecture, else
/// its first one (an Intel-only app runs under Rosetta).
pub fn runs_as(exe: &[Arch]) -> Option<Arch> {
    let host = Arch::host();
    exe.contains(&host)
        .then_some(host)
        .or_else(|| exe.first().copied())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn thin(cputype: u32) -> Vec<u8> {
        let mut v = 0xfeed_facfu32.to_le_bytes().to_vec();
        v.extend(cputype.to_le_bytes());
        v.extend([0u8; 24]);
        v
    }

    fn fat(types: &[u32]) -> Vec<u8> {
        let mut v = 0xcafe_babeu32.to_be_bytes().to_vec();
        v.extend((types.len() as u32).to_be_bytes());
        for t in types {
            v.extend(t.to_be_bytes());
            v.extend([0u8; 16]);
        }
        v
    }

    #[test]
    fn thin_and_universal_headers() {
        assert_eq!(parse(&thin(0x0100_000c)), Some(vec![Arch::Arm64]));
        assert_eq!(parse(&thin(0x0100_0007)), Some(vec![Arch::X86_64]));
        assert_eq!(
            parse(&fat(&[0x0100_0007, 0x0100_000c])),
            Some(vec![Arch::X86_64, Arch::Arm64])
        );
        assert_eq!(parse(b"MZ\x90\x00 a Windows dll"), None);
        assert_eq!(
            parse(&[0xca, 0xfe, 0xba, 0xbe, 0, 0, 0, 50]),
            None,
            "a Java class"
        );
    }

    #[test]
    fn intel_only_apps_run_as_intel() {
        assert_eq!(runs_as(&[Arch::X86_64]), Some(Arch::X86_64));
        assert_eq!(runs_as(&[Arch::X86_64, Arch::Arm64]), Some(Arch::host()));
        assert_eq!(runs_as(&[]), None);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn real_system_binaries() {
        // /bin/ls is universal on every supported macOS.
        let a = archs(Path::new("/bin/ls")).unwrap();
        assert!(a.contains(&Arch::host()), "{a:?}");
    }
}
