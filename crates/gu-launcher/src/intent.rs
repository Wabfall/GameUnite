//! ES-DE's Android launch commands (intents) as a structured `IntentSpec`.

use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::LazyLock;

static RE_VAR: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"%[A-Za-z0-9_\-!]+%").expect("a valid pattern"));

/// `%EXTERNALDATA%` for the primary Android user, as documented by ES-DE (`/storage/emulated/<userid>`).
const PRIMARY_USER_EXTERNAL: &str = "/storage/emulated/0";
/// `%INTERNALDATA%` for the primary Android user, as documented by ES-DE (`/data/user/<userid>`).
const PRIMARY_USER_INTERNAL: &str = "/data/user/0";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IntentSpec {
    pub package: String,
    pub activity: Option<String>,
    pub action: Option<String>,
    pub category: Option<String>,
    pub mime: Option<String>,
    pub data: Option<String>,
    pub extras: BTreeMap<String, Extra>,
    pub flags: Vec<Flag>,
    pub grant_read: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "camelCase")]
pub enum Extra {
    Str(String),
    Bool(bool),
    Int(i64),
    StrArray(Vec<String>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Flag {
    ClearTask,
    ClearTop,
    NoHistory,
}

pub struct IntentCtx<'a> {
    /// The `androidpackage` find-rule entry: `package/activity`, `package/.Activity` or `package`.
    pub component: &'a str,
    /// `%ROM%` and `%ROMRAW%`; `None` when only a SAF URI is known.
    pub rom_path: Option<&'a str>,
    /// `%ROMSAF%` (and `%ROMPROVIDER%` until a FileProvider URI is available).
    pub rom_saf: &'a str,
    /// Text of the game file, for `%INJECT%` and `%FILEINJECT%` (only the first line is used).
    /// `None` when the file could not be read.
    pub rom_content: Option<&'a str>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum IntentError {
    #[error("this emulator needs a file path but no path is known")]
    NeedsFilePath,
    #[error("this command reads the game file, which could not be read")]
    NeedsFileContent,
    #[error("unknown variable {0} in Android launch command")]
    UnknownVariable(String),
    #[error("empty Android launch command")]
    EmptyTemplate,
    #[error("invalid Android intent: {0}")]
    InvalidIntent(String),
}

pub fn parse_intent(template: &str, ctx: &IntentCtx<'_>) -> Result<IntentSpec, IntentError> {
    let tokens = tokenize(template);
    if tokens.is_empty() {
        return Err(IntentError::EmptyTemplate);
    }
    let (package, activity) = if ctx.component.trim().is_empty() {
        (String::new(), None)
    } else {
        parse_component(ctx.component)?
    };
    let mut spec = IntentSpec {
        package,
        activity,
        action: None,
        category: None,
        mime: None,
        data: None,
        extras: BTreeMap::new(),
        flags: Vec::new(),
        grant_read: false,
    };
    for token in tokens {
        if token.starts_with("%EMULATOR_") && token.ends_with('%') && !token.contains('=') {
            continue;
        }
        if let Some(flag) = flag_for(&token) {
            if !spec.flags.contains(&flag) {
                spec.flags.push(flag);
            }
            continue;
        }
        let Some((name, raw_value)) = token.split_once('=') else {
            if token.starts_with('%') && token.ends_with('%') {
                return Err(IntentError::UnknownVariable(token));
            }
            return Err(IntentError::InvalidIntent(format!(
                "unexpected token {token}"
            )));
        };
        let value = unquote(raw_value);
        match name {
            "%ACTION%" => spec.action = Some(expand_value(value, ctx, &spec.package)?),
            "%CATEGORY%" => spec.category = Some(expand_value(value, ctx, &spec.package)?),
            "%MIMETYPE%" => spec.mime = Some(expand_value(value, ctx, &spec.package)?),
            "%DATA%" => spec.data = Some(expand_value(value, ctx, &spec.package)?),
            "%ANDROIDAPP%" => {
                let (package, activity) =
                    parse_component(&expand_value(value, ctx, &spec.package)?)?;
                spec.package = package;
                spec.activity = activity;
            }
            _ if name.starts_with("%EXTRABOOL_") => {
                let key = extra_key(name, "%EXTRABOOL_")?;
                let value = expand_value(value, ctx, &spec.package)?;
                spec.extras
                    .insert(key.to_string(), Extra::Bool(parse_bool(&value)?));
            }
            _ if name.starts_with("%EXTRAINTEGER_") => {
                let key = extra_key(name, "%EXTRAINTEGER_")?;
                let value = expand_value(value, ctx, &spec.package)?;
                let int = value
                    .trim()
                    .parse::<i64>()
                    .map_err(|_| IntentError::InvalidIntent(format!("invalid integer {value}")))?;
                spec.extras.insert(key.to_string(), Extra::Int(int));
            }
            _ if name.starts_with("%EXTRAARRAY_") => {
                let key = extra_key(name, "%EXTRAARRAY_")?;
                let values = split_array(value)
                    .into_iter()
                    .map(|item| expand_value(&item, ctx, &spec.package))
                    .collect::<Result<Vec<_>, _>>()?;
                spec.extras.insert(key.to_string(), Extra::StrArray(values));
            }
            _ if name.starts_with("%EXTRA_") => {
                let key = extra_key(name, "%EXTRA_")?;
                let value = expand_value(value, ctx, &spec.package)?;
                spec.extras.insert(key.to_string(), Extra::Str(value));
            }
            _ if name.starts_with('%') && name.ends_with('%') => {
                return Err(IntentError::UnknownVariable(name.to_string()));
            }
            _ => {
                return Err(IntentError::InvalidIntent(format!(
                    "unexpected token {token}"
                )));
            }
        }
    }
    if spec.package.is_empty() {
        return Err(IntentError::InvalidIntent("missing component".into()));
    }
    spec.grant_read = spec.data.as_deref().is_some_and(is_content_uri)
        || spec.extras.values().any(extra_has_content_uri);
    Ok(spec)
}

fn tokenize(template: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    let mut chars = template.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                in_quotes = !in_quotes;
                cur.push(c);
            }
            '\\' => {
                cur.push(c);
                if let Some(next) = chars.next() {
                    cur.push(next);
                }
            }
            c if c.is_whitespace() && !in_quotes => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
            }
            _ => cur.push(c),
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn unquote(value: &str) -> &str {
    let bytes = value.as_bytes();
    if bytes.len() >= 2 && bytes[0] == b'"' && bytes[bytes.len() - 1] == b'"' {
        &value[1..value.len() - 1]
    } else {
        value
    }
}

