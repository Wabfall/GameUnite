//! `home.json`: the user's file, or the built-in default.

use gu_library::HomeSpec;
use std::path::Path;

pub const DEFAULT_HOME: &str = include_str!("home_default.json");

pub fn default_home() -> HomeSpec {
    serde_json::from_str(DEFAULT_HOME).expect("built-in home.json is valid")
}

/// The user's `home.json` when it exists and is valid; otherwise the default,
/// with a warning when the file exists but cannot be read.
pub fn load_home(path: &Path) -> (HomeSpec, Option<String>) {
    match std::fs::read_to_string(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (default_home(), None),
        Err(e) => (default_home(), Some(format!("{}: {e}", path.display()))),
        Ok(text) => match serde_json::from_str::<HomeSpec>(&text) {
            Ok(spec) => (spec, None),
            Err(e) => (default_home(), Some(format!("{}: {e}", path.display()))),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_valid_and_generic() {
        let spec = default_home();
        let kinds: Vec<&str> = spec.rows.iter().map(|r| r.kind.as_str()).collect();
        assert_eq!(kinds[0], "continue");
        assert!(kinds.contains(&"systems") && kinds.contains(&"collections"));
        assert!(
            spec.rows.iter().all(|r| r.collection.is_none()),
            "no user collection by default"
        );
        let kid: Vec<&str> = spec
            .rows
            .iter()
            .filter(|r| r.visible_in_kid_mode)
            .map(|r| r.kind.as_str())
            .collect();
        assert_eq!(
            kid,
            vec![
                "continue",
                "favorites",
                "systems",
                "top_rated",
                "collections",
                "random"
            ]
        );
    }

    #[test]
    fn user_file_wins_and_broken_file_falls_back() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("home.json");
        assert_eq!(load_home(&p), (default_home(), None));
        std::fs::write(&p, r#"{"rows":[{"type":"favorites"}]}"#).unwrap();
        let (spec, w) = load_home(&p);
        assert_eq!(spec.rows.len(), 1);
        assert!(w.is_none());
        std::fs::write(&p, "{ broken").unwrap();
        let (spec, w) = load_home(&p);
        assert_eq!(spec, default_home());
        assert!(w.unwrap().contains("home.json"));
    }
}
