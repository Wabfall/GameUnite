//! RetroArch configuration: one `key = "value"` per line, no sections.

use crate::doc::{Doc, EditError};
use crate::model::{KeyPath, Value};
use crate::text::Lines;

pub struct Cfg {
    text: Lines,
}

fn parse_line(line: &str) -> Option<(&str, &str)> {
    let (k, v) = line.split_once('=')?;
    let k = k.trim();
    if k.is_empty() || k.starts_with('#') {
        return None;
    }
    let v = v.trim();
    let v = v
        .strip_prefix('"')
        .and_then(|v| v.strip_suffix('"'))
        .unwrap_or(v);
    Some((k, v))
}

fn one_key(key: &KeyPath) -> Result<&str, EditError> {
    match key.0.as_slice() {
        [k] => Ok(k),
        _ => Err(EditError::BadPath(key.joined())),
    }
}

impl Cfg {
    pub fn parse(text: &str) -> Self {
        Self {
            text: Lines::parse(text),
        }
    }

    fn find(&self, key: &str) -> Option<usize> {
        self.text
            .lines
            .iter()
            .position(|l| parse_line(l).is_some_and(|(k, _)| k == key))
    }
}

impl Doc for Cfg {
    fn get(&self, key: &KeyPath) -> Option<Value> {
        let k = one_key(key).ok()?;
        let i = self.find(k)?;
        parse_line(&self.text.lines[i]).map(|(_, v)| Value::str(v))
    }

    fn set(&mut self, key: &KeyPath, value: &Value) -> Result<(), EditError> {
        let k = one_key(key)?;
        match (value.text(), self.find(k)) {
            (None, Some(i)) => {
                self.text.lines.remove(i);
            }
            (None, None) => {}
            (Some(v), Some(i)) => self.text.lines[i] = format!("{k} = \"{v}\""),
            (Some(v), None) => self.text.lines.push(format!("{k} = \"{v}\"")),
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

    const RA: &str = "video_driver = \"gl\"\ncheevos_enable = \"false\"\n";

    #[test]
    fn reads_without_quotes() {
        let c = Cfg::parse(RA);
        assert_eq!(
            c.get(&KeyPath::new(&["video_driver"])),
            Some(Value::str("gl"))
        );
        assert_eq!(c.get(&KeyPath::new(&["nope"])), None);
    }

    #[test]
    fn replaces_and_appends_quoted() {
        let mut c = Cfg::parse(RA);
        c.set(&KeyPath::new(&["video_driver"]), &Value::str("vulkan"))
            .unwrap();
        c.set(&KeyPath::new(&["cheevos_username"]), &Value::str("me"))
            .unwrap();
        assert_eq!(
            c.render(),
            "video_driver = \"vulkan\"\ncheevos_enable = \"false\"\ncheevos_username = \"me\"\n"
        );
    }

    #[test]
    fn removes() {
        let mut c = Cfg::parse(RA);
        c.set(&KeyPath::new(&["cheevos_enable"]), &Value::Absent)
            .unwrap();
        assert_eq!(c.render(), "video_driver = \"gl\"\n");
    }
}
