//! `registre.json` of an emulator: for every key GameUnite wrote, the value before its first
//! write and the last value it wrote (spec emulation §4.2).

use crate::model::{Domain, Value};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Owned {
    pub origin: Value,
    pub written: Value,
    pub domain: Domain,
    pub at: i64,
}

/// File role → joined key path → owned key.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Registry {
    pub files: BTreeMap<String, BTreeMap<String, Owned>>,
}

impl Registry {
    /// A broken file is treated as empty: GameUnite then owns nothing and overwrites nothing
    /// it did not write (the safe direction).
    pub fn load(path: &Path) -> Self {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let text = serde_json::to_string_pretty(self).map_err(std::io::Error::other)?;
        crate::apply::write_atomic(path, &text)
    }

    pub fn is_empty(&self) -> bool {
        self.files.values().all(BTreeMap::is_empty)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saves_and_loads() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("pcsx2").join("registre.json");
        let mut r = Registry::default();
        r.files.entry("main".into()).or_default().insert(
            "EmuCore/GS › upscale_multiplier".into(),
            Owned {
                origin: Value::str("1"),
                written: Value::Int(6),
                domain: Domain::Quality,
                at: 1,
            },
        );
        r.save(&p).unwrap();
        assert_eq!(Registry::load(&p), r);
    }

    #[test]
    fn a_missing_or_broken_file_is_empty() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(
            Registry::load(&dir.path().join("none.json")),
            Registry::default()
        );
        let p = dir.path().join("bad.json");
        std::fs::write(&p, "{").unwrap();
        assert_eq!(Registry::load(&p), Registry::default());
    }
}
