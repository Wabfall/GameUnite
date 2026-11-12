//! Internal id → title: GameTDB for GameCube/Wii (6 characters) and DS (4), PCSX2's game
//! index for PS2 serials. Lists cached for a month.

use crate::http::{cached, Http, MONTH};
use crate::Identity;
use regex::Regex;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

const LISTS: [(&str, &str, &str); 3] = [
    (
        "wii",
        "https://www.gametdb.com/wiitdb.txt?LANG=EN",
        "wiitdb.txt",
    ),
    (
        "ds",
        "https://www.gametdb.com/dstdb.txt?LANG=EN",
        "dstdb.txt",
    ),
    (
        "ps2",
        "https://raw.githubusercontent.com/PCSX2/pcsx2/master/bin/resources/GameIndex.yaml",
        "pcsx2-gameindex.yaml",
    ),
];

pub struct TitleDb {
    http: Arc<dyn Http>,
    dir: PathBuf,
    maps: HashMap<&'static str, HashMap<String, String>>,
}

impl TitleDb {
    pub fn new(http: Arc<dyn Http>, dir: PathBuf) -> Self {
        Self {
            http,
            dir,
            maps: HashMap::new(),
        }
    }

    pub fn title(&mut self, game: &Identity) -> Option<String> {
        let serial = game.serial.as_deref()?;
        let kind = if serial.contains('-') {
            "ps2"
        } else if serial.len() == 6 {
            "wii"
        } else if serial.len() == 4 {
            "ds"
        } else {
            return None;
        };
        self.map(kind).get(serial).cloned()
    }

    fn map(&mut self, kind: &'static str) -> &HashMap<String, String> {
        if !self.maps.contains_key(kind) {
            let (_, url, file) = LISTS.iter().find(|l| l.0 == kind).expect("known list");
            let text = cached(self.http.as_ref(), &self.dir.join(file), url, MONTH)
                .map(|b| String::from_utf8_lossy(&b).into_owned())
                .unwrap_or_default();
            let map = if kind == "ps2" {
                parse_pcsx2(&text)
            } else {
                parse_gametdb(&text)
            };
            self.maps.insert(kind, map);
        }
        &self.maps[kind]
    }
}

fn parse_gametdb(text: &str) -> HashMap<String, String> {
    text.lines()
        .skip(1)
        .filter_map(|l| l.split_once(" = "))
        .map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))
        .collect()
}

fn parse_pcsx2(text: &str) -> HashMap<String, String> {
    let re = Regex::new(r#"(?m)^([A-Z]{4}-\d{5}):\s*\n\s+name:\s*"([^"]*)""#).expect("regex");
    re.captures_iter(text)
        .map(|c| (c[1].to_string(), c[2].to_string()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::FakeHttp;

    #[test]
    fn titles_by_internal_id() {
        let http = Arc::new(FakeHttp::new());
        http.on(
            "wiitdb.txt",
            200,
            "TITLES = https://www.gametdb.com\nGALE01 = Super Smash Bros. Melee\nRZTP01 = Wii Sports Resort\n",
        );
        http.on("dstdb.txt", 200, "TITLES = x\nADAE = Pokemon Diamond\n");
        http.on(
            "GameIndex.yaml",
            200,
            "SLES-52585:\n  name: \"Burnout 3 - Takedown\"\n  region: \"PAL-E\"\nSLUS-20776:\n  name: \"X\"\n",
        );
        let tmp = tempfile::tempdir().unwrap();
        let mut db = TitleDb::new(http.clone(), tmp.path().to_path_buf());
        let id = |s: &str| Identity {
            serial: Some(s.into()),
            ..Identity::default()
        };
        assert_eq!(
            db.title(&id("GALE01")).as_deref(),
            Some("Super Smash Bros. Melee")
        );
        assert_eq!(db.title(&id("ADAE")).as_deref(), Some("Pokemon Diamond"));
        assert_eq!(
            db.title(&id("SLES-52585")).as_deref(),
            Some("Burnout 3 - Takedown")
        );
        assert_eq!(db.title(&id("ZZZZ99")), None);
        assert_eq!(db.title(&Identity::default()), None);
        db.title(&id("RZTP01"));
        assert_eq!(http.calls().len(), 3, "each list downloaded once");
    }
}
