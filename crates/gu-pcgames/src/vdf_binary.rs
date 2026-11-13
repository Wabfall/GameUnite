//! Steam's binary KeyValues: `userdata/<id>/config/shortcuts.vdf` (L3).
//!
//! Types: `0x00` object start (key follows, NUL-terminated), `0x01` string, `0x02` int32
//! little-endian, `0x08` object end. The file is one root object named `shortcuts`; it ends
//! with the object's end and the root's end, `08 08`.

use std::fmt::Write as _;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    Map(Vec<(String, Value)>),
    Str(String),
    Int(i32),
}

impl Value {
    pub fn get(&self, key: &str) -> Option<&Value> {
        match self {
            Value::Map(m) => m
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(key))
                .map(|(_, v)| v),
            _ => None,
        }
    }

    pub fn str(&self) -> Option<&str> {
        match self {
            Value::Str(s) => Some(s),
            _ => None,
        }
    }

    pub fn int(&self) -> Option<i32> {
        match self {
            Value::Int(i) => Some(*i),
            _ => None,
        }
    }

    pub fn entries(&self) -> &[(String, Value)] {
        match self {
            Value::Map(m) => m,
            _ => &[],
        }
    }
}

fn cstr(bytes: &[u8], at: &mut usize) -> Result<String, String> {
    let start = *at;
    let end = bytes[start..]
        .iter()
        .position(|b| *b == 0)
        .map(|n| start + n)
        .ok_or("unterminated string")?;
    *at = end + 1;
    String::from_utf8(bytes[start..end].to_vec()).map_err(|e| e.to_string())
}

fn map(bytes: &[u8], at: &mut usize) -> Result<Vec<(String, Value)>, String> {
    let mut out = Vec::new();
    loop {
        let kind = *bytes.get(*at).ok_or("missing 0x08")?;
        *at += 1;
        match kind {
            0x08 => return Ok(out),
            0x00 => {
                let key = cstr(bytes, at)?;
                out.push((key, Value::Map(map(bytes, at)?)));
            }
            0x01 => {
                let key = cstr(bytes, at)?;
                out.push((key, Value::Str(cstr(bytes, at)?)));
            }
            0x02 => {
                let key = cstr(bytes, at)?;
                let raw = bytes.get(*at..*at + 4).ok_or("truncated int")?;
                *at += 4;
                out.push((key, Value::Int(i32::from_le_bytes(raw.try_into().unwrap()))));
            }
            0x07 => {
                // uint64: read as two int32 to keep it untouched when writing is not needed.
                let key = cstr(bytes, at)?;
                let raw = bytes.get(*at..*at + 8).ok_or("truncated uint64")?;
                *at += 8;
                out.push((
                    key,
                    Value::Str(format!(
                        "u64:{}",
                        u64::from_le_bytes(raw.try_into().unwrap())
                    )),
                ));
            }
            other => return Err(format!("unknown binary VDF type 0x{other:02x}")),
        }
    }
}

/// The `shortcuts` root map.
pub fn parse(bytes: &[u8]) -> Result<Value, String> {
    let mut at = 0;
    if bytes.get(at) != Some(&0x00) {
        return Err("not a binary VDF object".into());
    }
    at += 1;
    let key = cstr(bytes, &mut at)?;
    if !key.eq_ignore_ascii_case("shortcuts") {
        return Err(format!("root is {key}, not shortcuts"));
    }
    let children = map(bytes, &mut at)?;
    if bytes.get(at) == Some(&0x08) {
        at += 1;
    }
    if at != bytes.len() {
        return Err("trailing bytes".into());
    }
    Ok(Value::Map(children))
}

fn write_cstr(out: &mut Vec<u8>, s: &str) {
    out.extend(s.as_bytes());
    out.push(0);
}

fn write_map(out: &mut Vec<u8>, entries: &[(String, Value)]) {
    for (key, value) in entries {
        match value {
            Value::Map(children) => {
                out.push(0x00);
                write_cstr(out, key);
                write_map(out, children);
                out.push(0x08);
            }
            Value::Str(s) if s.strip_prefix("u64:").is_some() => {
                out.push(0x07);
                write_cstr(out, key);
                let n: u64 = s[4..].parse().unwrap_or(0);
                out.extend(n.to_le_bytes());
            }
            Value::Str(s) => {
                out.push(0x01);
                write_cstr(out, key);
                write_cstr(out, s);
            }
            Value::Int(i) => {
                out.push(0x02);
                write_cstr(out, key);
                out.extend(i.to_le_bytes());
            }
        }
    }
}

/// `00 "shortcuts" 00`, the entries, then the object end and the root end.
pub fn write(root: &Value) -> Vec<u8> {
    let mut out = Vec::new();
    out.push(0x00);
    write_cstr(&mut out, "shortcuts");
    write_map(&mut out, root.entries());
    out.push(0x08);
    out.push(0x08);
    out
}

/// Steam's 32-bit id for a non-Steam shortcut: `crc32(exe + name) | 0x80000000`. `exe` is
/// the quoted path as stored in `Exe`.
pub fn shortcut_app_id(exe: &str, name: &str) -> u32 {
    let mut h = crc32fast::Hasher::new();
    h.update(exe.as_bytes());
    h.update(name.as_bytes());
    h.finalize() | 0x8000_0000
}

