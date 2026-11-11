//! `collections/custom-<name>.cfg`: one `%ROMPATH%/<system>/<file>` per line.

use std::path::Path;

#[derive(Debug, Clone, PartialEq)]
pub struct CustomCollection {
    pub name: String,
    /// `(system, path relative to the system folder)`
    pub games: Vec<(String, String)>,
}

pub fn parse_collection(name: &str, text: &str) -> CustomCollection {
    let games = text
        .lines()
        .filter_map(|line| {
            let line = line.trim().replace('\\', "/");
            let rest = line.strip_prefix("%ROMPATH%")?.trim_start_matches('/');
            let (system, path) = rest.split_once('/')?;
            (!system.is_empty() && !path.is_empty()).then(|| (system.to_string(), path.to_string()))
        })
        .collect();
    CustomCollection {
        name: name.to_string(),
        games,
    }
}

/// All custom collections of a `collections` folder, plus warnings for unreadable files.
pub fn read_collections(dir: &Path) -> (Vec<CustomCollection>, Vec<String>) {
    let mut cols = Vec::new();
    let mut warnings = Vec::new();
    let Ok(rd) = std::fs::read_dir(dir) else {
        return (cols, warnings);
    };
    for entry in rd.flatten() {
        let file = entry.file_name().to_string_lossy().into_owned();
        let Some(name) = file
            .strip_prefix("custom-")
            .and_then(|n| n.strip_suffix(".cfg"))
        else {
            continue;
        };
        match crate::read_to_string(&entry.path()) {
            Ok(text) => cols.push(parse_collection(name, &text)),
            Err(e) => warnings.push(e.to_string()),
        }
    }
    cols.sort_by(|a, b| a.name.cmp(&b.name));
    (cols, warnings)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_rompath_lines() {
        let c = parse_collection(
            "Canapé",
            "%ROMPATH%/switch/Mario Kart 8 Deluxe.nsp\r\n%ROMPATH%\\snes\\sub\\A.zip\n\nbroken\n",
        );
        assert_eq!(c.name, "Canapé");
        assert_eq!(
            c.games,
            vec![
                ("switch".to_string(), "Mario Kart 8 Deluxe.nsp".to_string()),
                ("snes".to_string(), "sub/A.zip".to_string()),
            ]
        );
    }

    #[test]
    fn reads_custom_cfg_files() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("custom-RPG.cfg"), "%ROMPATH%/snes/A.zip\n").unwrap();
        std::fs::write(dir.path().join("other.txt"), "x").unwrap();
        let (cols, warnings) = read_collections(dir.path());
        assert!(warnings.is_empty());
        assert_eq!(cols.len(), 1);
        assert_eq!(cols[0].name, "RPG");
    }
}
