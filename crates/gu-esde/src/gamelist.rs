//! `gamelists/<system>/gamelist.xml`.

use crate::xml::{parse_document, Element};
use crate::EsdeError;
use chrono::{Local, NaiveDateTime};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct GamelistEntry {
    /// Relative to the system folder, `/` separators, no leading `./`.
    pub path: String,
    pub is_folder: bool,
    pub name: Option<String>,
    pub description: Option<String>,
    /// `YYYY-MM-DD`
    pub release_date: Option<String>,
    pub developer: Option<String>,
    pub publisher: Option<String>,
    pub genre: Option<String>,
    pub players: Option<(u8, u8)>,
    pub rating: Option<f32>,
    pub favorite: bool,
    pub hidden: bool,
    pub kidgame: bool,
    pub playcount: u32,
    /// Unix seconds (ES-DE stores local time).
    pub lastplayed: Option<i64>,
    pub playtime_s: u64,
    pub altemulator: Option<String>,
    pub folderlink: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Gamelist {
    pub alternative_emulator: Option<String>,
    pub entries: Vec<GamelistEntry>,
}

pub fn parse_gamelist(xml: &str) -> Result<Gamelist, EsdeError> {
    let roots = parse_document(xml).map_err(EsdeError::Xml)?;
    let root = roots
        .iter()
        .find(|e| e.name == "gameList")
        .ok_or_else(|| EsdeError::Xml("missing <gameList>".into()))?;
    // ES-DE writes <alternativeEmulator> before <gameList>, at the top level.
    let alternative_emulator = roots
        .iter()
        .find(|e| e.name == "alternativeEmulator")
        .or_else(|| root.child("alternativeEmulator"))
        .and_then(|a| a.child_text("label"));
    let mut entries = Vec::new();
    for e in root.elements() {
        let is_folder = match e.name.as_str() {
            "game" => false,
            "folder" => true,
            _ => continue,
        };
        let Some(path) = e.child_text("path") else {
            continue;
        };
        entries.push(GamelistEntry {
            path: normalize_rel_path(&path),
            is_folder,
            name: e.child_text("name"),
            description: e.child_text("desc"),
            release_date: e.child_text("releasedate").and_then(|d| esde_date(&d)),
            developer: e.child_text("developer"),
            publisher: e.child_text("publisher"),
            genre: e.child_text("genre"),
            players: e.child_text("players").and_then(|p| parse_players(&p)),
            rating: e
                .child_text("rating")
                .and_then(|r| r.parse::<f32>().ok())
                .filter(|r| *r > 0.0),
            favorite: flag(e, "favorite"),
            hidden: flag(e, "hidden"),
            kidgame: flag(e, "kidgame"),
            playcount: number(e, "playcount").unwrap_or(0) as u32,
            lastplayed: e.child_text("lastplayed").and_then(|d| esde_datetime(&d)),
            playtime_s: number(e, "playtime").unwrap_or(0),
            altemulator: e.child_text("altemulator"),
            folderlink: e.child_text("folderlink"),
        });
    }
    Ok(Gamelist {
        alternative_emulator,
        entries,
    })
}

fn flag(e: &Element, name: &str) -> bool {
    e.child_text(name).is_some_and(|v| v == "true")
}

fn number(e: &Element, name: &str) -> Option<u64> {
    e.child_text(name).and_then(|v| v.parse().ok())
}

pub fn normalize_rel_path(p: &str) -> String {
    let p = p.replace('\\', "/");
    p.strip_prefix("./").unwrap_or(&p).to_string()
}

/// `19901216T000000` → `1990-12-16`.
pub fn esde_date(s: &str) -> Option<String> {
    let d = s.get(0..8)?;
    if !d.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    Some(format!("{}-{}-{}", &d[0..4], &d[4..6], &d[6..8]))
}

/// `20261108T213000` (local time) → Unix seconds.
pub fn esde_datetime(s: &str) -> Option<i64> {
    let dt = NaiveDateTime::parse_from_str(s, "%Y%m%dT%H%M%S").ok()?;
    Some(dt.and_local_timezone(Local).earliest()?.timestamp())
}

/// Unix seconds → `20261108T213000`, local time, as ES-DE writes it.
pub fn format_esde_datetime(ts: i64) -> Option<String> {
    use chrono::TimeZone;
    Local
        .timestamp_opt(ts, 0)
        .single()
        .map(|d| d.format("%Y%m%dT%H%M%S").to_string())
}

/// `1` → (1,1), `1-4` → (1,4), `4` → (1,4), `2+` → (1,2).
pub fn parse_players(s: &str) -> Option<(u8, u8)> {
    let nums: Vec<u8> = s
        .split(|c: char| !c.is_ascii_digit())
        .filter_map(|n| n.parse().ok())
        .collect();
    let (min, max) = match nums.as_slice() {
        [] => return None,
        [n] => (1, *n),
        [a, b, ..] => (*a.min(b), *a.max(b)),
    };
    (max > 0).then_some((min.max(1), max))
}

/// `1990-12-16` → `19901216T000000`.
pub fn format_esde_date(date: &str) -> Option<String> {
    let d: String = date.chars().filter(char::is_ascii_digit).collect();
    (d.len() == 8).then(|| format!("{d}T000000"))
}

/// `(1, 1)` → `1`, `(1, 4)` → `1-4`; any other range keeps both ends (`2-2`).
pub fn format_players(min: u8, max: u8) -> String {
    if min == 1 && max == 1 {
        "1".into()
    } else {
        format!("{min}-{max}")
    }
}

/// `0.80` → `0.8`, `1.0` → `1`.
pub fn format_rating(r: f64) -> String {
    let s = format!("{r:.2}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    const XML: &str = r#"<?xml version="1.0"?>
<alternativeEmulator><label>Beetle PSX HW</label></alternativeEmulator>
<gameList>
    <folder><path>./_hidden</path><hidden>true</hidden></folder>
    <game>
        <path>./ActRaiser (France).zip</path>
        <name>ActRaiser</name>
        <desc>Un jeu.</desc>
        <releasedate>19901216T000000</releasedate>
        <developer>Quintet</developer>
        <genre>Action / Plates-formes</genre>
        <players>1-2</players>
        <rating>0.82</rating>
        <favorite>true</favorite>
        <playcount>3</playcount>
        <lastplayed>20261108T213000</lastplayed>
        <playtime>3600</playtime>
        <altemulator>Snes9x 2010</altemulator>
        <sortname>unknown fields are ignored</sortname>
    </game>
    <game><path>sub\Other.zip</path><rating>0</rating><players>4</players></game>
    <game><name>no path</name></game>
</gameList>"#;

    #[test]
    fn parses_entries() {
        let gl = parse_gamelist(XML).unwrap();
        assert_eq!(gl.alternative_emulator.as_deref(), Some("Beetle PSX HW"));
        assert_eq!(gl.entries.len(), 3, "entry without <path> skipped");

        let folder = &gl.entries[0];
        assert!(folder.is_folder && folder.hidden);
        assert_eq!(folder.path, "_hidden");

        let a = &gl.entries[1];
        assert_eq!(a.path, "ActRaiser (France).zip");
        assert_eq!(a.name.as_deref(), Some("ActRaiser"));
        assert_eq!(a.release_date.as_deref(), Some("1990-12-16"));
        assert_eq!(a.players, Some((1, 2)));
        assert_eq!(a.rating, Some(0.82));
        assert!(a.favorite && !a.hidden);
        assert_eq!(a.playcount, 3);
        assert!(a.lastplayed.is_some());
        assert_eq!(a.playtime_s, 3600);
        assert_eq!(a.altemulator.as_deref(), Some("Snes9x 2010"));

        let b = &gl.entries[2];
        assert_eq!(b.path, "sub/Other.zip");
        assert_eq!(b.rating, None, "a zero rating means unrated");
        assert_eq!(b.players, Some((1, 4)));
    }

    #[test]
    fn helpers() {
        assert_eq!(normalize_rel_path(r".\a\b.zip"), "a/b.zip");
        assert_eq!(esde_date("2001"), None);
        assert_eq!(parse_players("2+"), Some((1, 2)));
        assert_eq!(parse_players("?"), None);
        assert_eq!(parse_players("0"), None);
    }

    #[test]
    fn datetime_round_trip() {
        let s = format_esde_datetime(1_700_000_000).unwrap();
        assert_eq!(s.len(), 15);
        assert_eq!(esde_datetime(&s), Some(1_700_000_000));
    }

    #[test]
    fn formats_written_back() {
        assert_eq!(
            format_esde_date("1990-12-16").as_deref(),
            Some("19901216T000000")
        );
        assert_eq!(format_esde_date("1990"), None);
        assert_eq!(format_players(1, 1), "1");
        assert_eq!(format_players(1, 4), "1-4");
        assert_eq!(format_players(2, 2), "2-2");
        assert_eq!(parse_players(&format_players(2, 2)), Some((2, 2)));
        assert_eq!(format_rating(0.8), "0.8");
        assert_eq!(format_rating(0.75), "0.75");
        assert_eq!(format_rating(1.0), "1");
        assert_eq!(format_rating(0.0), "0");
    }

    #[test]
    fn folder_with_folderlink() {
        let gl = parse_gamelist(
            "<gameList><folder><path>./Mario Party 10</path><name>MP10</name><folderlink>code/x.rpx</folderlink></folder></gameList>",
        )
        .unwrap();
        let f = &gl.entries[0];
        assert!(f.is_folder);
        assert_eq!(f.folderlink.as_deref(), Some("code/x.rpx"));
        assert!(!f.hidden);
    }
}
