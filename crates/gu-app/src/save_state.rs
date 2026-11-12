//! Continue / New game (spec §7.1): where each emulator keeps its resume state, and the
//! command-line option that loads it. Windows emulators only for now; an unknown emulator
//! keeps the old "Play" behaviour.

use crate::resolve::{Plan, Target};
use gu_emu::{detect, DirEnv};
use gu_launcher::Resolved;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use ts_rs::TS;

/// What the game page asked for.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum LaunchMode {
    /// No state is forced: the emulator's own settings decide.
    #[default]
    Play,
    /// Ignore the automatic state (RetroArch).
    New,
    /// Load the last automatic/resume state when there is one.
    Continue,
}

/// The state "Continue" would load, for the game page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ResumeInfo {
    /// `gu-emu` id: `retroarch`, `pcsx2`, `dolphin`.
    pub emulator: String,
    pub emulator_name: String,
    /// Absolute state file.
    pub file: String,
    /// Last write, in Unix seconds.
    #[ts(type = "number | null")]
    pub modified: Option<i64>,
}

/// The resume state of a prepared launch, if this emulator has one for this game.
pub fn inspect(target: &Target, env: &dyn DirEnv) -> Option<ResumeInfo> {
    let Plan::Command(r) = &target.plan else {
        return None;
    };
    let det = detect(&r.program, env)?;
    let file = match det.def.id {
        "retroarch" => retroarch_state(&det, &target.game_path, env)?,
        "pcsx2" => {
            let serial = serial_of(&target.game_path)?;
            let dir = pcsx2_savestates(&det, env);
            newest_named(&dir, &format!("{serial} ("), ".resume.p2s")?
        }
        "dolphin" => {
            let serial = serial_of(&target.game_path)?;
            let dir = det.root.join("StateSaves");
            newest_named(&dir, &serial, "")?
        }
        _ => return None,
    };
    Some(ResumeInfo {
        emulator: det.def.id.to_string(),
        emulator_name: det.def.name.to_string(),
        file: file.to_string_lossy().into_owned(),
        modified: modified(&file),
    })
}

/// Adds the options of `mode` to a prepared command. `Continue` without a state does nothing.
pub fn apply(target: &mut Target, mode: LaunchMode, cache: &Path, env: &dyn DirEnv) {
    if mode == LaunchMode::Play {
        return;
    }
    let Plan::Command(r) = &mut target.plan else {
        return;
    };
    let Some(det) = detect(&r.program, env) else {
        return;
    };
    match det.def.id {
        "retroarch" => {
            if mode == LaunchMode::Continue
                && retroarch_state(&det, &target.game_path, env).is_none()
            {
                return;
            }
            let auto = mode == LaunchMode::Continue;
            let file = cache.join(if auto {
                "retroarch-reprise.cfg"
            } else {
                "retroarch-nouvelle.cfg"
            });
            let body = format!(
                "savestate_auto_load = \"{}\"\nsavestate_auto_save = \"true\"\n",
                auto
            );
            if std::fs::create_dir_all(cache).is_ok() && std::fs::write(&file, body).is_ok() {
                append_config(r, &file);
            }
        }
        "pcsx2" if mode == LaunchMode::Continue => {
            let Some(serial) = serial_of(&target.game_path) else {
                return;
            };
            let dir = pcsx2_savestates(&det, env);
            let Some(file) = newest_named(&dir, &format!("{serial} ("), ".resume.p2s") else {
                return;
            };
            set_option(r, &["-statefile", "-state"], "-statefile", &file);
        }
        "dolphin" if mode == LaunchMode::Continue => {
            let Some(serial) = serial_of(&target.game_path) else {
                return;
            };
            let dir = det.root.join("StateSaves");
            let Some(file) = newest_named(&dir, &serial, "") else {
                return;
            };
            set_option(r, &["-s", "--save_state"], "-s", &file);
        }
        _ => {}
    }
}

fn modified(p: &Path) -> Option<i64> {
    let t = std::fs::metadata(p).ok()?.modified().ok()?;
    Some(t.duration_since(UNIX_EPOCH).ok()?.as_secs() as i64)
}

