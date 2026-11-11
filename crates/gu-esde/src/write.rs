//! Writing a gamelist back (spec §5.4): only the given fields change; entry order, unknown
//! fields and layout are kept.

use crate::gamelist::normalize_rel_path;
use crate::xml::{parse_document, write_document, Element, Node};
use crate::EsdeError;

#[derive(Debug, Clone, PartialEq)]
pub struct EntryPatch {
    /// Relative to the system folder, `/` separators.
    pub path: String,
    /// A `<folder>` entry (folder game with a `<folderlink>`), else `<game>`.
    pub folder: bool,
    /// Written only when the entry is new.
    pub name: String,
    /// `(element, value)`; `None` removes the element (ES-DE omits default values).
    pub fields: Vec<(String, Option<String>)>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct GamelistPatch {
    /// `Some(Some(label))` sets `<alternativeEmulator>`, `Some(None)` removes it, `None` keeps it.
    pub alternative_emulator: Option<Option<String>>,
    pub entries: Vec<EntryPatch>,
}

fn is_space(n: &Node) -> bool {
    matches!(n, Node::Text(t) if t.trim().is_empty())
}

fn leaf(name: &str, value: &str) -> Element {
    Element {
        name: name.into(),
        attrs: Vec::new(),
        children: vec![Node::Text(value.into())],
    }
}

/// Whitespace before the first child element (`"\n\t\t"` in ES-DE files).
fn child_indent(e: &Element) -> String {
    let first = e.children.iter().position(|n| matches!(n, Node::Elem(_)));
    match first.and_then(|i| i.checked_sub(1)).map(|i| &e.children[i]) {
        Some(Node::Text(t)) if t.trim().is_empty() => t.clone(),
        _ => "\n\t\t".into(),
    }
}

/// Inserts `el` before the closing whitespace of `parent` (added when missing).
fn insert_child(parent: &mut Element, indent: &str, el: Element, closing: &str) {
    if !parent.children.last().is_some_and(is_space) {
        parent.children.push(Node::Text(closing.into()));
    }
    let at = parent.children.len() - 1;
    parent.children.insert(at, Node::Elem(el));
    parent.children.insert(at, Node::Text(indent.into()));
}

fn set_child(e: &mut Element, name: &str, value: Option<&str>, indent: &str) {
    let pos = e
        .children
        .iter()
        .position(|n| matches!(n, Node::Elem(c) if c.name == name));
    match (pos, value) {
        (Some(i), Some(v)) => {
            if let Node::Elem(c) = &mut e.children[i] {
                c.children = vec![Node::Text(v.into())];
            }
        }
        (None, Some(v)) => {
            let closing = indent.strip_suffix('\t').unwrap_or("\n").to_string();
            insert_child(e, indent, leaf(name, v), &closing);
        }
        (Some(i), None) => {
            e.children.remove(i);
            if i > 0 && is_space(&e.children[i - 1]) {
                e.children.remove(i - 1);
            }
        }
        (None, None) => {}
    }
}

fn entry_path(e: &Element) -> Option<String> {
    (e.name == "game" || e.name == "folder")
        .then(|| e.child_text("path"))
        .flatten()
        .map(|p| normalize_rel_path(&p).to_lowercase())
}

/// Applies `patch` to a gamelist (`None`: the file does not exist yet).
pub fn patch_gamelist(xml: Option<&str>, patch: &GamelistPatch) -> Result<String, EsdeError> {
    let mut roots = match xml {
        Some(x) => parse_document(x).map_err(EsdeError::Xml)?,
        None => Vec::new(),
    };
    if !roots.iter().any(|e| e.name == "gameList") {
        roots.push(Element {
            name: "gameList".into(),
            attrs: Vec::new(),
            children: vec![Node::Text("\n".into())],
        });
    }
    if let Some(alt) = &patch.alternative_emulator {
        roots.retain(|e| e.name != "alternativeEmulator");
        if let Some(label) = alt {
            let at = roots.iter().position(|e| e.name == "gameList").unwrap_or(0);
            roots.insert(
                at,
                Element {
                    name: "alternativeEmulator".into(),
                    attrs: Vec::new(),
                    children: vec![
                        Node::Text("\n\t".into()),
                        Node::Elem(leaf("label", label)),
                        Node::Text("\n".into()),
                    ],
                },
            );
        }
    }
    let list = roots
        .iter_mut()
        .find(|e| e.name == "gameList")
        .ok_or_else(|| EsdeError::Xml("missing <gameList>".into()))?;
    for p in &patch.entries {
        let key = normalize_rel_path(&p.path).to_lowercase();
        let existing = list.children.iter_mut().find_map(|n| match n {
            Node::Elem(e) if entry_path(e).as_deref() == Some(key.as_str()) => Some(e),
            _ => None,
        });
        match existing {
            Some(e) => {
                let indent = child_indent(e);
                for (f, v) in &p.fields {
                    set_child(e, f, v.as_deref(), &indent);
                }
            }
            None => {
                let mut e = Element {
                    name: if p.folder { "folder" } else { "game" }.into(),
                    attrs: Vec::new(),
                    children: vec![Node::Text("\n\t".into())],
                };
                set_child(&mut e, "path", Some(&format!("./{}", p.path)), "\n\t\t");
                set_child(&mut e, "name", Some(&p.name), "\n\t\t");
                for (f, v) in &p.fields {
                    if v.is_some() {
                        set_child(&mut e, f, v.as_deref(), "\n\t\t");
                    }
                }
                insert_child(list, "\n\t", e, "\n");
            }
        }
    }
    Ok(write_document(&roots))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gamelist::parse_gamelist;

    const XML: &str = "<?xml version=\"1.0\"?>\n<gameList>\n\t<game>\n\t\t<path>./ActRaiser (France).zip</path>\n\t\t<name>ActRaiser &amp; co</name>\n\t\t<favorite>true</favorite>\n\t\t<playcount>3</playcount>\n\t\t<sortname>keep me</sortname>\n\t</game>\n</gameList>\n";

    fn entry(path: &str, fields: &[(&str, Option<&str>)]) -> EntryPatch {
        EntryPatch {
            path: path.into(),
            folder: false,
            name: "New Game".into(),
            fields: fields
                .iter()
                .map(|(k, v)| (k.to_string(), v.map(String::from)))
                .collect(),
        }
    }

    #[test]
    fn changes_only_the_given_fields() {
        let p = GamelistPatch {
            alternative_emulator: None,
            entries: vec![entry(
                "actraiser (france).zip",
                &[
                    ("favorite", None),
                    ("playcount", Some("4")),
                    ("playtime", Some("120")),
                ],
            )],
        };
        assert_eq!(
            patch_gamelist(Some(XML), &p).unwrap(),
            "<?xml version=\"1.0\"?>\n<gameList>\n\t<game>\n\t\t<path>./ActRaiser (France).zip</path>\n\t\t<name>ActRaiser &amp; co</name>\n\t\t<playcount>4</playcount>\n\t\t<sortname>keep me</sortname>\n\t\t<playtime>120</playtime>\n\t</game>\n</gameList>\n"
        );
    }

    #[test]
    fn adds_entries_and_the_system_emulator() {
        let p = GamelistPatch {
            alternative_emulator: Some(Some("Snes9x 2010".into())),
            entries: vec![entry(
                "Sub/New Game.zip",
                &[("favorite", Some("true")), ("playcount", None)],
            )],
        };
        let out = patch_gamelist(Some(XML), &p).unwrap();
        assert!(
            out.contains("<alternativeEmulator>\n\t<label>Snes9x 2010</label>\n</alternativeEmulator>\n<gameList>"),
            "{out}"
        );
        assert!(
            out.ends_with("\t\t<favorite>true</favorite>\n\t</game>\n</gameList>\n"),
            "{out}"
        );
        let gl = parse_gamelist(&out).unwrap();
        assert_eq!(gl.alternative_emulator.as_deref(), Some("Snes9x 2010"));
        assert_eq!(gl.entries.len(), 2);
        let n = &gl.entries[1];
        assert_eq!(n.path, "Sub/New Game.zip");
        assert_eq!(n.name.as_deref(), Some("New Game"));
        assert!(n.favorite);

        let cleared = GamelistPatch {
            alternative_emulator: Some(None),
            entries: vec![],
        };
        assert!(!patch_gamelist(Some(&out), &cleared)
            .unwrap()
            .contains("alternativeEmulator"));
    }

    #[test]
    fn creates_a_gamelist_and_folder_entries() {
        let mut e = entry("Mario Party 10", &[("playcount", Some("1"))]);
        e.folder = true;
        let out = patch_gamelist(
            None,
            &GamelistPatch {
                alternative_emulator: None,
                entries: vec![e],
            },
        )
        .unwrap();
        assert_eq!(
            out,
            "<?xml version=\"1.0\"?>\n<gameList>\n\t<folder>\n\t\t<path>./Mario Party 10</path>\n\t\t<name>New Game</name>\n\t\t<playcount>1</playcount>\n\t</folder>\n</gameList>\n"
        );
    }

    #[test]
    fn broken_xml_is_an_error() {
        assert!(patch_gamelist(Some("<gameList><game>"), &GamelistPatch::default()).is_err());
    }
}
