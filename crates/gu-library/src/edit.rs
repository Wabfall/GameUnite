//! Manual edits of a game sheet (spec §8): a changed field is locked, so imports and the
//! scraper leave it alone; "reset" puts back the value from before the first edit.

use crate::{Library, LibraryError, Result};
use gu_core::{GameId, MediaKind};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::path::Path;
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum EditField {
    Name,
    Description,
    Genre,
    Players,
    Rating,
    ReleaseDate,
    Developer,
    Publisher,
    KidFriendly,
    Hidden,
}

impl EditField {
    pub const ALL: [EditField; 10] = [
        EditField::Name,
        EditField::Description,
        EditField::Genre,
        EditField::Players,
        EditField::Rating,
        EditField::ReleaseDate,
        EditField::Developer,
        EditField::Publisher,
        EditField::KidFriendly,
        EditField::Hidden,
    ];

    /// Columns of `games`, which are also the names of their locks.
    pub fn columns(self) -> &'static [&'static str] {
        match self {
            EditField::Name => &["name"],
            EditField::Description => &["description"],
            EditField::Genre => &["genre"],
            EditField::Players => &["players_min", "players_max"],
            EditField::Rating => &["rating"],
            EditField::ReleaseDate => &["release_date"],
            EditField::Developer => &["developer"],
            EditField::Publisher => &["publisher"],
            EditField::KidFriendly => &["kid_friendly"],
            EditField::Hidden => &["hidden"],
        }
    }

    /// Gamelist element (queued as `meta:<element>`).
    pub fn esde(self) -> &'static str {
        match self {
            EditField::Name => "name",
            EditField::Description => "desc",
            EditField::Genre => "genre",
            EditField::Players => "players",
            EditField::Rating => "rating",
            EditField::ReleaseDate => "releasedate",
            EditField::Developer => "developer",
            EditField::Publisher => "publisher",
            EditField::KidFriendly => "kidgame",
            EditField::Hidden => "hidden",
        }
    }

    fn searchable(self) -> bool {
        matches!(
            self,
            EditField::Name | EditField::Genre | EditField::Developer | EditField::Publisher
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct PlayerRange {
    pub min: u8,
    pub max: u8,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
#[ts(export)]
pub enum EditValue {
    Text(Option<String>),
    Players(Option<PlayerRange>),
    Rating(Option<f32>),
    Flag(bool),
}

/// Everything the editor shows.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct GameFields {
    #[ts(type = "number")]
    pub id: GameId,
    pub system_id: String,
    pub system_name: String,
    pub path: String,
    pub name: String,
    pub description: Option<String>,
    pub genre: Option<String>,
    pub players: Option<PlayerRange>,
    pub rating: Option<f32>,
    pub release_date: Option<String>,
    pub developer: Option<String>,
    pub publisher: Option<String>,
    pub kid_friendly: bool,
    pub hidden: bool,
    /// Fields changed by hand.
    pub locked: Vec<EditField>,
    pub media: Vec<MediaKind>,
}

/// `YYYY`, `YYYY-MM`, `YYYY-MM-DD`, `DD MM YYYY`, `DD/MM/YYYY`, `DDMMYYYY`, `YYYYMMDD`
/// → `YYYY-MM-DD` (a year alone gives the 1st of January).
pub fn normalize_date(input: &str) -> Option<String> {
    let parts: Vec<&str> = input
        .split(|c: char| !c.is_ascii_digit())
        .filter(|p| !p.is_empty())
        .collect();
    let ymd = |y: &str, m: &str, d: &str| -> Option<chrono::NaiveDate> {
        let y: i32 = y.parse().ok()?;
        if !(1950..=2100).contains(&y) {
            return None;
        }
        chrono::NaiveDate::from_ymd_opt(y, m.parse().ok()?, d.parse().ok()?)
    };
    let date = match parts.as_slice() {
        [y] if y.len() == 4 => ymd(y, "1", "1"),
        [x] if x.len() == 8 => {
            ymd(&x[4..], &x[2..4], &x[..2]).or_else(|| ymd(&x[..4], &x[4..6], &x[6..]))
        }
        [y, m] if y.len() == 4 => ymd(y, m, "1"),
        [y, m, d] if y.len() == 4 => ymd(y, m, d),
        [d, m, y] if y.len() == 4 => ymd(y, m, d),
        _ => None,
    }?;
    Some(date.format("%Y-%m-%d").to_string())
}

fn invalid() -> LibraryError {
    LibraryError::Invalid("field_invalid")
}

fn clean_text(v: Option<String>, max: usize) -> Result<Option<String>> {
    let v = v.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    if v.as_ref().is_some_and(|s| s.chars().count() > max) {
        return Err(invalid());
    }
    Ok(v)
}

/// Checks a value for a field and puts it in its stored form.
pub fn validate(field: EditField, value: EditValue) -> Result<EditValue> {
    Ok(match (field, value) {
        (EditField::Name, EditValue::Text(v)) => {
            EditValue::Text(Some(clean_text(v, 200)?.ok_or_else(invalid)?))
        }
        (EditField::Description, EditValue::Text(v)) => EditValue::Text(clean_text(v, 10_000)?),
        (EditField::Genre | EditField::Developer | EditField::Publisher, EditValue::Text(v)) => {
            EditValue::Text(clean_text(v, 200)?)
        }
        (EditField::ReleaseDate, EditValue::Text(v)) => match clean_text(v, 20)? {
            None => EditValue::Text(None),
            Some(s) => EditValue::Text(Some(normalize_date(&s).ok_or_else(invalid)?)),
        },
        (EditField::Players, EditValue::Players(p)) => {
            if p.is_some_and(|r| r.min == 0 || r.min > r.max || r.max > 16) {
                return Err(invalid());
            }
            EditValue::Players(p)
        }
        (EditField::Rating, EditValue::Rating(r)) => match r {
            Some(x) if !(0.0..=1.0).contains(&x) => return Err(invalid()),
            Some(x) => EditValue::Rating(Some((x * 20.0).round() / 20.0)),
            None => EditValue::Rating(None),
        },
        (EditField::KidFriendly | EditField::Hidden, EditValue::Flag(b)) => EditValue::Flag(b),
        _ => return Err(invalid()),
    })
}

fn read_value(conn: &Connection, id: GameId, field: EditField) -> Result<EditValue> {
    let sql = format!(
        "SELECT {} FROM games WHERE id = ?1",
        field.columns().join(", ")
    );
    conn.query_row(&sql, [id], |r| {
        Ok(match field {
            EditField::Players => EditValue::Players(
                match (r.get::<_, Option<i64>>(0)?, r.get::<_, Option<i64>>(1)?) {
                    (min, Some(max)) => Some(PlayerRange {
                        min: min.unwrap_or(1) as u8,
                        max: max as u8,
                    }),
                    _ => None,
                },
            ),
            EditField::Rating => EditValue::Rating(r.get::<_, Option<f64>>(0)?.map(|x| x as f32)),
            EditField::KidFriendly | EditField::Hidden => EditValue::Flag(r.get(0)?),
            _ => EditValue::Text(r.get(0)?),
        })
    })
    .optional()?
    .ok_or(LibraryError::Invalid("not_found"))
}

fn write_value(conn: &Connection, id: GameId, field: EditField, v: &EditValue) -> Result<()> {
    let col = field.columns()[0];
    match (field, v) {
        (EditField::Players, EditValue::Players(p)) => conn.execute(
            "UPDATE games SET players_min = ?2, players_max = ?3 WHERE id = ?1",
            params![id, p.map(|r| r.min), p.map(|r| r.max)],
        )?,
        (EditField::Rating, EditValue::Rating(x)) => conn.execute(
            "UPDATE games SET rating = ?2 WHERE id = ?1",
            params![id, x.map(f64::from)],
        )?,
        (EditField::KidFriendly | EditField::Hidden, EditValue::Flag(b)) => conn.execute(
            &format!("UPDATE games SET {col} = ?2 WHERE id = ?1"),
            params![id, b],
        )?,
        (EditField::Name, EditValue::Text(Some(n))) => conn.execute(
            "UPDATE games SET name = ?2, sort_name = ?3 WHERE id = ?1",
            params![id, n, crate::sort_name(n)],
        )?,
        (EditField::Name, _) => return Err(invalid()),
        (_, EditValue::Text(t)) => conn.execute(
            &format!("UPDATE games SET {col} = ?2 WHERE id = ?1"),
            params![id, t],
        )?,
        _ => return Err(invalid()),
    };
    Ok(())
}

/// Search row of one game, after a change of its name, genre, developer or publisher.
pub(crate) fn refresh_fts(conn: &Connection, id: GameId) -> Result<()> {
    conn.execute("DELETE FROM games_fts WHERE rowid = ?1", [id])?;
    let row: Option<(String, String, String, String, String, String)> = conn
        .query_row(
            "SELECT g.name, g.path, COALESCE(g.developer, ''), COALESCE(g.publisher, ''), \
             COALESCE(g.genre, ''), s.name || ' ' || s.full_name \
             FROM games g JOIN systems s ON s.id = g.system_id \
             WHERE g.id = ?1 AND g.missing_since IS NULL",
            [id],
            |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                ))
            },
        )
        .optional()?;
    if let Some((name, path, dev, publ, genre, system)) = row {
        conn.execute(
            "INSERT INTO games_fts (rowid, name, file, developer, publisher, genre, system) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                id,
                name,
                crate::import::file_stem(&path),
                dev,
                publ,
                genre,
                system
            ],
        )?;
    }
    Ok(())
}

