//! Full screen or window for an emulator, by the options of its command line.
//!
//! The emulator is told by the start of its executable name (lower case). Options of the
//! other mode already in the command (`-f` of ES-DE's Eden, Cemu…) are removed first, then
//! those of the chosen mode are put right after the program. An emulator that has no option
//! for a window (Eden, Cemu, Azahar, RPCS3, xemu…) only loses its full-screen option: its own
//! setting decides then. An emulator missing from the table is left as is.

use crate::Resolved;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowMode {
    Fullscreen,
    Windowed,
}

struct Rule {
    /// Starts of executable names, lower case.
    names: &'static [&'static str],
    /// Options removed whatever the mode (also as `<option>=…`).
    strip: &'static [&'static str],
    full: &'static [&'static str],
    window: &'static [&'static str],
}

const RULES: &[Rule] = &[
    // Window: `--appendconfig` with `video_fullscreen = "false"` (no option for it).
    Rule {
        names: &["retroarch"],
        strip: &["-f", "--fullscreen"],
        full: &["-f"],
        window: &[],
    },
    Rule {
        names: &["dolphin"],
        strip: &[],
        full: &["-C", "Dolphin.Display.Fullscreen=True"],
        window: &["-C", "Dolphin.Display.Fullscreen=False"],
    },
    Rule {
        names: &["pcsx2", "duckstation"],
        strip: &["-fullscreen", "-nofullscreen"],
        full: &["-fullscreen"],
        window: &["-nofullscreen"],
    },
    Rule {
        names: &["ppsspp"],
        strip: &["--fullscreen", "--windowed"],
        full: &["--fullscreen"],
        window: &["--windowed"],
    },
    Rule {
        names: &[
            "eden", "yuzu", "suyu", "citron", "sudachi", "torzu", "azahar", "citra", "lime3ds",
            "cemu", "melonds",
        ],
        strip: &["-f", "--fullscreen"],
        full: &["-f"],
        window: &[],
    },
    Rule {
        names: &["ryujinx"],
        strip: &["-f", "--fullscreen"],
        full: &["--fullscreen"],
        window: &[],
    },
    Rule {
        names: &["rpcs3"],
        strip: &["--fullscreen"],
        full: &["--fullscreen"],
        window: &[],
    },
    Rule {
        names: &["xemu"],
        strip: &["-full-screen"],
        full: &["-full-screen"],
        window: &[],
    },
    Rule {
        names: &["xenia"],
        strip: &["--fullscreen"],
        full: &["--fullscreen=true"],
        window: &["--fullscreen=false"],
    },
    Rule {
        names: &["vita3k"],
        strip: &["-F", "--fullscreen"],
        full: &["-F"],
        window: &[],
    },
    Rule {
        names: &["mame"],
        strip: &["-window", "-nowindow", "-w", "-now"],
        full: &["-nowindow"],
        window: &["-window"],
    },
];

/// Content of the file RetroArch appends to its configuration for a window.
pub const RETROARCH_WINDOW_CFG: &str = "video_fullscreen = \"false\"\n";

fn rule_for(program: &Path) -> Option<&'static Rule> {
    let stem = program.file_stem()?.to_string_lossy().to_lowercase();
    RULES
        .iter()
        .find(|r| r.names.iter().any(|n| stem.starts_with(n)))
}

/// Whether GameUnite knows how to put this emulator in full screen.
pub fn knows(program: &Path) -> bool {
    rule_for(program).is_some()
}

