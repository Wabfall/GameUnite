//! Text of an XML element found by its path of element names (Cemu `settings.xml`). Elements
//! are never created: Cemu writes all of its keys.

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
                    stack.push(String::from_utf8_lossy(e.name().as_ref()).into_owned());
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
                    let name = String::from_utf8_lossy(e.name().as_ref()).into_owned();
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
        let text = value.text().unwrap_or_default();
        let escaped = quick_xml::escape::escape(text.as_str()).into_owned();
        match self
            .locate(&key.0)
            .ok_or_else(|| EditError::NotFound(key.joined()))?
        {
            Spot::Content(a, b) => {
                if self.text[a..b].contains('<') {
                    return Err(EditError::NotScalar(key.joined()));
                }
                self.text.replace_range(a..b, &escaped);
            }
            Spot::Empty(a, b, name) => {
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
    fn missing_elements_are_errors() {
        let mut x = Xml::parse(CEMU);
        assert!(matches!(
            x.set(&KeyPath::new(&["content", "Audio"]), &Value::Int(1)),
            Err(EditError::NotFound(_))
        ));
    }
}
