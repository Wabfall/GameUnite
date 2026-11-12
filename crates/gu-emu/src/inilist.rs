//! INI files whose sections are lists of bare lines (Dolphin's `[OnFrame_Enabled]`):
//! `[section, line]`, present when the trimmed line is there, absent otherwise.

use crate::doc::{Doc, EditError};
use crate::model::{KeyPath, Value};
use crate::text::Lines;

pub struct IniList {
    text: Lines,
}

fn section_name(line: &str) -> Option<&str> {
    line.trim().strip_prefix('[')?.strip_suffix(']')
}

/// The trimmed line when it is a bare list entry (not a comment, a blank or a `key = value`).
fn bare(line: &str) -> Option<&str> {
    let t = line.trim();
    if t.is_empty() || t.starts_with(';') || t.starts_with('#') || t.contains('=') {
        return None;
    }
    Some(t)
}

fn split(key: &KeyPath) -> Result<(&str, &str), EditError> {
    match key.0.as_slice() {
        [s, l] => Ok((s.as_str(), l.as_str())),
        _ => Err(EditError::BadPath(key.joined())),
    }
}

impl IniList {
    pub fn parse(text: &str) -> Self {
        Self {
            text: Lines::parse(text),
        }
    }

    /// Lines of a section's body: `(first, end)`, end excluded.
    fn body(&self, section: &str) -> Option<(usize, usize)> {
        let lines = &self.text.lines;
        let start = lines
            .iter()
            .position(|l| section_name(l) == Some(section))?
            + 1;
        let end = lines[start..]
            .iter()
            .position(|l| section_name(l).is_some())
            .map_or(lines.len(), |p| start + p);
        Some((start, end))
    }

    fn find(&self, section: &str, line: &str) -> Option<usize> {
        let (a, b) = self.body(section)?;
        (a..b).find(|&i| bare(&self.text.lines[i]) == Some(line))
    }

    fn remove(&mut self, section: &str, line: &str) {
        let Some((a, mut end)) = self.body(section) else {
            return;
        };
        let mut i = a;
        while i < end {
            if bare(&self.text.lines[i]) == Some(line) {
                self.text.lines.remove(i);
                end -= 1;
            } else {
                i += 1;
            }
        }
    }
}

impl Doc for IniList {
    fn get(&self, key: &KeyPath) -> Option<Value> {
        let (section, line) = split(key).ok()?;
        self.find(section, line).map(|_| Value::Bool(true))
    }

    fn set(&mut self, key: &KeyPath, value: &Value) -> Result<(), EditError> {
        let (section, line) = split(key)?;
        match value {
            Value::Bool(true) => {
                if self.find(section, line).is_some() {
                    return Ok(());
                }
                match self.body(section) {
                    Some((a, b)) => {
                        let at = (a..b)
                            .rev()
                            .find(|&i| !self.text.lines[i].trim().is_empty())
                            .map_or(a, |i| i + 1);
                        self.text.lines.insert(at, line.to_string());
                    }
                    None => {
                        if self.text.lines.last().is_some_and(|l| !l.trim().is_empty()) {
                            self.text.lines.push(String::new());
                        }
                        self.text.lines.push(format!("[{section}]"));
                        self.text.lines.push(line.to_string());
                    }
                }
                Ok(())
            }
            Value::Bool(false) | Value::Absent => {
                self.remove(section, line);
                Ok(())
            }
            _ => Err(EditError::NotScalar(key.joined())),
        }
    }

    fn render(&self) -> String {
        self.text.render()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn k(p: &[&str]) -> KeyPath {
        KeyPath::new(p)
    }

    const DOLPHIN: &str = "[OnFrame]\n$16:9 Widescreen\n0x80001234:dword:0x3F800000\n[OnFrame_Enabled]\n$16:9 Widescreen\n";

    #[test]
    fn reads_a_present_line_and_not_an_absent_one() {
        let i = IniList::parse(DOLPHIN);
        assert_eq!(
            i.get(&k(&["OnFrame_Enabled", "$16:9 Widescreen"])),
            Some(Value::Bool(true))
        );
        assert_eq!(i.get(&k(&["OnFrame_Enabled", "$60 FPS"])), None);
        assert_eq!(i.get(&k(&["Nope", "$16:9 Widescreen"])), None);
    }

    #[test]
    fn ignores_comments_blanks_and_key_value_lines() {
        let i = IniList::parse("[OnFrame_Enabled]\n; comment\n\n$A = x\n0x1:byte:0x1\n");
        assert_eq!(i.get(&k(&["OnFrame_Enabled", "$A"])), None);
        assert_eq!(
            i.get(&k(&["OnFrame_Enabled", "0x1:byte:0x1"])),
            Some(Value::Bool(true))
        );
    }

    #[test]
    fn adds_to_an_existing_section() {
        let mut i = IniList::parse("[OnFrame_Enabled]\n$A\n");
        i.set(&k(&["OnFrame_Enabled", "$B"]), &Value::Bool(true))
            .unwrap();
        assert_eq!(i.render(), "[OnFrame_Enabled]\n$A\n$B\n");
    }

    #[test]
    fn adds_a_missing_section_at_the_end() {
        let mut i = IniList::parse("[OnFrame_Enabled]\n$A\n");
        i.set(&k(&["Other", "$B"]), &Value::Bool(true)).unwrap();
        assert_eq!(i.render(), "[OnFrame_Enabled]\n$A\n\n[Other]\n$B\n");
    }

    #[test]
    fn creating_a_section_in_an_empty_file_has_no_blank_line() {
        let mut i = IniList::parse("");
        i.set(&k(&["Other", "$B"]), &Value::Bool(true)).unwrap();
        assert_eq!(i.render(), "[Other]\n$B\n");
    }

    #[test]
    fn removes_with_false_and_absent() {
        let mut i = IniList::parse(DOLPHIN);
        let key = k(&["OnFrame_Enabled", "$16:9 Widescreen"]);
        i.set(&key, &Value::Bool(false)).unwrap();
        assert_eq!(i.get(&key), None);
        assert!(i.render().ends_with("[OnFrame_Enabled]\n"));
        i.set(&key, &Value::Bool(true)).unwrap();
        i.set(&key, &Value::Absent).unwrap();
        assert_eq!(i.get(&key), None);
    }

    #[test]
    fn wrong_path_lengths_are_refused() {
        let mut i = IniList::parse("");
        for p in [&["a"][..], &["a", "b", "c"][..]] {
            assert!(matches!(
                i.set(&k(p), &Value::Bool(true)),
                Err(EditError::BadPath(_))
            ));
        }
    }

    #[test]
    fn other_values_are_not_a_line_list() {
        let mut i = IniList::parse("");
        assert!(matches!(
            i.set(&k(&["S", "$A"]), &Value::Int(1)),
            Err(EditError::NotScalar(_))
        ));
    }

    #[test]
    fn untouched_text_comes_back_byte_for_byte() {
        for t in ["", DOLPHIN, "\u{feff}[S]\r\n$A\r\n"] {
            assert_eq!(IniList::parse(t).render(), t);
        }
    }

    #[test]
    fn new_lines_follow_the_file_line_ends() {
        let mut i = IniList::parse("[S]\r\n$A\r\n");
        i.set(&k(&["S", "$B"]), &Value::Bool(true)).unwrap();
        assert_eq!(i.render(), "[S]\r\n$A\r\n$B\r\n");
    }
}