/// RetroArch's automatic state: `<savestate_directory>/<content>.state.auto`, also in a
/// per-core/per-content subfolder.
fn retroarch_state(det: &gu_emu::Detected, game: &str, env: &dyn DirEnv) -> Option<PathBuf> {
    let game = Path::new(game);
    let stem = game.file_stem()?.to_string_lossy();
    let text = det
        .file_path_in("main", env)
        .and_then(|p| std::fs::read_to_string(p).ok())
        .unwrap_or_default();
    let dir = if cfg_value(&text, "savestates_in_content_dir").as_deref() == Some("true") {
        game.parent()?.to_path_buf()
    } else {
        match cfg_value(&text, "savestate_directory") {
            Some(v) if v.starts_with(':') => det
                .root
                .join(v[1..].trim_start_matches(|c| c == '\\' || c == '/')),
            Some(v) if !v.is_empty() => PathBuf::from(v),
            _ => det.root.join("states"),
        }
    };
    let name = format!("{stem}.state.auto");
    find_named(&dir, &name, 2).or_else(|| Some(dir.join(name)).filter(|p| p.is_file()))
}

/// PCSX2's save-state folder, from `[Folders] Savestates` (relative to the data root).
fn pcsx2_savestates(det: &gu_emu::Detected, env: &dyn DirEnv) -> PathBuf {
    let text = det
        .file_path_in("main", env)
        .and_then(|p| std::fs::read_to_string(p).ok())
        .unwrap_or_default();
    match ini_value(&text, "Folders", "Savestates").filter(|v| !v.is_empty()) {
        Some(v) => {
            let p = PathBuf::from(v);
            if p.is_absolute() {
                p
            } else {
                det.root.join(p)
            }
        }
        None => det.root.join("sstates"),
    }
}

/// A file whose name starts with `prefix` and ends with `suffix`; the newest one.
fn newest_named(dir: &Path, prefix: &str, suffix: &str) -> Option<PathBuf> {
    let mut best: Option<(SystemTime, PathBuf)> = None;
    for e in std::fs::read_dir(dir).ok()?.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if !name.starts_with(prefix)
            || !name.to_lowercase().ends_with(&suffix.to_lowercase())
            || !e.path().is_file()
        {
            continue;
        }
        let t = e
            .metadata()
            .and_then(|m| m.modified())
            .unwrap_or(UNIX_EPOCH);
        if best.as_ref().is_none_or(|(bt, _)| t > *bt) {
            best = Some((t, e.path()));
        }
    }
    best.map(|(_, p)| p)
}

/// A file with this exact name at most `depth` folders under `dir`; the newest one.
fn find_named(dir: &Path, name: &str, depth: usize) -> Option<PathBuf> {
    let mut best: Option<(SystemTime, PathBuf)> = None;
    let Ok(rd) = std::fs::read_dir(dir) else {
        return None;
    };
    for e in rd.flatten() {
        let path = e.path();
        if path.is_file() && e.file_name().to_string_lossy() == name {
            let t = e
                .metadata()
                .and_then(|m| m.modified())
                .unwrap_or(UNIX_EPOCH);
            if best.as_ref().is_none_or(|(bt, _)| t > *bt) {
                best = Some((t, path));
            }
        } else if depth > 1 && path.is_dir() {
            if let Some((t, p)) = find_named(&path, name, depth - 1).and_then(|p| {
                let t = std::fs::metadata(&p)
                    .and_then(|m| m.modified())
                    .unwrap_or(UNIX_EPOCH);
                Some((t, p))
            }) {
                if best.as_ref().is_none_or(|(bt, _)| t > *bt) {
                    best = Some((t, p));
                }
            }
        }
    }
    best.map(|(_, p)| p)
}

/// PS2 serial (`SLUS-20238`) or GameCube/Wii id (`GALE01`), from the launched file.
fn serial_of(game: &str) -> Option<String> {
    let path = Path::new(game);
    if game.is_empty() || !path.is_file() {
        return None;
    }
    let name = path.file_name()?.to_string_lossy().into_owned();
    gu_scraper::identity::identify(&gu_scraper::identity::RomRef {
        system: "",
        platforms: &[],
        file: Some(path),
        rel_path: &name,
        is_dir: false,
        name: "",
    })
    .serial
}

