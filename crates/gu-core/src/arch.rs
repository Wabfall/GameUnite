//! Processor architectures of a program or library, read from its header: Mach-O (thin or
//! universal), PE or ELF. A program loads only libraries of the architecture it runs as: an
//! Intel RetroArch under Rosetta with Apple Silicon cores crashes at once, and a 32-bit one on
//! Windows or Linux refuses 64-bit cores.

use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arch {
    X86,
    X86_64,
    Arm,
    Arm64,
    Other(u32),
}

impl Arch {
    fn from_cputype(t: u32) -> Self {
        match t {
            7 => Arch::X86,
            0x0100_0007 => Arch::X86_64,
            12 => Arch::Arm,
            0x0100_000c => Arch::Arm64,
            other => Arch::Other(other),
        }
    }

    fn from_pe(machine: u16) -> Self {
        match machine {
            0x014c => Arch::X86,
            0x8664 => Arch::X86_64,
            0x01c0 | 0x01c4 => Arch::Arm,
            // ARM64, ARM64EC and ARM64X.
            0xaa64 | 0xa641 | 0xa64e => Arch::Arm64,
            other => Arch::Other(other.into()),
        }
    }

    fn from_elf(machine: u16) -> Self {
        match machine {
            3 => Arch::X86,
            62 => Arch::X86_64,
            40 => Arch::Arm,
            183 => Arch::Arm64,
            other => Arch::Other(other.into()),
        }
    }

    /// The name players know: the maker of the chip on a Mac, the number of bits elsewhere
    /// (Intel and AMD run the same programs).
    pub fn name(self) -> String {
        let mac = cfg!(target_os = "macos");
        match self {
            Arch::X86_64 if mac => "Intel".into(),
            Arch::Arm64 if mac => "Apple Silicon".into(),
            Arch::X86_64 => "x64 (Intel/AMD)".into(),
            Arch::X86 => "x86 (32 bits)".into(),
            Arch::Arm64 => "ARM64".into(),
            Arch::Arm => "ARM (32 bits)".into(),
            Arch::Other(t) => format!("CPU {t:#x}"),
        }
    }

    /// The architecture of GameUnite's own build.
    pub fn host() -> Self {
        match std::env::consts::ARCH {
            "aarch64" => Arch::Arm64,
            "x86" => Arch::X86,
            "arm" => Arch::Arm,
            _ => Arch::X86_64,
        }
    }

    /// Whether this machine runs such a program, natively or translated: Rosetta on Apple
    /// Silicon, Windows on ARM, and 32-bit programs on a 64-bit PC.
    pub fn runs_here(self) -> bool {
        runs_on(self, Arch::host(), std::env::consts::OS)
    }
}

fn runs_on(program: Arch, host: Arch, os: &str) -> bool {
    match (program, host) {
        (a, b) if a == b => true,
        // An unknown number says nothing: leave the decision to the system.
        (Arch::Other(_), _) => true,
        (Arch::X86_64, Arch::Arm64) => os != "linux",
        (Arch::X86, Arch::X86_64) => os != "macos",
        (Arch::X86, Arch::Arm64) => os == "windows",
        (Arch::Arm, Arch::Arm64) => os != "macos",
        _ => false,
    }
}

impl std::fmt::Display for Arch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.name())
    }
}

/// Architectures in a file header; `None` when it is not a program (a script, a missing or
/// truncated header).
pub fn parse(head: &[u8]) -> Option<Vec<Arch>> {
    let be = |i: usize| -> Option<u32> {
        Some(u32::from_be_bytes(head.get(i..i + 4)?.try_into().ok()?))
    };
    let le = |i: usize| -> Option<u32> {
        Some(u32::from_le_bytes(head.get(i..i + 4)?.try_into().ok()?))
    };
    let half = |i: usize| -> Option<u16> {
        Some(u16::from_le_bytes(head.get(i..i + 2)?.try_into().ok()?))
    };
    if head.starts_with(b"\x7fELF") {
        return Some(vec![Arch::from_elf(half(18)?)]);
    }
    if head.starts_with(b"MZ") {
        let pe = le(0x3c)? as usize;
        return (head.get(pe..pe.checked_add(4)?)? == b"PE\0\0")
            .then(|| half(pe + 4))?
            .map(|m| vec![Arch::from_pe(m)]);
    }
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
    let mut f = std::fs::File::open(path).ok()?;
    let mut head = Vec::with_capacity(4096);
    f.by_ref().take(4096).read_to_end(&mut head).ok()?;
    // A PE header may sit after a long DOS stub.
    if head.starts_with(b"MZ") && head.len() == 4096 {
        let pe = u32::from_le_bytes(head.get(0x3c..0x40)?.try_into().ok()?) as usize;
        if pe + 8 > head.len() {
            let mut at = [0u8; 6];
            f.seek(SeekFrom::Start(pe as u64)).ok()?;
            f.read_exact(&mut at).ok()?;
            return at
                .starts_with(b"PE\0\0")
                .then(|| vec![Arch::from_pe(u16::from_le_bytes([at[4], at[5]]))]);
        }
    }
    parse(&head)
}

