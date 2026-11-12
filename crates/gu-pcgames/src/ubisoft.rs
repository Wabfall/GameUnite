//! Ubisoft Connect installs (`HKLM\SOFTWARE\WOW6432Node\Ubisoft\Launcher\Installs`).

use crate::{PcGame, Store};
use std::path::PathBuf;

pub fn ubisoft_games(installs: &[(String, PathBuf)]) -> Vec<PcGame> {
    installs
        .iter()
        .filter(|(_, dir)| dir.is_dir())
        .filter_map(|(id, dir)| {
            let name = dir
                .components()
                .next_back()?
                .as_os_str()
                .to_string_lossy()
                .into_owned();
            Some(PcGame {
                store: Store::Ubisoft,
                id: id.clone(),
                name,
                install_dir: Some(dir.clone()),
                launch_uri: format!("uplay://launch/{id}/0"),
                install_uri: None,
                installed: true,
                playtime_s: None,
                last_played: None,
                images: Vec::new(),
                meta: None,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_games_after_their_folder() {
        let tmp = tempfile::tempdir().unwrap();
        let anno = tmp.path().join("Anno 1800");
        std::fs::create_dir_all(&anno).unwrap();
        let with_slash = PathBuf::from(format!("{}/", anno.display()));
        let games = ubisoft_games(&[
            ("4553".into(), with_slash),
            ("1".into(), tmp.path().join("gone")),
        ]);
        assert_eq!(games.len(), 1, "missing folders are skipped");
        assert_eq!(games[0].name, "Anno 1800");
        assert_eq!(games[0].launch_uri, "uplay://launch/4553/0");
    }
}