fn unquote(v: &str) -> String {
    let v = v.trim();
    v.strip_prefix('"')
        .and_then(|v| v.strip_suffix('"'))
        .unwrap_or(v)
        .to_string()
}

/// `key = "value"` of a RetroArch config.
fn cfg_value(text: &str, key: &str) -> Option<String> {
    text.lines().find_map(|l| {
        let (k, v) = l.split_once('=')?;
        (k.trim() == key).then(|| unquote(v))
    })
}

/// `key` of `[section]` in an INI file.
fn ini_value(text: &str, section: &str, key: &str) -> Option<String> {
    let mut current = String::new();
    for l in text.lines() {
        let l = l.trim();
        if let Some(s) = l.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            current = s.trim().to_string();
            continue;
        }
        if current == section {
            if let Some((k, v)) = l.split_once('=') {
                if k.trim() == key {
                    return Some(unquote(v));
                }
            }
        }
    }
    None
}

fn tokens(args: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    for c in args.chars() {
        if c == '"' {
            quoted = !quoted;
        }
        if c == ' ' && !quoted {
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
        } else {
            cur.push(c);
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn rebuild(r: &mut Resolved, toks: Vec<String>) {
    r.args = toks.join(" ");
    let program = r.program.to_string_lossy().replace('/', "\\");
    r.command_line = if r.args.is_empty() {
        format!("\"{program}\"")
    } else {
        format!("\"{program}\" {}", r.args)
    };
}

/// RetroArch takes one `--appendconfig` (files separated by `|`): ours joins an existing one.
fn append_config(r: &mut Resolved, cfg: &Path) {
    let mut toks = tokens(&r.args);
    let ours = cfg.to_string_lossy().replace('/', "\\");
    if let Some(i) = toks.iter().position(|t| t == "--appendconfig") {
        if let Some(v) = toks.get_mut(i + 1) {
            *v = format!("\"{}|{ours}\"", v.trim_matches('"'));
            rebuild(r, toks);
            return;
        }
    }
    if let Some(t) = toks.iter_mut().find(|t| t.starts_with("--appendconfig=")) {
        let v = t["--appendconfig=".len()..].trim_matches('"').to_string();
        *t = format!("--appendconfig=\"{v}|{ours}\"");
        rebuild(r, toks);
        return;
    }
    toks.insert(0, format!("\"{ours}\""));
    toks.insert(0, "--appendconfig".into());
    rebuild(r, toks);
}

/// Removes `strip` options (and their value), then puts `option "file"` after the program.
fn set_option(r: &mut Resolved, strip: &[&str], option: &str, file: &Path) {
    let mut toks = tokens(&r.args);
    let mut i = 0;
    while i < toks.len() {
        let t = toks[i].trim_matches('"');
        if strip
            .iter()
            .any(|s| t == *s || t.starts_with(&format!("{s}=")))
        {
            let has_value = !t.contains('=');
            toks.remove(i);
            if has_value && i < toks.len() && !toks[i].starts_with('-') {
                toks.remove(i);
            }
            continue;
        }
        i += 1;
    }
    let file = file.to_string_lossy().replace('/', "\\");
    toks.insert(0, format!("\"{file}\""));
    toks.insert(0, option.to_string());
    rebuild(r, toks);
}

#[cfg(test)]
mod tests {
    use super::*;
    use gu_core::GameId;
    use gu_emu::RealDirs;
    use std::fs;

    fn command(program: &Path, args: &str) -> Target {
        Target {
            id: 1 as GameId,
            name: "Game".into(),
            system_id: "snes".into(),
            system_full: "Super Nintendo".into(),
            script_path: String::new(),
            game_path: String::new(),
            plan: Plan::Command(Resolved {
                label: None,
                program: program.to_path_buf(),
                args: args.into(),
                start_dir: None,
                hide_window: false,
                run_in_background: false,
                emulator: None,
                core: None,
                command_line: String::new(),
            }),
        }
    }

    fn ps2_iso(cnf: &str) -> Vec<u8> {
        let mut img = vec![0u8; 22 * 2048];
        let pvd = 16 * 2048;
        img[pvd] = 1;
        img[pvd + 1..pvd + 6].copy_from_slice(b"CD001");
        img[pvd + 158..pvd + 162].copy_from_slice(&20u32.to_le_bytes());
        img[pvd + 166..pvd + 170].copy_from_slice(&2048u32.to_le_bytes());
        let dir = 20 * 2048;
        let name = b"SYSTEM.CNF;1";
        img[dir] = (33 + name.len()) as u8;
        img[dir + 2..dir + 6].copy_from_slice(&21u32.to_le_bytes());
        img[dir + 10..dir + 14].copy_from_slice(&(cnf.len() as u32).to_le_bytes());
        img[dir + 32] = name.len() as u8;
        img[dir + 33..dir + 33 + name.len()].copy_from_slice(name);
        img[21 * 2048..21 * 2048 + cnf.len()].copy_from_slice(cnf.as_bytes());
        img
    }

    #[test]
    fn retroarch_continue_uses_the_auto_state() {
        let tmp = tempfile::tempdir().unwrap();
        let exe = tmp.path().join("retroarch.exe");
        fs::write(
            tmp.path().join("retroarch.cfg"),
            "savestate_directory = \":\\\\states\"\nsavestate_auto_load = \"false\"\n",
        )
        .unwrap();
        fs::create_dir_all(tmp.path().join("states")).unwrap();
        fs::write(tmp.path().join("states/Game.state.auto"), b"x").unwrap();
        let mut t = command(&exe, "-L core.dll \"Game.sfc\"");
        t.game_path = tmp
            .path()
            .join("roms/Game.sfc")
            .to_string_lossy()
            .into_owned();
        let info = inspect(&t, &RealDirs).unwrap();
        assert_eq!(info.emulator, "retroarch");
        assert!(info.file.ends_with("Game.state.auto"));
        apply(
            &mut t,
            LaunchMode::Continue,
            &tmp.path().join("cache"),
            &RealDirs,
        );
        let Plan::Command(r) = &t.plan else { panic!() };
        assert!(r.args.starts_with("--appendconfig "), "{}", r.args);
        let cfg = fs::read_to_string(tmp.path().join("cache/retroarch-reprise.cfg")).unwrap();
        assert!(cfg.contains("savestate_auto_load = \"true\""));
        assert!(cfg.contains("savestate_auto_save = \"true\""));
    }

    #[test]
    fn retroarch_new_game_disables_the_auto_state() {
        let tmp = tempfile::tempdir().unwrap();
        let exe = tmp.path().join("retroarch.exe");
        fs::write(
            tmp.path().join("retroarch.cfg"),
            "savestate_auto_load = \"true\"\n",
        )
        .unwrap();
        let mut t = command(&exe, "-L core.dll \"Game.sfc\"");
        t.game_path = tmp
            .path()
            .join("roms/Game.sfc")
            .to_string_lossy()
            .into_owned();
        assert!(inspect(&t, &RealDirs).is_none());
        apply(
            &mut t,
            LaunchMode::New,
            &tmp.path().join("cache"),
            &RealDirs,
        );
        let Plan::Command(r) = &t.plan else { panic!() };
        assert!(r.args.starts_with("--appendconfig "), "{}", r.args);
        let cfg = fs::read_to_string(tmp.path().join("cache/retroarch-nouvelle.cfg")).unwrap();
        assert!(cfg.contains("savestate_auto_load = \"false\""));
    }

    #[test]
    fn retroarch_continue_without_a_state_changes_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        let exe = tmp.path().join("retroarch.exe");
        let mut t = command(&exe, "-L core.dll \"Game.sfc\"");
        t.game_path = tmp
            .path()
            .join("roms/Game.sfc")
            .to_string_lossy()
            .into_owned();
        apply(
            &mut t,
            LaunchMode::Continue,
            &tmp.path().join("cache"),
            &RealDirs,
        );
        let Plan::Command(r) = &t.plan else { panic!() };
        assert_eq!(r.args, "-L core.dll \"Game.sfc\"");
    }

    #[test]
    fn pcsx2_continue_loads_the_newest_resume_state() {
        let tmp = tempfile::tempdir().unwrap();
        let exe = tmp.path().join("pcsx2-qt.exe");
        fs::write(tmp.path().join("portable.txt"), b"").unwrap();
        fs::create_dir_all(tmp.path().join("inis")).unwrap();
        fs::create_dir_all(tmp.path().join("sstates")).unwrap();
        fs::write(
            tmp.path().join("inis/PCSX2.ini"),
            "[Folders]\nSavestates = sstates\n",
        )
        .unwrap();
        let old = tmp.path().join("sstates/SLES-52585 (11111111).resume.p2s");
        let new = tmp.path().join("sstates/SLES-52585 (22222222).resume.p2s");
        fs::write(&old, b"old").unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        fs::write(&new, b"new").unwrap();
        let iso = tmp.path().join("burnout.iso");
        fs::write(
            &iso,
            ps2_iso("BOOT2 = cdrom0:\\SLES_525.85;1\r\nVER = 1.00\r\n"),
        )
        .unwrap();
        let mut t = command(&exe, "-fullscreen -state 2 -- \"burnout.iso\"");
        t.game_path = iso.to_string_lossy().into_owned();
        let info = inspect(&t, &RealDirs).unwrap();
        assert_eq!(info.emulator, "pcsx2");
        assert_eq!(Path::new(&info.file), new);
        apply(
            &mut t,
            LaunchMode::Continue,
            &tmp.path().join("cache"),
            &RealDirs,
        );
        let Plan::Command(r) = &t.plan else { panic!() };
        assert!(r.args.starts_with("-statefile \""), "{}", r.args);
        assert!(r.args.contains("22222222"));
        assert!(!r.args.contains("-state 2"), "{}", r.args);
    }

    #[test]
    fn dolphin_continue_loads_the_newest_state() {
        let tmp = tempfile::tempdir().unwrap();
        let exe = tmp.path().join("Dolphin.exe");
        fs::write(tmp.path().join("portable.txt"), b"").unwrap();
        fs::create_dir_all(tmp.path().join("User/StateSaves")).unwrap();
        fs::write(tmp.path().join("User/StateSaves/GALE01.s01"), b"old").unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        let new = tmp.path().join("User/StateSaves/GALE01.s02");
        fs::write(&new, b"new").unwrap();
        let iso = tmp.path().join("melee.iso");
        let mut b = vec![0u8; 0x40];
        b[..6].copy_from_slice(b"GALE01");
        b[0x1C..0x20].copy_from_slice(&[0xC2, 0x33, 0x9F, 0x3D]);
        fs::write(&iso, b).unwrap();
        let mut t = command(&exe, "-b -e \"melee.iso\"");
        t.game_path = iso.to_string_lossy().into_owned();
        let info = inspect(&t, &RealDirs).unwrap();
        assert_eq!(info.emulator, "dolphin");
        assert_eq!(Path::new(&info.file), new);
        apply(
            &mut t,
            LaunchMode::Continue,
            &tmp.path().join("cache"),
            &RealDirs,
        );
        let Plan::Command(r) = &t.plan else { panic!() };
        assert!(r.args.starts_with("-s \""), "{}", r.args);
        assert!(r.args.contains("GALE01.s02"));
    }

    #[test]
    fn unknown_emulators_are_left_alone() {
        let tmp = tempfile::tempdir().unwrap();
        let exe = tmp.path().join("cmd.exe");
        let mut t = command(&exe, "/C play.bat");
        t.game_path = tmp.path().join("play.bat").to_string_lossy().into_owned();
        assert!(inspect(&t, &RealDirs).is_none());
        apply(
            &mut t,
            LaunchMode::Continue,
            &tmp.path().join("cache"),
            &RealDirs,
        );
        let Plan::Command(r) = &t.plan else { panic!() };
        assert_eq!(r.args, "/C play.bat");
    }
}