/// What a program runs as on this machine: natively when it has the host's architecture, else
/// the first one the machine can translate, else its first one.
pub fn runs_as(program: &[Arch]) -> Option<Arch> {
    let host = Arch::host();
    if program.contains(&host) {
        return Some(host);
    }
    program
        .iter()
        .find(|a| a.runs_here())
        .or_else(|| program.first())
        .copied()
}

/// The program behind a path: the main executable of a macOS bundle, else the path itself.
fn program(path: &Path) -> PathBuf {
    let bundle = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("app"));
    if !bundle || !path.is_dir() {
        return path.to_path_buf();
    }
    let dir = path.join("Contents").join("MacOS");
    let named = path.file_stem().map(|s| dir.join(s));
    named
        .filter(|p| p.is_file())
        .or_else(|| {
            let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
                .ok()?
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.is_file())
                .collect();
            files.sort();
            files.into_iter().next()
        })
        .unwrap_or_else(|| path.to_path_buf())
}

/// What the program at `path` (executable or macOS bundle) runs as; `None` when its header
/// cannot be read.
pub fn program_arch(path: &Path) -> Option<Arch> {
    runs_as(&archs(&program(path))?)
}

/// Whether the program at `path` can start here; an unreadable header does not say no.
pub fn can_run(path: &Path) -> bool {
    program_arch(path).is_none_or(Arch::runs_here)
}

/// Whether a library loads in a program that runs as `runs`; an unreadable one does not say no.
pub fn loads_in(library: &Path, runs: Arch) -> bool {
    archs(library).is_none_or(|a| a.contains(&runs))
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

    fn pe(machine: u16, at: usize) -> Vec<u8> {
        let mut v = vec![0u8; at + 64];
        v[..2].copy_from_slice(b"MZ");
        v[0x3c..0x40].copy_from_slice(&(at as u32).to_le_bytes());
        v[at..at + 4].copy_from_slice(b"PE\0\0");
        v[at + 4..at + 6].copy_from_slice(&machine.to_le_bytes());
        v
    }

    fn elf(machine: u16) -> Vec<u8> {
        let mut v = vec![0u8; 64];
        v[..4].copy_from_slice(b"\x7fELF");
        v[18..20].copy_from_slice(&machine.to_le_bytes());
        v
    }

    #[test]
    fn mac_headers() {
        assert_eq!(parse(&thin(0x0100_000c)), Some(vec![Arch::Arm64]));
        assert_eq!(parse(&thin(0x0100_0007)), Some(vec![Arch::X86_64]));
        assert_eq!(
            parse(&fat(&[0x0100_0007, 0x0100_000c])),
            Some(vec![Arch::X86_64, Arch::Arm64])
        );
        assert_eq!(
            parse(&[0xca, 0xfe, 0xba, 0xbe, 0, 0, 0, 50]),
            None,
            "a Java class"
        );
    }

    #[test]
    fn windows_and_linux_headers() {
        assert_eq!(parse(&pe(0x014c, 0x80)), Some(vec![Arch::X86]));
        assert_eq!(parse(&pe(0x8664, 0x80)), Some(vec![Arch::X86_64]));
        assert_eq!(parse(&pe(0xaa64, 0x80)), Some(vec![Arch::Arm64]));
        assert_eq!(parse(&elf(3)), Some(vec![Arch::X86]));
        assert_eq!(parse(&elf(62)), Some(vec![Arch::X86_64]));
        assert_eq!(parse(&elf(183)), Some(vec![Arch::Arm64]));
        assert_eq!(parse(b"MZ\x90\x00 cut short"), None);
        assert_eq!(parse(b"#!/bin/sh\nexec retroarch"), None);
        assert_eq!(parse(b""), None);
    }

    #[test]
    fn a_pe_header_after_a_long_stub_is_read() {
        let dir = std::env::temp_dir().join(format!("gu-arch-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("far.exe");
        std::fs::write(&exe, pe(0x014c, 6000)).unwrap();
        assert_eq!(archs(&exe), Some(vec![Arch::X86]));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn what_each_machine_can_run() {
        use Arch::*;
        for (program, host, os, want) in [
            (X86_64, Arm64, "macos", true),
            (Arm64, X86_64, "macos", false),
            (X86, X86_64, "macos", false),
            (X86, X86_64, "windows", true),
            (X86_64, Arm64, "windows", true),
            (Arm64, X86_64, "windows", false),
            (X86, X86_64, "linux", true),
            (X86_64, Arm64, "linux", false),
            (Arm64, Arm64, "linux", true),
        ] {
            assert_eq!(
                runs_on(program, host, os),
                want,
                "{program:?} on {host:?} {os}"
            );
        }
    }

    #[test]
    fn a_program_runs_natively_when_it_can() {
        assert_eq!(runs_as(&[Arch::X86_64, Arch::Arm64]), Some(Arch::host()));
        assert_eq!(runs_as(&[Arch::X86_64]), Some(Arch::X86_64));
        assert_eq!(runs_as(&[]), None);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn real_system_binaries() {
        // /bin/ls is universal on every supported macOS.
        let a = archs(Path::new("/bin/ls")).unwrap();
        assert!(a.contains(&Arch::host()), "{a:?}");
        assert!(can_run(Path::new("/bin/ls")));
    }
}
