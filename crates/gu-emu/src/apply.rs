//! The only place that writes emulator files (spec emulation §4.2).

use crate::detect::{Detected, DirEnv};
use crate::doc::{open, Doc};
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

/// The text of `path`: `Ok(None)` when it does not exist yet. A file that exists but cannot
/// be read as text is an error: treating it as empty would replace it with GameUnite's keys
/// alone.
fn read(path: &Path) -> Result<Option<String>, String> {
    match std::fs::read_to_string(path) {
        Ok(s) => Ok(Some(s)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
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
    let mut by_role: BTreeMap<(&str, Option<&str>), Vec<&Intent>> = BTreeMap::new();
    for i in intents {
        by_role
            .entry((i.role, i.game.as_deref()))
            .or_default()
            .push(i);
    }
    for ((role, game), list) in by_role {
        let (Some(fdef), Some(path)) = (det.file_def(role), det.file_path_for(role, game, o.env))
        else {
            report
                .errors
                .push(format!("{}: no file {role}", det.def.name));
            continue;
        };
        let reg_role = match game {
            Some(g) => format!("{role}:{g}"),
            None => role.to_string(),
        };
        let original = match read(&path) {
            Ok(o) => o,
            Err(e) => {
                report.errors.push(e);
                continue;
            }
        };
        let mut doc = match open(fdef.format, original.as_deref().unwrap_or("")) {
            Ok(d) => d,
            Err(e) => {
                report.errors.push(format!("{}: {e}", path.display()));
                continue;
            }
        };
        let before = work.files.get(&reg_role).cloned();
        let written_before = report.written.len();
        let owned_file = work.files.entry(reg_role.clone()).or_default();
        let changed = set_keys(
            doc.as_mut(),
            &list,
            owned_file,
            &reg_role,
            &path,
            o,
            &mut report,
        );
        if changed && !o.dry_run {
            if let Err(e) = commit(&path, original.as_deref(), &doc.render()) {
                // Nothing reached the file: own nothing new, report nothing as written.
                match before {
                    Some(b) => work.files.insert(reg_role.clone(), b),
                    None => work.files.remove(&reg_role),
                };
                report.written.truncate(written_before);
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

/// Writes the keys of one file in `doc`, and what they replaced in `owned`; `true` when one
/// changed. A key changed by hand since the last time is left as it is.
fn set_keys(
    doc: &mut dyn Doc,
    intents: &[&Intent],
    owned: &mut BTreeMap<String, Owned>,
    role: &str,
    path: &Path,
    o: &ApplyOpts,
    report: &mut Report,
) -> bool {
    let mut changed = false;
    for i in intents {
        let key = i.key.joined();
        let current = doc.get(&i.key);
        let change = Change {
            role: role.to_string(),
            key: key.clone(),
            from: text_of(&current),
            to: i.value.text(),
            reason: i.reason.clone(),
        };
        let before = owned.get(&key);
        if before.is_some_and(|b| text_of(&current) != b.written.text()) {
            report.by_hand.push(change);
            continue;
        }
        if text_of(&current) == i.value.text() {
            report.unchanged += 1;
            continue;
        }
        if let Err(e) = doc.set(&i.key, &i.value) {
            report.errors.push(format!("{}: {e}", path.display()));
            continue;
        }
        let origin = before
            .map(|b| b.origin.clone())
            .unwrap_or_else(|| current.unwrap_or(Value::Absent));
        owned.insert(
            key,
            Owned {
                origin,
                written: i.value.clone(),
                domain: i.domain,
                at: o.now,
            },
        );
        report.written.push(change);
        changed = true;
    }
    changed
}

/// A registry role is `role` or `role:game`; the game form is used only when the base role is
/// still known (old role-only entries keep working).
fn split_registry_role<'a>(det: &Detected, role: &'a str) -> (&'a str, Option<&'a str>) {
    match role.split_once(':') {
        Some((base, game)) if det.file_def(base).is_some() => (base, Some(game)),
        _ => (role, None),
    }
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
        let (base, game) = split_registry_role(det, role);
        let (Some(fdef), Some(path)) = (det.file_def(base), det.file_path_for(base, game, o.env))
        else {
            continue;
        };
        let original = match read(&path) {
            Ok(o) => o,
            Err(e) => {
                report.errors.push(e);
                continue;
            }
        };
        let Ok(mut doc) = open(fdef.format, original.as_deref().unwrap_or("")) else {
            continue;
        };
        let kept = keys.clone();
        let written_before = report.written.len();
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
                // The file still holds GameUnite's values: keep owning them.
                *keys = kept;
                report.written.truncate(written_before);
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
    use crate::detect::{detect, SandboxDirs};
    use crate::model::KeyPath;

    fn setup() -> (tempfile::TempDir, Detected, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let exe = dir.path().join("pcsx2-qt.exe");
        std::fs::write(&exe, b"").unwrap();
        std::fs::write(dir.path().join("portable.ini"), b"").unwrap();
        std::fs::create_dir_all(dir.path().join("inis")).unwrap();
        let ini = dir.path().join("inis").join("PCSX2.ini");
        std::fs::write(&ini, "[EmuCore/GS]\r\nupscale_multiplier = 1\r\n").unwrap();
        let d = detect(&exe, &SandboxDirs::windows(exe.parent().unwrap())).unwrap();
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
            env: &*NO_FOLDERS,
            now: 7,
        }
    }

    const NOT_RUNNING: &dyn Fn(&Path) -> bool = &|_| false;

    /// Known folders that do not exist: the tests work in their own temporary folder.
    static NO_FOLDERS: std::sync::LazyLock<SandboxDirs> =
        std::sync::LazyLock::new(|| SandboxDirs::windows(Path::new("/nonexistent-sandbox")));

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
    fn a_file_that_is_not_text_is_never_replaced() {
        let (_t, d, ini) = setup();
        let bytes = b"[EmuCore/GS]\r\nupscale_multiplier = 1\r\nPath = C:\\Jeux\\\xe9\r\n";
        std::fs::write(&ini, bytes).unwrap();
        let mut reg = Registry::default();
        let r = apply(&d, &[scale(6)], &mut reg, &opts(false, NOT_RUNNING));
        assert!(r.written.is_empty() && r.errors.len() == 1, "{r:?}");
        assert_eq!(std::fs::read(&ini).unwrap(), bytes);
        assert!(reg.is_empty());
    }

    #[test]
    fn a_failed_write_owns_nothing() {
        let (_t, d, ini) = setup();
        // The temporary file cannot be created: the write fails.
        std::fs::create_dir_all(format!("{}.gu-tmp", ini.display())).unwrap();
        let mut reg = Registry::default();
        let r = apply(&d, &[scale(6)], &mut reg, &opts(false, NOT_RUNNING));
        assert!(r.written.is_empty() && r.errors.len() == 1, "{r:?}");
        assert!(reg.is_empty(), "nothing written, nothing owned");
        std::fs::remove_dir_all(format!("{}.gu-tmp", ini.display())).unwrap();
        let r = apply(&d, &[scale(6)], &mut reg, &opts(false, NOT_RUNNING));
        assert_eq!(
            r.written.len(),
            1,
            "written next time, not taken for a hand change"
        );
    }

    #[test]
    fn a_failed_release_keeps_ownership() {
        let (_t, d, ini) = setup();
        let mut reg = Registry::default();
        apply(&d, &[scale(6)], &mut reg, &opts(false, NOT_RUNNING));
        std::fs::create_dir_all(format!("{}.gu-tmp", ini.display())).unwrap();
        let r = release(&d, &mut reg, None, &opts(false, NOT_RUNNING));
        assert_eq!(r.errors.len(), 1, "{r:?}");
        assert!(!reg.is_empty(), "the file still holds GameUnite's value");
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

    fn dolphin_with_two_games() -> (tempfile::TempDir, Detected, PathBuf, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let exe = dir.path().join("Dolphin.exe");
        std::fs::write(&exe, b"").unwrap();
        let settings = dir.path().join("User").join("GameSettings");
        std::fs::create_dir_all(&settings).unwrap();
        let a = settings.join("GMSE01.ini");
        let b = settings.join("GSAE01.ini");
        std::fs::write(&a, "[Core]\r\nEnableCheats = False\r\n").unwrap();
        std::fs::write(&b, "[Core]\r\nEnableCheats = False\r\n").unwrap();
        let d = detect(&exe, &SandboxDirs::windows(exe.parent().unwrap())).unwrap();
        (dir, d, a, b)
    }

    fn cheat(game: &str) -> Intent {
        Intent::new(
            "game",
            KeyPath::new(&["Core", "EnableCheats"]),
            Value::Bool(true),
            Domain::Test,
            "test",
        )
        .with_game(game)
    }

    #[test]
    fn each_game_gets_its_own_file_and_registry_entry() {
        let (_t, d, a, b) = dolphin_with_two_games();
        let mut reg = Registry::default();
        let r = apply(
            &d,
            &[cheat("GMSE01"), cheat("GSAE01")],
            &mut reg,
            &opts(false, NOT_RUNNING),
        );
        assert_eq!(r.written.len(), 2, "{r:?}");
        assert!(reg.files.contains_key("game:GMSE01"), "{reg:?}");
        assert!(reg.files.contains_key("game:GSAE01"), "{reg:?}");
        assert!(!reg.files.contains_key("game"));
        assert!(std::fs::read_to_string(&a)
            .unwrap()
            .contains("EnableCheats = true"));
        assert!(std::fs::read_to_string(&b)
            .unwrap()
            .contains("EnableCheats = true"));
        let r = release(&d, &mut reg, None, &opts(false, NOT_RUNNING));
        assert_eq!(r.written.len(), 2, "{r:?}");
        assert_eq!(
            std::fs::read_to_string(&a).unwrap(),
            "[Core]\r\nEnableCheats = False\r\n"
        );
        assert_eq!(
            std::fs::read_to_string(&b).unwrap(),
            "[Core]\r\nEnableCheats = False\r\n"
        );
        assert!(reg.is_empty());
    }

    #[test]
    fn old_role_only_registry_entries_still_release() {
        let (_t, d, ini) = setup();
        let before = std::fs::read(&ini).unwrap();
        let mut reg = Registry::default();
        apply(&d, &[scale(6)], &mut reg, &opts(false, NOT_RUNNING));
        assert!(reg.files.contains_key("main"));
        let r = release(&d, &mut reg, None, &opts(false, NOT_RUNNING));
        assert_eq!(r.written.len(), 1, "{r:?}");
        assert_eq!(std::fs::read(&ini).unwrap(), before);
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
