//! Dolphin's own widescreen and 60 fps codes (`Sys/GameSettings/<id>.ini` of the install),
//! enabled per game in `User/GameSettings/<id>.ini`.

use crate::games::names::{kind, Kind};
use std::path::Path;

/// `(name, kind)` of the widescreen and 60 fps codes of a `Sys/GameSettings/<id>.ini`.
pub fn codes(sys_ini: &str) -> Vec<(String, Kind)> {
    let mut in_frame = false;
    let mut out = Vec::new();
    for l in sys_ini.lines() {
        let t = l.trim();
        if t.starts_with('[') {
            in_frame = t == "[OnFrame]";
            continue;
        }
        if in_frame {
            if let Some(name) = t.strip_prefix('$') {
                if let Some(k) = kind(name) {
                    out.push((name.to_string(), k));
                }
            }
        }
    }
    out
}

pub fn parse_game_id(out: &str) -> Option<String> {
    out.lines()
        .find_map(|l| l.trim().strip_prefix("Game ID:"))
        .map(|s| s.trim().to_string())
        .filter(|s| s.len() == 6)
}

/// Game id of a disc by `DolphinTool.exe header -i <file>` (next to Dolphin), cached by the
/// caller.
pub fn game_id(dolphin_exe: &Path, game: &Path) -> Option<String> {
    let tool = dolphin_exe.with_file_name("DolphinTool.exe");
    let out = std::process::Command::new(tool)
        .args(["header", "-i"])
        .arg(game)
        .output()
        .ok()?;
    parse_game_id(&String::from_utf8_lossy(&out.stdout))
}

/// `Sys/GameSettings` of the install (portable: next to the exe), files `<id>.ini`, `<id6 minus
/// region>.ini` (first 3 or 4 characters): Dolphin merges them; GameUnite reads them in that order.
pub fn sys_inis(dolphin_exe: &Path, id: &str) -> Vec<String> {
    let dir = dolphin_exe.with_file_name("Sys").join("GameSettings");
    let mut names: Vec<&str> = Vec::new();
    for n in [Some(id), id.get(..4), id.get(..3)].into_iter().flatten() {
        if !names.contains(&n) {
            names.push(n);
        }
    }
    names
        .into_iter()
        .filter_map(|n| std::fs::read_to_string(dir.join(format!("{n}.ini"))).ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SYS: &str = "[OnFrame]\n$16:9 Widescreen\n0x80001234:dword:0x3F800000\n$60 FPS\n0x80005678:byte:0x01\n$Moon Jump\n0x1:byte:0x1\n[OnFrame_Enabled]\n";

    #[test]
    fn lists_codes_by_kind() {
        let codes = codes(SYS);
        assert_eq!(
            codes,
            vec![
                (
                    "16:9 Widescreen".to_string(),
                    crate::games::names::Kind::Widescreen
                ),
                ("60 FPS".to_string(), crate::games::names::Kind::Fps60)
            ]
        );
    }

    #[test]
    fn game_id_from_dolphin_tool_output() {
        assert_eq!(
            parse_game_id("Internal Name: Super Mario Sunshine\nGame ID: GMSE01\nRevision: 0\n")
                .as_deref(),
            Some("GMSE01")
        );
    }

    #[test]
    fn sys_inis_are_read_full_then_region_then_four() {
        let d = tempfile::tempdir().unwrap();
        let exe = d.path().join("Dolphin.exe");
        let dir = d.path().join("Sys").join("GameSettings");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("GMSE01.ini"), "full").unwrap();
        std::fs::write(dir.join("GMSE.ini"), "region").unwrap();
        std::fs::write(dir.join("GMS.ini"), "short").unwrap();
        assert_eq!(sys_inis(&exe, "GMSE01"), vec!["full", "region", "short"]);
        assert_eq!(sys_inis(&exe, "GMSE"), vec!["region", "short"]);
    }

    #[test]
    fn short_ids_do_not_panic() {
        let d = tempfile::tempdir().unwrap();
        let exe = d.path().join("Dolphin.exe");
        let dir = d.path().join("Sys").join("GameSettings");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("AB.ini"), "two").unwrap();
        assert_eq!(sys_inis(&exe, "AB"), vec!["two"]);
        assert!(sys_inis(&exe, "A").is_empty());
    }
}