fn parse_component(component: &str) -> Result<(String, Option<String>), IntentError> {
    let component = component.trim();
    if component.is_empty() {
        return Err(IntentError::InvalidIntent("missing component".into()));
    }
    let (package, activity) = match component.split_once('/') {
        Some((package, activity)) => (package, Some(activity)),
        None => (component, None),
    };
    if package.is_empty() {
        return Err(IntentError::InvalidIntent(format!(
            "invalid component {component}"
        )));
    }
    let activity = match activity {
        Some("") | None => None,
        Some(activity) if activity.starts_with('.') => Some(format!("{package}{activity}")),
        Some(activity) => Some(activity.to_string()),
    };
    Ok((package.to_string(), activity))
}

fn expand_value(value: &str, ctx: &IntentCtx<'_>, package: &str) -> Result<String, IntentError> {
    // `%INJECT%=<anything>` and a bare `%FILEINJECT%` both stand for the first line of the game file.
    if value == "%FILEINJECT%" || value.starts_with("%INJECT%=") {
        return ctx
            .rom_content
            .and_then(first_line)
            .ok_or(IntentError::NeedsFileContent);
    }
    let mut out = String::with_capacity(value.len());
    let mut last = 0;
    for m in RE_VAR.find_iter(value) {
        out.push_str(&value[last..m.start()]);
        out.push_str(&resolve_var(m.as_str(), ctx, package)?);
        last = m.end();
    }
    out.push_str(&value[last..]);
    Ok(out)
}

/// The first non-blank line of a game file, trimmed, without a leading UTF-8 BOM.
fn first_line(content: &str) -> Option<String> {
    // `trim` does not remove U+FEFF, so the BOM is stripped from each line (it can only start the file).
    content
        .lines()
        .map(|line| line.trim_start_matches('\u{feff}').trim())
        .find(|line| !line.is_empty())
        .map(str::to_string)
}