/// Splits on spaces outside double quotes; quotes stay in the tokens.
fn tokens(args: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    for c in args.chars() {
        if c == '"' {
            in_quotes = !in_quotes;
        }
        if c == ' ' && !in_quotes {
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

fn matches(token: &str, option: &str) -> bool {
    token == option
        || token
            .strip_prefix(option)
            .is_some_and(|rest| rest.starts_with('='))
}

/// RetroArch takes one `--appendconfig` (files separated by `|`): ours joins an existing one.
fn append_config(toks: &mut Vec<String>, cfg: &Path) {
    let ours = cfg.to_string_lossy().replace('/', "\\");
    if let Some(i) = toks.iter().position(|t| t == "--appendconfig") {
        if let Some(v) = toks.get_mut(i + 1) {
            *v = format!("\"{}|{ours}\"", v.trim_matches('"'));
            return;
        }
    }
    if let Some(t) = toks.iter_mut().find(|t| t.starts_with("--appendconfig=")) {
        let v = t["--appendconfig=".len()..].trim_matches('"').to_string();
        *t = format!("--appendconfig=\"{v}|{ours}\"");
        return;
    }
    toks.insert(0, format!("\"{ours}\""));
    toks.insert(0, "--appendconfig".into());
}

/// Puts the emulator of `r` in `mode`. `retroarch_cfg`: a file holding
/// [`RETROARCH_WINDOW_CFG`], used for a RetroArch window. Returns whether the command changed.
pub fn apply(r: &mut Resolved, mode: WindowMode, retroarch_cfg: Option<&Path>) -> bool {
    let Some(rule) = rule_for(&r.program) else {
        return false;
    };
    let mut toks: Vec<String> = tokens(&r.args)
        .into_iter()
        .filter(|t| !rule.strip.iter().any(|o| matches(t, o)))
        .collect();
    let add = match mode {
        WindowMode::Fullscreen => rule.full,
        WindowMode::Windowed => rule.window,
    };
    for (i, o) in add.iter().enumerate() {
        toks.insert(i, (*o).to_string());
    }
    if mode == WindowMode::Windowed && rule.names.contains(&"retroarch") {
        if let Some(cfg) = retroarch_cfg {
            append_config(&mut toks, cfg);
        }
    }
    let args = toks.join(" ");
    if args == r.args {
        return false;
    }
    r.args = args;
    let program = r.program.to_string_lossy().replace('/', "\\");
    r.command_line = if r.args.is_empty() {
        format!("\"{program}\"")
    } else {
        format!("\"{program}\" {}", r.args)
    };
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn cmd(program: &str, args: &str) -> Resolved {
        Resolved {
            label: None,
            program: PathBuf::from(program),
            args: args.into(),
            start_dir: None,
            hide_window: false,
            run_in_background: false,
            emulator: None,
            core: None,
            command_line: String::new(),
        }
    }

    fn run(program: &str, args: &str, mode: WindowMode) -> String {
        let mut r = cmd(program, args);
        apply(
            &mut r,
            mode,
            Some(Path::new(r"C:\GU\cache\retroarch-fenetre.cfg")),
        );
        r.args
    }

    use WindowMode::{Fullscreen as F, Windowed as W};

    #[test]
    fn eden_keeps_or_loses_its_option() {
        let e = r"C:\scoop\apps\eden\current\eden.exe";
        assert_eq!(
            run(e, r#"-f -g "D:\roms\switch\a b.nsp""#, F),
            r#"-f -g "D:\roms\switch\a b.nsp""#
        );
        assert_eq!(
            run(e, r#"-g "D:\roms\switch\a b.nsp""#, F),
            r#"-f -g "D:\roms\switch\a b.nsp""#
        );
        assert_eq!(
            run(e, r#"-f -g "D:\roms\switch\a -f.nsp""#, W),
            r#"-g "D:\roms\switch\a -f.nsp""#
        );
    }

    #[test]
    fn options_of_both_modes() {
        let p = r"C:\scoop\apps\pcsx2\current\pcsx2-qt.exe";
        assert_eq!(
            run(p, r#"-batch "x.chd""#, F),
            r#"-fullscreen -batch "x.chd""#
        );
        assert_eq!(
            run(p, r#"-fullscreen -batch "x.chd""#, W),
            r#"-nofullscreen -batch "x.chd""#
        );
        let d = r"C:\Dolphin\Dolphin.exe";
        assert_eq!(
            run(d, r#"-b -e "x.rvz""#, W),
            r#"-C Dolphin.Display.Fullscreen=False -b -e "x.rvz""#
        );
        let x = r"C:\xenia\xenia_canary.exe";
        assert_eq!(
            run(x, r#"--fullscreen=false "x.iso""#, F),
            r#"--fullscreen=true "x.iso""#
        );
    }

    #[test]
    fn retroarch_window_appends_a_config() {
        let ra = r"C:\RetroArch\retroarch.exe";
        assert_eq!(
            run(ra, r#"-L "c.dll" "x.sfc""#, F),
            r#"-f -L "c.dll" "x.sfc""#
        );
        assert_eq!(
            run(ra, r#"-f -L "c.dll" "x.sfc""#, W),
            r#"--appendconfig "C:\GU\cache\retroarch-fenetre.cfg" -L "c.dll" "x.sfc""#
        );
        assert_eq!(
            run(ra, r#"-L "c.dll" --appendconfig "D:\a.cfg" "x.sfc""#, W),
            r#"-L "c.dll" --appendconfig "D:\a.cfg|C:\GU\cache\retroarch-fenetre.cfg" "x.sfc""#
        );
    }

    #[test]
    fn unknown_programs_are_left_alone() {
        let mut r = cmd(r"D:\Games\roms\windows\jeu.bat", "-f");
        assert!(!apply(&mut r, W, None));
        assert_eq!(r.args, "-f");
        assert!(!knows(Path::new("cmd.exe")));
    }

    #[test]
    fn command_line_follows() {
        let mut r = cmd(r"C:\Cemu\Cemu.exe", r#"-f -g "x.wux""#);
        assert!(apply(&mut r, W, None));
        assert_eq!(r.command_line, r#""C:\Cemu\Cemu.exe" -g "x.wux""#);
        assert!(!apply(&mut r, W, None));
    }
}
