//! The YAML that RPCS3 writes: maps indented by two spaces, scalars after `key: `. Edited line
//! by line (a YAML library would reformat the file, and RPCS3 ignores a whole file that has
//! one unknown key: nothing is ever added but the asked key).

use crate::doc::{Doc, EditError};
use crate::model::{KeyPath, Value};
use crate::text::Lines;

pub struct Yaml {
    text: Lines,
    /// Missing parents are created at the end of the file (`YamlCreate`).
    create_parents: bool,
}

struct Entry<'a> {
    indent: usize,
    /// The key as written, quotes included.
    raw_key: &'a str,
    /// The key without its quotes (for lookup).
    key: String,
    /// Text after the colon (one leading space removed).
    rest: &'a str,
}

fn unescape_double(s: &str) -> String {
    let mut out = String::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('\\') => out.push('\\'),
                Some('"') => out.push('"'),
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some('t') => out.push('\t'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// `(indent, raw key, unquoted key, rest after the colon)` of a `key:` line.
fn entry(line: &str) -> Option<Entry<'_>> {
    let indent = line.len() - line.trim_start_matches(' ').len();
    let t = &line[indent..];
    if t.is_empty() || t.starts_with('#') || t.starts_with('-') {
        return None;
    }
    let (raw_key, key, after) = if let Some(body) = t.strip_prefix('"') {
        let mut end = None;
        let mut escaped = false;
        for (i, c) in body.char_indices() {
            if escaped {
                escaped = false;
                continue;
            }
            match c {
                '\\' => escaped = true,
                '"' => {
                    end = Some(i);
                    break;
                }
                _ => {}
            }
        }
        let end = end?;
        (
            &t[..end + 2],
            unescape_double(&body[..end]),
            t.get(end + 2..)?.strip_prefix(':')?,
        )
    } else if let Some(body) = t.strip_prefix('\'') {
        let bytes = body.as_bytes();
        let mut end = None;
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == b'\'' {
                if i + 1 < bytes.len() && bytes[i + 1] == b'\'' {
                    i += 2;
                    continue;
                }
                end = Some(i);
                break;
            }
            i += 1;
        }
        let end = end?;
        (
            &t[..end + 2],
            body[..end].replace("''", "'"),
            t.get(end + 2..)?.strip_prefix(':')?,
        )
    } else {
        let bytes = t.as_bytes();
        let mut colon = None;
        for (i, b) in bytes.iter().enumerate() {
            if *b == b':' && (i + 1 == bytes.len() || bytes[i + 1] == b' ') {
                colon = Some(i);
                break;
            }
        }
        let i = colon?;
        (&t[..i], t[..i].trim_end().to_string(), &t[i + 1..])
    };
    let rest = after.strip_prefix(' ').unwrap_or(after);
    Some(Entry {
        indent,
        raw_key,
        key,
        rest,
    })
}

fn unquote_scalar(s: &str) -> String {
    if let Some(body) = s.strip_prefix('"') {
        if let Some(end) = closing_double(body) {
            return unescape_double(&body[..end]);
        }
    }
    if let Some(body) = s.strip_prefix('\'') {
        if let Some(end) = closing_single(body) {
            return body[..end].replace("''", "'");
        }
    }
    s.to_string()
}

fn closing_double(body: &str) -> Option<usize> {
    let mut escaped = false;
    for (i, c) in body.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        match c {
            '\\' => escaped = true,
            '"' => return Some(i),
            _ => {}
        }
    }
    None
}

fn closing_single(body: &str) -> Option<usize> {
    let bytes = body.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\'' {
            if i + 1 < bytes.len() && bytes[i + 1] == b'\'' {
                i += 2;
                continue;
            }
            return Some(i);
        }
        i += 1;
    }
    None
}

fn escape_double(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            _ => out.push(c),
        }
    }
    out
}

fn needs_quotes(s: &str) -> bool {
    if s.is_empty() || s.trim() != s {
        return true;
    }
    s.chars().any(|c| {
        matches!(
            c,
            ':' | '#'
                | '"'
                | '\''
                | '['
                | ']'
                | '{'
                | '}'
                | ','
                | '&'
                | '*'
                | '?'
                | '|'
                | '>'
                | '!'
                | '%'
                | '@'
                | '`'
                | '\\'
                | '\n'
                | '\r'
                | '\t'
        )
    })
}

fn quoted(s: &str) -> String {
    if needs_quotes(s) {
        format!("\"{}\"", escape_double(s))
    } else {
        s.to_string()
    }
}

/// The YAML text of a value; strings are quoted when they would otherwise change meaning.
fn rendered(value: &Value) -> Option<String> {
    match value {
        Value::Absent => None,
        Value::Str(s) => Some(quoted(s)),
        other => other.text(),
    }
}

