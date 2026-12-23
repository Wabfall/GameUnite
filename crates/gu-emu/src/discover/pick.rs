//! Which install to use when an emulator was found several times.

use super::{Candidate, Source};
use std::collections::BTreeSet;
use std::path::Path;

/// The candidate to use: the user's choice, else the one with their saves, else GameUnite's
/// own install, else the newest one built for this processor, else the newest, else the first.
pub fn pick<'a>(
    list: &'a [Candidate],
    chosen: Option<&Path>,
    user_files: &dyn Fn(&Path) -> usize,
) -> Option<&'a Candidate> {
    let first = list.first()?;
    if let Some(path) = chosen {
        if let Some(c) = list.iter().find(|c| same_path(&c.exe, path)) {
            return Some(c);
        }
    }

    let best = list
        .iter()
        .map(|c| (user_files(&c.data_root), c))
        .max_by_key(|(n, _)| *n);
    if let Some((n, c)) = best.filter(|(n, _)| *n > 0) {
        let tied = list
            .iter()
            .filter(|c| user_files(&c.data_root) == n)
            .count();
        if tied == 1 {
            return Some(c);
        }
    }

    if let Some(c) = list.iter().find(|c| c.source == Source::GameUnite) {
        return Some(c);
    }

    let any_native = list.iter().any(|c| c.native);
    let mut newest = list.iter().find(|c| c.native).unwrap_or(first);
    for c in list.iter().filter(|c| c.native || !any_native) {
        if newer(
            c.version.as_deref().unwrap_or(""),
            newest.version.as_deref().unwrap_or(""),
        ) {
            newest = c;
        }
    }
    Some(newest)
}

/// Emulator ids found more than once.
pub fn conflicts(list: &[Candidate]) -> Vec<&str> {
    let ids: BTreeSet<&str> = list.iter().map(|c| c.id.as_str()).collect();
    ids.into_iter()
        .filter(|id| list.iter().filter(|c| c.id == *id).count() > 1)
        .collect()
}

fn same_path(a: &Path, b: &Path) -> bool {
    let n = |p: &Path| p.to_string_lossy().replace('/', "\\").to_lowercase();
    n(a) == n(b)
}

/// `a` is a newer version than `b`; dot-separated numbers, missing parts as 0, with the letter
/// Dolphin adds to a corrected release (`2609b`).
pub fn newer(a: &str, b: &str) -> bool {
    let parse = |s: &str| -> Vec<(u64, Option<char>)> {
        s.split('.')
            .map(|p| {
                let p = p.trim();
                let end = p.find(|c: char| !c.is_ascii_digit()).unwrap_or(p.len());
                let letter = p[end..].chars().next().filter(char::is_ascii_lowercase);
                (p[..end].parse().unwrap_or(0), letter)
            })
            .collect()
    };
    let (a, b) = (parse(a), parse(b));
    let len = a.len().max(b.len());
    for i in 0..len {
        let x = a.get(i).copied().unwrap_or_default();
        let y = b.get(i).copied().unwrap_or_default();
        if x != y {
            return x > y;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::discover::{Candidate, Source};
    use std::path::PathBuf;

    fn c(exe: &str, version: Option<&str>, source: Source) -> Candidate {
        Candidate {
            id: "pcsx2".into(),
            exe: exe.into(),
            version: version.map(Into::into),
            portable: true,
            data_root: PathBuf::from(exe).parent().unwrap().into(),
            source,
            native: true,
        }
    }

    #[test]
    fn a_native_build_beats_a_newer_translated_one() {
        let mut list = vec![
            c("A/pcsx2.exe", Some("2.4.0"), Source::Folder),
            c("B/pcsx2.exe", Some("2.2.0"), Source::Folder),
        ];
        list[0].native = false;
        assert_eq!(pick(&list, None, &|_| 0).unwrap().exe, list[1].exe);
        list[1].native = false;
        assert_eq!(pick(&list, None, &|_| 0).unwrap().exe, list[0].exe);
    }

    #[test]
    fn the_user_choice_wins() {
        let list = vec![
            c("A/pcsx2.exe", Some("2.2.0"), Source::Folder),
            c("B/pcsx2.exe", Some("1.6.0"), Source::Folder),
        ];
        let p = pick(&list, Some(&PathBuf::from("B/pcsx2.exe")), &|_| 0);
        assert_eq!(p.unwrap().exe, PathBuf::from("B/pcsx2.exe"));
    }

    #[test]
    fn then_the_one_with_the_users_saves_then_the_newest() {
        let list = vec![
            c("A/pcsx2.exe", Some("2.2.0"), Source::Folder),
            c("B/pcsx2.exe", Some("1.6.0"), Source::Folder),
        ];
        let saves = |root: &std::path::Path| if root.ends_with("B") { 40 } else { 0 };
        assert_eq!(
            pick(&list, None, &saves).unwrap().exe,
            PathBuf::from("B/pcsx2.exe")
        );
        assert_eq!(
            pick(&list, None, &|_| 0).unwrap().exe,
            PathBuf::from("A/pcsx2.exe")
        );
    }

    #[test]
    fn versions_compare_as_numbers() {
        assert!(newer("2.10.0", "2.9.9"));
        assert!(!newer("1.6.0", "1.6.0"));
        assert!(newer("2412", "2409"));
        assert!(newer("2609b", "2603a"));
        assert!(newer("2609b", "2609"));
        assert!(!newer("2609b", "2609b"));
    }

    #[test]
    fn conflicts_lists_repeated_ids_once() {
        let list = vec![
            c("A/pcsx2.exe", None, Source::Folder),
            c("B/pcsx2.exe", None, Source::Folder),
            Candidate {
                id: "dolphin".into(),
                ..c(r"B\Dolphin.exe", None, Source::Folder)
            },
        ];
        assert_eq!(conflicts(&list), vec!["pcsx2"]);
    }

    #[test]
    fn gameunite_install_wins_when_nothing_else_says() {
        let list = vec![
            c(r"Z\pcsx2.exe", Some("9.0"), Source::Folder),
            c("A/pcsx2.exe", Some("1.0"), Source::GameUnite),
        ];
        assert_eq!(
            pick(&list, None, &|_| 0).unwrap().exe,
            PathBuf::from("A/pcsx2.exe")
        );
    }
}
