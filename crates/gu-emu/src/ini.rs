//! INI files: `[section]` then `key = value` (PCSX2, Dolphin, DuckStation, PPSSPP) or
//! `key=value` (Qt emulators: Eden, Azahar). Only touched lines change.

use crate::doc::{Doc, EditError};
use crate::model::{KeyPath, Sep, Value};
use crate::text::Lines;

pub struct Ini {
    text: Lines,
    sep: Sep,
}

fn section_name(line: &str) -> Option<&str> {
    line.trim().strip_prefix('[')?.strip_suffix(']')
}

/// `(key, value, separator)` of a `key = value` line.
fn key_value(line: &str) -> Option<(&str, &str, Sep)> {
    let t = line.trim_start();
    if t.is_empty() || t.starts_with(';') || t.starts_with('#') || t.starts_with('[') {
        return None;
    }
    let i = line.find('=')?;
    let sep = if line[..i].ends_with(' ') {
        Sep::Spaced
    } else {
        Sep::Tight
    };
    Some((line[..i].trim(), line[i + 1..].trim(), sep))
}

fn split(key: &KeyPath) -> Result<(Option<&str>, &str), EditError> {
    match key.0.as_slice() {
        [k] => Ok((None, k.as_str())),
        [s, k] => Ok((Some(s.as_str()), k.as_str())),
        _ => Err(EditError::BadPath(key.joined())),
    }
}

impl Ini {
    pub fn parse(text: &str, default_sep: Sep) -> Self {
        let text = Lines::parse(text);
        let sep = text
            .lines
            .iter()
            .find_map(|l| key_value(l).map(|(_, _, s)| s))
            .unwrap_or(default_sep);
        Self { text, sep }
    }

    /// Lines of a section's body: `(first, end)`, end excluded. `None`: the part before any
    /// section. `Err(())`: no such section.
    fn body(&self, section: Option<&str>) -> Result<(usize, usize), ()> {
        let lines = &self.text.lines;
        let start = match section {
            None => 0,
            Some(s) => {
                lines
                    .iter()
                    .position(|l| section_name(l) == Some(s))
                    .ok_or(())?
                    + 1
            }
        };
        let end = lines[start..]
            .iter()
            .position(|l| section_name(l).is_some())
            .map_or(lines.len(), |p| start + p);
        Ok((start, end))
    }

    fn find(&self, section: Option<&str>, key: &str) -> Option<usize> {
        let (a, b) = self.body(section).ok()?;
        (a..b).find(|&i| key_value(&self.text.lines[i]).is_some_and(|(k, _, _)| k == key))
    }

    fn line(&self, key: &str, value: &str, sep: Sep) -> String {
        match sep {
            Sep::Spaced => format!("{key} = {value}"),
            Sep::Tight => format!("{key}={value}"),
        }
    }
}

impl Doc for Ini {
    fn get(&self, key: &KeyPath) -> Option<Value> {
        let (section, k) = split(key).ok()?;
        let (a, b) = self.body(section).ok()?;
        let vals: Vec<String> = (a..b)
            .filter_map(|i| {
                key_value(&self.text.lines[i])
                    .filter(|(kk, _, _)| *kk == k)
                    .map(|(_, v, _)| v.to_string())
            })
            .collect();
        match vals.len() {
            0 => None,
            1 => Some(Value::Str(vals.into_iter().next().unwrap())),
            _ => Some(Value::Many(vals)),
        }
    }

    fn set(&mut self, key: &KeyPath, value: &Value) -> Result<(), EditError> {
        let (section, k) = split(key)?;
        let values: Vec<String> = match value {
            Value::Absent => Vec::new(),
            Value::Many(v) => v.clone(),
            other => vec![other.text().expect("not absent")],
        };
        let first = self.find(section, k);
        let sep = first
            .and_then(|i| key_value(&self.text.lines[i]).map(|(_, _, s)| s))
            .unwrap_or(self.sep);
        while let Some(i) = self.find(section, k) {
            self.text.lines.remove(i);
        }
        if values.is_empty() {
            return Ok(());
        }
        let lines: Vec<String> = values.iter().map(|v| self.line(k, v, sep)).collect();
        let at = match (first, self.body(section)) {
            (Some(i), _) => i,
            (None, Ok((a, b))) => (a..b)
                .rev()
                .find(|&i| !self.text.lines[i].trim().is_empty())
                .map_or(a, |i| i + 1),
            (None, Err(())) => {
                let s = section.expect("the root body always exists");
                if self.text.lines.last().is_some_and(|l| !l.trim().is_empty()) {
                    self.text.lines.push(String::new());
                }
                self.text.lines.push(format!("[{s}]"));
                self.text.lines.len()
            }
        };
        for (n, l) in lines.into_iter().enumerate() {
            self.text.lines.insert(at + n, l);
        }
        Ok(())
    }

