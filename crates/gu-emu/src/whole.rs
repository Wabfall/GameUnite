//! A file written in one piece (Cemu controller profiles, Dolphin profiles).

use crate::doc::{Doc, EditError};
use crate::model::{KeyPath, Value};

pub struct Whole(String);

impl Whole {
    pub fn parse(text: &str) -> Self {
        Whole(text.to_string())
    }
}

impl Doc for Whole {
    fn get(&self, key: &KeyPath) -> Option<Value> {
        (key.0.is_empty() && !self.0.is_empty()).then(|| Value::str(&self.0))
    }

    fn set(&mut self, key: &KeyPath, value: &Value) -> Result<(), EditError> {
        if !key.0.is_empty() {
            return Err(EditError::BadPath(key.joined()));
        }
        self.0 = value.text().unwrap_or_default();
        Ok(())
    }

    fn render(&self) -> String {
        self.0.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replaces_everything() {
        let mut w = Whole::parse("old");
        assert_eq!(w.get(&KeyPath::whole()), Some(Value::str("old")));
        w.set(&KeyPath::whole(), &Value::str("new")).unwrap();
        assert_eq!(w.render(), "new");
        assert_eq!(Whole::parse("").get(&KeyPath::whole()), None);
    }
}
