//! Choosing the launch command and replacing ES-DE variables.

use crate::find::{find_core, find_emulator, Found};
use crate::{HostEnv, LaunchError};
use gu_esde::find_rules::FindRules;
use gu_esde::systems::{CommandDef, SystemDef};
use regex::Regex;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

static RE_EMU: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"%EMULATOR_([A-Za-z0-9_\-!]+)%").unwrap());
static RE_CORE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"%CORE_([A-Za-z0-9_\-!]+)%[\\/]([^\s"]+)"#).unwrap());
static RE_START: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"%STARTDIR%=("[^"]*"|\S+)"#).unwrap());
static RE_INJECT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"%INJECT%=("[^"]*"|\S+)"#).unwrap());
static RE_VAR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"%[A-Za-z0-9_\-!]+%").unwrap());

const KNOWN: [&str; 11] = [
    "%ROM%",
    "%ROMRAW%",
    "%ROMPATH%",
    "%BASENAME%",
    "%FILENAME%",
    "%GAMEDIR%",
    "%GAMEDIRRAW%",
    "%GAMEENTRYDIR%",
    "%EMUDIR%",
    "%ESPATH%",
    // Left as is: RPCS3 reads `%RPCS3_GAMEID%:<serial>` itself.
    "%RPCS3_GAMEID%",
];
/// Stands for the `%INJECT%` token until paths are substituted (injected text may contain `%`).
const INJECT_MARK: &str = "\u{1}INJECT\u{1}";

pub struct LaunchContext<'a> {
    /// `%ROMPATH%`
    pub rom_root: &'a Path,
    /// The system's ROM folder.
    pub system_dir: &'a Path,
    /// Game path relative to `system_dir`, `/` separators.
    pub game_path: &'a str,
    /// The gamelist entry when it is a folder (folder game, `<folderlink>`): `%GAMEENTRYDIR%`.
    pub entry_dir: Option<&'a Path>,
    /// `%ESPATH%`, the ES-DE install folder.
    pub espath: Option<&'a Path>,
    pub rules: &'a FindRules,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Resolved {
    pub label: Option<String>,
    pub program: PathBuf,
    /// Raw Windows command line after the program.
    pub args: String,
    pub start_dir: Option<PathBuf>,
    pub hide_window: bool,
    pub run_in_background: bool,
    pub emulator: Option<Found>,
    pub core: Option<PathBuf>,
    /// The full command, for display.
    pub command_line: String,
}

/// First label of `prefs` that the system has, else its first command. Callers pass, in order:
/// GameUnite's game choice, ES-DE's `<altemulator>`, GameUnite's system choice,
/// ES-DE's `<alternativeEmulator>`.
pub fn choose_command<'s>(
    sys: &'s SystemDef,
    prefs: &[Option<&str>],
) -> Result<&'s CommandDef, LaunchError> {
    let first = sys
        .commands
        .first()
        .ok_or_else(|| LaunchError::NoCommand(sys.name.clone()))?;
    for label in prefs.iter().flatten() {
        if let Some(c) = sys
            .commands
            .iter()
            .find(|c| c.label.as_deref() == Some(*label))
        {
            return Ok(c);
        }
    }
    Ok(first)
}

/// A path as it is written in a command line: `\\` separators on Windows, as is elsewhere.
pub fn path_str(p: &Path) -> String {
    #[cfg(windows)]
    {
        p.to_string_lossy().replace('/', "\\")
    }
    #[cfg(not(windows))]
    {
        p.to_string_lossy().into_owned()
    }
}

/// `s` between double quotes. Outside Windows the arguments are split like a POSIX shell
/// (`shell_words`), so `\\` and `"` inside are escaped; `$` and `` ` `` too, to read the same
/// in a real shell (scripts, the command shown to the user).
pub fn quote(s: &str) -> String {
    format!("\"{}\"", escape_in_quotes(s))
}

