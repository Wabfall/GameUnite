//! LaunchBox games database (`Metadata.zip`, ~110 MB): downloaded into the cache and turned
//! into a SQLite index, rebuilt after a month. Matching by No-Intro file name (`Files.xml`),
//! MAME short name (`Mame.xml`), title from an internal id, then comparable title (alternate
//! names too). Overviews are in English; genres are translated when French comes first.

use crate::http::{Http, MONTH};
use crate::names::{plain_key, title_key};
use crate::platforms::{self, is_arcade};
pub use crate::screenscraper::esrb_age;
use crate::{Found, Identity, Lookup, MatchedBy, MediaRef, Prefs, ScrapedFields, Source};
use gu_core::MediaKind;
use quick_xml::events::Event;
use rusqlite::{params, Connection, OptionalExtension};
use std::collections::HashMap;
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::sync::Arc;

const URL: &str = "https://gamesdb.launchbox-app.com/Metadata.zip";
const IMAGES: &str = "https://images.launchbox-app.com/";
const INDEX_VERSION: i64 = 1;

const IMAGE_TYPES: [(MediaKind, &[&str]); 8] = [
    (MediaKind::Cover, &["Box - Front"]),
    (MediaKind::Back, &["Box - Back"]),
    (MediaKind::Fanart, &["Fanart - Background"]),
    (MediaKind::Screenshot, &["Screenshot - Gameplay"]),
    (MediaKind::Titlescreen, &["Screenshot - Game Title"]),
    (MediaKind::Marquee, &["Clear Logo"]),
    (MediaKind::Box3d, &["Box - 3D"]),
    (MediaKind::Physical, &["Cart - Front", "Disc"]),
];

const GENRES_FR: [(&str, &str); 28] = [
    ("Action", "Action"),
    ("Adventure", "Aventure"),
    ("Shooter", "Tir"),
    ("Platform", "Plates-formes"),
    ("Puzzle", "Réflexion"),
    ("Role-Playing", "Jeu de rôle"),
    ("Strategy", "Stratégie"),
    ("Sports", "Sport"),
    ("Racing", "Course"),
    ("Education", "Éducatif"),
    ("Fighting", "Combat"),
    ("Board Game", "Jeu de société"),
    ("Construction and Management Simulation", "Gestion"),
    ("Visual Novel", "Visual novel"),
    ("Compilation", "Compilation"),
    ("Casino", "Casino"),
    ("Pinball", "Flipper"),
    ("Horror", "Horreur"),
    ("Life Simulation", "Simulation de vie"),
    ("Beat 'em Up", "Beat'em up"),
    ("Music", "Musique"),
    ("Flight Simulator", "Simulation de vol"),
    ("Quiz", "Quiz"),
    ("Vehicle Simulation", "Simulation de véhicule"),
    ("Sandbox", "Bac à sable"),
    ("Party", "Party game"),
    ("Stealth", "Infiltration"),
    ("MMO", "MMO"),
];

const SCHEMA: &str = "
PRAGMA journal_mode = OFF;
PRAGMA synchronous = OFF;
CREATE TABLE games (id TEXT PRIMARY KEY, platform TEXT NOT NULL, name TEXT NOT NULL, overview TEXT,
    release_date TEXT, developer TEXT, publisher TEXT, genres TEXT, max_players INTEGER, rating REAL, esrb TEXT);
CREATE TABLE names (platform TEXT NOT NULL, key TEXT NOT NULL, id TEXT NOT NULL);
CREATE TABLE alts (id TEXT NOT NULL, key TEXT NOT NULL);
CREATE TABLE files (platform TEXT NOT NULL, file TEXT NOT NULL, game_name TEXT NOT NULL);
CREATE TABLE mame (file TEXT NOT NULL, name TEXT NOT NULL);
CREATE TABLE images (id TEXT NOT NULL, type TEXT NOT NULL, region TEXT, file TEXT NOT NULL);
";

const FINISH: &str = "
INSERT INTO names (platform, key, id) SELECT g.platform, a.key, a.id FROM alts a JOIN games g ON g.id = a.id;
DROP TABLE alts;
CREATE INDEX names_key ON names(platform, key);
CREATE INDEX files_key ON files(platform, file);
CREATE INDEX mame_file ON mame(file);
CREATE INDEX images_id ON images(id);
";

