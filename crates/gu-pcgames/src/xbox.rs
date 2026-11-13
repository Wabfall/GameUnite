//! Xbox app (PC Game Pass, Microsoft Store): `XboxGames\<Game>\Content\MicrosoftGame.config`.

use crate::{PcGame, Store};
use quick_xml::events::Event;
use quick_xml::XmlVersion;
use std::path::{Path, PathBuf};

pub(crate) fn family_name(full: &str) -> Option<String> {
    let (left, publisher) = full.split_once("__")?;
    let name = left.split('_').next()?;
    (!name.is_empty() && !publisher.is_empty()).then(|| format!("{name}_{publisher}"))
}

struct Config {
    display_name: String,
    app_id: String,
}

fn read_config(file: &Path) -> Option<Config> {
    let xml = std::fs::read_to_string(file).ok()?;
    let mut reader = quick_xml::Reader::from_str(&xml);
    let (mut display_name, mut app_id) = (None, None);
    loop {
        match reader.read_event().ok()? {
            Event::Empty(e) | Event::Start(e) => {
                let attr = |key: &str| {
                    e.attributes()
                        .flatten()
                        .find(|a| a.key.as_ref() == key)
                        .and_then(|a| {
                            a.normalized_value(XmlVersion::Implicit1_0)
                                .ok()
                                .map(|v| v.into_owned())
                        })
                };
                match e.name().as_ref() {
                    "ShellVisuals" => display_name = display_name.or(attr("DefaultDisplayName")),
                    "Executable" => app_id = app_id.or(attr("Id")),
                    _ => {}
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    Some(Config {
        display_name: display_name?,
        app_id: app_id?,
    })
}

/// `roots`: the `XboxGames` folders; `packages`: (package full name, root folder) pairs.
pub fn xbox_games(roots: &[PathBuf], packages: &[(String, PathBuf)]) -> Vec<PcGame> {
    let mut out = Vec::new();
    for root in roots {
        let Ok(rd) = std::fs::read_dir(root) else {
            continue;
        };
        for entry in rd.flatten() {
            let content = entry.path().join("Content");
            let Some(cfg) = read_config(&content.join("MicrosoftGame.config")) else {
                continue;
            };
            let Some(family) = packages
                .iter()
                .find(|(_, dir)| crate::same_dir(dir, &content))
                .and_then(|(full, _)| family_name(full))
            else {
                continue;
            };
            out.push(PcGame {
                store: Store::Xbox,
                launch_uri: format!(r"shell:AppsFolder\{family}!{}", cfg.app_id),
                install_uri: None,
                installed: true,
                install_dir: Some(content),
                playtime_s: None,
                last_played: None,
                images: Vec::new(),
                meta: None,
                name: cfg.display_name,
                id: family,
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xbox_games_are_matched_to_their_package() {
        let tmp = tempfile::tempdir().unwrap();
        let content = tmp.path().join("XboxGames/Forza Horizon 5/Content");
        std::fs::create_dir_all(&content).unwrap();
        std::fs::write(
            content.join("MicrosoftGame.config"),
            r#"<Game configVersion="1"><Identity Name="Microsoft.624F8B84B80" Publisher="CN=x" Version="1.0.0.0"/>
               <ExecutableList><Executable Name="ForzaHorizon5.exe" Id="Game"/></ExecutableList>
               <ShellVisuals DefaultDisplayName="Forza Horizon 5"/></Game>"#,
        )
        .unwrap();
        let packages = vec![(
            "Microsoft.624F8B84B80_3.0.0.0_x64__8wekyb3d8bbwe".to_string(),
            content.clone(),
        )];
        let games = xbox_games(&[tmp.path().join("XboxGames")], &packages);
        assert_eq!(games.len(), 1);
        assert_eq!(games[0].name, "Forza Horizon 5");
        assert_eq!(games[0].key(), "xbox:Microsoft.624F8B84B80_8wekyb3d8bbwe");
        assert_eq!(
            games[0].launch_uri,
            r"shell:AppsFolder\Microsoft.624F8B84B80_8wekyb3d8bbwe!Game"
        );
    }

    #[test]
    fn family_name_of_a_full_name() {
        assert_eq!(
            family_name("A.B_1.2.3.4_x64__pub").as_deref(),
            Some("A.B_pub")
        );
        assert_eq!(family_name("nonsense"), None);
    }
}