    fn render(&self) -> String {
        self.text.render()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PCSX2: &str = "[UI]\r\n; comment\r\nStartFullscreen = false\r\n\r\n[EmuCore/GS]\r\nupscale_multiplier = 1\r\n";

    fn k(p: &[&str]) -> KeyPath {
        KeyPath::new(p)
    }

    #[test]
    fn reads_values_by_section() {
        let i = Ini::parse(PCSX2, Sep::Spaced);
        assert_eq!(
            i.get(&k(&["EmuCore/GS", "upscale_multiplier"])),
            Some(Value::str("1"))
        );
        assert_eq!(i.get(&k(&["UI", "missing"])), None);
        assert_eq!(i.get(&k(&["Nope", "x"])), None);
    }

    #[test]
    fn changes_one_line_and_keeps_the_rest() {
        let mut i = Ini::parse(PCSX2, Sep::Spaced);
        i.set(&k(&["EmuCore/GS", "upscale_multiplier"]), &Value::Int(6))
            .unwrap();
        assert_eq!(
            i.render(),
            PCSX2.replace("upscale_multiplier = 1", "upscale_multiplier = 6")
        );
    }

    #[test]
    fn adds_a_key_at_the_end_of_its_section() {
        let mut i = Ini::parse(PCSX2, Sep::Spaced);
        i.set(&k(&["UI", "HideMouseCursor"]), &Value::Bool(true))
            .unwrap();
        assert!(i
            .render()
            .contains("StartFullscreen = false\r\nHideMouseCursor = true\r\n\r\n[EmuCore/GS]"));
    }

    #[test]
    fn adds_a_missing_section_at_the_end() {
        let mut i = Ini::parse(PCSX2, Sep::Spaced);
        i.set(&k(&["Pad1", "Type"]), &Value::str("DualShock2"))
            .unwrap();
        assert!(i
            .render()
            .ends_with("upscale_multiplier = 1\r\n\r\n[Pad1]\r\nType = DualShock2\r\n"));
    }

    #[test]
    fn tight_files_stay_tight() {
        let mut i = Ini::parse(
            "[Renderer]\nresolution_setup\\default=true\nresolution_setup=2\n",
            Sep::Spaced,
        );
        i.set(&k(&["Renderer", "resolution_setup"]), &Value::Int(6))
            .unwrap();
        i.set(
            &k(&["Renderer", "resolution_setup\\default"]),
            &Value::Bool(false),
        )
        .unwrap();
        assert_eq!(
            i.render(),
            "[Renderer]\nresolution_setup\\default=false\nresolution_setup=6\n"
        );
    }

    #[test]
    fn removes_a_key() {
        let mut i = Ini::parse(PCSX2, Sep::Spaced);
        i.set(&k(&["UI", "StartFullscreen"]), &Value::Absent)
            .unwrap();
        assert!(!i.render().contains("StartFullscreen"));
        assert!(i.render().contains("; comment"));
    }

    #[test]
    fn keys_before_any_section() {
        let mut i = Ini::parse("a = 1\n[S]\nb = 2\n", Sep::Spaced);
        assert_eq!(i.get(&k(&["a"])), Some(Value::str("1")));
        i.set(&k(&["c"]), &Value::Int(3)).unwrap();
        assert_eq!(i.render(), "a = 1\nc = 3\n[S]\nb = 2\n");
    }

    #[test]
    fn an_empty_file_uses_the_default_separator() {
        let mut i = Ini::parse("", Sep::Tight);
        i.set(&k(&["Controls", "x"]), &Value::str("y")).unwrap();
        assert_eq!(i.render(), "[Controls]\nx=y\n");
    }

    #[test]
    fn repeated_keys_read_and_write_as_one_value() {
        let text = "[Hotkeys]\nSaveStateToSlot = A\nSaveStateToSlot = B\nOther = x\n";
        let mut i = Ini::parse(text, Sep::Spaced);
        let k = KeyPath::new(&["Hotkeys", "SaveStateToSlot"]);
        assert_eq!(i.get(&k), Some(Value::Many(vec!["A".into(), "B".into()])));
        i.set(&k, &Value::Many(vec!["C".into(), "D".into(), "E".into()]))
            .unwrap();
        assert_eq!(
            i.render(),
            "[Hotkeys]\nSaveStateToSlot = C\nSaveStateToSlot = D\nSaveStateToSlot = E\nOther = x\n"
        );
        i.set(&k, &Value::str("F")).unwrap();
        assert_eq!(i.render(), "[Hotkeys]\nSaveStateToSlot = F\nOther = x\n");
    }

    #[test]
    fn wrong_path_lengths_are_refused() {
        let mut i = Ini::parse("", Sep::Tight);
        assert!(matches!(
            i.set(&k(&["a", "b", "c"]), &Value::Int(1)),
            Err(EditError::BadPath(_))
        ));
    }
}
