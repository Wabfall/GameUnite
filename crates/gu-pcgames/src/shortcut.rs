//! Windows shortcuts (`.lnk`, [MS-SHLLINK]): the program they start, its arguments and its
//! working folder. A shortcut to a link (`zaap://…`) or to a Windows item has no program.

use std::path::{Component, Path, PathBuf};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Shortcut {
    pub target: PathBuf,
    /// As written, not split.
    pub args: String,
    pub dir: Option<PathBuf>,
}

fn u16_at(b: &[u8], at: usize) -> Option<usize> {
    Some(u16::from_le_bytes(b.get(at..at.checked_add(2)?)?.try_into().ok()?) as usize)
}

fn u32_at(b: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes(b.get(at..at.checked_add(4)?)?.try_into().ok()?) as usize)
}

fn utf16(b: &[u8]) -> String {
    let units: Vec<u16> = b
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| u16::from_le_bytes(*c))
        .take_while(|u| *u != 0)
        .collect();
    String::from_utf16_lossy(&units)
}

/// Text of the machine's own code page: only plain letters are sure to be right.
fn ansi(b: &[u8]) -> Option<String> {
    let end = b.iter().position(|c| *c == 0).unwrap_or(b.len());
    b[..end]
        .is_ascii()
        .then(|| String::from_utf8_lossy(&b[..end]).into_owned())
}

/// The path of a `LinkInfo` block, in UTF-16 when it has one.
fn link_info(b: &[u8]) -> Option<String> {
    if u32_at(b, 8)? & 1 == 0 {
        return None; // On the network.
    }
    let wide = u32_at(b, 4)? >= 0x24;
    let base = match wide.then(|| u32_at(b, 28)).flatten().filter(|o| *o > 0) {
        Some(o) => utf16(b.get(o..)?),
        None => ansi(b.get(u32_at(b, 16)?..)?)?,
    };
    let suffix = match wide.then(|| u32_at(b, 32)).flatten().filter(|o| *o > 0) {
        Some(o) => utf16(b.get(o..)?),
        None => ansi(b.get(u32_at(b, 24)?..)?)?,
    };
    Some(match (suffix.is_empty(), base.ends_with('\\')) {
        (true, _) => base,
        (false, true) => format!("{base}{suffix}"),
        (false, false) => format!("{base}\\{suffix}"),
    })
}

/// `..\..\Games\x.exe` from the shortcut's folder.
fn relative(from: &Path, to: &str) -> PathBuf {
    let to = if cfg!(windows) {
        to.to_string()
    } else {
        to.replace('\\', "/")
    };
    let mut out = from.to_path_buf();
    for c in Path::new(&to).components() {
        match c {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            c => out.push(c),
        }
    }
    out
}

/// `None` when it is not a shortcut to a file. `folder` is where the shortcut is.
pub fn parse(b: &[u8], folder: &Path) -> Option<Shortcut> {
    if u32_at(b, 0)? != 0x4c {
        return None;
    }
    let flags = u32_at(b, 20)?;
    let has = |bit: usize| flags & bit != 0;
    let mut at = 76;
    if has(0x01) {
        at += 2 + u16_at(b, at)?;
    }
    let mut target = None;
    if has(0x02) {
        let size = u32_at(b, at)?;
        target = link_info(b.get(at..at.checked_add(size)?)?);
        at += size;
    }
    let mut texts = [const { None::<String> }; 4]; // name, relative path, folder, arguments
    for (i, slot) in texts.iter_mut().enumerate() {
        if has(0x04 << i) {
            let len = u16_at(b, at)? * if has(0x80) { 2 } else { 1 };
            let raw = b.get(at + 2..(at + 2).checked_add(len)?)?;
            *slot = if has(0x80) {
                Some(utf16(raw))
            } else {
                ansi(raw)
            };
            at += 2 + len;
        }
    }
    let [_, rel, dir, args] = texts;
    let target = match target.filter(|t| !t.is_empty()) {
        Some(t) => PathBuf::from(t),
        None => relative(folder, &rel.filter(|r| !r.is_empty())?),
    };
    Some(Shortcut {
        target,
        args: args.unwrap_or_default().trim().to_string(),
        dir: dir.filter(|d| !d.trim().is_empty()).map(PathBuf::from),
    })
}

