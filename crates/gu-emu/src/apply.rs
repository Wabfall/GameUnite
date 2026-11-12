//! The only place that writes emulator files (spec emulation §4.2).

use crate::detect::{Detected, DirEnv};
use crate::doc::open;
use crate::model::{text_of, Domain, Intent, Value};
use crate::registry::{Owned, Registry};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Suffix of the copy of a file made before GameUnite's first write to it.
pub const ORIGIN_SUFFIX: &str = ".gameunite-origine";

pub struct ApplyOpts<'a> {
    pub dry_run: bool,
    /// Whether this executable runs now.
    pub is_running: &'a dyn Fn(&Path) -> bool,
    pub env: &'a dyn DirEnv,
    pub now: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Change {
    pub role: String,
    pub key: String,
    pub from: Option<String>,
    pub to: Option<String>,
    pub reason: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Report {
    pub written: Vec<Change>,
    pub unchanged: usize,
    /// Keys GameUnite wrote that the user changed since: left alone.
    pub by_hand: Vec<Change>,
    pub errors: Vec<String>,
    /// Set when nothing was done (the emulator runs).
    pub refused: Option<String>,
    /// Emulator id to ask the user about once (domains still off for it).
    pub ask: Option<String>,
}

fn read(path: &Path) -> Option<String> {
    std::fs::read_to_string(path).ok()
}

/// Writes one file's new text, backing up the original the first time.
fn commit(path: &Path, original: Option<&str>, text: &str) -> std::io::Result<()> {
    let backup = PathBuf::from(format!("{}{ORIGIN_SUFFIX}", path.display()));
    if let Some(o) = original {
        if !backup.exists() {
            std::fs::write(&backup, o)?;
        }
    }
    write_atomic(path, text)
}

pub fn apply(det: &Detected, intents: &[Intent], reg: &mut Registry, o: &ApplyOpts) -> Report {
    let mut report = Report::default();
    if (o.is_running)(&det.exe) {
        report.refused = Some(format!("{} is running", det.def.name));
        return report;
    }
    let mut work = reg.clone();
    let mut by_role: BTreeMap<&str, Vec<&Intent>> = BTreeMap::new();
    for i in intents {
        by_role.entry(i.role).or_default().push(i);
    }
    for (role, list) in by_role {
        let (Some(fdef), Some(path)) = (det.file_def(role), det.file_path_in(role, o.env)) else {
            report
                .errors
                .push(format!("{}: no file {role}", det.def.name));
            continue;
        };
        let original = read(&path);
        let mut doc = match open(fdef.format, original.as_deref().unwrap_or("")) {
            Ok(d) => d,
            Err(e) => {
                report.errors.push(format!("{}: {e}", path.display()));
                continue;
            }
        };
        let owned_file = work.files.entry(role.to_string()).or_default();
        let mut changed = false;
        for i in list {
            let key = i.key.joined();
            let current = doc.get(&i.key);
            let change = |from, to| Change {
                role: role.to_string(),
                key: key.clone(),
                from,
                to,
                reason: i.reason.clone(),
            };
            if let Some(owned) = owned_file.get(&key) {
                if text_of(&current) != owned.written.text() {
                    report
                        .by_hand
                        .push(change(text_of(&current), i.value.text()));
                    continue;
                }
            }
            if text_of(&current) == i.value.text() {
                report.unchanged += 1;
                continue;
            }
            if let Err(e) = doc.set(&i.key, &i.value) {
                report.errors.push(format!("{}: {e}", path.display()));
                continue;
            }
            let origin = owned_file
                .get(&key)
                .map(|w| w.origin.clone())
                .unwrap_or_else(|| current.clone().unwrap_or(Value::Absent));
            owned_file.insert(
                key.clone(),
                Owned {
                    origin,
                    written: i.value.clone(),
                    domain: i.domain,
                    at: o.now,
                },
            );
            report
                .written
                .push(change(text_of(&current), i.value.text()));
            changed = true;
        }
        if changed && !o.dry_run {
            if let Err(e) = commit(&path, original.as_deref(), &doc.render()) {
                report.errors.push(format!("{}: {e}", path.display()));
                continue;
            }
        }
    }
    work.files.retain(|_, keys| !keys.is_empty());
    if !o.dry_run {
        *reg = work;
    }
    report
}

/// Puts back the origin of every owned key (of `domain`, or all). A key changed by hand keeps
/// its value. Owned keys are forgotten either way.
pub fn release(
    det: &Detected,
    reg: &mut Registry,
    domain: Option<Domain>,
    o: &ApplyOpts,
) -> Report {
    let mut report = Report::default();
    if (o.is_running)(&det.exe) {
        report.refused = Some(format!("{} is running", det.def.name));
        return report;
    }
    let mut work = reg.clone();
    for (role, keys) in work.files.iter_mut() {
        let (Some(fdef), Some(path)) = (det.file_def(role), det.file_path_in(role, o.env)) else {
            continue;
        };
        let original = read(&path);
        let Ok(mut doc) = open(fdef.format, original.as_deref().unwrap_or("")) else {
            continue;
        };
        let mut changed = false;
        keys.retain(|key, owned| {
            if domain.is_some_and(|d| d != owned.domain) {
                return true;
            }
            let path_key = crate::model::KeyPath(key.split(" › ").map(String::from).collect());
            let path_key = if key.is_empty() {
                crate::model::KeyPath::whole()
            } else {
                path_key
            };
            let current = doc.get(&path_key);
            if text_of(&current) == owned.written.text()
                && doc.set(&path_key, &owned.origin).is_ok()
            {
                report.written.push(Change {
                    role: role.clone(),
                    key: key.clone(),
                    from: text_of(&current),
                    to: owned.origin.text(),
                    reason: "release".into(),
                });
                changed = true;
            }
            false
        });
        if changed && !o.dry_run {
            if let Err(e) = write_atomic(&path, &doc.render()) {
                report.errors.push(format!("{}: {e}", path.display()));
            }
        }
    }
    work.files.retain(|_, keys| !keys.is_empty());
    if !o.dry_run {
        *reg = work;
    }
    report
}

/// Writes through a temporary file in the same folder, then replaces the target.
pub fn write_atomic(path: &Path, text: &str) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_file_name(format!(
        "{}.gu-tmp",
        path.file_name()
            .map(|n| n.to_string_lossy())
            .unwrap_or_default()
    ));
    std::fs::write(&tmp, text)?;
    std::fs::rename(&tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::detect::{detect, RealDirs};
    use crate::model::KeyPath;

    fn setup() -> (tempfile::TempDir, Detected, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let exe = dir.path().join("pcsx2-qt.exe");
        std::fs::write(&exe, b"").unwrap();
        std::fs::write(dir.path().join("portable.ini"), b"").unwrap();
        std::fs::create_dir_all(dir.path().join("inis")).unwrap();
        let ini = dir.path().join("inis").join("PCSX2.ini");
        std::fs::write(&ini, "[EmuCore/GS]\r\nupscale_multiplier = 1\r\n").unwrap();
        let d = detect(&exe, &RealDirs).unwrap();
        (dir, d, ini)
    }

    fn scale(v: i64) -> Intent {
        Intent::new(
            "main",
            KeyPath::new(&["EmuCore/GS", "upscale_multiplier"]),
            Value::Int(v),
            Domain::Test,
            "test",
        )
    }

    fn opts<'a>(dry: bool, running: &'a dyn Fn(&Path) -> bool) -> ApplyOpts<'a> {
        ApplyOpts {
            dry_run: dry,
            is_running: running,
            env: &RealDirs,
            now: 7,
        }
    }

    const NOT_RUNNING: &dyn Fn(&Path) -> bool = &|_| false;

    #[test]
    fn writes_owns_and_backs_up_once() {
        let (_t, d, ini) = setup();
        let mut reg = Registry::default();
        let r = apply(&d, &[scale(6)], &mut reg, &opts(false, NOT_RUNNING));
        assert_eq!(r.written.len(), 1, "{r:?}");
        assert_eq!(
            std::fs::read_to_string(&ini).unwrap(),
            "[EmuCore/GS]\r\nupscale_multiplier = 6\r\n"
        );
        let backup = PathBuf::from(format!("{}{ORIGIN_SUFFIX}", ini.display()));
        assert_eq!(
            std::fs::read_to_string(&backup).unwrap(),
            "[EmuCore/GS]\r\nupscale_multiplier = 1\r\n"
        );
        let owned = &reg.files["main"]["EmuCore/GS › upscale_multiplier"];
        assert_eq!(owned.origin, Value::str("1"));
        assert_eq!(owned.written, Value::Int(6));
        // A second change keeps the first origin and the first backup.
        apply(&d, &[scale(4)], &mut reg, &opts(false, NOT_RUNNING));
        assert_eq!(
            reg.files["main"]["EmuCore/GS › upscale_multiplier"].origin,
            Value::str("1")
        );
        assert!(std::fs::read_to_string(&backup).unwrap().contains("= 1"));
    }

    #[test]
    fn same_value_is_unchanged_and_not_owned() {
        let (_t, d, _ini) = setup();
        let mut reg = Registry::default();
        let r = apply(&d, &[scale(1)], &mut reg, &opts(false, NOT_RUNNING));
        assert_eq!((r.written.len(), r.unchanged), (0, 1));
        assert!(reg.is_empty());
    }

    #[test]
    fn a_hand_change_is_left_alone() {
        let (_t, d, ini) = setup();
        let mut reg = Registry::default();
        apply(&d, &[scale(6)], &mut reg, &opts(false, NOT_RUNNING));
        std::fs::write(&ini, "[EmuCore/GS]\r\nupscale_multiplier = 3\r\n").unwrap();
        let r = apply(&d, &[scale(8)], &mut reg, &opts(false, NOT_RUNNING));
        assert_eq!(r.by_hand.len(), 1);
        assert!(r.written.is_empty());
        assert!(std::fs::read_to_string(&ini).unwrap().contains("= 3"));
    }

    #[test]
    fn dry_run_changes_nothing() {
        let (_t, d, ini) = setup();
        let mut reg = Registry::default();
        let r = apply(&d, &[scale(6)], &mut reg, &opts(true, NOT_RUNNING));
        assert_eq!(r.written[0].to.as_deref(), Some("6"));
        assert!(std::fs::read_to_string(&ini).unwrap().contains("= 1"));
        assert!(reg.is_empty());
    }

    #[test]
    fn refuses_while_the_emulator_runs() {
        let (_t, d, ini) = setup();
        let mut reg = Registry::default();
        let running: &dyn Fn(&Path) -> bool = &|_| true;
        let r = apply(&d, &[scale(6)], &mut reg, &opts(false, running));
        assert!(r.refused.is_some());
        assert!(std::fs::read_to_string(&ini).unwrap().contains("= 1"));
    }

    #[test]
    fn unknown_roles_and_bad_paths_are_errors_not_panics() {
        let (_t, d, _ini) = setup();
        let mut reg = Registry::default();
        let bad = Intent::new(
            "nope",
            KeyPath::new(&["x"]),
            Value::Int(1),
            Domain::Test,
            "t",
        );
        let worse = Intent::new(
            "main",
            KeyPath::new(&["a", "b", "c"]),
            Value::Int(1),
            Domain::Test,
            "t",
        );
        let r = apply(&d, &[bad, worse], &mut reg, &opts(false, NOT_RUNNING));
        assert_eq!(r.errors.len(), 2, "{r:?}");
    }

    #[test]
    fn a_missing_file_is_created() {
        let (_t, d, ini) = setup();
        std::fs::remove_file(&ini).unwrap();
        let mut reg = Registry::default();
        apply(&d, &[scale(6)], &mut reg, &opts(false, NOT_RUNNING));
        assert_eq!(
            std::fs::read_to_string(&ini).unwrap(),
            "[EmuCore/GS]\nupscale_multiplier = 6\n"
        );
        assert_eq!(
            reg.files["main"]["EmuCore/GS › upscale_multiplier"].origin,
            Value::Absent
        );
    }

    #[test]
    fn release_gives_the_files_back_byte_for_byte() {
        let (_t, d, ini) = setup();
        let before = std::fs::read(&ini).unwrap();
        let mut reg = Registry::default();
        apply(&d, &[scale(6)], &mut reg, &opts(false, NOT_RUNNING));
        let r = release(&d, &mut reg, None, &opts(false, NOT_RUNNING));
        assert_eq!(r.written.len(), 1);
        assert_eq!(std::fs::read(&ini).unwrap(), before);
        assert!(reg.is_empty());
    }

    #[test]
    fn release_of_a_created_key_removes_it_and_keeps_hand_changes() {
        let (_t, d, ini) = setup();
        let mut reg = Registry::default();
        let add = Intent::new(
            "main",
            KeyPath::new(&["UI", "StartFullscreen"]),
            Value::Bool(true),
            Domain::Pads,
            "t",
        );
        apply(&d, &[scale(6), add], &mut reg, &opts(false, NOT_RUNNING));
        std::fs::write(
            &ini,
            std::fs::read_to_string(&ini).unwrap().replace("= 6", "= 2"),
        )
        .unwrap();
        release(&d, &mut reg, Some(Domain::Pads), &opts(false, NOT_RUNNING));
        let text = std::fs::read_to_string(&ini).unwrap();
        assert!(!text.contains("StartFullscreen"));
        assert!(
            text.contains("= 2"),
            "quality keys stay owned: domain filter"
        );
        release(&d, &mut reg, None, &opts(false, NOT_RUNNING));
        assert!(
            std::fs::read_to_string(&ini).unwrap().contains("= 2"),
            "hand change kept"
        );
        assert!(reg.is_empty());
    }
}
