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

fn escape_attr(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// `es_settings.xml` with `CollectionSystemsCustom` set to `names`; every other line is kept.
pub fn with_custom_collections(xml: &str, names: &[String]) -> String {
    let line = format!(
        r#"<string name="CollectionSystemsCustom" value="{}" />"#,
        escape_attr(&names.join(","))
    );
    if let Some(at) = xml.find(r#"name="CollectionSystemsCustom""#) {
        let open = xml[..at].rfind('<').unwrap_or(at);
        if let Some(end) = xml[at..].find("/>") {
            let end = at + end + 2;
            return format!("{}{}{}", &xml[..open], line, &xml[end..]);
        }
    }
    let mut out = xml.to_string();
    if !out.is_empty() && !out.ends_with('\n') {
        out.push('\n');
    }
    out.push_str(&line);
    out.push('\n');
    out
}

/// The next `CollectionSystemsCustom`: what ES-DE shows, minus `removed`, plus `added`, in
/// GameUnite's `order`; shown names GameUnite does not know keep their place at the end, and a
/// collection ES-DE hides (absent from `current`) stays hidden.
pub fn custom_collections_order(
    current: &[String],
    order: &[String],
    added: &[String],
    removed: &[String],
) -> Vec<String> {
    let mut shown: Vec<String> = current
        .iter()
        .filter(|n| !removed.contains(n))
        .cloned()
        .collect();
    for a in added {
        if !shown.contains(a) {
            shown.push(a.clone());
        }
    }
    let mut out: Vec<String> = order
        .iter()
        .filter(|n| shown.contains(n))
        .cloned()
        .collect();
    out.extend(shown.into_iter().filter(|n| !order.contains(n)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rewrites_only_the_custom_collections_line() {
        let xml = "<?xml version=\"1.0\"?>\n<bool name=\"ShowHiddenGames\" value=\"false\" />\n\
                   <string name=\"CollectionSystemsCustom\" value=\"A,B\" />\n\
                   <string name=\"ROMDirectory\" value=\"D:\\roms\" />\n";
        let out = with_custom_collections(xml, &["B".into(), "Canapé & co".into()]);
        assert_eq!(out.lines().count(), 4);
        assert!(out.contains("ShowHiddenGames") && out.contains(r"D:\roms"));
        assert_eq!(
            parse_settings(&out).unwrap().custom_collections,
            vec!["B", "Canapé & co"]
        );
        let added = with_custom_collections("<?xml version=\"1.0\"?>\n", &["A".into()]);
        assert_eq!(
            parse_settings(&added).unwrap().custom_collections,
            vec!["A"]
        );
    }

    #[test]
    fn new_order_keeps_hidden_and_unknown_collections() {
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        // ES-DE shows A, B and Z (Z unknown to GameUnite); C exists but ES-DE hides it.
        let cur = s(&["A", "B", "Z"]);
        assert_eq!(
            custom_collections_order(&cur, &s(&["B", "C", "A", "New"]), &s(&["New"]), &s(&[])),
            s(&["B", "A", "New", "Z"])
        );
        assert_eq!(
            custom_collections_order(&cur, &s(&["A", "B"]), &s(&[]), &s(&["B"])),
            s(&["A", "Z"])
        );
        assert_eq!(
            custom_collections_order(&cur, &s(&["a", "B"]), &s(&["a"]), &s(&["A"])),
            s(&["a", "B", "Z"]),
            "a rename that only changes the case"
        );
    }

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
