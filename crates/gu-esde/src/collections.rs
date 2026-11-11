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

pub fn file_name(name: &str) -> String {
    format!("custom-{name}.cfg")
}

/// ES-DE's format: one `%ROMPATH%/<system>/<path>` per line.
pub fn format_collection(games: &[(String, String)]) -> String {
    games
        .iter()
        .map(|(system, path)| format!("%ROMPATH%/{system}/{path}\n"))
        .collect()
}

/// Writes `custom-<name>.cfg` through a temporary file; the previous version is kept as
/// `custom-<name>.cfg.bak-gameunite`.
pub fn write_collection(dir: &Path, name: &str, games: &[(String, String)]) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let file = dir.join(file_name(name));
    let tmp = dir.join(format!("{}.tmp-gameunite", file_name(name)));
    std::fs::write(&tmp, format_collection(games))?;
    if file.exists() {
        std::fs::copy(
            &file,
            dir.join(format!("{}.bak-gameunite", file_name(name))),
        )?;
    }
    std::fs::rename(&tmp, &file)
}

/// Removes `custom-<name>.cfg`, kept as `.bak-gameunite`; nothing to do when it is absent.
pub fn remove_collection(dir: &Path, name: &str) -> std::io::Result<()> {
    let file = dir.join(file_name(name));
    if !file.exists() {
        return Ok(());
    }
    std::fs::rename(
        &file,
        dir.join(format!("{}.bak-gameunite", file_name(name))),
    )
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
    fn writes_and_removes_with_a_backup() {
        let dir = tempfile::tempdir().unwrap();
        let games = vec![
            ("snes".to_string(), "A b.zip".to_string()),
            ("n64".to_string(), "sub/C.z64".to_string()),
        ];
        write_collection(dir.path(), "Canapé", &games).unwrap();
        let text = std::fs::read_to_string(dir.path().join("custom-Canapé.cfg")).unwrap();
        assert_eq!(text, "%ROMPATH%/snes/A b.zip\n%ROMPATH%/n64/sub/C.z64\n");
        assert_eq!(parse_collection("Canapé", &text).games, games, "reads back");
        write_collection(dir.path(), "Canapé", &games[..1]).unwrap();
        assert!(dir.path().join("custom-Canapé.cfg.bak-gameunite").is_file());
        remove_collection(dir.path(), "Canapé").unwrap();
        remove_collection(dir.path(), "Absente").unwrap();
        assert!(!dir.path().join("custom-Canapé.cfg").exists());
        let (cols, _) = read_collections(dir.path());
        assert!(cols.is_empty(), "backups are not collections");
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
