//! `settings/es_settings.xml` (no root element).

use crate::xml::parse_document;
use crate::EsdeError;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct EsdeSettings {
    pub rom_directory: Option<String>,
    pub media_directory: Option<String>,
    /// Display order of custom collections.
    pub custom_collections: Vec<String>,
}

pub fn parse_settings(xml: &str) -> Result<EsdeSettings, EsdeError> {
    let mut out = EsdeSettings::default();
    for e in parse_document(xml).map_err(EsdeError::Xml)? {
        let (Some(name), Some(value)) = (e.attr("name"), e.attr("value")) else {
            continue;
        };
        let value = value.trim();
        if value.is_empty() {
            continue;
        }
        match name {
            "ROMDirectory" => out.rom_directory = Some(value.to_string()),
            "MediaDirectory" => out.media_directory = Some(value.to_string()),
            "CollectionSystemsCustom" => {
                out.custom_collections = value
                    .split(',')
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .collect()
            }
            _ => {}
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_three_settings() {
        let s = parse_settings(
            r#"<?xml version="1.0"?>
<bool name="ShowHiddenGames" value="false" />
<string name="CollectionSystemsCustom" value="En cours,Canapé,Pokémon" />
<string name="MediaDirectory" value="" />
<string name="ROMDirectory" value="D:\Games\roms" />"#,
        )
        .unwrap();
        assert_eq!(s.rom_directory.as_deref(), Some(r"D:\Games\roms"));
        assert_eq!(s.media_directory, None, "empty value means default");
        assert_eq!(s.custom_collections, vec!["En cours", "Canapé", "Pokémon"]);
    }
}
