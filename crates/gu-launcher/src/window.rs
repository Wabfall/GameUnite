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
    // `--fullscreen` exists on every system; a window needs nothing.
    Rule {
        names: &["ares"],
        strip: &["--fullscreen", "--pseudofullscreen"],
        full: &["--fullscreen"],
        window: &[],
    },
    Rule {
        names: &["mgba"],
        strip: &["-f", "--fullscreen"],
        full: &["-f"],
        window: &[],
    },
    // The Mac application has no option: it opens the game in its window.
    Rule {
        names: &["sameboy"],
        strip: &["-f", "--fullscreen"],
        full: if cfg!(target_os = "macos") {
            &[]
        } else {
            &["-f"]
        },
        window: &[],
    },
    Rule {
        names: &["stella"],
        strip: &[],
        full: &["-fullscreen", "1"],
        window: &["-fullscreen", "0"],
    },
    Rule {
        names: &["openmsx"],
        strip: &[],
        full: &["-command", "\"set fullscreen on\""],
        window: &["-command", "\"set fullscreen off\""],
    },
    Rule {
        names: &["scummvm"],
        strip: &["-f", "--fullscreen", "-F", "--no-fullscreen"],
        full: &["-f"],
        window: &["-F"],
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

use crate::command::{command_line_of, escape_in_quotes, path_str, tokens};

fn matches(token: &str, option: &str) -> bool {
    token == option
        || token
            .strip_prefix(option)
            .is_some_and(|rest| rest.starts_with('='))
}

/// RetroArch takes one `--appendconfig` (files separated by `|`): ours joins an existing one.
fn append_config(toks: &mut Vec<String>, cfg: &Path) {
    let ours = escape_in_quotes(&path_str(cfg));
    let inner = |v: &str| v.trim_matches('"').to_string();
    if let Some(i) = toks.iter().position(|t| t == "--appendconfig") {
        if let Some(v) = toks.get_mut(i + 1) {
            *v = format!("\"{}|{ours}\"", inner(v));
            return;
        }
    }
    if let Some(t) = toks.iter_mut().find(|t| t.starts_with("--appendconfig=")) {
        let v = inner(&t["--appendconfig=".len()..]);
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
    r.command_line = command_line_of(&r.program, &r.args);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    /// A Windows path written in a test, with `/` outside Windows so that its file name is read
    /// the same way on every platform.
    fn native(path: &str) -> String {
        if cfg!(windows) {
            path.to_string()
        } else {
            path.replace('\\', "/")
        }
    }

    fn cmd(program: &str, args: &str) -> Resolved {
        Resolved {
            label: None,
            program: PathBuf::from(native(program)),
            args: args.into(),
            start_dir: None,
            hide_window: false,
            run_in_background: false,
            emulator: None,
            core: None,
            command_line: String::new(),
        }
    }

    const CFG: &str = r"C:\GU\cache\retroarch-fenetre.cfg";

    fn run(program: &str, args: &str, mode: WindowMode) -> String {
        let mut r = cmd(program, args);
        apply(&mut r, mode, Some(Path::new(&native(CFG))));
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
            format!(r#"--appendconfig "{}" -L "c.dll" "x.sfc""#, native(CFG))
        );
        assert_eq!(
            run(ra, r#"-L "c.dll" --appendconfig "D:\a.cfg" "x.sfc""#, W),
            format!(
                r#"-L "c.dll" --appendconfig "D:\a.cfg|{}" "x.sfc""#,
                native(CFG)
            )
        );
    }

    #[test]
    fn the_small_emulators_have_their_own_options() {
        let game = r#""D:\roms\a b.zip""#;
        let both = |exe: &str, args: &str, full: &str, window: &str| {
            assert_eq!(run(exe, args, F), full, "{exe}, full screen");
            assert_eq!(run(exe, args, W), window, "{exe}, window");
        };
        both(
            r"C:\e\ares\ares.exe",
            &format!(r#"--fullscreen --system "Nintendo 64" {game}"#),
            &format!(r#"--fullscreen --system "Nintendo 64" {game}"#),
            &format!(r#"--system "Nintendo 64" {game}"#),
        );
        both(
            r"C:\e\mgba\mGBA.exe",
            &format!("-f {game}"),
            &format!("-f {game}"),
            game,
        );
        both(
            r"C:\e\stella\Stella.exe",
            game,
            &format!("-fullscreen 1 {game}"),
            &format!("-fullscreen 0 {game}"),
        );
        both(
            r"C:\e\openmsx\openmsx.exe",
            &format!("-machine C-BIOS_MSX2+ {game}"),
            &format!(r#"-command "set fullscreen on" -machine C-BIOS_MSX2+ {game}"#),
            &format!(r#"-command "set fullscreen off" -machine C-BIOS_MSX2+ {game}"#),
        );
        both(r"C:\e\scummvm\scummvm.exe", "queen", "-f queen", "-F queen");
        let sameboy = run(r"C:\e\sameboy\sameboy.exe", game, F);
        let expected = if cfg!(target_os = "macos") {
            game.to_string()
        } else {
            format!("-f {game}")
        };
        assert_eq!(sameboy, expected);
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
        assert_eq!(
            r.command_line,
            format!(r#""{}" -g "x.wux""#, native(r"C:\Cemu\Cemu.exe"))
        );
        assert!(!apply(&mut r, W, None));
    }
}