pub fn read(path: &Path) -> Option<Shortcut> {
    // A shortcut is a few kilobytes.
    if path.metadata().ok()?.len() > 1024 * 1024 {
        return None;
    }
    parse(&std::fs::read(path).ok()?, path.parent()?)
}

/// A command line cut like Windows programs do: spaces, quotes and `\"`.
pub fn split_args(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let (mut quoted, mut started) = (false, false);
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' if chars.peek() == Some(&'"') => {
                chars.next();
                cur.push('"');
                started = true;
            }
            '"' => {
                quoted = !quoted;
                started = true;
            }
            c if c.is_whitespace() && !quoted => {
                if std::mem::take(&mut started) {
                    out.push(std::mem::take(&mut cur));
                }
            }
            c => {
                cur.push(c);
                started = true;
            }
        }
    }
    if started {
        out.push(cur);
    }
    out
}

/// A shortcut for tests, as Windows writes it.
#[cfg(any(test, feature = "testing"))]
pub fn sample(target: &str, args: &str, dir: &str) -> Vec<u8> {
    let mut b = vec![0u8; 76];
    b[0] = 0x4c;
    b[20..24].copy_from_slice(&(0x02u32 | 0x10 | 0x20 | 0x80).to_le_bytes());
    let wide = |s: &str| -> Vec<u8> { s.encode_utf16().flat_map(u16::to_le_bytes).collect() };
    let path = [wide(target), vec![0, 0]].concat();
    // Header, one empty plain path, then the UTF-16 path and an empty suffix.
    let size = 0x28 + path.len() + 2;
    let suffix = 0x28 + path.len();
    for v in [size, 0x24, 1, 0, 0x24, 0, 0x24, 0x28, suffix, 0] {
        b.extend((v as u32).to_le_bytes());
    }
    b.extend(path);
    b.extend([0, 0]);
    for text in [dir, args] {
        b.extend((text.encode_utf16().count() as u16).to_le_bytes());
        b.extend(wide(text));
    }
    b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shortcut_gives_its_program_arguments_and_folder() {
        let b = sample(
            r"D:\Games\The Last of Us\launcher.exe",
            "service steam",
            r"D:\Games\The Last of Us",
        );
        let s = parse(&b, Path::new("/x")).unwrap();
        assert_eq!(
            s.target,
            PathBuf::from(r"D:\Games\The Last of Us\launcher.exe")
        );
        assert_eq!(s.args, "service steam");
        assert_eq!(s.dir, Some(PathBuf::from(r"D:\Games\The Last of Us")));
        for cut in 0..b.len() {
            parse(&b[..cut], Path::new("/x"));
        }
        assert_eq!(parse(b"hello", Path::new("/x")), None);
    }

    #[test]
    fn without_a_full_path_the_relative_one_counts() {
        let mut b = vec![0u8; 76];
        b[0] = 0x4c;
        b[20] = 0x88; // relative path, UTF-16
        let rel = r"..\Games\A\a.exe";
        b.extend((rel.len() as u16).to_le_bytes());
        b.extend(rel.encode_utf16().flat_map(u16::to_le_bytes));
        let s = parse(&b, Path::new("/home/me/Desktop")).unwrap();
        assert_eq!(s.target, Path::new("/home/me/Games/A/a.exe"));
        b[20] = 0x80;
        assert_eq!(parse(&b, Path::new("/x")), None, "a link has no program");
    }

    #[test]
    fn arguments_are_cut_like_windows_does() {
        assert_eq!(split_args("service steam"), ["service", "steam"]);
        assert_eq!(
            split_args(r#"run "C:\My Games\a.exe"  --name="A B" "" \"x\""#),
            ["run", r"C:\My Games\a.exe", "--name=A B", "", "\"x\""]
        );
        assert!(split_args("  ").is_empty());
    }
}
