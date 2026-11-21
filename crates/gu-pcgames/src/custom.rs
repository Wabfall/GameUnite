//! Games added by hand: a program, an app bundle, a shortcut or a link GameUnite does not find
//! by itself (a small launcher, a standalone game, a `zaap://` or `steam://` link…).

use crate::{exec_uri_in, PcGame, Store};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Default)]
pub struct CustomGame {
    /// Stable id, kept across renames (`custom:<id>` in the library).
    pub id: String,
    pub name: String,
    /// A program, a `.app`, a `.lnk`/`.url`/`.desktop` shortcut, or a URI (`zaap://…`).
    pub target: String,
    pub args: Vec<String>,
    /// Working folder; the program's own folder when empty.
    pub start_dir: Option<String>,
}

/// A link opened by its handler rather than a program started directly.
fn is_link(target: &str) -> bool {
    target.contains("://")
}

/// Shortcuts are opened by the system: they carry their own target and arguments.
fn is_shortcut(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| matches!(e.to_ascii_lowercase().as_str(), "lnk" | "url" | "desktop"))
}

pub fn custom_games(list: &[CustomGame]) -> Vec<PcGame> {
    list.iter()
        .filter(|c| !c.id.is_empty() && !c.target.trim().is_empty())
        .map(|c| {
            let target = c.target.trim();
            let path = PathBuf::from(target);
            let (launch_uri, installed, dir) = if is_link(target) {
                (target.to_string(), true, None)
            } else if is_shortcut(&path) {
                (
                    target.to_string(),
                    path.exists(),
                    path.parent().map(Path::to_path_buf),
                )
            } else {
                let dir = c
                    .start_dir
                    .as_deref()
                    .filter(|d| !d.trim().is_empty())
                    .map(PathBuf::from);
                (
                    exec_uri_in(&path, &c.args, dir.as_deref()),
                    path.exists(),
                    dir.or_else(|| path.parent().map(Path::to_path_buf)),
                )
            };
            let name = if c.name.trim().is_empty() {
                path.file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_else(|| target.to_string())
            } else {
                c.name.trim().to_string()
            };
            PcGame {
                store: Store::Custom,
                id: c.id.clone(),
                name,
                // No folder watch for a link: the game is not in a folder GameUnite knows.
                install_dir: dir.filter(|d| d.is_dir()),
                launch_uri,
                install_uri: None,
                installed,
                playtime_s: None,
                last_played: None,
                images: Vec::new(),
                meta: None,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse_exec_uri;

    fn game(id: &str, name: &str, target: &str) -> CustomGame {
        CustomGame {
            id: id.into(),
            name: name.into(),
            target: target.into(),
            ..Default::default()
        }
    }

    #[test]
    fn a_program_starts_with_its_arguments_in_its_folder() {
        let tmp = tempfile::tempdir().unwrap();
        let exe = tmp.path().join("Dofus.exe");
        std::fs::write(&exe, "").unwrap();
        let mut c = game("a1", "Dofus 3", &exe.to_string_lossy());
        c.args = vec!["--lang".into(), "fr".into()];
        let g = &custom_games(&[c])[0];
        assert_eq!(g.key(), "custom:a1");
        assert!(g.installed);
        assert_eq!(g.install_dir.as_deref(), Some(tmp.path()));
        let e = parse_exec_uri(&g.launch_uri).unwrap();
        assert_eq!(e.program, exe);
        assert_eq!(e.args, ["--lang", "fr"]);
        assert_eq!(e.dir, None, "the program's own folder");
    }

    #[test]
    fn a_chosen_folder_a_link_and_a_missing_program() {
        let tmp = tempfile::tempdir().unwrap();
        let mut c = game("b", "", "/nowhere/Game.exe");
        c.start_dir = Some(tmp.path().to_string_lossy().into_owned());
        let games = custom_games(&[
            c,
            game("c", "Dofus", "zaap://app/dofus"),
            game("", "no id", "x"),
            game("d", "empty", "  "),
        ]);
        assert_eq!(games.len(), 2);
        assert_eq!(games[0].name, "Game", "the file name when no name is given");
        assert!(!games[0].installed);
        assert_eq!(
            parse_exec_uri(&games[0].launch_uri).unwrap().dir.as_deref(),
            Some(tmp.path())
        );
        assert_eq!(games[1].launch_uri, "zaap://app/dofus");
        assert!(games[1].installed && games[1].install_dir.is_none());
    }
}
