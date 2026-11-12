//! EA app: games of the uninstall list whose folder has `__Installer\installerdata.xml`.

use crate::uninstall::UninstallEntry;
use crate::{PcGame, Store};
use std::path::Path;

fn first_content_id(xml: &str) -> Option<String> {
    let mut reader = quick_xml::Reader::from_str(xml);
    let mut inside = false;
    loop {
        match reader.read_event().ok()? {
            quick_xml::events::Event::Start(e) if e.name().as_ref() == b"contentID" => {
                inside = true
            }
            quick_xml::events::Event::Text(t) if inside => {
                let id = t.unescape().ok()?.trim().to_string();
                return (!id.is_empty()).then_some(id);
            }
            quick_xml::events::Event::Eof => return None,
            _ => {}
        }
    }
}

fn content_id(dir: &Path) -> Option<String> {
    first_content_id(&std::fs::read_to_string(dir.join("__Installer/installerdata.xml")).ok()?)
}

pub fn ea_games(entries: &[UninstallEntry]) -> Vec<PcGame> {
    let mut out: Vec<PcGame> = Vec::new();
    for e in entries {
        let Some(dir) = e.install_location.as_ref().filter(|d| d.is_dir()) else {
            continue;
        };
        let Some(id) = content_id(dir) else {
            continue;
        };
        if out.iter().any(|g| g.id == id) {
            continue;
        }
        out.push(PcGame {
            store: Store::Ea,
            launch_uri: format!("origin2://game/launch?offerIds={id}"),
            install_uri: None,
            installed: true,
            install_dir: Some(dir.clone()),
            playtime_s: None,
            last_played: None,
            images: Vec::new(),
            meta: None,
            name: e.display_name.clone(),
            id,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ea_games_have_an_installer_data_file() {
        let tmp = tempfile::tempdir().unwrap();
        let game = tmp.path().join("Mass Effect Legendary Edition");
        std::fs::create_dir_all(game.join("__Installer")).unwrap();
        std::fs::write(
            game.join("__Installer/installerdata.xml"),
            "<DiPManifest><contentIDs><contentID>Origin.OFR.50.0004284</contentID>\
             <contentID>71433</contentID></contentIDs></DiPManifest>",
        )
        .unwrap();
        let entries = vec![
            UninstallEntry {
                display_name: "Mass Effect Legendary Edition".into(),
                install_location: Some(game.clone()),
                uninstall_string: None,
            },
            UninstallEntry {
                display_name: "Some tool".into(),
                install_location: Some(tmp.path().to_path_buf()),
                uninstall_string: None,
            },
        ];
        let games = ea_games(&entries);
        assert_eq!(games.len(), 1);
        assert_eq!(games[0].key(), "ea:Origin.OFR.50.0004284");
        assert_eq!(
            games[0].launch_uri,
            "origin2://game/launch?offerIds=Origin.OFR.50.0004284"
        );
    }
}