/// Every child of the root element as `(tag, {field: text})`.
fn records<R: BufRead>(
    r: R,
    mut f: impl FnMut(&str, &HashMap<String, String>) -> rusqlite::Result<()>,
) -> Result<(), String> {
    // No `trim_text`: it trims each text event, and the text around an entity (`A &amp; B`)
    // comes as separate events. A field is trimmed once complete, below.
    let mut reader = quick_xml::Reader::from_reader(r);
    let mut buf = Vec::new();
    let (mut depth, mut tag, mut field) = (0usize, String::new(), String::new());
    let mut fields: HashMap<String, String> = HashMap::new();
    loop {
        match reader
            .read_event_into(&mut buf)
            .map_err(|e| e.to_string())?
        {
            Event::Start(e) => {
                depth += 1;
                let name = e.name().as_ref().to_string();
                if depth == 2 {
                    tag = name;
                    fields.clear();
                } else if depth == 3 {
                    field = name;
                }
            }
            Event::Text(t) if depth == 3 => {
                fields
                    .entry(field.clone())
                    .or_default()
                    .push_str(&t.into_inner());
            }
            Event::GeneralRef(r) if depth == 3 => {
                let entity = format!("&{};", &*r);
                let v = quick_xml::escape::unescape(&entity).map_err(|e| e.to_string())?;
                fields.entry(field.clone()).or_default().push_str(&v);
            }
            Event::CData(t) if depth == 3 => {
                fields
                    .entry(field.clone())
                    .or_default()
                    .push_str(&t.into_inner());
            }
            Event::End(_) => {
                if depth == 3 {
                    match fields.get_mut(&field) {
                        Some(v) if v.trim().is_empty() => {
                            fields.remove(&field);
                        }
                        Some(v) if v.trim().len() != v.len() => *v = v.trim().to_string(),
                        _ => {}
                    }
                }
                if depth == 2 {
                    f(&tag, &fields).map_err(|e| e.to_string())?;
                }
                depth = depth.saturating_sub(1);
            }
            Event::Eof => break,
            _ => {}
        }
        buf.clear();
    }
    Ok(())
}

/// LaunchBox release date (`1994-04-18T02:00:00+02:00`) or year → `YYYY-MM-DD`.
fn lb_date(m: &HashMap<String, String>) -> Option<String> {
    let d = m.get("ReleaseDate").map(String::as_str).unwrap_or_default();
    if d.len() >= 10 && d[..10].chars().all(|c| c.is_ascii_digit() || c == '-') {
        return Some(d[..10].to_string());
    }
    m.get("ReleaseYear")
        .filter(|y| y.len() == 4 && y.chars().all(|c| c.is_ascii_digit()))
        .map(|y| format!("{y}-01-01"))
}

