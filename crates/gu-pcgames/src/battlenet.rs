//! Battle.net: games of the uninstall list removed by Blizzard's agent (`--uid=<uid>`).

use crate::uninstall::UninstallEntry;
use crate::{PcGame, Store};

/// Uninstall uid (prefix) → launch code of `battlenet://<code>`. Checked on 12 November 2026
/// against the Steam Community "Run Games from Battlenet Launcher with Steam Overlay" guide,
/// its `--exec="launch <code>"` table, and Playnite's BattleNetLibrary product list
/// (`BattleNetGames.cs`: uids `wow`, `osi`, `fenris`, `prometheus`, `s2`, `hs_beta`…).
/// Verify a new row on a machine with the game: open `battlenet://<code>` from the Run
/// dialog, it must select that game.
const CODES: &[(&str, &str)] = &[
    ("wow", "WoW"),
    ("diablo3", "D3"),
    ("fenris", "Fen"),
    ("osi", "OSI"),
    ("prometheus", "Pro"),
    ("s2", "S2"),
    ("hs_beta", "WTCG"),
    ("heroes", "Hero"),
    ("w3", "W3"),
    ("odin", "ODIN"),
    ("viper", "VIPR"),
    ("lazarus", "LAZR"),
    ("auks", "AUKS"),
];

fn uid(uninstall: &str) -> Option<&str> {
    if !uninstall.contains(r"Battle.net\Agent") {
        return None;
    }
    let start = uninstall.find("--uid=")? + "--uid=".len();
    uninstall[start..].split_whitespace().next()
}

pub fn battlenet_games(entries: &[UninstallEntry]) -> Vec<PcGame> {
    let mut out: Vec<PcGame> = Vec::new();
    for e in entries {
        let Some(uid) = e.uninstall_string.as_deref().and_then(uid) else {
            continue;
        };
        let Some((_, code)) = CODES.iter().find(|(prefix, _)| uid.starts_with(prefix)) else {
            continue;
        };
        if out.iter().any(|g| g.id == *code) {
            continue;
        }
        out.push(PcGame {
            store: Store::Battlenet,
            id: code.to_string(),
            name: e.display_name.clone(),
            install_dir: e.install_location.clone().filter(|d| d.is_dir()),
            launch_uri: format!("battlenet://{code}"),
            install_uri: None,
            installed: true,
            playtime_s: None,
            last_played: None,
            images: Vec::new(),
            meta: None,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn battlenet_games_from_the_uninstall_list() {
        let tmp = tempfile::tempdir().unwrap();
        let entry = |name: &str, uid: &str| {
            UninstallEntry {
            display_name: name.into(),
            install_location: Some(tmp.path().to_path_buf()),
            uninstall_string: Some(format!(
                "\"C:\\ProgramData\\Battle.net\\Agent\\Blizzard Uninstaller.exe\" --lang=enUS --uid={uid} --displayname=\"{name}\""
            )),
        }
        };
        let games = battlenet_games(&[
            entry("Diablo IV", "fenris"),
            entry("Overwatch", "prometheus"),
            entry("Unknown", "zzz"),
            UninstallEntry {
                display_name: "Other".into(),
                install_location: None,
                uninstall_string: Some("msiexec /x".into()),
            },
        ]);
        let keys: Vec<_> = games.iter().map(|g| g.key()).collect();
        assert_eq!(keys, vec!["battlenet:Fen", "battlenet:Pro"]);
        assert_eq!(games[0].launch_uri, "battlenet://Fen");
    }
}
