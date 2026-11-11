//! Emulator logs, shown when a game closes at once (spec §6.2).

use std::collections::BTreeMap;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

/// Log files of common emulators. Key: start of the executable name, lower case;
/// values: candidates, first existing wins. Completed by `launch.emulatorLogs`.
pub fn default_logs() -> BTreeMap<String, Vec<String>> {
    [
        (
            "azahar",
            vec![
                r"%EMUDIR%\user\log\azahar_log.txt",
                r"%APPDATA%\Azahar\log\azahar_log.txt",
            ],
        ),
        ("cemu", vec![r"%EMUDIR%\log.txt"]),
        (
            "dolphin",
            vec![
                r"%EMUDIR%\User\Logs\dolphin.log",
                r"%APPDATA%\Dolphin Emulator\Logs\dolphin.log",
            ],
        ),
        (
            "eden",
            vec![
                r"%EMUDIR%\user\log\eden_log.txt",
                r"%APPDATA%\eden\log\eden_log.txt",
            ],
        ),
        (
            "pcsx2",
            vec![
                r"%EMUDIR%\logs\emulog.txt",
                r"%USERPROFILE%\Documents\PCSX2\logs\emulog.txt",
            ],
        ),
        ("rpcs3", vec![r"%EMUDIR%\RPCS3.log"]),
        ("xenia", vec![r"%EMUDIR%\xenia.log"]),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v.into_iter().map(String::from).collect()))
    .collect()
}

/// `%EMUDIR%`, `%APPDATA%`, `%LOCALAPPDATA%`, `%USERPROFILE%`.
pub fn expand(template: &str, emudir: &Path) -> PathBuf {
    let mut s = template.replace("%EMUDIR%", &emudir.to_string_lossy());
    for (var, name) in [
        ("%APPDATA%", "APPDATA"),
        ("%LOCALAPPDATA%", "LOCALAPPDATA"),
        ("%USERPROFILE%", "USERPROFILE"),
    ] {
        if s.contains(var) {
            s = s.replace(var, &std::env::var(name).unwrap_or_default());
        }
    }
    PathBuf::from(s)
}

/// The log of an emulator (its executable), from the longest matching key.
pub fn find_log(table: &BTreeMap<String, Vec<String>>, emulator: &Path) -> Option<PathBuf> {
    let stem = emulator.file_stem()?.to_string_lossy().to_lowercase();
    let emudir = emulator.parent()?;
    let (_, candidates) = table
        .iter()
        .filter(|(k, _)| stem.starts_with(k.as_str()))
        .max_by_key(|(k, _)| k.len())?;
    candidates
        .iter()
        .map(|c| expand(c, emudir))
        .find(|p| p.is_file())
}

/// Last `n` non-empty lines, read from the last 64 KiB.
pub fn tail(path: &Path, n: usize) -> Vec<String> {
    let Ok(mut f) = std::fs::File::open(path) else {
        return Vec::new();
    };
    let len = f.metadata().map(|m| m.len()).unwrap_or(0);
    let start = len.saturating_sub(64 * 1024);
    let mut buf = Vec::new();
    if f.seek(SeekFrom::Start(start)).is_err() || f.read_to_end(&mut buf).is_err() {
        return Vec::new();
    }
    let text = String::from_utf8_lossy(&buf);
    let mut lines: Vec<String> = text
        .lines()
        .skip(usize::from(start > 0))
        .map(|l| l.trim_end().to_string())
        .filter(|l| !l.is_empty())
        .collect();
    let cut = lines.len().saturating_sub(n);
    lines.split_off(cut)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tail_keeps_the_last_non_empty_lines() {
        let tmp = tempfile::tempdir().unwrap();
        let f = tmp.path().join("log.txt");
        std::fs::write(&f, "a\n\nb\r\nc\n\n").unwrap();
        assert_eq!(tail(&f, 2), vec!["b", "c"]);
        assert_eq!(tail(&f, 10), vec!["a", "b", "c"]);
        assert!(tail(&tmp.path().join("none.txt"), 3).is_empty());
    }

    #[test]
    fn tail_of_a_big_file_skips_the_cut_line() {
        let tmp = tempfile::tempdir().unwrap();
        let f = tmp.path().join("big.log");
        let mut text = "x".repeat(100_000);
        text.push_str("\nlast line\n");
        std::fs::write(&f, text).unwrap();
        assert_eq!(tail(&f, 3), vec!["last line"]);
    }

    #[test]
    fn finds_the_log_of_the_longest_matching_key() {
        let tmp = tempfile::tempdir().unwrap();
        let emu = tmp.path().join("Cemu.exe");
        std::fs::write(tmp.path().join("log.txt"), "x").unwrap();
        let mut table = default_logs();
        assert_eq!(find_log(&table, &emu), Some(tmp.path().join("log.txt")));
        table.insert("cemu_".into(), vec![r"%EMUDIR%\other.txt".into()]);
        let emu2 = tmp.path().join("cemu_debug.exe");
        assert_eq!(
            find_log(&table, &emu2),
            None,
            "longer key wins, file absent"
        );
        assert_eq!(find_log(&table, &tmp.path().join("unknown.exe")), None);
    }

    #[test]
    fn expands_folders() {
        let p = expand(r"%EMUDIR%\user\log.txt", Path::new(r"C:\Emu"));
        assert_eq!(p, PathBuf::from(r"C:\Emu\user\log.txt"));
        if let Ok(appdata) = std::env::var("APPDATA") {
            assert_eq!(
                expand(r"%APPDATA%\x.log", Path::new("")),
                PathBuf::from(format!(r"{appdata}\x.log"))
            );
        }
    }
}