fn resolve_var(var: &str, ctx: &IntentCtx<'_>, package: &str) -> Result<String, IntentError> {
    Ok(match var {
        "%ROM%" | "%ROMRAW%" => ctx.rom_path.ok_or(IntentError::NeedsFilePath)?.to_string(),
        "%ROMSAF%" => required(ctx.rom_saf, "SAF URI")?.to_string(),
        "%ROMPROVIDER%" => required(ctx.rom_saf, "SAF URI")?.to_string(),
        "%ANDROIDPACKAGE%" => package.to_string(),
        "%EXTERNALDATA%" => PRIMARY_USER_EXTERNAL.to_string(),
        "%INTERNALDATA%" => PRIMARY_USER_INTERNAL.to_string(),
        "%GAMEDIRRAW%" => game_dir(ctx.rom_path.ok_or(IntentError::NeedsFilePath)?)?,
        "%BASENAME%" => file_stem(ctx.rom_path.ok_or(IntentError::NeedsFilePath)?)?,
        "%FILENAME%" => file_name(ctx.rom_path.ok_or(IntentError::NeedsFilePath)?)?,
        other => return Err(IntentError::UnknownVariable(other.to_string())),
    })
}

fn required<'a>(value: &'a str, what: &str) -> Result<&'a str, IntentError> {
    if value.is_empty() {
        Err(IntentError::InvalidIntent(format!("missing {what}")))
    } else {
        Ok(value)
    }
}

fn game_dir(rom: &str) -> Result<String, IntentError> {
    match rom.rfind('/') {
        Some(0) => Ok("/".into()),
        Some(i) => Ok(rom[..i].to_string()),
        None => Err(IntentError::NeedsFilePath),
    }
}

fn file_name(rom: &str) -> Result<String, IntentError> {
    rom.rsplit('/')
        .next()
        .filter(|name| !name.is_empty())
        .map(str::to_string)
        .ok_or(IntentError::NeedsFilePath)
}

fn file_stem(rom: &str) -> Result<String, IntentError> {
    let name = file_name(rom)?;
    Ok(name
        .rsplit_once('.')
        .map(|(stem, _)| stem)
        .unwrap_or(&name)
        .to_string())
}

fn flag_for(token: &str) -> Option<Flag> {
    match token {
        "%ACTIVITY_CLEAR_TASK%" => Some(Flag::ClearTask),
        "%ACTIVITY_CLEAR_TOP%" => Some(Flag::ClearTop),
        "%ACTIVITY_NO_HISTORY%" => Some(Flag::NoHistory),
        _ => None,
    }
}

fn extra_key<'a>(name: &'a str, prefix: &str) -> Result<&'a str, IntentError> {
    name.strip_prefix(prefix)
        .and_then(|key| key.strip_suffix('%'))
        .filter(|key| !key.is_empty())
        .ok_or_else(|| IntentError::InvalidIntent(format!("invalid extra {name}")))
}

fn parse_bool(value: &str) -> Result<bool, IntentError> {
    match value.trim().to_ascii_lowercase().as_str() {
        "true" | "1" => Ok(true),
        "false" | "0" => Ok(false),
        other => Err(IntentError::InvalidIntent(format!(
            "invalid boolean {other}"
        ))),
    }
}

fn split_array(value: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut chars = value.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' if chars.peek() == Some(&',') => {
                chars.next();
                cur.push(',');
            }
            ',' => out.push(std::mem::take(&mut cur)),
            _ => cur.push(c),
        }
    }
    out.push(cur);
    out
}

fn is_content_uri(value: &str) -> bool {
    // `saf://`: a document of a granted folder, the way RetroArch names it.
    value.starts_with("content://") || value.starts_with("saf://content:")
}