/// Builds the index of a downloaded `Metadata.zip` into `db`.
pub fn build_index(zip: &Path, db: &Path) -> Result<(), String> {
    let mut conn = Connection::open(db).map_err(|e| e.to_string())?;
    conn.execute_batch(SCHEMA).map_err(|e| e.to_string())?;
    let mut z = zip::ZipArchive::new(BufReader::new(File::open(zip).map_err(|e| e.to_string())?))
        .map_err(|e| e.to_string())?;
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    {
        let get =
            |m: &HashMap<String, String>, k: &str| m.get(k).filter(|v| !v.is_empty()).cloned();
        let mut game = tx.prepare(
            "INSERT OR IGNORE INTO games (id, platform, name, overview, release_date, developer, publisher, \
             genres, max_players, rating, esrb) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        ).map_err(|e| e.to_string())?;
        let mut name = tx
            .prepare("INSERT INTO names (platform, key, id) VALUES (?1, ?2, ?3)")
            .map_err(|e| e.to_string())?;
        let mut alt = tx
            .prepare("INSERT INTO alts (id, key) VALUES (?1, ?2)")
            .map_err(|e| e.to_string())?;
        let mut image = tx
            .prepare("INSERT INTO images (id, type, region, file) VALUES (?1, ?2, ?3, ?4)")
            .map_err(|e| e.to_string())?;
        let wanted: Vec<&str> = IMAGE_TYPES
            .iter()
            .flat_map(|(_, t)| t.iter().copied())
            .collect();
        let meta = z.by_name("Metadata.xml").map_err(|e| e.to_string())?;
        records(BufReader::new(meta), |tag, m| {
            match tag {
                "Game" => {
                    let (Some(id), Some(platform), Some(n)) =
                        (get(m, "DatabaseID"), get(m, "Platform"), get(m, "Name"))
                    else {
                        return Ok(());
                    };
                    game.execute(params![
                        id,
                        platform,
                        n,
                        get(m, "Overview"),
                        lb_date(m),
                        get(m, "Developer"),
                        get(m, "Publisher"),
                        get(m, "Genres"),
                        get(m, "MaxPlayers").and_then(|p| p.parse::<i64>().ok()),
                        get(m, "CommunityRating").and_then(|r| r.parse::<f64>().ok()),
                        get(m, "ESRB")
                    ])?;
                    name.execute(params![platform, title_key(&n), id])?;
                }
                "GameAlternateName" => {
                    if let (Some(id), Some(n)) = (get(m, "DatabaseID"), get(m, "AlternateName")) {
                        alt.execute(params![id, title_key(&n)])?;
                    }
                }
                "GameImage" => {
                    if let (Some(id), Some(t), Some(file)) =
                        (get(m, "DatabaseID"), get(m, "Type"), get(m, "FileName"))
                    {
                        if wanted.contains(&t.as_str()) {
                            image.execute(params![id, t, get(m, "Region"), file])?;
                        }
                    }
                }
                _ => {}
            }
            Ok(())
        })?;
    }
    {
        let mut file = tx
            .prepare("INSERT INTO files (platform, file, game_name) VALUES (?1, ?2, ?3)")
            .map_err(|e| e.to_string())?;
        let files = z.by_name("Files.xml").map_err(|e| e.to_string())?;
        records(BufReader::new(files), |_, m| {
            if let (Some(p), Some(f), Some(g)) =
                (m.get("Platform"), m.get("FileName"), m.get("GameName"))
            {
                file.execute(params![p, f.to_lowercase(), g])?;
            }
            Ok(())
        })?;
    }
    if let Ok(mame) = z.by_name("Mame.xml") {
        let mut row = tx
            .prepare("INSERT INTO mame (file, name) VALUES (?1, ?2)")
            .map_err(|e| e.to_string())?;
        records(BufReader::new(mame), |_, m| {
            if let (Some(f), Some(n)) = (m.get("FileName"), m.get("Name")) {
                row.execute(params![f.to_lowercase(), n])?;
            }
            Ok(())
        })?;
    }
    tx.execute_batch(FINISH).map_err(|e| e.to_string())?;
    tx.pragma_update(None, "user_version", INDEX_VERSION)
        .map_err(|e| e.to_string())?;
    tx.commit().map_err(|e| e.to_string())
}

pub struct LaunchBox {
    http: Arc<dyn Http>,
    dir: PathBuf,
    db: Option<Connection>,
    failed: Option<String>,
}

impl LaunchBox {
    pub fn new(http: Arc<dyn Http>, dir: PathBuf) -> Self {
        Self {
            http,
            dir,
            db: None,
            failed: None,
        }
    }

    fn index(&mut self) -> Result<&Connection, String> {
        if self.db.is_none() {
            if let Some(e) = &self.failed {
                return Err(e.clone());
            }
            match self.open_or_build() {
                Ok(c) => self.db = Some(c),
                Err(e) => {
                    self.failed = Some(e.clone());
                    return Err(e);
                }
            }
        }
        Ok(self.db.as_ref().expect("opened"))
    }

    fn open_or_build(&self) -> Result<Connection, String> {
        let db = self.dir.join("index.db");
        let open = |p: &Path| Connection::open(p).map_err(|e| e.to_string());
        let fresh = std::fs::metadata(&db)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok())
            .is_some_and(|age| age < MONTH);
        if fresh {
            let c = open(&db)?;
            let v: i64 = c
                .pragma_query_value(None, "user_version", |r| r.get(0))
                .map_err(|e| e.to_string())?;
            if v == INDEX_VERSION {
                return Ok(c);
            }
        }
        std::fs::create_dir_all(&self.dir).map_err(|e| e.to_string())?;
        let zip = self.dir.join("Metadata.zip");
        let status = self.http.download(URL, &zip)?;
        if status != 200 {
            return if db.exists() {
                open(&db)
            } else {
                Err(format!("LaunchBox HTTP {status}"))
            };
        }
        let tmp = self.dir.join("index.db.part");
        let _ = std::fs::remove_file(&tmp);
        build_index(&zip, &tmp)?;
        std::fs::rename(&tmp, &db).map_err(|e| e.to_string())?;
        let _ = std::fs::remove_file(&zip);
        open(&db)
    }
}

