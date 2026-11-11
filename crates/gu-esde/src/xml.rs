//! A tiny in-memory XML tree, enough for ES-DE files.

use quick_xml::events::{BytesStart, Event};
use quick_xml::Reader;

#[derive(Debug, Clone, PartialEq)]
pub enum Node {
    Elem(Element),
    Text(String),
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Element {
    pub name: String,
    pub attrs: Vec<(String, String)>,
    pub children: Vec<Node>,
}

impl Element {
    pub fn attr(&self, key: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }

    pub fn elements(&self) -> impl Iterator<Item = &Element> {
        self.children.iter().filter_map(|n| match n {
            Node::Elem(e) => Some(e),
            Node::Text(_) => None,
        })
    }

    pub fn children_named<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Element> + 'a {
        self.elements().filter(move |e| e.name == name)
    }

    pub fn child(&self, name: &str) -> Option<&Element> {
        self.elements().find(|e| e.name == name)
    }

    /// Concatenated text of the direct text children.
    pub fn text(&self) -> String {
        self.children
            .iter()
            .filter_map(|n| match n {
                Node::Text(t) => Some(t.as_str()),
                Node::Elem(_) => None,
            })
            .collect()
    }

    /// Trimmed text of the first child with that name, `None` if absent or empty.
    pub fn child_text(&self, name: &str) -> Option<String> {
        self.child(name)
            .map(|e| e.text().trim().to_string())
            .filter(|s| !s.is_empty())
    }
}

/// Parses a document and returns its top-level elements.
pub fn parse_document(xml: &str) -> Result<Vec<Element>, String> {
    let mut reader = Reader::from_str(xml);
    let mut stack: Vec<Element> = Vec::new();
    let mut roots: Vec<Element> = Vec::new();
    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => stack.push(start_element(&e)?),
            Ok(Event::Empty(e)) => {
                let el = start_element(&e)?;
                attach(&mut stack, &mut roots, el);
            }
            Ok(Event::End(_)) => {
                let el = stack.pop().ok_or("unexpected end tag")?;
                attach(&mut stack, &mut roots, el);
            }
            Ok(Event::Text(t)) => {
                if let Some(top) = stack.last_mut() {
                    let s = t.unescape().map_err(|e| e.to_string())?.into_owned();
                    top.children.push(Node::Text(s));
                }
            }
            Ok(Event::CData(c)) => {
                if let Some(top) = stack.last_mut() {
                    let s = String::from_utf8_lossy(&c.into_inner()).into_owned();
                    top.children.push(Node::Text(s));
                }
            }
            Ok(Event::Eof) => break,
            // quick-xml is pinned to 0.37: 0.38 emits `Event::GeneralRef` for entities,
            // which this arm would silently drop.
            Ok(_) => {}
            Err(e) => return Err(format!("at byte {}: {e}", reader.error_position())),
        }
    }
    if !stack.is_empty() {
        return Err("unclosed element".into());
    }
    Ok(roots)
}

fn start_element(e: &BytesStart) -> Result<Element, String> {
    let mut el = Element {
        name: String::from_utf8_lossy(e.name().as_ref()).into_owned(),
        ..Element::default()
    };
    for a in e.attributes() {
        let a = a.map_err(|e| e.to_string())?;
        let key = String::from_utf8_lossy(a.key.as_ref()).into_owned();
        let value = a.unescape_value().map_err(|e| e.to_string())?.into_owned();
        el.attrs.push((key, value));
    }
    Ok(el)
}

fn attach(stack: &mut [Element], roots: &mut Vec<Element>, el: Element) {
    match stack.last_mut() {
        Some(parent) => parent.children.push(Node::Elem(el)),
        None => roots.push(el),
    }
}

/// Writes top-level elements back, like ES-DE (pugixml): declaration, one root per line,
/// text kept as is (it holds the original indentation), `<x />` for empty elements.
pub fn write_document(roots: &[Element]) -> String {
    let mut out = String::from("<?xml version=\"1.0\"?>\n");
    for r in roots {
        write_element(r, &mut out);
        out.push('\n');
    }
    out
}

fn write_element(e: &Element, out: &mut String) {
    out.push('<');
    out.push_str(&e.name);
    for (k, v) in &e.attrs {
        out.push(' ');
        out.push_str(k);
        out.push_str("=\"");
        out.push_str(&escape(v, true));
        out.push('"');
    }
    if e.children.is_empty() {
        out.push_str(" />");
        return;
    }
    out.push('>');
    for n in &e.children {
        match n {
            Node::Text(t) => out.push_str(&escape(t, false)),
            Node::Elem(c) => write_element(c, out),
        }
    }
    out.push_str("</");
    out.push_str(&e.name);
    out.push('>');
}

fn escape(s: &str, attr: bool) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' if attr => o.push_str("&quot;"),
            c => o.push(c),
        }
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_nested_elements_text_and_attributes() {
        let doc = parse_document(
            r#"<?xml version="1.0"?>
<gameList>
  <game id="1"><path>./a.zip</path><name>Batman &amp; Robin</name></game>
  <game><path>./b.zip</path><desc>line 1
line 2</desc></game>
</gameList>"#,
        )
        .unwrap();
        assert_eq!(doc.len(), 1);
        let games: Vec<_> = doc[0].children_named("game").collect();
        assert_eq!(games.len(), 2);
        assert_eq!(games[0].attr("id"), Some("1"));
        assert_eq!(
            games[0].child_text("name").as_deref(),
            Some("Batman & Robin")
        );
        assert_eq!(
            games[1].child_text("desc").as_deref(),
            Some("line 1\nline 2")
        );
        assert_eq!(games[1].child_text("name"), None);
    }

    #[test]
    fn accepts_several_top_level_elements() {
        let doc = parse_document(
            r#"<?xml version="1.0"?>
<string name="ROMDirectory" value="D:\Games\roms" />
<bool name="X" value="true" />"#,
        )
        .unwrap();
        assert_eq!(doc.len(), 2);
        assert_eq!(doc[0].attr("value"), Some(r"D:\Games\roms"));
    }

    #[test]
    fn rejects_broken_xml() {
        assert!(parse_document("<a><b></a>").is_err());
        assert!(parse_document("<a>").is_err());
    }

    #[test]
    fn writing_an_unchanged_document_gives_it_back() {
        let xml = "<?xml version=\"1.0\"?>\n<gameList>\n\t<game>\n\t\t<path>./A &amp; B.zip</path>\n\t\t<name>Tom &lt;3</name>\n\t\t<image />\n\t\t<sortname>keep me</sortname>\n\t</game>\n</gameList>\n";
        assert_eq!(write_document(&parse_document(xml).unwrap()), xml);
    }
}
