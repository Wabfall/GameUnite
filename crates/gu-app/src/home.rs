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

/// Writes `home.json` with only the useful keys (no `null`, `false` nor empty list); the
/// previous file is kept as `home.json.bak`. Refusals: the codes of `HomeSpec::check`.
pub fn save_home(path: &Path, spec: &HomeSpec) -> Result<(), String> {
    spec.check()?;
    let mut v = serde_json::to_value(spec).map_err(|e| e.to_string())?;
    compact(&mut v);
    let text = serde_json::to_string_pretty(&v).map_err(|e| e.to_string())? + "\n";
    backup(path).map_err(|e| e.to_string())?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, text)
        .and_then(|_| std::fs::rename(&tmp, path))
        .map_err(|e| e.to_string())
}

/// Back to the built-in home: the file goes to `home.json.bak`.
pub fn reset_home(path: &Path) -> std::io::Result<()> {
    if path.is_file() {
        backup(path)?;
        std::fs::remove_file(path)?;
    }
    Ok(())
}

fn backup(path: &Path) -> std::io::Result<()> {
    if path.is_file() {
        std::fs::copy(path, path.with_extension("json.bak"))?;
    }
    Ok(())
}

fn compact(v: &mut serde_json::Value) {
    use serde_json::Value;
    match v {
        Value::Object(m) => {
            m.retain(|_, x| {
                !(x.is_null()
                    || *x == Value::Bool(false)
                    || x.as_array().is_some_and(|a| a.is_empty()))
            });
            m.values_mut().for_each(compact);
        }
        Value::Array(a) => a.iter_mut().for_each(compact),
        _ => {}
    }
}

/// Library game ids of the started, unfinished RA games, in the API's order (latest first).
pub fn cheevos_rows(
    progress: &[(u32, u32, u32)],
    local: &[(gu_core::GameId, u32)],
) -> Vec<gu_core::GameId> {
    progress
        .iter()
        .filter(|(_, earned, total)| *earned > 0 && earned < total)
        .filter_map(|(ra, _, _)| local.iter().find(|(_, r)| r == ra).map(|(id, _)| *id))
        .collect()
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
                "remote",
                "favorites",
                "systems",
                "top_rated",
                "collections",
                "random"
            ]
        );
    }

    #[test]
    fn cheevos_in_progress_lists_started_games_known_locally() {
        let rows = cheevos_rows(
            &[(228, 5, 10), (300, 10, 10), (999, 1, 3)],
            &[(1, 228), (2, 300)],
        );
        assert_eq!(rows, vec![1]);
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

    #[test]
    fn saves_compact_json_with_a_backup_and_resets() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("home.json");
        let mut spec = default_home();
        spec.rows.truncate(2);
        save_home(&p, &spec).unwrap();
        let text = std::fs::read_to_string(&p).unwrap();
        assert!(!text.contains("null") && !text.contains("false"), "{text}");
        assert!(text.contains("\"type\": \"continue\""));
        assert_eq!(load_home(&p).0, spec);
        spec.rows.truncate(1);
        save_home(&p, &spec).unwrap();
        let bak: gu_library::HomeSpec =
            serde_json::from_str(&std::fs::read_to_string(p.with_extension("json.bak")).unwrap())
                .unwrap();
        assert_eq!(bak.rows.len(), 2, "the previous file is kept");
        spec.rows.clear();
        assert_eq!(save_home(&p, &spec), Err("home_empty".into()));
        assert_eq!(
            load_home(&p).0.rows.len(),
            1,
            "a refused spec writes nothing"
        );
        reset_home(&p).unwrap();
        assert!(!p.exists());
        assert_eq!(load_home(&p).0, default_home());
        reset_home(&p).unwrap();
    }
}
