//! JSON (Ryujinx `Config.json`). Written back pretty-printed with two spaces; key order
//! becomes alphabetical (serde_json without `preserve_order`), which Ryujinx accepts.

use crate::doc::{Doc, EditError};
use crate::model::{KeyPath, Value};
use serde_json::Value as J;

pub struct Json {
    root: J,
    final_newline: bool,
}

impl Json {
    pub fn parse(text: &str) -> Result<Self, EditError> {
        let root = if text.trim().is_empty() {
            J::Object(Default::default())
        } else {
            serde_json::from_str(text).map_err(|e| EditError::Parse(e.to_string()))?
        };
        Ok(Self {
            root,
            final_newline: text.is_empty() || text.ends_with('\n'),
        })
    }
}

fn to_json(v: &Value) -> J {
    match v {
        Value::Str(s) => J::String(s.clone()),
        Value::Int(i) => J::from(*i),
        Value::Float(f) => J::from(*f),
        Value::Bool(b) => J::Bool(*b),
        Value::Absent => J::Null,
        Value::Many(_) => J::Null,
    }
}

fn child_mut<'a>(j: &'a mut J, part: &str, key: &KeyPath) -> Result<&'a mut J, EditError> {
    match j {
        J::Array(a) => {
            let idx = part
                .parse::<usize>()
                .map_err(|_| EditError::NotScalar(key.joined()))?;
            while a.len() <= idx {
                a.push(J::Object(Default::default()));
            }
            Ok(&mut a[idx])
        }
        _ => {
            let obj = j
                .as_object_mut()
                .ok_or_else(|| EditError::NotScalar(key.joined()))?;
            Ok(obj
                .entry(part.to_string())
                .or_insert_with(|| J::Object(Default::default())))
        }
    }
}

impl Doc for Json {
    fn get(&self, key: &KeyPath) -> Option<Value> {
        let mut j = &self.root;
        for p in &key.0 {
            j = match j {
                J::Array(_) => j.get(p.parse::<usize>().ok()?)?,
                _ => j.get(p.as_str())?,
            };
        }
        match j {
            J::String(s) => Some(Value::str(s)),
            J::Bool(b) => Some(Value::Bool(*b)),
            J::Number(n) => n
                .as_i64()
                .map(Value::Int)
                .or_else(|| n.as_f64().map(Value::Float)),
            _ => None,
        }
    }

    fn set(&mut self, key: &KeyPath, value: &Value) -> Result<(), EditError> {
        if matches!(value, Value::Many(_)) {
            return Err(EditError::NotScalar(key.joined()));
        }
        let Some((last, parents)) = key.0.split_last() else {
            return Err(EditError::BadPath(key.joined()));
        };
        let mut j = &mut self.root;
        for p in parents {
            j = child_mut(j, p, key)?;
        }
        if let J::Array(a) = j {
            let Some(idx) = last.parse::<usize>().ok() else {
                return Err(EditError::NotScalar(key.joined()));
            };
            if *value == Value::Absent {
                if idx < a.len() {
                    a.remove(idx);
                }
                return Ok(());
            }
            while a.len() <= idx {
                a.push(J::Null);
            }
            a[idx] = to_json(value);
            return Ok(());
        }
        let obj = j
            .as_object_mut()
            .ok_or_else(|| EditError::NotScalar(key.joined()))?;
        if *value == Value::Absent {
            obj.remove(last);
        } else {
            obj.insert(last.clone(), to_json(value));
        }
        Ok(())
    }

    fn render(&self) -> String {
        let mut s = serde_json::to_string_pretty(&self.root).unwrap_or_default();
        if self.final_newline {
            s.push('\n');
        }
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_sets_and_removes_by_path() {
        let mut j = Json::parse("{\"a\": {\"b\": 1, \"c\": \"x\"}}\n").unwrap();
        assert_eq!(j.get(&KeyPath::new(&["a", "b"])), Some(Value::Int(1)));
        j.set(&KeyPath::new(&["a", "c"]), &Value::str("y")).unwrap();
        j.set(&KeyPath::new(&["a", "d", "e"]), &Value::Bool(true))
            .unwrap();
        j.set(&KeyPath::new(&["a", "b"]), &Value::Absent).unwrap();
        assert_eq!(
            j.render(),
            "{\n  \"a\": {\n    \"c\": \"y\",\n    \"d\": {\n      \"e\": true\n    }\n  }\n}\n"
        );
    }

    #[test]
    fn arrays_and_objects_are_not_single_values() {
        let j = Json::parse("{\"a\": [1]}").unwrap();
        assert_eq!(j.get(&KeyPath::new(&["a"])), None);
    }

    #[test]
    fn numeric_parts_index_arrays() {
        let mut j = Json::parse("{\"a\": [{\"b\": 1}]}").unwrap();
        assert_eq!(j.get(&KeyPath::new(&["a", "0", "b"])), Some(Value::Int(1)));
        j.set(&KeyPath::new(&["a", "1", "b"]), &Value::Int(2))
            .unwrap();
        assert_eq!(j.get(&KeyPath::new(&["a", "1", "b"])), Some(Value::Int(2)));
    }
}
