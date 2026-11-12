//! What a domain asks for: a value at a key of an emulator's file.

use serde::{Deserialize, Serialize};

/// A configuration value. `Absent` removes the key.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "t", content = "v", rename_all = "lowercase")]
pub enum Value {
    Str(String),
    Int(i64),
    Float(f64),
    Bool(bool),
    Absent,
    Many(Vec<String>),
}

impl Value {
    pub fn str(s: impl Into<String>) -> Self {
        Value::Str(s.into())
    }

    /// The text form, used to compare values across formats (`None` for `Absent`).
    pub fn text(&self) -> Option<String> {
        match self {
            Value::Str(s) => Some(s.clone()),
            Value::Int(i) => Some(i.to_string()),
            Value::Float(f) => Some(f.to_string()),
            Value::Bool(b) => Some(b.to_string()),
            Value::Absent => None,
            Value::Many(v) => Some(v.join("\n")),
        }
    }
}

/// Text form of an optional value read from a file.
pub fn text_of(v: &Option<Value>) -> Option<String> {
    v.as_ref().and_then(Value::text)
}

/// Where a value lives: `[section, key]` or `[key]` for INI and `.cfg`; a path of keys for
/// TOML, JSON, YAML and XML (element names); empty for a whole file.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct KeyPath(pub Vec<String>);

impl KeyPath {
    pub fn new<S: AsRef<str>>(parts: &[S]) -> Self {
        KeyPath(parts.iter().map(|p| p.as_ref().to_string()).collect())
    }

    pub fn whole() -> Self {
        KeyPath(Vec::new())
    }

    /// Display and registry form: parts joined by ` › `.
    pub fn joined(&self) -> String {
        self.0.join(" › ")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Domain {
    Pads,
    Quality,
    Cheevos,
    /// Tests and `--prepare` checks.
    Test,
}

impl Domain {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "pads" => Some(Domain::Pads),
            "quality" => Some(Domain::Quality),
            "cheevos" => Some(Domain::Cheevos),
            _ => None,
        }
    }
}

/// `key = value` or `key=value`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sep {
    Spaced,
    Tight,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// INI; Qt files (`qt-config.ini`) are `Ini(Sep::Tight)`.
    Ini(Sep),
    /// Sections whose body is a list of bare lines (Dolphin's `[OnFrame_Enabled]`).
    IniList,
    /// RetroArch: `key = "value"`.
    RetroArchCfg,
    Toml,
    Json,
    Yaml,
    /// YAML that creates the missing parents of a new key (RPCS3's `patch_config.yml`).
    YamlCreate,
    Xml,
    /// The whole file is one value.
    Whole,
}

/// One value a domain wants in an emulator's file.
#[derive(Debug, Clone, PartialEq)]
pub struct Intent {
    /// Role of the file in the emulator's definition (`main`, `gfx`, `gcpad`…).
    pub role: &'static str,
    /// Game id of a per-game file (a role whose paths contain `{GAME}`).
    pub game: Option<String>,
    pub key: KeyPath,
    pub value: Value,
    pub domain: Domain,
    /// Shown by `--prepare --dry-run` and in the reports.
    pub reason: String,
}

impl Intent {
    pub fn new(
        role: &'static str,
        key: KeyPath,
        value: Value,
        domain: Domain,
        reason: impl Into<String>,
    ) -> Self {
        Self {
            role,
            game: None,
            key,
            value,
            domain,
            reason: reason.into(),
        }
    }

    /// The same intent for one game's file.
    pub fn with_game(mut self, game: impl Into<String>) -> Self {
        self.game = Some(game.into());
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_forms_compare_across_formats() {
        assert_eq!(Value::Bool(true).text().as_deref(), Some("true"));
        assert_eq!(Value::Int(6).text().as_deref(), Some("6"));
        assert_eq!(Value::Float(1.5).text().as_deref(), Some("1.5"));
        assert_eq!(Value::Absent.text(), None);
        assert_eq!(text_of(&Some(Value::str("x"))).as_deref(), Some("x"));
    }

    #[test]
    fn values_round_trip_in_json() {
        for v in [
            Value::str("a"),
            Value::Int(3),
            Value::Bool(false),
            Value::Absent,
        ] {
            let s = serde_json::to_string(&v).unwrap();
            assert_eq!(serde_json::from_str::<Value>(&s).unwrap(), v);
        }
    }

    #[test]
    fn many_compares_as_lines() {
        assert_eq!(
            Value::Many(vec!["a".into(), "b".into()]).text().as_deref(),
            Some("a\nb")
        );
    }

    #[test]
    fn key_paths_join_for_display() {
        assert_eq!(
            KeyPath::new(&["EmuCore/GS", "upscale_multiplier"]).joined(),
            "EmuCore/GS › upscale_multiplier"
        );
        assert_eq!(KeyPath::whole().joined(), "");
    }
}