/// The game of `(platform, title key)`, the one with an overview first.
fn game_by_key(
    db: &Connection,
    platform: &str,
    key: &str,
) -> rusqlite::Result<Option<HashMap<&'static str, rusqlite::types::Value>>> {
    db.query_row(
        "SELECT g.id, g.name, g.overview, g.release_date, g.developer, g.publisher, g.genres, \
         g.max_players, g.rating, g.esrb FROM names n JOIN games g ON g.id = n.id \
         WHERE n.platform = ?1 AND n.key = ?2 ORDER BY g.overview IS NULL, length(g.name) LIMIT 1",
        params![platform, key],
        |r| {
            let cols = [
                "id",
                "name",
                "overview",
                "release_date",
                "developer",
                "publisher",
                "genres",
                "max_players",
                "rating",
                "esrb",
            ];
            let mut m = HashMap::new();
            for (i, c) in cols.into_iter().enumerate() {
                m.insert(c, r.get::<_, rusqlite::types::Value>(i)?);
            }
            Ok(m)
        },
    )
    .optional()
}

/// Store names differ from the site's (`… - Deluxe Edition`, a translated subtitle, a shorter
/// title). They are only followed when exactly one game can be meant.
fn close_key(db: &Connection, platform: &str, name: &str) -> rusqlite::Result<Option<String>> {
    // How many games have this key, and which ones only start with it.
    let exact = |key: &str| -> rusqlite::Result<i64> {
        db.query_row(
            "SELECT count(DISTINCT id) FROM names WHERE platform = ?1 AND key = ?2",
            params![platform, key],
            |r| r.get(0),
        )
    };
    // `!` follows the space: the keys that continue with another word.
    let longer = |key: &str| -> rusqlite::Result<(i64, Option<String>)> {
        db.query_row(
            "SELECT count(DISTINCT id), min(key) FROM names \
             WHERE platform = ?1 AND key > ?2 || ' ' AND key < ?2 || '!'",
            params![platform, key],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
    };
    if let Some(plain) = plain_key(name) {
        if exact(&plain)? == 1 {
            return Ok(Some(plain));
        }
    }
    let several_words = |key: &str| key.contains(' ');
    if let Some((title, _)) = name.split_once(": ") {
        let title = title_key(title);
        if several_words(&title) && exact(&title)? == 1 && longer(&title)?.0 == 0 {
            return Ok(Some(title));
        }
    }
    let key = title_key(name);
    if several_words(&key) {
        if let (1, Some(full)) = longer(&key)? {
            return Ok(Some(full));
        }
    }
    Ok(None)
}

fn text(m: &HashMap<&'static str, rusqlite::types::Value>, k: &str) -> Option<String> {
    match m.get(k) {
        Some(rusqlite::types::Value::Text(t)) if !t.trim().is_empty() => Some(t.trim().to_string()),
        _ => None,
    }
}

fn number(m: &HashMap<&'static str, rusqlite::types::Value>, k: &str) -> Option<f64> {
    match m.get(k) {
        Some(rusqlite::types::Value::Integer(i)) => Some(*i as f64),
        Some(rusqlite::types::Value::Real(r)) => Some(*r),
        _ => None,
    }
}

fn region_code(lb: Option<&str>) -> &'static str {
    match lb {
        Some("France") => "fr",
        Some("Europe") | Some("United Kingdom") | Some("Germany") => "eu",
        Some("North America") | Some("United States") => "us",
        Some("Japan") => "jp",
        _ => "wor",
    }
}

