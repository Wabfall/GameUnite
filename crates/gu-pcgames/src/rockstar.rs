//! Rockstar Games Launcher (Windows): its games are in the uninstall list, removed by the
//! launcher's `uninstall.exe`. A game starts from its own `Play*.exe` (`PlayGTAV.exe`,
//! `PlayRDR2.exe`), which signs in through the launcher; without one, the launcher opens.

use crate::uninstall::UninstallEntry;
use crate::{exec_uri, PcGame, Store};
use std::path::{Path, PathBuf};

fn is_rockstar(e: &UninstallEntry) -> bool {
    e.uninstall_string
        .as_deref()
        .is_some_and(|u| u.contains(r"Rockstar Games\Launcher"))
        && !e.display_name.contains("Rockstar Games Launcher")
        && !e.display_name.contains("Social Club")
}

/// `Play*.exe` at the root of the game folder.
fn play_exe(dir: &Path) -> Option<PathBuf> {
    let mut found: Vec<PathBuf> = std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_name().and_then(|n| n.to_str()).is_some_and(|n| {
                let n = n.to_ascii_lowercase();
                n.starts_with("play") && n.ends_with(".exe")
            })
        })
        .collect();
    found.sort();
    found.into_iter().next()
}

pub fn rockstar_games(entries: &[UninstallEntry], launcher: Option<&Path>) -> Vec<PcGame> {
    let mut out: Vec<PcGame> = Vec::new();
    for e in entries.iter().filter(|e| is_rockstar(e)) {
        let Some(dir) = e.install_location.clone().filter(|d| d.is_dir()) else {
            continue;
        };
        let Some(program) = play_exe(&dir).or_else(|| launcher.map(Path::to_path_buf)) else {
            continue;
        };
        let id = dir
            .file_name()
            .map(|n| n.to_string_lossy().to_lowercase().replace(' ', "-"))
            .unwrap_or_else(|| e.display_name.to_lowercase());
        if out.iter().any(|g| g.id == id) {
            continue;
        }
        out.push(PcGame {
            store: Store::Rockstar,
            id,
            name: e.display_name.clone(),
            install_dir: Some(dir),
            launch_uri: exec_uri(&program, &[]),
            install_uri: None,
            installed: true,
            playtime_s: None,
            last_played: None,
            images: Vec::new(),
            meta: None,
        });
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse_exec_uri;

    fn entry(name: &str, dir: &Path) -> UninstallEntry {
        UninstallEntry {
            display_name: name.into(),
            install_location: Some(dir.to_path_buf()),
            uninstall_string: Some(
                r#""C:\Program Files\Rockstar Games\Launcher\uninstall.exe" -uninstall=gta5"#
                    .into(),
            ),
        }
    }

    #[test]
    fn a_game_starts_from_its_play_exe() {
        let tmp = tempfile::tempdir().unwrap();
        let gta = tmp.path().join("Grand Theft Auto V");
        std::fs::create_dir(&gta).unwrap();
        std::fs::write(gta.join("PlayGTAV.exe"), "").unwrap();
        std::fs::write(gta.join("GTA5.exe"), "").unwrap();
        let bully = tmp.path().join("Bully");
        std::fs::create_dir(&bully).unwrap();
        let launcher = tmp.path().join("Launcher.exe");
        let mut other = entry("Some App", &gta);
        other.uninstall_string = Some(r"C:\Other\uninstall.exe".into());
        let games = rockstar_games(
            &[
                entry("Grand Theft Auto V", &gta),
                entry("Bully: Scholarship Edition", &bully),
                entry("Rockstar Games Launcher", &gta),
                other,
            ],
            Some(&launcher),
        );
        let names: Vec<_> = games.iter().map(|g| g.name.as_str()).collect();
        assert_eq!(names, ["Bully: Scholarship Edition", "Grand Theft Auto V"]);
        assert_eq!(games[1].key(), "rockstar:grand-theft-auto-v");
        assert_eq!(
            parse_exec_uri(&games[1].launch_uri).unwrap().program,
            gta.join("PlayGTAV.exe")
        );
        assert_eq!(
            parse_exec_uri(&games[0].launch_uri).unwrap().program,
            launcher,
            "no Play*.exe: the launcher"
        );
    }
}
