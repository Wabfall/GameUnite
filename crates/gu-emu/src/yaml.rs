//! The YAML that RPCS3 writes: maps indented by two spaces, scalars after `key: `. Edited line
//! by line (a YAML library would reformat the file, and RPCS3 ignores a whole file that has
//! one unknown key: nothing is ever added but the asked key).

use crate::doc::{Doc, EditError};
use crate::model::{KeyPath, Value};
use crate::text::Lines;

pub struct Yaml {
    text: Lines,
}

/// `(indent, key, rest after the colon)` of a `key:` line.
fn entry(line: &str) -> Option<(usize, &str, &str)> {
    let indent = line.len() - line.trim_start_matches(' ').len();
    let t = &line[indent..];
    if t.is_empty() || t.starts_with('#') || t.starts_with('-') {
        return None;
    }
    let (k, rest) = if let Some(i) = t.find(": ") {
        (&t[..i], &t[i + 2..])
    } else {
        (t.strip_suffix(':')?, "")
    };
    Some((indent, k, rest))
}

fn unquote(s: &str) -> &str {
    s.strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .or_else(|| s.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')))
        .unwrap_or(s)
}

impl Yaml {
    pub fn parse(text: &str) -> Self {
        Self {
            text: Lines::parse(text),
        }
    }

    /// Line of the key at `path`.
    fn find(&self, path: &[String]) -> Option<usize> {
        let mut stack: Vec<(usize, &str)> = Vec::new();
        for (i, line) in self.text.lines.iter().enumerate() {
            let Some((indent, key, _)) = entry(line) else {
                continue;
            };
            while stack.last().is_some_and(|(d, _)| *d >= indent) {
                stack.pop();
            }
            stack.push((indent, key));
            if stack.len() == path.len() && stack.iter().zip(path).all(|((_, k), p)| *k == p) {
                return Some(i);
            }
        }
        None
    }

    /// End of the block of the map at line `i` (first later line indented as much or less).
    fn block_end(&self, i: usize, indent: usize) -> usize {
        (i + 1..self.text.lines.len())
            .find(|&j| entry(&self.text.lines[j]).is_some_and(|(d, _, _)| d <= indent))
            .unwrap_or(self.text.lines.len())
    }
}

impl Doc for Yaml {
    /// A value is present only when text follows the colon (`Adapter: ""` gives `""`).
    fn get(&self, key: &KeyPath) -> Option<Value> {
        let i = self.find(&key.0)?;
        let (_, _, rest) = entry(&self.text.lines[i])?;
        (!rest.trim().is_empty()).then(|| Value::str(unquote(rest.trim())))
    }

    fn set(&mut self, key: &KeyPath, value: &Value) -> Result<(), EditError> {
        let Some((last, parents)) = key.0.split_last() else {
            return Err(EditError::BadPath(key.joined()));
        };
        if let Some(i) = self.find(&key.0) {
            let (indent, k, rest) = entry(&self.text.lines[i]).expect("found an entry");
            if rest.is_empty() && self.block_end(i, indent) > i + 1 {
                return Err(EditError::NotScalar(key.joined()));
            }
            let k = k.to_string();
            match value.text() {
                Some(v) => self.text.lines[i] = format!("{}{k}: {v}", " ".repeat(indent)),
                None => {
                    self.text.lines.remove(i);
                }
            }
            return Ok(());
        }
        let Some(v) = value.text() else {
            return Ok(());
        };
        let (at, indent) = if parents.is_empty() {
            (self.text.lines.len(), 0)
        } else {
            let p = self
                .find(parents)
                .ok_or_else(|| EditError::MissingParent(key.joined()))?;
            let pi = entry(&self.text.lines[p]).expect("found an entry").0;
            let child = self
                .text
                .lines
                .get(p + 1)
                .and_then(|l| entry(l))
                .map(|(d, _, _)| d)
                .filter(|d| *d > pi)
                .unwrap_or(pi + 2);
            (self.block_end(p, pi), child)
        };
        self.text
            .lines
            .insert(at, format!("{}{last}: {v}", " ".repeat(indent)));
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

    #[test]
    fn reads_nested_scalars() {
        let y = Yaml::parse(RPCS3);
        assert_eq!(
            y.get(&KeyPath::new(&["Video", "Resolution Scale"])),
            Some(Value::str("100"))
        );
        assert_eq!(
            y.get(&KeyPath::new(&["Video", "Vulkan", "Adapter"])),
            Some(Value::str(""))
        );
        assert_eq!(y.get(&KeyPath::new(&["Video"])), None);
        assert_eq!(y.get(&KeyPath::new(&["Audio", "x"])), None);
    }

    #[test]
    fn replaces_in_place() {
        let mut y = Yaml::parse(RPCS3);
        y.set(
            &KeyPath::new(&["Player 1 Input", "Device"]),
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
            &KeyPath::new(&["Video", "Anisotropic Filter Override"]),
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
            y.set(&KeyPath::new(&["Audio", "x"]), &Value::Int(1)),
            Err(EditError::MissingParent(_))
        ));
        assert!(matches!(
            y.set(&KeyPath::new(&["Video"]), &Value::Int(1)),
            Err(EditError::NotScalar(_))
        ));
    }
}