impl Source for LaunchBox {
    fn id(&self) -> &'static str {
        "launchbox"
    }

    fn lookup(&mut self, g: &Identity, prefs: &Prefs) -> Lookup {
        let Some(p) = platforms::find(&g.system, &g.platforms).filter(|p| !p.launchbox.is_empty())
        else {
            return Lookup::Unsupported;
        };
        let db = match self.index() {
            Ok(d) => d,
            Err(e) => return Lookup::Unavailable(format!("LaunchBox: {e}")),
        };
        let mut stems = vec![g.stem.clone()];
        if let Some(inner) = &g.inner_name {
            let s = inner
                .rsplit_once('.')
                .map_or(inner.as_str(), |(a, _)| a)
                .to_string();
            if !stems.contains(&s) {
                stems.insert(0, s);
            }
        }
        let mut names: Vec<(String, MatchedBy)> = Vec::new();
        if let Some(t) = &g.id_title {
            names.push((t.clone(), MatchedBy::Id));
        }
        for plat in p.launchbox {
            for s in &stems {
                if let Ok(Some(n)) = db
                    .query_row(
                        "SELECT game_name FROM files WHERE platform = ?1 AND file = ?2",
                        params![plat, s.to_lowercase()],
                        |r| r.get::<_, String>(0),
                    )
                    .optional()
                {
                    names.push((n, MatchedBy::FileName));
                }
            }
        }
        if is_arcade(p) {
            for s in &stems {
                if let Ok(Some(n)) = db
                    .query_row(
                        "SELECT name FROM mame WHERE file = ?1",
                        [s.to_lowercase()],
                        |r| r.get::<_, String>(0),
                    )
                    .optional()
                {
                    names.push((n, MatchedBy::FileName));
                }
            }
        }
        names.extend(stems.iter().map(|s| (s.clone(), MatchedBy::Name)));
        names.push((g.name.clone(), MatchedBy::Name));
        for (name, by) in names {
            let key = title_key(&name);
            if key.is_empty() {
                continue;
            }
            for plat in p.launchbox {
                let Ok(Some(row)) = game_by_key(db, plat, &key) else {
                    continue;
                };
                return Lookup::Found(Box::new(build(db, &row, by, prefs)));
            }
        }
        if g.system == "pcgames" {
            for plat in p.launchbox {
                let close = close_key(db, plat, &g.name).ok().flatten();
                if let Some(Ok(Some(row))) = close.map(|key| game_by_key(db, plat, &key)) {
                    return Lookup::Found(Box::new(build(db, &row, MatchedBy::Name, prefs)));
                }
            }
        }
        Lookup::NotFound
    }
}