pub(crate) fn queue_meta(conn: &Connection, id: GameId, element: &str) -> Result<()> {
    conn.execute(
        "INSERT OR IGNORE INTO esde_dirty (game_id, field) VALUES (?1, ?2)",
        params![id, format!("meta:{element}")],
    )?;
    Ok(())
}

impl Library {
    pub fn game_fields(&self, id: GameId) -> Result<Option<GameFields>> {
        let Some(mut f) = self
            .conn
            .query_row(
                "SELECT g.system_id, s.name, g.path, g.name, g.description, g.genre, g.rating, \
                 g.release_date, g.developer, g.publisher, g.kid_friendly, g.hidden \
                 FROM games g JOIN systems s ON s.id = g.system_id WHERE g.id = ?1",
                [id],
                |r| {
                    Ok(GameFields {
                        id,
                        system_id: r.get(0)?,
                        system_name: r.get(1)?,
                        path: r.get(2)?,
                        name: r.get(3)?,
                        description: r.get(4)?,
                        genre: r.get(5)?,
                        players: None,
                        rating: r.get::<_, Option<f64>>(6)?.map(|x| x as f32),
                        release_date: r.get(7)?,
                        developer: r.get(8)?,
                        publisher: r.get(9)?,
                        kid_friendly: r.get(10)?,
                        hidden: r.get(11)?,
                        locked: Vec::new(),
                        media: Vec::new(),
                    })
                },
            )
            .optional()?
        else {
            return Ok(None);
        };
        if let EditValue::Players(p) = read_value(&self.conn, id, EditField::Players)? {
            f.players = p;
        }
        let cols: Vec<String> = self
            .conn
            .prepare("SELECT field FROM game_locks WHERE game_id = ?1")?
            .query_map([id], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        f.locked = EditField::ALL
            .into_iter()
            .filter(|e| e.columns().iter().any(|c| cols.iter().any(|x| x == c)))
            .collect();
        let kinds: Vec<String> = self
            .conn
            .prepare("SELECT kind FROM media WHERE game_id = ?1")?
            .query_map([id], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        f.media = MediaKind::ALL
            .into_iter()
            .filter(|k| kinds.iter().any(|x| x == k.as_str()))
            .collect();
        Ok(Some(f))
    }

    /// Changes one field: the value is checked, the field locked (its value kept for
    /// "reset" the first time) and queued for ES-DE.
    pub fn edit_game(&mut self, id: GameId, field: EditField, value: EditValue) -> Result<()> {
        let value = validate(field, value)?;
        let tx = self
            .conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let before = read_value(&tx, id, field)?;
        let locked: bool = tx.query_row(
            "SELECT EXISTS (SELECT 1 FROM game_locks WHERE game_id = ?1 AND field = ?2)",
            params![id, field.columns()[0]],
            |r| r.get(0),
        )?;
        if !locked {
            let original = serde_json::to_string(&before).expect("plain enum");
            for col in field.columns() {
                tx.execute(
                    "INSERT OR REPLACE INTO game_locks (game_id, field, original) VALUES (?1, ?2, ?3)",
                    params![id, col, original],
                )?;
            }
        }
        write_value(&tx, id, field, &value)?;
        queue_meta(&tx, id, field.esde())?;
        if field.searchable() {
            refresh_fts(&tx, id)?;
        }
        if matches!(field, EditField::Name | EditField::Hidden) {
            crate::copies::group(&tx)?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Puts back the value from before the first manual edit and unlocks the field.
    pub fn reset_field(&mut self, id: GameId, field: EditField) -> Result<()> {
        let tx = self
            .conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let original: Option<Option<String>> = tx
            .query_row(
                "SELECT original FROM game_locks WHERE game_id = ?1 AND field = ?2",
                params![id, field.columns()[0]],
                |r| r.get(0),
            )
            .optional()?;
        let Some(original) = original else {
            return Ok(());
        };
        if let Some(v) = original.and_then(|o| serde_json::from_str::<EditValue>(&o).ok()) {
            write_value(&tx, id, field, &v)?;
        }
        for col in field.columns() {
            tx.execute(
                "DELETE FROM game_locks WHERE game_id = ?1 AND field = ?2",
                params![id, col],
            )?;
        }
        queue_meta(&tx, id, field.esde())?;
        if field.searchable() {
            refresh_fts(&tx, id)?;
        }
        if matches!(field, EditField::Name | EditField::Hidden) {
            crate::copies::group(&tx)?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn set_hidden(&mut self, id: GameId, hidden: bool) -> Result<()> {
        // The game goes with all its copies, or another one would take its place.
        for copy in self.copy_ids(id)? {
            self.edit_game(copy, EditField::Hidden, EditValue::Flag(hidden))?;
        }
        Ok(())
    }

    /// A media file written by GameUnite (cover choice, scraper).
    pub fn set_media(&mut self, id: GameId, kind: MediaKind, path: &Path) -> Result<()> {
        self.conn.execute(
            "INSERT OR REPLACE INTO media (game_id, kind, path) VALUES (?1, ?2, ?3)",
            params![id, kind.as_str(), path.to_string_lossy().into_owned()],
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ImportBatch, ImportGame, ImportSystem, Library};
    use gu_core::SystemInfo;
    use std::path::PathBuf;

    fn batch(games: Vec<ImportGame>) -> ImportBatch {
        ImportBatch {
            systems: vec![ImportSystem {
                info: SystemInfo {
                    id: "snes".into(),
                    name: "SNES".into(),
                    full_name: "Super Nintendo".into(),
                    manufacturer: None,
                    year: None,
                    rom_dir: PathBuf::from("D:/roms/snes"),
                    extensions: vec![".zip".into()],
                    platform_ids: vec!["snes".into()],
                    sort_order: 0,
                    hidden: false,
                },
                alt_emulator: None,
                games,
            }],
            collections: vec![],
        }
    }

    fn alpha() -> ImportGame {
        let mut g = ImportGame::new("A.zip", "Alpha", "esde");
        g.meta.genre = Some("Action".into());
        g.meta.players_min = Some(1);
        g.meta.players_max = Some(2);
        g
    }

    fn setup() -> (Library, GameId) {
        let mut lib = Library::open_in_memory().unwrap();
        lib.apply_import(&batch(vec![alpha()]), 1).unwrap();
        let id = lib.game_id("snes", "A.zip").unwrap().unwrap();
        (lib, id)
    }

    fn text(s: &str) -> EditValue {
        EditValue::Text(Some(s.into()))
    }

    fn dirty(lib: &Library, id: GameId) -> Vec<String> {
        let mut v: Vec<String> = lib
            .conn
            .prepare("SELECT field FROM esde_dirty WHERE game_id = ?1")
            .unwrap()
            .query_map([id], |r| r.get(0))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        v.sort();
        v
    }

    #[test]
    fn an_edit_is_locked_survives_imports_and_can_be_reset() {
        let (mut lib, id) = setup();
        lib.edit_game(id, EditField::Name, text("  Alpha FR "))
            .unwrap();
        lib.edit_game(id, EditField::Name, text("Alpha VF"))
            .unwrap();
        let f = lib.game_fields(id).unwrap().unwrap();
        assert_eq!(f.name, "Alpha VF");
        assert_eq!(f.locked, vec![EditField::Name]);
        assert_eq!(dirty(&lib, id), vec!["meta:name"]);
        assert_eq!(
            lib.search("vf", 0, 5).unwrap().len(),
            1,
            "search follows the new name"
        );

        lib.apply_import(&batch(vec![alpha()]), 2).unwrap();
        assert_eq!(lib.game_fields(id).unwrap().unwrap().name, "Alpha VF");

        lib.reset_field(id, EditField::Name).unwrap();
        let f = lib.game_fields(id).unwrap().unwrap();
        assert_eq!(f.name, "Alpha", "the value from before the first edit");
        assert!(f.locked.is_empty());
        lib.reset_field(id, EditField::Name).unwrap();
    }

    #[test]
    fn players_rating_dates_and_flags() {
        let (mut lib, id) = setup();
        lib.edit_game(
            id,
            EditField::Players,
            EditValue::Players(Some(PlayerRange { min: 1, max: 4 })),
        )
        .unwrap();
        lib.edit_game(id, EditField::Rating, EditValue::Rating(Some(0.73)))
            .unwrap();
        lib.edit_game(id, EditField::ReleaseDate, text("20 03 2020"))
            .unwrap();
        lib.edit_game(id, EditField::KidFriendly, EditValue::Flag(true))
            .unwrap();
        lib.edit_game(id, EditField::Genre, EditValue::Text(Some("  ".into())))
            .unwrap();
        let f = lib.game_fields(id).unwrap().unwrap();
        assert_eq!(f.players, Some(PlayerRange { min: 1, max: 4 }));
        assert_eq!(f.rating, Some(0.75), "rounded to a 20th");
        assert_eq!(f.release_date.as_deref(), Some("2020-03-20"));
        assert!(f.kid_friendly);
        assert_eq!(f.genre, None, "blank text clears the field");
        assert_eq!(
            dirty(&lib, id),
            vec![
                "meta:genre",
                "meta:kidgame",
                "meta:players",
                "meta:rating",
                "meta:releasedate"
            ]
        );
        let locks: i64 = lib
            .conn
            .query_row(
                "SELECT count(*) FROM game_locks WHERE game_id = ?1",
                [id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(locks, 6, "players lock both columns");

        lib.reset_field(id, EditField::Players).unwrap();
        assert_eq!(
            lib.game_fields(id).unwrap().unwrap().players,
            Some(PlayerRange { min: 1, max: 2 })
        );
    }

    #[test]
    fn bad_values_are_refused() {
        let (mut lib, id) = setup();
        let code = |r: Result<()>| match r {
            Err(LibraryError::Invalid(c)) => c,
            other => panic!("{other:?}"),
        };
        assert_eq!(
            code(lib.edit_game(id, EditField::Name, EditValue::Text(None))),
            "field_invalid"
        );
        assert_eq!(
            code(lib.edit_game(id, EditField::Name, text(" "))),
            "field_invalid"
        );
        assert_eq!(
            code(lib.edit_game(id, EditField::ReleaseDate, text("32 13 2020"))),
            "field_invalid"
        );
        assert_eq!(
            code(lib.edit_game(
                id,
                EditField::Players,
                EditValue::Players(Some(PlayerRange { min: 3, max: 2 }))
            )),
            "field_invalid"
        );
        assert_eq!(
            code(lib.edit_game(id, EditField::Rating, EditValue::Rating(Some(1.5)))),
            "field_invalid"
        );
        assert_eq!(
            code(lib.edit_game(id, EditField::Hidden, text("yes"))),
            "field_invalid"
        );
        assert_eq!(
            code(lib.edit_game(999, EditField::Name, text("X"))),
            "not_found"
        );
        assert!(lib.game_fields(999).unwrap().is_none());
    }

    #[test]
    fn hiding_a_game() {
        let (mut lib, id) = setup();
        lib.set_hidden(id, true).unwrap();
        assert!(lib.game_fields(id).unwrap().unwrap().hidden);
        assert_eq!(
            lib.list_games(&crate::GameQuery::default()).unwrap().len(),
            0
        );
        lib.apply_import(&batch(vec![alpha()]), 2).unwrap();
        assert!(
            lib.game_fields(id).unwrap().unwrap().hidden,
            "locked against the import"
        );
    }

    #[test]
    fn media_rows() {
        let (mut lib, id) = setup();
        lib.set_media(id, MediaKind::Cover, std::path::Path::new("D:/m/a.png"))
            .unwrap();
        assert_eq!(
            lib.media_path(id, MediaKind::Cover).unwrap().unwrap(),
            PathBuf::from("D:/m/a.png")
        );
        assert_eq!(
            lib.game_fields(id).unwrap().unwrap().media,
            vec![MediaKind::Cover]
        );
    }

    #[test]
    fn hidden_games_shown_on_demand_and_marked() {
        let (mut lib, id) = setup();
        lib.set_hidden(id, true).unwrap();
        assert!(lib
            .list_games(&crate::GameQuery::default())
            .unwrap()
            .is_empty());
        lib.set_restriction(crate::Restriction {
            show_hidden_games: true,
            ..crate::Restriction::default()
        });
        let all = lib.list_games(&crate::GameQuery::default()).unwrap();
        assert_eq!(all.len(), 1);
        assert!(all[0].hidden);
        assert_eq!(lib.search("alpha", 0, 5).unwrap().len(), 1);
    }

    #[test]
    fn dates() {
        assert_eq!(normalize_date("2020").as_deref(), Some("2020-01-01"));
        assert_eq!(normalize_date("1994-04").as_deref(), Some("1994-04-01"));
        assert_eq!(normalize_date("1994-04-28").as_deref(), Some("1994-04-28"));
        assert_eq!(normalize_date("28/04/1994").as_deref(), Some("1994-04-28"));
        assert_eq!(normalize_date("28041994").as_deref(), Some("1994-04-28"));
        assert_eq!(normalize_date("19940428").as_deref(), Some("1994-04-28"));
        assert_eq!(normalize_date("31 02 1994"), None);
        assert_eq!(normalize_date("1800"), None);
        assert_eq!(normalize_date("abc"), None);
    }
}