/// Adds GameUnite's entry at the next index; nothing when an entry with the same `Exe` is
/// already there. `tags` puts it in the "GameUnite" collection.
pub fn add_shortcut(
    root: &mut Value,
    exe: &str,
    name: &str,
    start_dir: &str,
    launch_options: &str,
) -> bool {
    let Value::Map(entries) = root else {
        return false;
    };
    if entries.iter().any(|(_, v)| {
        v.get("Exe")
            .and_then(Value::str)
            .is_some_and(|e| e.eq_ignore_ascii_case(exe))
    }) {
        return false;
    }
    let next = entries
        .iter()
        .filter_map(|(k, _)| k.parse::<u32>().ok())
        .max()
        .map_or(0, |n| n + 1);
    let appid = shortcut_app_id(exe, name);
    let entry = Value::Map(vec![
        ("appid".into(), Value::Int(appid as i32)),
        ("AppName".into(), Value::Str(name.into())),
        ("Exe".into(), Value::Str(exe.into())),
        ("StartDir".into(), Value::Str(start_dir.into())),
        ("icon".into(), Value::Str(String::new())),
        ("ShortcutPath".into(), Value::Str(String::new())),
        ("LaunchOptions".into(), Value::Str(launch_options.into())),
        ("IsHidden".into(), Value::Int(0)),
        ("AllowDesktopConfig".into(), Value::Int(1)),
        ("AllowOverlay".into(), Value::Int(1)),
        ("OpenVR".into(), Value::Int(0)),
        ("Devkit".into(), Value::Int(0)),
        ("DevkitGameID".into(), Value::Str(String::new())),
        ("DevkitOverrideAppID".into(), Value::Int(0)),
        ("LastPlayTime".into(), Value::Int(0)),
        ("FlatpakAppID".into(), Value::Str(String::new())),
        ("sortas".into(), Value::Str(String::new())),
        (
            "tags".into(),
            Value::Map(vec![("0".into(), Value::Str(name.into()))]),
        ),
    ]);
    entries.push((next.to_string(), entry));
    true
}

/// A short text form, for logs and tests (`shortcuts/0/AppName=GameUnite`).
pub fn describe(root: &Value) -> String {
    let mut out = String::new();
    fn walk(v: &Value, path: &str, out: &mut String) {
        for (k, v) in v.entries() {
            let p = if path.is_empty() {
                k.clone()
            } else {
                format!("{path}/{k}")
            };
            match v {
                Value::Map(_) => walk(v, &p, out),
                Value::Str(s) => {
                    let _ = writeln!(out, "{p}={s}");
                }
                Value::Int(i) => {
                    let _ = writeln!(out, "{p}={i}");
                }
            }
        }
    }
    walk(root, "shortcuts", &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Vec<u8> {
        std::fs::read("tests/fixtures/steam/shortcuts.vdf").unwrap()
    }

    #[test]
    fn the_fixture_round_trips_byte_for_byte() {
        let bytes = fixture();
        let tree = parse(&bytes).unwrap();
        assert_eq!(write(&tree), bytes);
        assert_eq!(tree.entries().len(), 2);
        assert_eq!(
            tree.get("0").unwrap().get("AppName").unwrap().str(),
            Some("Hades")
        );
        assert_eq!(
            tree.get("1").unwrap().get("Exe").unwrap().str(),
            Some("\"/home/deck/Applications/RetroArch.AppImage\"")
        );
    }

    #[test]
    fn steam_shortcut_id() {
        assert_eq!(
            shortcut_app_id(
                "\"/home/deck/Applications/GameUnite.AppImage\"",
                "GameUnite"
            ),
            0xcdc5_56cd
        );
    }

    #[test]
    fn adding_a_shortcut_keeps_the_others() {
        let mut tree = parse(&fixture()).unwrap();
        assert!(add_shortcut(
            &mut tree,
            "\"/home/deck/Applications/GameUnite.AppImage\"",
            "GameUnite",
            "\"/home/deck/Applications\"",
            "",
        ));
        assert_eq!(tree.entries().len(), 3);
        let e = tree.get("2").unwrap();
        assert_eq!(e.get("AppName").unwrap().str(), Some("GameUnite"));
        assert_eq!(e.get("AllowDesktopConfig").unwrap().int(), Some(1));
        assert_eq!(e.get("AllowOverlay").unwrap().int(), Some(1));
        assert_eq!(
            e.get("tags").unwrap().get("0").unwrap().str(),
            Some("GameUnite")
        );
        assert_eq!(e.get("appid").unwrap().int(), Some(0xcdc5_56cd_u32 as i32));
        assert!(!add_shortcut(
            &mut tree,
            "\"/home/deck/Applications/GameUnite.AppImage\"",
            "GameUnite",
            "\"/home/deck/Applications\"",
            "",
        ));
        assert_eq!(tree.entries().len(), 3, "the same Exe is not added twice");
        let bytes = write(&tree);
        assert_eq!(parse(&bytes).unwrap(), tree);
    }
}
