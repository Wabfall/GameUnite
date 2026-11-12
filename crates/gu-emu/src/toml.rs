//! TOML (xemu, Xenia) with `toml_edit`: comments and layout kept.

use crate::doc::{Doc, EditError};
use crate::model::{KeyPath, Value};
use toml_edit::{DocumentMut, Item};

pub struct Toml(DocumentMut);

fn to_value(item: &Item) -> Option<Value> {
    let v = item.as_value()?;
    Some(if let Some(s) = v.as_str() {
        Value::str(s)
    } else if let Some(i) = v.as_integer() {
        Value::Int(i)
    } else if let Some(f) = v.as_float() {
        Value::Float(f)
    } else if let Some(b) = v.as_bool() {
        Value::Bool(b)
    } else {
        return None;
    })
}

impl Toml {
    pub fn parse(text: &str) -> Result<Self, EditError> {
        text.parse::<DocumentMut>()
            .map(Toml)
            .map_err(|e| EditError::Parse(e.to_string()))
    }
}

impl Doc for Toml {
    fn get(&self, key: &KeyPath) -> Option<Value> {
        let mut item = self.0.as_item();
        for part in &key.0 {
            item = item.get(part)?;
        }
        to_value(item)
    }

    fn set(&mut self, key: &KeyPath, value: &Value) -> Result<(), EditError> {
        if matches!(value, Value::Many(_)) {
            return Err(EditError::NotScalar(key.joined()));
        }
        let Some((last, parents)) = key.0.split_last() else {
            return Err(EditError::BadPath(key.joined()));
        };
        let mut table = self.0.as_table_mut();
        for p in parents {
            let item = table.entry(p).or_insert(toml_edit::table());
            table = item
                .as_table_mut()
                .ok_or_else(|| EditError::NotScalar(key.joined()))?;
        }
        match value {
            Value::Absent => {
                table.remove(last);
            }
            Value::Str(s) => table[last.as_str()] = toml_edit::value(s.as_str()),
            Value::Int(i) => table[last.as_str()] = toml_edit::value(*i),
            Value::Float(f) => table[last.as_str()] = toml_edit::value(*f),
            Value::Bool(b) => table[last.as_str()] = toml_edit::value(*b),
            Value::Many(_) => return Err(EditError::NotScalar(key.joined())),
        }
        Ok(())
    }

    fn render(&self) -> String {
        self.0.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const XEMU: &str = "# xemu\n[input.bindings]\nport1 = 'abc'\n\n[display]\nrender_scale = 1\n";

    #[test]
    fn reads_typed_values() {
        let t = Toml::parse(XEMU).unwrap();
        assert_eq!(
            t.get(&KeyPath::new(&["input", "bindings", "port1"])),
            Some(Value::str("abc"))
        );
        assert_eq!(
            t.get(&KeyPath::new(&["display", "render_scale"])),
            Some(Value::Int(1))
        );
        assert_eq!(t.get(&KeyPath::new(&["display", "nope"])), None);
    }

    #[test]
    fn sets_creates_and_removes_keeping_comments() {
        let mut t = Toml::parse(XEMU).unwrap();
        t.set(&KeyPath::new(&["display", "render_scale"]), &Value::Int(4))
            .unwrap();
        t.set(
            &KeyPath::new(&["general", "show_welcome"]),
            &Value::Bool(false),
        )
        .unwrap();
        t.set(
            &KeyPath::new(&["input", "bindings", "port1"]),
            &Value::Absent,
        )
        .unwrap();
        let out = t.render();
        assert!(out.starts_with("# xemu\n"));
        assert!(out.contains("render_scale = 4"));
        assert!(out.contains("[general]\nshow_welcome = false"));
        assert!(!out.contains("port1"));
    }
}
