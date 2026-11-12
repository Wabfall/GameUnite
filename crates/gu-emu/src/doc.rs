//! One open configuration file, whatever its format.

use crate::model::{Format, KeyPath, Value};

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum EditError {
    #[error("{0}: key path of the wrong length for this format")]
    BadPath(String),
    #[error("{0}: not found")]
    NotFound(String),
    #[error("{0}: parent missing")]
    MissingParent(String),
    #[error("{0}: not a single value")]
    NotScalar(String),
    #[error("parse error: {0}")]
    Parse(String),
}

pub trait Doc {
    /// The value at `key`, `None` when absent.
    fn get(&self, key: &KeyPath) -> Option<Value>;
    /// Sets (or removes, with `Value::Absent`) the value at `key`.
    fn set(&mut self, key: &KeyPath, value: &Value) -> Result<(), EditError>;
    /// The file's new content.
    fn render(&self) -> String;
}

pub fn open(format: Format, text: &str) -> Result<Box<dyn Doc>, EditError> {
    Ok(match format {
        Format::Ini(sep) => Box::new(crate::ini::Ini::parse(text, sep)),
        Format::IniList => Box::new(crate::inilist::IniList::parse(text)),
        Format::RetroArchCfg => Box::new(crate::cfg::Cfg::parse(text)),
        Format::Toml => Box::new(crate::toml::Toml::parse(text)?),
        Format::Json => Box::new(crate::json::Json::parse(text)?),
        Format::Yaml => Box::new(crate::yaml::Yaml::parse(text)),
        Format::YamlCreate => Box::new(crate::yaml::Yaml::parse_create(text)),
        Format::Xml => Box::new(crate::xml::Xml::parse(text)),
        Format::Whole => Box::new(crate::whole::Whole::parse(text)),
    })
}