fn extra_has_content_uri(extra: &Extra) -> bool {
    match extra {
        Extra::Str(value) => is_content_uri(value),
        Extra::StrArray(values) => values.iter().any(|value| is_content_uri(value)),
        Extra::Bool(_) | Extra::Int(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx<'a>(component: &'a str, rom_path: Option<&'a str>, rom_saf: &'a str) -> IntentCtx<'a> {
        IntentCtx {
            component,
            rom_path,
            rom_saf,
            rom_content: None,
        }
    }

    fn ctx_with_content<'a>(component: &'a str, rom_content: Option<&'a str>) -> IntentCtx<'a> {
        IntentCtx {
            component,
            rom_path: None,
            rom_saf: "content://x",
            rom_content,
        }
    }

    #[test]
    fn gamenative_takes_the_app_id_from_the_game_file() {
        let spec = parse_intent(
            "%EMULATOR_GAMENATIVE% %ACTION%=app.gamenative.LAUNCH_GAME %EXTRA_game_source%=STEAM %EXTRAINTEGER_app_id%=%INJECT%=%ROM%",
            &ctx_with_content("app.gamenative/.MainActivity", Some("\u{feff} 620\n")),
        )
        .unwrap();
        assert_eq!(spec.package, "app.gamenative");
        assert_eq!(
            spec.activity.as_deref(),
            Some("app.gamenative.MainActivity")
        );
        assert_eq!(spec.action.as_deref(), Some("app.gamenative.LAUNCH_GAME"));
        assert_eq!(spec.extras["game_source"], Extra::Str("STEAM".into()));
        assert_eq!(spec.extras["app_id"], Extra::Int(620));
    }

    #[test]
    fn fileinject_sets_the_package_from_the_first_line() {
        let spec = parse_intent(
            "%ANDROIDAPP%=%FILEINJECT%",
            &ctx_with_content("", Some("com.foo.game")),
        )
        .unwrap();
        assert_eq!(spec.package, "com.foo.game");
        assert_eq!(spec.activity, None);
    }

    #[test]
    fn fileinject_sets_the_activity_when_the_line_has_one() {
        let spec = parse_intent(
            "%ANDROIDAPP%=%FILEINJECT%",
            &ctx_with_content("", Some("com.foo/.Main")),
        )
        .unwrap();
        assert_eq!(spec.package, "com.foo");
        assert_eq!(spec.activity.as_deref(), Some("com.foo.Main"));
    }

    #[test]
    fn inject_skips_blank_lines_and_strips_the_bom() {
        let spec = parse_intent(
            "%EMULATOR_X% %EXTRAINTEGER_app_id%=%INJECT%=%ROM%",
            &ctx_with_content("a/b", Some("\u{feff}\n  \r\n 42 \r\nignored\n")),
        )
        .unwrap();
        assert_eq!(spec.extras["app_id"], Extra::Int(42));
    }

    #[test]
    fn inject_without_content_needs_the_file() {
        for content in [None, Some(""), Some("  \n\u{feff}\n")] {
            let err = parse_intent(
                "%EMULATOR_X% %EXTRAINTEGER_app_id%=%INJECT%=%ROM%",
                &ctx_with_content("a/b", content),
            );
            assert_eq!(err, Err(IntentError::NeedsFileContent), "{content:?}");
        }
        let err = parse_intent("%ANDROIDAPP%=%FILEINJECT%", &ctx_with_content("", None));
        assert_eq!(err, Err(IntentError::NeedsFileContent));
    }

    #[test]
    fn retroarch_command_becomes_an_intent() {
        let spec = parse_intent(
            "%EMULATOR_RETROARCH% %EXTRA_CONFIGFILE%=/storage/emulated/0/Android/data/%ANDROIDPACKAGE%/files/retroarch.cfg %EXTRA_LIBRETRO%=snes9x_libretro_android.so %EXTRA_ROM%=%ROM%",
            &IntentCtx {
                component: "com.retroarch.aarch64/com.retroarch.browser.retroactivity.RetroActivityFuture",
                rom_path: Some("/storage/emulated/0/ROMs/snes/Mario.sfc"),
                rom_saf: "content://com.android.externalstorage.documents/tree/primary%3AROMs/document/primary%3AROMs%2Fsnes%2FMario.sfc",
                rom_content: None,
            },
        )
        .unwrap();
        assert_eq!(spec.package, "com.retroarch.aarch64");
        assert_eq!(
            spec.activity.as_deref(),
            Some("com.retroarch.browser.retroactivity.RetroActivityFuture")
        );
        assert_eq!(
            spec.extras["CONFIGFILE"],
            Extra::Str(
                "/storage/emulated/0/Android/data/com.retroarch.aarch64/files/retroarch.cfg".into()
            )
        );
        assert_eq!(
            spec.extras["ROM"],
            Extra::Str("/storage/emulated/0/ROMs/snes/Mario.sfc".into())
        );
    }

    #[test]
    fn saf_data_uri_and_flags() {
        let spec = parse_intent(
            "%EMULATOR_DOLPHIN% %ACTION%=android.intent.action.VIEW %DATA%=%ROMSAF% %ACTIVITY_CLEAR_TASK%",
            &IntentCtx {
                component: "org.dolphinemu.dolphinemu/.ui.main.MainActivity",
                rom_path: None,
                rom_saf: "content://x/doc",
                rom_content: None,
            },
        )
        .unwrap();
        assert_eq!(spec.action.as_deref(), Some("android.intent.action.VIEW"));
        assert_eq!(spec.data.as_deref(), Some("content://x/doc"));
        assert!(spec.grant_read && spec.flags.contains(&Flag::ClearTask));
    }

    #[test]
    fn a_path_only_emulator_without_a_path_is_an_error() {
        let err = parse_intent(
            "%EMULATOR_X% %EXTRA_ROM%=%ROM%",
            &IntentCtx {
                component: "a/b",
                rom_path: None,
                rom_saf: "content://x",
                rom_content: None,
            },
        );
        assert!(matches!(err, Err(IntentError::NeedsFilePath)));
    }

    #[test]
    fn real3doplayer_receives_the_saf_document() {
        let spec = parse_intent(
            "%EMULATOR_REAL3DOPLAYER% %DATA%=%ROMSAF%",
            &ctx(
                "ru.vastness.altmer.real3doplayer/.EmulatorActivity",
                None,
                "content://3do/doc",
            ),
        )
        .unwrap();
        assert_eq!(spec.package, "ru.vastness.altmer.real3doplayer");
        assert_eq!(
            spec.activity.as_deref(),
            Some("ru.vastness.altmer.real3doplayer.EmulatorActivity")
        );
        assert_eq!(spec.data.as_deref(), Some("content://3do/doc"));
        assert!(spec.grant_read);
    }

    #[test]
    fn dolphin_standalone_uses_category_and_autostart_extra() {
        let spec = parse_intent(
            "%EMULATOR_DOLPHIN% %ACTION%=android.intent.action.MAIN %CATEGORY%=android.intent.category.LEANBACK_LAUNCHER %EXTRA_AutoStartFile%=%ROMSAF%",
            &ctx(
                "org.dolphinemu.dolphinemu/.ui.main.TvMainActivity",
                None,
                "content://dolphin/doc",
            ),
        )
        .unwrap();
        assert_eq!(spec.action.as_deref(), Some("android.intent.action.MAIN"));
        assert_eq!(
            spec.category.as_deref(),
            Some("android.intent.category.LEANBACK_LAUNCHER")
        );
        assert_eq!(
            spec.extras["AutoStartFile"],
            Extra::Str("content://dolphin/doc".into())
        );
        assert!(spec.grant_read);
    }

    #[test]
    fn duckstation_activity_flags_and_bool_extra() {
        let spec = parse_intent(
            "%EMULATOR_DUCKSTATION% %ACTIVITY_CLEAR_TASK% %ACTIVITY_CLEAR_TOP% %EXTRABOOL_resumeState%=false %EXTRA_bootPath%=%ROMSAF%",
            &ctx(
                "com.github.stenzek.duckstation/.EmulationActivity",
                None,
                "content://duck/doc",
            ),
        )
        .unwrap();
        assert_eq!(spec.flags, vec![Flag::ClearTask, Flag::ClearTop]);
        assert_eq!(spec.extras["resumeState"], Extra::Bool(false));
        assert_eq!(
            spec.extras["bootPath"],
            Extra::Str("content://duck/doc".into())
        );
        assert!(spec.grant_read);
    }

    #[test]
    fn eden_uses_the_rom_provider_uri() {
        let spec = parse_intent(
            "%EMULATOR_EDEN% %ACTION%=android.nfc.action.TECH_DISCOVERED %DATA%=%ROMPROVIDER%",
            &ctx(
                "dev.eden.eden_emulator/org.yuzu.yuzu_emu.activities.EmulationActivity",
                None,
                "content://eden/doc",
            ),
        )
        .unwrap();
        assert_eq!(
            spec.action.as_deref(),
            Some("android.nfc.action.TECH_DISCOVERED")
        );
        assert_eq!(spec.data.as_deref(), Some("content://eden/doc"));
        assert!(spec.grant_read);
    }

    #[test]
    fn droidarcadia_mimetype_and_provider() {
        let spec = parse_intent(
            "%EMULATOR_DROIDARCADIA% %MIMETYPE%=application/zip %DATA%=%ROMPROVIDER%",
            &ctx(
                "com.amigan.droidarcadia/.MainActivity",
                None,
                "content://arcadia/doc",
            ),
        )
        .unwrap();
        assert_eq!(spec.mime.as_deref(), Some("application/zip"));
        assert_eq!(spec.data.as_deref(), Some("content://arcadia/doc"));
        assert!(spec.grant_read);
    }

    #[test]
    fn esde_android_data_variables_expand() {
        let spec = parse_intent(
            "%EMULATOR_RETROARCH% %EXTRA_CONFIGFILE%=%EXTERNALDATA%/Android/data/%ANDROIDPACKAGE%/files/retroarch.cfg %EXTRA_LIBRETRO%=%INTERNALDATA%/%ANDROIDPACKAGE%/cores/x.so",
            &ctx(
                "com.retroarch.aarch64/com.retroarch.browser.retroactivity.RetroActivityFuture",
                None,
                "content://x",
            ),
        )
        .unwrap();
        assert_eq!(
            spec.extras["CONFIGFILE"],
            Extra::Str(
                "/storage/emulated/0/Android/data/com.retroarch.aarch64/files/retroarch.cfg".into()
            )
        );
        assert_eq!(
            spec.extras["LIBRETRO"],
            Extra::Str("/data/user/0/com.retroarch.aarch64/cores/x.so".into())
        );
    }

    #[test]
    fn quoted_values_keep_spaces_and_expand_rom_paths() {
        let spec = parse_intent(
            r#"%EMULATOR_MAME4DROID-CURRENT% %ACTION%=android.intent.action.VIEW %EXTRA_cli_params%="-rompath '%GAMEDIRRAW%' -flop1 '%ROMRAW%'" %DATA%=adam"#,
            &ctx(
                "com.seleuco.mame4d2024/com.seleuco.mame4droid.MAME4droid",
                Some("/storage/emulated/0/ROMs/adam/Game.zip"),
                "content://x",
            ),
        )
        .unwrap();
        assert_eq!(
            spec.extras["cli_params"],
            Extra::Str("-rompath '/storage/emulated/0/ROMs/adam' -flop1 '/storage/emulated/0/ROMs/adam/Game.zip'".into())
        );
        assert_eq!(spec.data.as_deref(), Some("adam"));
        assert!(!spec.grant_read);
    }

    #[test]
    fn extra_key_casing_is_preserved() {
        let spec = parse_intent(
            "%EMULATOR_DUCKSTATION% %EXTRA_bootPath%=%ROMSAF% %EXTRA_AutoStartFile%=%ROMSAF% %EXTRA_CONFIGFILE%=x",
            &ctx("a/b", None, "content://x"),
        )
        .unwrap();
        assert!(spec.extras.contains_key("bootPath"));
        assert!(spec.extras.contains_key("AutoStartFile"));
        assert!(spec.extras.contains_key("CONFIGFILE"));
    }

    #[test]
    fn boolean_integer_and_array_extras() {
        let spec = parse_intent(
            r#"%EMULATOR_VITA3K% %EXTRABOOL_resumeState%=0 %EXTRABOOL_autoStartGame%=true %EXTRAINTEGER_app_id%=42 %EXTRAARRAY_AppStartParameters%=-r,one,two\,three"#,
            &ctx("org.vita3k.emulator/.Emulator", None, "content://x"),
        )
        .unwrap();
        assert_eq!(spec.extras["resumeState"], Extra::Bool(false));
        assert_eq!(spec.extras["autoStartGame"], Extra::Bool(true));
        assert_eq!(spec.extras["app_id"], Extra::Int(42));
        assert_eq!(
            spec.extras["AppStartParameters"],
            Extra::StrArray(vec!["-r".into(), "one".into(), "two,three".into()])
        );
    }

    #[test]
    fn activity_dot_shorthand_expands_with_the_package() {
        let spec = parse_intent(
            "%EMULATOR_X% %DATA%=x",
            &ctx("com.foo/.MainActivity", None, "content://x"),
        )
        .unwrap();
        assert_eq!(spec.package, "com.foo");
        assert_eq!(spec.activity.as_deref(), Some("com.foo.MainActivity"));

        let spec = parse_intent(
            "%EMULATOR_X% %DATA%=x",
            &ctx("com.foo", None, "content://x"),
        )
        .unwrap();
        assert_eq!(spec.activity, None);
    }

    #[test]
    fn android_app_assignment_sets_the_component() {
        let spec = parse_intent(
            "%ANDROIDAPP%=org.ppsspp.ppssppgold/org.ppsspp.ppsspp.PpssppActivity",
            &ctx("", None, "content://x"),
        )
        .unwrap();
        assert_eq!(spec.package, "org.ppsspp.ppssppgold");
        assert_eq!(
            spec.activity.as_deref(),
            Some("org.ppsspp.ppsspp.PpssppActivity")
        );
    }

    #[test]
    fn rom_variable_uses_the_file_path() {
        let spec = parse_intent(
            "%EMULATOR_X% %ACTION%=android.intent.action.VIEW %DATA%=%ROM%",
            &ctx(
                "a/b",
                Some("/storage/emulated/0/ROMs/n64/Game.z64"),
                "content://x",
            ),
        )
        .unwrap();
        assert_eq!(
            spec.data.as_deref(),
            Some("/storage/emulated/0/ROMs/n64/Game.z64")
        );
        assert!(!spec.grant_read);
    }

    #[test]
    fn a_content_uri_in_an_extra_grants_read() {
        let spec = parse_intent(
            "%EMULATOR_X% %EXTRA_bootPath%=%ROMSAF%",
            &ctx("a/b", None, "content://x/doc"),
        )
        .unwrap();
        assert!(spec.grant_read);
    }

    #[test]
    fn unsupported_catalog_variables_are_errors() {
        for var in ["%ROMPATHRAW%", "%STARTDIR%", "%ROMRAWWIN%"] {
            let template = format!("%EMULATOR_X% %EXTRA_A%={var}");
            let err = parse_intent(
                &template,
                &ctx(
                    "a/b",
                    Some("/storage/emulated/0/ROMs/x/Game.bin"),
                    "content://x",
                ),
            );
            assert!(
                matches!(err, Err(IntentError::UnknownVariable(ref v)) if v == var),
                "{var}: {err:?}"
            );
        }
    }

    #[test]
    fn a_bare_unknown_token_is_an_error() {
        let err = parse_intent("%EMULATOR_X% %FOO%", &ctx("a/b", None, "content://x"));
        assert!(matches!(err, Err(IntentError::UnknownVariable(ref v)) if v == "%FOO%"));
    }

    #[test]
    fn empty_template_is_an_error() {
        assert!(matches!(
            parse_intent("   ", &ctx("a/b", None, "content://x")),
            Err(IntentError::EmptyTemplate)
        ));
    }

    #[test]
    fn a_command_without_a_component_is_invalid() {
        assert!(matches!(
            parse_intent("%DATA%=x", &ctx("", None, "content://x")),
            Err(IntentError::InvalidIntent(_))
        ));
    }

    #[test]
    fn a_saf_uri_is_required_when_the_command_uses_it() {
        assert!(matches!(
            parse_intent("%EMULATOR_X% %DATA%=%ROMSAF%", &ctx("a/b", None, "")),
            Err(IntentError::InvalidIntent(_))
        ));
    }
}
