//! Text of an XML element found by its path of element names (Cemu `settings.xml`). A missing
//! element is created: before its first start, an emulator has written none.

use crate::doc::{Doc, EditError};
use crate::model::{KeyPath, Value};
use quick_xml::events::Event;
use quick_xml::Reader;

pub struct Xml {
    text: String,
}

/// Byte range of the element's content (`<a>`…`</a>`) or of the empty element (`<a/>`).
enum Spot {
    Content(usize, usize),
    Empty(usize, usize, String),
}

impl Xml {
    pub fn parse(text: &str) -> Self {
        Self {
            text: text.to_string(),
        }
    }

    fn locate(&self, path: &[String]) -> Option<Spot> {
        let mut r = Reader::from_str(&self.text);
        let mut stack: Vec<String> = Vec::new();
        let mut start = None;
        loop {
            let before = r.buffer_position() as usize;
            match r.read_event().ok()? {
                Event::Start(e) => {
                    stack.push(e.name().as_ref().to_string());
                    if stack == path {
                        start = Some(r.buffer_position() as usize);
                    }
                }
                Event::End(_) => {
                    if stack == path {
                        return Some(Spot::Content(start?, before));
                    }
                    stack.pop();
                }
                Event::Empty(e) => {
                    let name = e.name().as_ref().to_string();
                    stack.push(name.clone());
                    if stack == path {
                        return Some(Spot::Empty(before, r.buffer_position() as usize, name));
                    }
                    stack.pop();
                }
                Event::Eof => return None,
                _ => {}
            }
        }
    }

    /// Adds an element, inside those of its path that exist, at their end.
    fn create(&mut self, key: &KeyPath, escaped: &str) -> Result<(), EditError> {
        let path = &key.0;
        let nested = |names: &[String]| {
            names.iter().rev().fold(escaped.to_string(), |inner, n| {
                format!("<{n}>{inner}</{n}>")
            })
        };
        for depth in (1..path.len()).rev() {
            match self.locate(&path[..depth]) {
                Some(Spot::Content(a, b)) => {
                    let body = self.text[a..b].trim_end().len();
                    self.text
                        .replace_range(a + body..b, &format!("\n{}\n", nested(&path[depth..])));
                    return Ok(());
                }
                Some(Spot::Empty(a, b, name)) => {
                    let inner = nested(&path[depth..]);
                    self.text
                        .replace_range(a..b, &format!("<{name}>{inner}</{name}>"));
                    return Ok(());
                }
                None => {}
            }
        }
        if !self.text.trim().is_empty() {
            return Err(EditError::NotFound(key.joined()));
        }
        self.text = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n{}\n",
            nested(path)
        );
        Ok(())
    }

    /// Takes an element out, tags included.
    fn remove(&mut self, path: &[String]) {
        let range = match self.locate(path) {
            Some(Spot::Empty(a, b, _)) => Some(a..b),
            Some(Spot::Content(a, b)) => {
                let start = self.text[..a].rfind('<');
                let end = self.text[b..].find('>').map(|n| b + n + 1);
                start.zip(end).map(|(s, e)| s..e)
            }
            None => None,
        };
        if let Some(r) = range {
            self.text.replace_range(r, "");
        }
    }
}

impl Doc for Xml {
    fn get(&self, key: &KeyPath) -> Option<Value> {
        match self.locate(&key.0)? {
            Spot::Content(a, b) => {
                let raw = &self.text[a..b];
                if raw.contains('<') {
                    return None;
                }
                quick_xml::escape::unescape(raw)
                    .ok()
                    .map(|s| Value::str(s.into_owned()))
            }
            Spot::Empty(..) => Some(Value::str("")),
        }
    }

    fn set(&mut self, key: &KeyPath, value: &Value) -> Result<(), EditError> {
        let spot = self.locate(&key.0);
        if *value == Value::Absent {
            if spot.is_some() {
                self.remove(&key.0);
            }
            return Ok(());
        }
        let text = value.text().unwrap_or_default();
        let escaped = quick_xml::escape::escape(text.as_str()).into_owned();
        match spot {
            None => return self.create(key, &escaped),
            Some(Spot::Content(a, b)) => {
                if self.text[a..b].contains('<') {
                    return Err(EditError::NotScalar(key.joined()));
                }
                self.text.replace_range(a..b, &escaped);
            }
            Some(Spot::Empty(a, b, name)) => {
                self.text
                    .replace_range(a..b, &format!("<{name}>{escaped}</{name}>"));
            }
        }
        Ok(())
    }

    fn render(&self) -> String {
        self.text.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CEMU: &str = "<?xml version=\"1.0\"?>\n<content>\n  <Graphic>\n    <api>0</api>\n    <VSync/>\n  </Graphic>\n</content>\n";

    #[test]
    fn reads_and_replaces_text() {
        let mut x = Xml::parse(CEMU);
        assert_eq!(
            x.get(&KeyPath::new(&["content", "Graphic", "api"])),
            Some(Value::str("0"))
        );
        x.set(
            &KeyPath::new(&["content", "Graphic", "api"]),
            &Value::Int(1),
        )
        .unwrap();
        assert_eq!(x.render(), CEMU.replace("<api>0</api>", "<api>1</api>"));
    }

    #[test]
    fn fills_an_empty_element() {
        let mut x = Xml::parse(CEMU);
        assert_eq!(
            x.get(&KeyPath::new(&["content", "Graphic", "VSync"])),
            Some(Value::str(""))
        );
        x.set(
            &KeyPath::new(&["content", "Graphic", "VSync"]),
            &Value::Int(1),
        )
        .unwrap();
        assert!(x.render().contains("<VSync>1</VSync>"));
    }

    #[test]
    fn creates_what_is_missing_and_takes_it_out_again() {
        let api = KeyPath::new(&["content", "Graphic", "api"]);
        let audio = KeyPath::new(&["content", "Audio", "delay"]);
        let mut x = Xml::parse("");
        x.set(&api, &Value::Int(1)).unwrap();
        x.set(&audio, &Value::Int(2)).unwrap();
        assert_eq!(x.get(&api), Some(Value::str("1")));
        assert_eq!(x.get(&audio), Some(Value::str("2")));
        assert_eq!(x.render().matches("<content>").count(), 1);

        x.set(&api, &Value::Absent).unwrap();
        x.set(&api, &Value::Absent).unwrap();
        assert_eq!(x.get(&api), None);
        assert_eq!(x.get(&audio), Some(Value::str("2")));

        let mut x = Xml::parse("<other/>");
        assert!(matches!(
            x.set(&api, &Value::Int(1)),
            Err(EditError::NotFound(_))
        ));
    }
}