impl Yaml {
    pub fn parse(text: &str) -> Self {
        Self {
            text: Lines::parse(text),
            create_parents: false,
        }
    }

    pub fn parse_create(text: &str) -> Self {
        Self {
            text: Lines::parse(text),
            create_parents: true,
        }
    }

    /// Line of the key at `path`.
    fn find(&self, path: &[String]) -> Option<usize> {
        let mut stack: Vec<(usize, String)> = Vec::new();
        for (i, line) in self.text.lines.iter().enumerate() {
            let Some(e) = entry(line) else {
                continue;
            };
            while stack.last().is_some_and(|(d, _)| *d >= e.indent) {
                stack.pop();
            }
            stack.push((e.indent, e.key));
            if stack.len() == path.len() && stack.iter().zip(path).all(|((_, k), p)| k == p) {
                return Some(i);
            }
        }
        None
    }

    /// End of the block of the map at line `i` (first later line indented as much or less).
    fn block_end(&self, i: usize, indent: usize) -> usize {
        (i + 1..self.text.lines.len())
            .find(|&j| entry(&self.text.lines[j]).is_some_and(|e| e.indent <= indent))
            .unwrap_or(self.text.lines.len())
    }

    /// Indent of the first child of the entry at line `i`, or two more spaces.
    fn child_indent(&self, i: usize, indent: usize) -> usize {
        (i + 1..self.block_end(i, indent))
            .find_map(|j| entry(&self.text.lines[j]).map(|e| e.indent))
            .filter(|d| *d > indent)
            .unwrap_or(indent + 2)
    }
}

impl Doc for Yaml {
    /// A value is present only when text follows the colon (`Adapter: ""` gives `""`).
    fn get(&self, key: &KeyPath) -> Option<Value> {
        let i = self.find(&key.0)?;
        let e = entry(&self.text.lines[i])?;
        (!e.rest.trim().is_empty()).then(|| Value::str(unquote_scalar(e.rest.trim())))
    }