/// `s` escaped to sit inside double quotes (nothing to do on Windows).
pub fn escape_in_quotes(s: &str) -> String {
    if cfg!(windows) {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if matches!(c, '\\' | '"' | '$' | '`') {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// Whether byte `pos` of `line` is inside double quotes, reading `\\x` as an escaped character
/// outside Windows (POSIX rules of `shell_words`).
fn inside_quotes(line: &str, pos: usize) -> bool {
    let mut quoted = false;
    let mut escaped = false;
    for c in line[..pos].chars() {
        if escaped {
            escaped = false;
        } else if c == '\\' && !cfg!(windows) {
            escaped = true;
        } else if c == '"' {
            quoted = !quoted;
        }
    }
    quoted
}

/// Replaces every `var` of `line` with `value`. On Windows, `quoted` values get double quotes
/// and the others are inserted as is (ES-DE's Windows behaviour). Elsewhere every value is
/// escaped for where it lands: inside a quoted argument it is escaped, outside it gets its own
/// quotes, so a path with spaces, quotes or `$` stays one argument after `shell_words`
/// (`"%GAMEDIRRAW%;%ROMPATH%/x"` and `%GAMEDIR%\;%ROMPATH%/x` both work).
fn put(line: &str, var: &str, value: &str, quoted: bool) -> String {
    if cfg!(windows) {
        return line.replace(
            var,
            &if quoted {
                quote(value)
            } else {
                value.to_string()
            },
        );
    }
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(i) = rest.find(var) {
        out.push_str(&rest[..i]);
        let inside = inside_quotes(&out, out.len());
        if inside {
            out.push_str(&escape_in_quotes(value));
        } else {
            out.push_str(&quote(value));
        }
        rest = &rest[i + var.len()..];
    }
    out.push_str(rest);
    out
}

/// Expands a leading `~` with the home folder (macOS and Linux `%STARTDIR%=~/.mame`).
fn expand_home(path: &str, home: Option<&Path>) -> PathBuf {
    match (path.strip_prefix('~'), home) {
        (Some(rest), Some(home)) if rest.is_empty() || rest.starts_with('/') => {
            home.join(rest.trim_start_matches('/'))
        }
        _ => PathBuf::from(path),
    }
}

/// The path of a `%STARTDIR%=` or `%INJECT%=` value once substituted: its quotes and escapes
/// removed, `~` expanded.
fn start_dir_of(value: &str, home: Option<&Path>) -> PathBuf {
    if cfg!(windows) {
        return PathBuf::from(value.trim().trim_matches('"'));
    }
    let value = value.trim();
    let unquoted = shell_words::split(value)
        .ok()
        .filter(|w| w.len() == 1)
        .and_then(|mut w| w.pop())
        .unwrap_or_else(|| value.trim_matches('"').to_string());
    expand_home(&unquoted, home)
}

fn take_flag(t: &mut String, flag: &str) -> bool {
    let found = t.contains(flag);
    if found {
        *t = t.replace(flag, "");
    }
    found
}

/// Collapses runs of spaces outside double quotes (left by removed flags) and trims.
/// Spaces inside quoted paths are kept: some ROM names have two in a row.
fn collapse_spaces(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_quotes = false;
    let mut prev_space = false;
    let mut escaped = false;
    for c in s.trim().chars() {
        if escaped {
            escaped = false;
            out.push(c);
            prev_space = false;
            continue;
        }
        if c == '\\' && !cfg!(windows) {
            escaped = true;
        } else if c == '"' {
            in_quotes = !in_quotes;
        }
        let space = c == ' ' && !in_quotes;
        if !(space && prev_space) {
            out.push(c);
        }
        prev_space = space;
    }
    out
}

/// The full command shown to the user and written in the logs: the program quoted, then its
/// arguments.
pub fn command_line_of(program: &Path, args: &str) -> String {
    let program = quote(&path_str(program));
    if args.is_empty() {
        program
    } else {
        format!("{program} {args}")
    }
}

/// Splits arguments on spaces outside double quotes; quotes and escapes stay in the tokens, so
/// joining them with spaces gives the line back. Outside Windows `\\x` is one escaped character.
pub fn tokens(args: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    let mut escaped = false;
    for c in args.chars() {
        if escaped {
            escaped = false;
            cur.push(c);
            continue;
        }
        if c == '\\' && !cfg!(windows) {
            escaped = true;
        } else if c == '"' {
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

/// The program (first word, quotes and escapes removed) and the rest of the line.
fn split_program(cmd: &str) -> Result<(String, String), LaunchError> {
    let s = cmd.trim_start();
    if !cfg!(windows) {
        let mut program = String::new();
        let mut quoted = false;
        let mut chars = s.char_indices();
        let mut end = s.len();
        while let Some((i, c)) = chars.next() {
            match c {
                '\\' => {
                    if let Some((_, next)) = chars.next() {
                        if quoted && !matches!(next, '\\' | '"' | '$' | '`') {
                            program.push('\\');
                        }
                        program.push(next);
                    }
                }
                '"' => quoted = !quoted,
                c if c.is_whitespace() && !quoted => {
                    end = i;
                    break;
                }
                c => program.push(c),
            }
        }
        if program.is_empty() {
            return Err(LaunchError::EmptyCommand);
        }
        return Ok((program, s[end..].trim().to_string()));
    }
    if let Some(rest) = s.strip_prefix('"') {
        let end = rest.find('"').ok_or(LaunchError::EmptyCommand)?;
        return Ok((rest[..end].to_string(), rest[end + 1..].trim().to_string()));
    }
    let end = s.find(char::is_whitespace).unwrap_or(s.len());
    if end == 0 {
        return Err(LaunchError::EmptyCommand);
    }
    Ok((s[..end].to_string(), s[end..].trim().to_string()))
}

/// A core RetroArch cannot load: no architecture in common with what the emulator runs as.
/// Unreadable files (tests, a missing header) are not checked.
fn check_core_arch(emulator: &Path, core: &Path) -> Result<(), LaunchError> {
    use crate::macho::{archs, runs_as};
    let exe = crate::spawn::bundle_executable(emulator).unwrap_or_else(|| emulator.to_path_buf());
    let (Some(e), Some(c)) = (archs(&exe), archs(core)) else {
        return Ok(());
    };
    let Some(runs) = runs_as(&e) else {
        return Ok(());
    };
    if c.contains(&runs) {
        return Ok(());
    }
    let names =
        |v: &[crate::macho::Arch]| v.iter().map(|a| a.name()).collect::<Vec<_>>().join(" + ");
    Err(LaunchError::CoreArchitecture {
        file: core
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
        core: names(&c),
        emulator: exe
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
        runs: runs.name(),
    })
}

/// A game file that the system opens rather than a script: an application bundle on macOS.
fn is_shortcut(rom: &Path) -> bool {
    cfg!(target_os = "macos")
        && rom
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("app"))
}

pub fn resolve(
    template: &str,
    ctx: &LaunchContext,
    env: &dyn HostEnv,
) -> Result<Resolved, LaunchError> {
    let mut t = template.to_string();
    let hide_window = take_flag(&mut t, "%HIDEWINDOW%");
    let run_in_background = take_flag(&mut t, "%RUNINBACKGROUND%");
    let escape = take_flag(&mut t, "%ESCAPESPECIALS%") && cfg!(windows);
    let shortcuts = take_flag(&mut t, "%ENABLESHORTCUTS%");

    let mut inject_raw = None;
    if let Some(c) = RE_INJECT.captures(&t) {
        let whole = c[0].to_string();
        inject_raw = Some(c[1].trim_matches('"').to_string());
        t = t.replacen(&whole, INJECT_MARK, 1);
    }

    let mut start_raw = None;
    if let Some(c) = RE_START.captures(&t) {
        let whole = c[0].to_string();
        start_raw = Some(c[1].to_string());
        t = t.replacen(&whole, "", 1);
    }

    let mut emulator = None;
    if let Some(c) = RE_EMU.captures(&t) {
        let whole = c[0].to_string();
        let found = find_emulator(ctx.rules, &c[1], ctx.espath, env)?;
        let program = match found.args.as_deref() {
            Some(args) if !args.trim().is_empty() => {
                format!("{} {}", quote(&path_str(&found.path)), args)
            }
            _ => quote(&path_str(&found.path)),
        };
        t = t.replacen(&whole, &program, 1);
        emulator = Some(found);
    }

    let mut core = None;
    if let Some(c) = RE_CORE.captures(&t) {
        let whole = c[0].to_string();
        let emu = emulator
            .as_ref()
            .ok_or(LaunchError::NeedsEmulator("%CORE_…%"))?;
        let path = find_core(ctx.rules, &c[1], &emu.path, &c[2], ctx.espath, env)?;
        if cfg!(target_os = "macos") {
            check_core_arch(&emu.path, &path)?;
        }
        t = t.replacen(&whole, &quote(&path_str(&path)), 1);
        core = Some(path);
    }

    // Check variables before inserting paths, which may contain `%`.
    for m in RE_VAR.find_iter(&t) {
        if !KNOWN.contains(&m.as_str()) {
            return Err(LaunchError::UnknownVariable(m.as_str().to_string()));
        }
    }
    if let Some(raw) = &start_raw {
        if let Some(m) = RE_VAR.find_iter(raw).find(|m| !KNOWN.contains(&m.as_str())) {
            return Err(LaunchError::UnknownVariable(m.as_str().to_string()));
        }
    }

    let rom = ctx.system_dir.join(ctx.game_path);
    let rom_s = path_str(&rom);
    // With `%ESCAPESPECIALS%` the command goes through `cmd /C`, which strips the outer
    // pair of quotes: the path is quoted twice and left unescaped.
    let rom_cmd = if escape {
        format!("\"\"{rom_s}\"\"")
    } else {
        quote(&rom_s)
    };
    let game_dir = rom.parent().map(path_str).unwrap_or_default();
    let entry_dir = ctx
        .entry_dir
        .map(path_str)
        .unwrap_or_else(|| game_dir.clone());
    let base = rom
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let file = rom
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let emu_dir = emulator
        .as_ref()
        .and_then(|f| f.path.parent())
        .map(path_str);

    let subst = |s: &str| -> Result<String, LaunchError> {
        let mut out = s.to_string();
        if out.contains("%EMUDIR%") {
            let d = emu_dir
                .as_ref()
                .ok_or(LaunchError::NeedsEmulator("%EMUDIR%"))?;
            out = put(&out, "%EMUDIR%", d, true);
        }
        if out.contains("%ESPATH%") {
            let p = ctx.espath.ok_or(LaunchError::MissingEsPath)?;
            out = put(&out, "%ESPATH%", &path_str(p), false);
        }
        out = put(&out, "%ROMPATH%", &path_str(ctx.rom_root), false);
        out = put(&out, "%GAMEDIRRAW%", &game_dir, false);
        out = put(&out, "%GAMEENTRYDIR%", &entry_dir, true);
        out = put(&out, "%GAMEDIR%", &game_dir, true);
        out = put(&out, "%BASENAME%", &base, false);
        out = put(&out, "%FILENAME%", &file, false);
        out = put(&out, "%ROMRAW%", &rom_s, false);
        if cfg!(windows) {
            out = out.replace("%ROM%", &rom_cmd);
        } else {
            out = put(&out, "%ROM%", &rom_s, true);
        }
        Ok(out)
    };

    let mut line = subst(&t)?;
    if line.contains(INJECT_MARK) {
        let injected = match &inject_raw {
            Some(raw) => {
                let name = start_dir_of(&subst(raw)?, None);
                std::fs::read_to_string(rom.parent().unwrap_or(Path::new("")).join(&name))
                    .map(|c| c.split_whitespace().collect::<Vec<_>>().join(" "))
                    .unwrap_or_default()
            }
            None => String::new(),
        };
        line = line.replace(INJECT_MARK, &injected);
    }
    let mut command_line = collapse_spaces(&line);
    if shortcuts && is_shortcut(&rom) {
        // ES-DE's `%ENABLESHORTCUTS%`: a shortcut in the ROM folder (an `.app` bundle on macOS)
        // is opened by the system instead of being run by the shell. `open -W` waits for it to
        // quit, so play time and the return to GameUnite work.
        command_line = format!("open -W -a {}", quote(&rom_s));
    }
    let (program, args) = split_program(&command_line)?;
    let home = env.home();
    let start_dir = match start_raw {
        Some(raw) => Some(start_dir_of(&subst(&raw)?, home.as_deref())),
        None => None,
    };
    Ok(Resolved {
        label: None,
        program: PathBuf::from(program),
        args,
        start_dir,
        hide_window,
        run_in_background,
        emulator,
        core,
        command_line,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::find::tests::{FakeEnv, RULES};
    use gu_esde::find_rules::parse_find_rules;
    use gu_esde::systems::{CommandDef, SystemDef};

    fn ctx<'a>(rules: &'a FindRules, game: &'a str) -> LaunchContext<'a> {
        LaunchContext {
            rom_root: Path::new(r"D:\roms"),
            system_dir: Path::new(r"D:\roms\snes"),
            game_path: game,
            entry_dir: None,
            espath: Some(Path::new(r"C:\ES")),
            rules,
        }
    }

    fn env() -> FakeEnv {
        let mut e = FakeEnv::with_files(&[
            r"C:\ES\Emulators\RetroArch\retroarch.exe",
            r"C:\ES\Emulators\RetroArch\cores\snes9x_libretro.dll",
            r"C:\Windows\System32\cmd.exe",
        ]);
        e.path_dirs.push(PathBuf::from(r"C:\Windows\System32"));
        e
    }

    // Windows paths and `cmd.exe`: the POSIX counterparts are in `unix_tests`.
    #[cfg(windows)]
    #[test]
    fn retroarch_command() {
        let rules = parse_find_rules(RULES).unwrap();
        let r = resolve(
            r"%EMULATOR_RETROARCH% -L %CORE_RETROARCH%\snes9x_libretro.dll %ROM%",
            &ctx(&rules, "sub/Super Metroid (Europe).zip"),
            &env(),
        )
        .unwrap();
        assert_eq!(
            r.program,
            Path::new(r"C:\ES\Emulators\RetroArch\retroarch.exe")
        );
        assert_eq!(
            r.args,
            r#"-L "C:\ES\Emulators\RetroArch\cores\snes9x_libretro.dll" "D:\roms\snes\sub\Super Metroid (Europe).zip""#
        );
        assert!(!r.hide_window);
        assert!(r.emulator.unwrap().rule.starts_with("staticpath"));
    }

    // Windows paths and `cmd.exe`: the POSIX counterparts are in `unix_tests`.
    #[cfg(windows)]
    #[test]
    fn flags_startdir_and_escaping() {
        let rules = parse_find_rules(RULES).unwrap();
        let r = resolve(
            "%HIDEWINDOW% %ESCAPESPECIALS% %STARTDIR%=%GAMEDIR% %EMULATOR_OS-SHELL% /C %ROM% %BASENAME% %FILENAME% %ROMRAW%",
            &ctx(&rules, "Tom & Jerry.lnk"),
            &env(),
        )
        .unwrap();
        assert!(r.hide_window);
        assert_eq!(r.program, Path::new(r"C:\Windows\System32\cmd.exe"));
        assert_eq!(
            r.args,
            r#"/C ""D:\roms\snes\Tom & Jerry.lnk"" Tom & Jerry Tom & Jerry.lnk D:\roms\snes\Tom & Jerry.lnk"#
        );
        assert_eq!(r.start_dir, Some(PathBuf::from(r"D:\roms\snes")));
    }

    #[test]
    fn unknown_variables_fail() {
        let rules = parse_find_rules(RULES).unwrap();
        let e = env();
        assert!(
            matches!(resolve("%EMULATOR_RETROARCH% %FOO%", &ctx(&rules, "a.zip"), &e), Err(LaunchError::UnknownVariable(v)) if v == "%FOO%")
        );
        assert!(matches!(
            resolve("%EMULATOR_NOPE% %ROM%", &ctx(&rules, "a.zip"), &e),
            Err(LaunchError::NoRuleForEmulator(_))
        ));
        assert!(matches!(
            resolve(r"x.exe %CORE_RETROARCH%\a.dll", &ctx(&rules, "a.zip"), &e),
            Err(LaunchError::NeedsEmulator(_))
        ));
    }

    #[test]
    fn rpcs3_game_id_stays_for_rpcs3() {
        let rules = parse_find_rules(RULES).unwrap();
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(tmp.path().join("Demon's Souls.ps3"), "BLUS30443\r\n").unwrap();
        let c = LaunchContext {
            rom_root: tmp.path(),
            system_dir: tmp.path(),
            game_path: "Demon's Souls.ps3",
            entry_dir: None,
            espath: Some(Path::new(r"C:\ES")),
            rules: &rules,
        };
        let r = resolve(
            "%EMULATOR_RETROARCH% --no-gui %RPCS3_GAMEID%:%INJECT%=%BASENAME%.ps3",
            &c,
            &env(),
        )
        .unwrap();
        assert_eq!(r.args, "--no-gui %RPCS3_GAMEID%:BLUS30443");
    }

    // Windows paths and `cmd.exe`: the POSIX counterparts are in `unix_tests`.
    #[cfg(windows)]
    #[test]
    fn game_entry_dir_is_the_folder_of_a_folder_game() {
        let rules = parse_find_rules(RULES).unwrap();
        let t = "%STARTDIR%=%GAMEENTRYDIR% %EMULATOR_RETROARCH% %ROM%";
        let folder = PathBuf::from(r"D:\roms\snes\Mario Party 10");
        let c = LaunchContext {
            game_path: "Mario Party 10/code/x.rpx",
            entry_dir: Some(&folder),
            ..ctx(&rules, "")
        };
        let r = resolve(t, &c, &env()).unwrap();
        assert_eq!(r.start_dir, Some(folder.clone()));
        let r = resolve(t, &ctx(&rules, "sub/a.zip"), &env()).unwrap();
        assert_eq!(r.start_dir, Some(PathBuf::from(r"D:\roms\snes\sub")));
    }

    // Windows paths and `cmd.exe`: the POSIX counterparts are in `unix_tests`.
    #[cfg(windows)]
    #[test]
    fn double_spaces_inside_quotes_are_kept() {
        let rules = parse_find_rules(RULES).unwrap();
        let r = resolve(
            "%HIDEWINDOW%  %EMULATOR_RETROARCH%   %ROM%",
            &ctx(&rules, "A  B.zip"),
            &env(),
        )
        .unwrap();
        assert_eq!(r.args, r#""D:\roms\snes\A  B.zip""#);
    }

    // Windows paths and `cmd.exe`: the POSIX counterparts are in `unix_tests`.
    #[cfg(windows)]
    #[test]
    fn rom_path_with_percent_is_not_a_variable() {
        let rules = parse_find_rules(RULES).unwrap();
        let r = resolve(
            "%EMULATOR_RETROARCH% %ROM%",
            &ctx(&rules, "100%Fun%.zip"),
            &env(),
        )
        .unwrap();
        assert_eq!(r.args, r#""D:\roms\snes\100%Fun%.zip""#);
    }

    #[test]
    fn choose_command_takes_the_first_known_label() {
        let cmd = |l: &str| CommandDef {
            label: Some(l.into()),
            template: l.into(),
        };
        let sys = SystemDef {
            name: "psx".into(),
            full_name: "PlayStation".into(),
            path: String::new(),
            extensions: vec![],
            commands: vec![cmd("Beetle PSX"), cmd("Beetle PSX HW"), cmd("DuckStation")],
            platforms: vec![],
        };
        let pick = |prefs: &[Option<&str>]| choose_command(&sys, prefs).unwrap().template.clone();
        assert_eq!(pick(&[]), "Beetle PSX");
        assert_eq!(
            pick(&[None, None, None, Some("Beetle PSX HW")]),
            "Beetle PSX HW"
        );
        assert_eq!(
            pick(&[Some("DuckStation"), Some("Beetle PSX HW")]),
            "DuckStation"
        );
        assert_eq!(
            pick(&[Some("Gone"), None, Some("Beetle PSX HW")]),
            "Beetle PSX HW",
            "unknown labels are skipped"
        );
        let empty = SystemDef {
            commands: vec![],
            ..sys.clone()
        };
        assert!(matches!(
            choose_command(&empty, &[]),
            Err(LaunchError::NoCommand(_))
        ));
    }

    #[test]
    fn inject_reads_the_commands_file_next_to_the_game() {
        let rules = parse_find_rules(RULES).unwrap();
        let tmp = tempfile::tempdir().unwrap();
        let sys = tmp.path().join("xbox360");
        std::fs::create_dir_all(&sys).unwrap();
        std::fs::write(sys.join("Halo 3.commands"), "  --a=1\r\n--b  \n").unwrap();
        let c = LaunchContext {
            rom_root: tmp.path(),
            system_dir: &sys,
            game_path: "Halo 3.iso",
            entry_dir: None,
            espath: Some(Path::new(r"C:\ES")),
            rules: &rules,
        };
        let t = "%EMULATOR_RETROARCH% %INJECT%=%BASENAME%.commands %ROM%";
        let r = resolve(t, &c, &env()).unwrap();
        assert!(r.args.starts_with("--a=1 --b \""), "{}", r.args);
        let c2 = LaunchContext {
            game_path: "Other.iso",
            ..c
        };
        let r = resolve(t, &c2, &env()).unwrap();
        assert!(r.args.starts_with('"'), "token dropped: {}", r.args);
    }

    #[cfg(unix)]
    #[test]
    fn posix_paths_keep_their_separator() {
        let rules = parse_find_rules(
            r#"<ruleList><emulator name="RETROARCH"><rule type="staticpath"><entry>/opt/ra/retroarch</entry></rule></emulator></ruleList>"#,
        )
        .unwrap();
        let env = FakeEnv::with_files(&["/opt/ra/retroarch"]);
        let c = LaunchContext {
            rom_root: Path::new("/home/u/ROMs"),
            system_dir: Path::new("/home/u/ROMs/snes"),
            game_path: "Super Metroid.sfc",
            entry_dir: None,
            espath: None,
            rules: &rules,
        };
        let r = resolve("%EMULATOR_RETROARCH% %ROM%", &c, &env).unwrap();
        assert_eq!(r.program, Path::new("/opt/ra/retroarch"));
        assert_eq!(r.args, "\"/home/u/ROMs/snes/Super Metroid.sfc\"");
    }

    #[cfg(unix)]
    #[test]
    fn flatpak_entry_arguments_follow_the_program() {
        let rules = parse_find_rules(
            r#"<ruleList><emulator name="MEDNAFEN"><rule type="staticpath">
              <entry>/var/lib/flatpak/exports/bin/com.github.AmatCoder.mednaffe|flatpak run --command=mednafen com.github.AmatCoder.mednaffe</entry>
            </rule></emulator></ruleList>"#,
        )
        .unwrap();
        let env =
            FakeEnv::with_files(&["/var/lib/flatpak/exports/bin/com.github.AmatCoder.mednaffe"]);
        let c = LaunchContext {
            rom_root: Path::new("/home/u/ROMs"),
            system_dir: Path::new("/home/u/ROMs/snes"),
            game_path: "a.sfc",
            entry_dir: None,
            espath: None,
            rules: &rules,
        };
        let r = resolve("%EMULATOR_MEDNAFEN% %ROM%", &c, &env).unwrap();
        assert_eq!(
            r.program,
            Path::new("/var/lib/flatpak/exports/bin/com.github.AmatCoder.mednaffe")
        );
        assert_eq!(
            r.args,
            "flatpak run --command=mednafen com.github.AmatCoder.mednaffe \"/home/u/ROMs/snes/a.sfc\""
        );
    }

    #[test]
    fn bang_in_names_is_accepted() {
        let rules = parse_find_rules(
            r#"<ruleList><emulator name="PLAY!"><rule type="staticpath"><entry>C:\P\play.exe</entry></rule></emulator></ruleList>"#,
        )
        .unwrap();
        let e = FakeEnv::with_files(&[r"C:\P\play.exe"]);
        let r = resolve("%EMULATOR_PLAY!% %ROM%", &ctx(&rules, "a.zip"), &e).unwrap();
        assert_eq!(r.program, Path::new(r"C:\P\play.exe"));
    }
}

#[cfg(all(test, unix))]
mod unix_tests {
    use super::*;
    use crate::find::tests::FakeEnv;
    use gu_esde::find_rules::parse_find_rules;

    const RULES: &str = r#"<ruleList>
        <emulator name="RETROARCH"><rule type="staticpath"><entry>/Apps/RetroArch.app/Contents/MacOS/RetroArch</entry></rule></emulator>
        <core name="RETROARCH"><rule type="corepath"><entry>~/Library/Application Support/RetroArch/cores</entry></rule></core>
        <emulator name="MAME"><rule type="staticpath"><entry>/opt/mame/mame</entry></rule></emulator>
        <emulator name="OS-SHELL"><rule type="systempath"><entry>zsh</entry></rule></emulator>
    </ruleList>"#;

    fn env() -> FakeEnv {
        let mut e = FakeEnv::with_files(&[
            "/Apps/RetroArch.app/Contents/MacOS/RetroArch",
            "/Users/u/Library/Application Support/RetroArch/cores/snes9x_libretro.dylib",
            "/opt/mame/mame",
            "/bin/zsh",
        ]);
        e.path_dirs.push(PathBuf::from("/bin"));
        e.home = Some(PathBuf::from("/Users/u"));
        e
    }

    fn run(template: &str, root: &str, system: &str, game: &str) -> Resolved {
        let rules = parse_find_rules(RULES).unwrap();
        let system_dir = Path::new(root).join(system);
        let c = LaunchContext {
            rom_root: Path::new(root),
            system_dir: &system_dir,
            game_path: game,
            entry_dir: None,
            espath: None,
            rules: &rules,
        };
        resolve(template, &c, &env()).unwrap()
    }

    fn argv(r: &Resolved) -> Vec<String> {
        shell_words::split(&r.args).unwrap()
    }

    #[test]
    fn retroarch_on_macos() {
        let r = run(
            "%EMULATOR_RETROARCH% -L %CORE_RETROARCH%/snes9x_libretro.dylib %ROM%",
            "/Users/u/Games/roms",
            "snes",
            "sub/Super Metroid (Europe).zip",
        );
        assert_eq!(
            r.program,
            Path::new("/Apps/RetroArch.app/Contents/MacOS/RetroArch")
        );
        assert_eq!(
            argv(&r),
            [
                "-L",
                "/Users/u/Library/Application Support/RetroArch/cores/snes9x_libretro.dylib",
                "/Users/u/Games/roms/snes/sub/Super Metroid (Europe).zip",
            ]
        );
    }

    #[test]
    fn names_with_shell_characters_stay_one_argument() {
        for name in [
            r#"Tom "&" Jerry.zip"#,
            "A  B.zip",
            r#"Say "hi"  twice.zip"#,
            "100%Fun%.zip",
            "Cash $$$ `x`.zip",
            r"back\slash.zip",
            "It's.zip",
        ] {
            let r = run(
                "%EMULATOR_RETROARCH% %ROM% %BASENAME%",
                "/Users/u/roms",
                "snes",
                name,
            );
            let a = argv(&r);
            assert_eq!(a[0], format!("/Users/u/roms/snes/{name}"), "{}", r.args);
            assert_eq!(a[1], name.trim_end_matches(".zip"), "{}", r.args);
        }
    }

    #[test]
    fn raw_paths_inside_and_outside_quotes() {
        let root = "/Volumes/NAS Games/roms";
        let r = run(
            "%STARTDIR%=~/.mame %EMULATOR_MAME% -rompath %GAMEDIR%\\;%ROMPATH%/adam adam -flop1 %ROM%",
            root,
            "adam",
            "My Game.dsk",
        );
        assert_eq!(r.program, Path::new("/opt/mame/mame"));
        assert_eq!(
            argv(&r),
            [
                "-rompath",
                "/Volumes/NAS Games/roms/adam;/Volumes/NAS Games/roms/adam",
                "adam",
                "-flop1",
                "/Volumes/NAS Games/roms/adam/My Game.dsk",
            ]
        );
        assert_eq!(r.start_dir, Some(PathBuf::from("/Users/u/.mame")));

        let r = run(
            r#"%EMULATOR_RETROARCH% -L %CORE_RETROARCH%/snes9x_libretro.dylib "apple2e -rompath \"%GAMEDIRRAW%;%ROMPATH%/apple2\" -flop1 \"%ROMRAW%\"""#,
            root,
            "apple2",
            "Karateka (1984).dsk",
        );
        assert_eq!(
            argv(&r)[2],
            "apple2e -rompath \"/Volumes/NAS Games/roms/apple2;/Volumes/NAS Games/roms/apple2\" -flop1 \"/Volumes/NAS Games/roms/apple2/Karateka (1984).dsk\""
        );
    }

    #[test]
    fn quoted_start_dirs_lose_their_quotes() {
        let r = run(
            r#"%STARTDIR%="~/Library/Application Support/CPCemu" %EMULATOR_MAME% %ROM%"#,
            "/r",
            "cpc",
            "a.dsk",
        );
        assert_eq!(
            r.start_dir,
            Some(PathBuf::from("/Users/u/Library/Application Support/CPCemu"))
        );
        let r = run(
            "%STARTDIR%=%GAMEDIR% %EMULATOR_MAME% %ROM%",
            "/r/My roms",
            "cpc",
            "a.dsk",
        );
        assert_eq!(r.start_dir, Some(PathBuf::from("/r/My roms/cpc")));
    }

    #[test]
    fn scripts_go_through_the_shell() {
        let r = run(
            "%ENABLESHORTCUTS% %EMULATOR_OS-SHELL% %ROM%",
            "/r",
            "ports",
            "Doom 64.sh",
        );
        assert_eq!(r.program, Path::new("/bin/zsh"));
        assert_eq!(argv(&r), ["/r/ports/Doom 64.sh"]);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn app_bundles_are_opened_by_the_system() {
        let r = run(
            "%RUNINBACKGROUND% %ENABLESHORTCUTS% %EMULATOR_OS-SHELL% %ROM%",
            "/r",
            "desktop",
            "Celeste.app",
        );
        assert!(r.run_in_background);
        assert_eq!(r.program, Path::new("open"));
        assert_eq!(argv(&r), ["-W", "-a", "/r/desktop/Celeste.app"]);
    }
}