fn build(
    db: &Connection,
    row: &HashMap<&'static str, rusqlite::types::Value>,
    by: MatchedBy,
    prefs: &Prefs,
) -> Found {
    let french = prefs.languages.first().is_some_and(|l| l == "fr");
    let genre = text(row, "genres").map(|g| {
        g.split(';')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| {
                if french {
                    GENRES_FR
                        .iter()
                        .find(|(en, _)| *en == s)
                        .map_or(s, |(_, fr)| fr)
                        .to_string()
                } else {
                    s.to_string()
                }
            })
            .take(3)
            .collect::<Vec<_>>()
            .join(" / ")
    });
    let fields = ScrapedFields {
        name: text(row, "name"),
        description: text(row, "overview"),
        release_date: text(row, "release_date"),
        developer: text(row, "developer"),
        publisher: text(row, "publisher"),
        genre: genre.filter(|g| !g.is_empty()),
        players: number(row, "max_players")
            .filter(|n| *n >= 1.0)
            .map(|n| (1, n.min(16.0) as u8)),
        rating: number(row, "rating").map(|r| ((r / 5.0) as f32).clamp(0.0, 1.0)),
        age_rating: text(row, "esrb").as_deref().and_then(esrb_age),
    };
    let id = text(row, "id").unwrap_or_default();
    let images: Vec<(String, Option<String>, String)> = db
        .prepare("SELECT type, region, file FROM images WHERE id = ?1")
        .and_then(|mut s| {
            s.query_map([&id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
                .collect::<rusqlite::Result<_>>()
        })
        .unwrap_or_default();
    let rank = |region: &Option<String>| {
        let code = region_code(region.as_deref());
        prefs
            .regions
            .iter()
            .position(|p| p == code)
            .unwrap_or(prefs.regions.len())
    };
    let media = IMAGE_TYPES
        .iter()
        .filter_map(|(kind, types)| {
            images
                .iter()
                .filter(|(t, _, _)| types.contains(&t.as_str()))
                .min_by_key(|(_, region, _)| rank(region))
                .map(|(_, _, file)| MediaRef {
                    kind: *kind,
                    url: format!("{IMAGES}{}", file.replace(' ', "%20")),
                    ext: crate::url_ext(file),
                })
        })
        .collect();
    Found {
        fields,
        media,
        matched_by: by,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::FakeHttp;
    use std::io::Write;

    const METADATA: &str = r#"<?xml version="1.0" standalone="yes"?>
<LaunchBox>
  <Game>
    <Name>Super Metroid</Name>
    <ReleaseDate>1994-04-18T02:00:00+02:00</ReleaseDate>
    <Overview>The last Metroid is in captivity &amp; Samus must save it.</Overview>
    <MaxPlayers>1</MaxPlayers>
    <Platform>Super Nintendo Entertainment System</Platform>
    <Developer>Nintendo R&amp;D1</Developer>
    <Publisher>Nintendo</Publisher>
    <Genres>Action; Platform</Genres>
    <CommunityRating>4.5</CommunityRating>
    <ESRB>E - Everyone</ESRB>
    <DatabaseID>10</DatabaseID>
  </Game>
  <Game>
    <Name>The Legend of Zelda: A Link to the Past</Name>
    <ReleaseYear>1991</ReleaseYear>
    <Platform>Super Nintendo Entertainment System</Platform>
    <DatabaseID>11</DatabaseID>
  </Game>
  <GameAlternateName>
    <AlternateName>Zelda no Densetsu: Kamigami no Triforce</AlternateName>
    <DatabaseID>11</DatabaseID>
    <Region>Japan</Region>
  </GameAlternateName>
  <GameImage>
    <DatabaseID>10</DatabaseID>
    <FileName>us-front.jpg</FileName>
    <Type>Box - Front</Type>
    <Region>North America</Region>
  </GameImage>
  <GameImage>
    <DatabaseID>10</DatabaseID>
    <FileName>fr-front.jpg</FileName>
    <Type>Box - Front</Type>
    <Region>France</Region>
  </GameImage>
  <GameImage>
    <DatabaseID>10</DatabaseID>
    <FileName>logo.png</FileName>
    <Type>Clear Logo</Type>
  </GameImage>
</LaunchBox>"#;

    const FILES: &str = r#"<?xml version="1.0"?>
<Files>
  <File>
    <Platform>Super Nintendo Entertainment System</Platform>
    <FileName>Super Metroid (Europe) (En,Fr,De)</FileName>
    <GameName>Super Metroid</GameName>
  </File>
</Files>"#;

    const MAME: &str = r#"<?xml version="1.0"?>
<Mame><MameFile><FileName>1942</FileName><Name>1942 (Revision B)</Name></MameFile></Mame>"#;

    fn zip_bytes() -> Vec<u8> {
        let mut buf = std::io::Cursor::new(Vec::new());
        {
            let mut z = zip::ZipWriter::new(&mut buf);
            let o = zip::write::SimpleFileOptions::default();
            for (name, text) in [
                ("Metadata.xml", METADATA),
                ("Files.xml", FILES),
                ("Mame.xml", MAME),
            ] {
                z.start_file(name, o).unwrap();
                z.write_all(text.as_bytes()).unwrap();
            }
            z.finish().unwrap();
        }
        buf.into_inner()
    }

    fn game(stem: &str) -> Identity {
        Identity {
            system: "snes".into(),
            platforms: vec!["snes".into()],
            file_name: format!("{stem}.zip"),
            stem: stem.into(),
            name: stem.into(),
            ..Identity::default()
        }
    }

    #[test]
    fn builds_the_index_once_and_matches() {
        let http = Arc::new(FakeHttp::new());
        http.on("Metadata.zip", 200, zip_bytes());
        let tmp = tempfile::tempdir().unwrap();
        let mut lb = LaunchBox::new(http.clone(), tmp.path().to_path_buf());

        let Lookup::Found(f) = lb.lookup(
            &game("Super Metroid (Europe) (En,Fr,De)"),
            &Prefs::default(),
        ) else {
            panic!()
        };
        assert_eq!(f.matched_by, MatchedBy::FileName);
        let x = &f.fields;
        assert_eq!(x.name.as_deref(), Some("Super Metroid"));
        assert_eq!(
            x.description.as_deref(),
            Some("The last Metroid is in captivity & Samus must save it.")
        );
        assert_eq!(x.release_date.as_deref(), Some("1994-04-18"));
        assert_eq!(x.developer.as_deref(), Some("Nintendo R&D1"));
        assert_eq!(
            x.genre.as_deref(),
            Some("Action / Plates-formes"),
            "translated"
        );
        assert_eq!(x.players, Some((1, 1)));
        assert_eq!(x.rating, Some(0.9));
        assert_eq!(x.age_rating, Some(6));
        assert_eq!(f.media.len(), 2);
        assert_eq!(f.media[0].kind, MediaKind::Cover);
        assert_eq!(
            f.media[0].url, "https://images.launchbox-app.com/fr-front.jpg",
            "France first"
        );
        assert_eq!(f.media[1].kind, MediaKind::Marquee);

        let Lookup::Found(z) = lb.lookup(
            &game("Zelda no Densetsu - Kamigami no Triforce (Japan)"),
            &Prefs::default(),
        ) else {
            panic!()
        };
        assert_eq!(z.matched_by, MatchedBy::Name);
        assert_eq!(z.fields.release_date.as_deref(), Some("1991-01-01"));
        assert_eq!(
            lb.lookup(&game("Nothing Like It"), &Prefs::default()),
            Lookup::NotFound
        );

        let mut again = LaunchBox::new(http.clone(), tmp.path().to_path_buf());
        assert!(matches!(
            again.lookup(&game("Super Metroid"), &Prefs::default()),
            Lookup::Found(_)
        ));
        assert_eq!(http.calls().len(), 1, "the index is kept");
        assert!(
            !tmp.path().join("Metadata.zip").exists(),
            "the archive is removed once indexed"
        );
    }

    #[test]
    fn store_names_are_followed_when_one_game_is_meant() {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE names (platform TEXT, key TEXT, id TEXT)")
            .unwrap();
        for (i, key) in [
            "hogwarts legacy",
            "the textorcist the story of ray bibbia",
            "styx shards of darkness",
            "assassins creed",
            "assassins creed 2",
            "trackmania",
            "trackmania",
        ]
        .iter()
        .enumerate()
        {
            db.execute(
                "INSERT INTO names VALUES ('Windows', ?1, ?2)",
                params![key, i.to_string()],
            )
            .unwrap();
        }
        for (name, key) in [
            (
                "Hogwarts Legacy: L'Héritage de Poudlard",
                Some("hogwarts legacy"),
            ),
            (
                "The Textorcist",
                Some("the textorcist the story of ray bibbia"),
            ),
            (
                "Styx: Shards of Darkness - Deluxe Edition",
                Some("styx shards of darkness"),
            ),
            // Other games of the series, or two games of that name: not guessed.
            ("Assassins Creed: Unknown", None),
            ("Trackmania Starter Access", None),
            ("Nothing Like It", None),
        ] {
            let got = close_key(&db, "Windows", name).unwrap();
            assert_eq!(got.as_deref(), key, "{name}");
        }
    }

    #[test]
    fn arcade_names_and_failures() {
        let http = Arc::new(FakeHttp::new());
        let tmp = tempfile::tempdir().unwrap();
        let mut lb = LaunchBox::new(http.clone(), tmp.path().to_path_buf());
        assert!(matches!(
            lb.lookup(&game("x"), &Prefs::default()),
            Lookup::Unavailable(_)
        ));
        assert!(matches!(
            lb.lookup(&game("x"), &Prefs::default()),
            Lookup::Unavailable(_)
        ));
        assert_eq!(
            http.calls().len(),
            1,
            "a failed download is not retried in the same run"
        );
        assert_eq!(esrb_age("T - Teen"), Some(13));
    }
}