    fn set(&mut self, key: &KeyPath, value: &Value) -> Result<(), EditError> {
        let Some((_last, parents)) = key.0.split_last() else {
            return Err(EditError::BadPath(key.joined()));
        };
        if let Some(i) = self.find(&key.0) {
            let e = entry(&self.text.lines[i]).expect("found an entry");
            if e.rest.is_empty() && self.block_end(i, e.indent) > i + 1 {
                return Err(EditError::NotScalar(key.joined()));
            }
            let raw = e.raw_key.to_string();
            let indent = e.indent;
            match rendered(value) {
                Some(v) => self.text.lines[i] = format!("{}{raw}: {v}", " ".repeat(indent)),
                None => {
                    self.text.lines.remove(i);
                }
            }
            return Ok(());
        }
        let Some(v) = rendered(value) else {
            return Ok(());
        };
        // Deepest parent that already exists; the rest of the chain is created with it.
        let mut k = parents.len();
        while k > 0 && self.find(&key.0[..k]).is_none() {
            k -= 1;
        }
        if !self.create_parents && k < parents.len() {
            return Err(EditError::MissingParent(key.joined()));
        }
        let (at, first_indent) = if k == 0 {
            (self.text.lines.len(), 0)
        } else {
            let p = self.find(&key.0[..k]).expect("prefix found");
            let e = entry(&self.text.lines[p]).expect("found an entry");
            if !e.rest.is_empty() {
                return Err(EditError::MissingParent(key.joined()));
            }
            (self.block_end(p, e.indent), self.child_indent(p, e.indent))
        };
        let missing = &key.0[k..];
        let lines: Vec<String> = missing
            .iter()
            .enumerate()
            .map(|(n, part)| {
                let indent = first_indent + n * 2;
                let pad = " ".repeat(indent);
                let name = quoted(part);
                if n + 1 == missing.len() {
                    format!("{pad}{name}: {v}")
                } else {
                    format!("{pad}{name}:")
                }
            })
            .collect();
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

    const RPCS3: &str = "Core:\n  PPU Decoder: Recompiler (LLVM)\nVideo:\n  Renderer: Vulkan\n  Resolution Scale: 100\n  Vulkan:\n    Adapter: \"\"\nPlayer 1 Input:\n  Handler: SDL\n  Device: Xbox 360 Controller 1\n";

    fn k(p: &[&str]) -> KeyPath {
        KeyPath::new(p)
    }

    #[test]
    fn reads_nested_scalars() {
        let y = Yaml::parse(RPCS3);
        assert_eq!(
            y.get(&k(&["Video", "Resolution Scale"])),
            Some(Value::str("100"))
        );
        assert_eq!(
            y.get(&k(&["Video", "Vulkan", "Adapter"])),
            Some(Value::str(""))
        );
        assert_eq!(y.get(&k(&["Video"])), None);
        assert_eq!(y.get(&k(&["Audio", "x"])), None);
    }

    #[test]
    fn replaces_in_place() {
        let mut y = Yaml::parse(RPCS3);
        y.set(
            &k(&["Player 1 Input", "Device"]),
            &Value::str("XInput Controller 1"),
        )
        .unwrap();
        assert_eq!(
            y.render(),
            RPCS3.replace("Xbox 360 Controller 1", "XInput Controller 1")
        );
    }

    #[test]
    fn adds_under_an_existing_parent() {
        let mut y = Yaml::parse(RPCS3);
        y.set(
            &k(&["Video", "Anisotropic Filter Override"]),
            &Value::Int(16),
        )
        .unwrap();
        assert!(y
            .render()
            .contains("    Adapter: \"\"\n  Anisotropic Filter Override: 16\nPlayer 1 Input:"));
    }

    #[test]
    fn refuses_a_missing_parent_and_a_map() {
        let mut y = Yaml::parse(RPCS3);
        assert!(matches!(
            y.set(&k(&["Audio", "x"]), &Value::Int(1)),
            Err(EditError::MissingParent(_))
        ));
        // A map where a scalar is asked still refuses.
        assert!(matches!(
            y.set(&k(&["Video"]), &Value::Int(1)),
            Err(EditError::NotScalar(_))
        ));
    }

    #[test]
    fn creates_missing_nested_parents() {
        let mut y = Yaml::parse_create(RPCS3);
        y.set(&k(&["Patches", "Game", "x"]), &Value::Bool(true))
            .unwrap();
        assert!(
            y.render().ends_with("Patches:\n  Game:\n    x: true\n"),
            "{}",
            y.render()
        );
    }

    #[test]
    fn creates_a_missing_child_under_an_existing_nested_map() {
        let mut y = Yaml::parse_create(RPCS3);
        y.set(&k(&["Video", "Vulkan", "Device"]), &Value::str("RTX 5070"))
            .unwrap();
        assert!(y
            .render()
            .contains("    Adapter: \"\"\n    Device: RTX 5070\nPlayer 1 Input:"));
    }

    #[test]
    fn a_scalar_parent_refuses_a_child() {
        let mut y = Yaml::parse("Video: Vulkan\n");
        assert!(matches!(
            y.set(&k(&["Video", "Renderer"]), &Value::str("x")),
            Err(EditError::MissingParent(_))
        ));
    }

    #[test]
    fn reads_quoted_keys() {
        let y = Yaml::parse("Games:\n  \"Demon's Souls\":\n    BLUS30443: [ 01.00 ]\n");
        assert_eq!(
            y.get(&k(&["Games", "Demon's Souls", "BLUS30443"])),
            Some(Value::str("[ 01.00 ]"))
        );
    }

    #[test]
    fn insertion_quotes_keys_that_need_it() {
        let mut y = Yaml::parse_create("");
        y.set(&k(&["Patches", "Demon's Souls"]), &Value::Bool(true))
            .unwrap();
        assert_eq!(y.render(), "Patches:\n  \"Demon's Souls\": true\n");
    }

    #[test]
    fn insertion_escapes_quotes_and_backslashes() {
        let mut y = Yaml::parse("");
        y.set(&k(&[r#"He said "hi"\x"#]), &Value::Bool(false))
            .unwrap();
        assert_eq!(y.render(), "\"He said \\\"hi\\\"\\\\x\": false\n");
    }

    #[test]
    fn string_values_are_quoted_only_when_needed() {
        let mut y = Yaml::parse("");
        y.set(&k(&["Note"]), &Value::str("a: b")).unwrap();
        y.set(&k(&["Empty"]), &Value::str("")).unwrap();
        y.set(&k(&["Plain"]), &Value::str("Async with Shader Interpreter"))
            .unwrap();
        assert_eq!(
            y.render(),
            "Note: \"a: b\"\nEmpty: \"\"\nPlain: Async with Shader Interpreter\n"
        );
    }

    #[test]
    fn inserted_quoted_keys_round_trip_through_open() {
        let mut y = Yaml::parse_create("Video:\n  Renderer: Vulkan\n");
        y.set(&k(&["Patches", "Demon's Souls"]), &Value::Bool(true))
            .unwrap();
        let text = y.render();
        let doc = crate::open(crate::model::Format::YamlCreate, &text).unwrap();
        assert_eq!(
            doc.get(&k(&["Patches", "Demon's Souls"])),
            Some(Value::str("true"))
        );
    }

    #[test]
    fn untouched_text_comes_back_byte_for_byte() {
        assert_eq!(Yaml::parse(RPCS3).render(), RPCS3);
    }
}
