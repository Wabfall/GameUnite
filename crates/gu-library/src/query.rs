//! Library queries.

use crate::{Library, Result};
use gu_core::{GameId, MediaKind, SystemInfo};
use rusqlite::types::Value;
use rusqlite::{params, params_from_iter, OptionalExtension, Row};
use serde::Serialize;
use std::path::PathBuf;

/// What a list or a row needs to show a game.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct GameSummary {
    pub id: GameId,
    pub system_id: String,
    pub name: String,
    pub year: Option<i32>,
    pub genre: Option<String>,
    pub rating: Option<f64>,
    pub players_max: Option<i64>,
    pub favorite: bool,
    pub last_played: Option<i64>,
    pub playtime_s: i64,
    pub play_count: i64,
    pub cover: Option<PathBuf>,
    pub fanart: Option<PathBuf>,
    pub screenshot: Option<PathBuf>,
    pub marquee: Option<PathBuf>,
    pub video: Option<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct GameDetail {
    pub summary: GameSummary,
    pub path: String,
    pub is_dir: bool,
    pub description: Option<String>,
    pub release_date: Option<String>,
    pub developer: Option<String>,
    pub publisher: Option<String>,
    pub players_min: Option<i64>,
    pub launch_uri: Option<String>,
    pub alt_emulator: Option<String>,
    pub folderlink: Option<String>,
    pub install_dir: Option<String>,
    pub media: Vec<(MediaKind, PathBuf)>,
    pub collections: Vec<(i64, String)>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub enum SortBy {
    #[default]
    Name,
    RatingDesc,
    ReleaseDesc,
    LastPlayedDesc,
    PlaytimeDesc,
    PlayCountDesc,
    AddedDesc,
    /// Order inside a collection (falls back to name without a collection).
    Position,
    Random,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GameQuery {
    pub system: Option<String>,
    pub collection: Option<i64>,
    pub favorites_only: bool,
    pub never_played: bool,
    pub played_only: bool,
    pub min_rating: Option<f32>,
    pub min_players: Option<u8>,
    pub genre: Option<String>,
    pub include_hidden: bool,
    pub sort: SortBy,
    pub offset: u32,
    pub limit: u32,
}

impl Default for GameQuery {
    fn default() -> Self {
        Self {
            system: None,
            collection: None,
            favorites_only: false,
            never_played: false,
            played_only: false,
            min_rating: None,
            min_players: None,
            genre: None,
            include_hidden: false,
            sort: SortBy::Name,
            offset: 0,
            limit: 100,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SystemRow {
    pub info: SystemInfo,
    pub alt_emulator: Option<String>,
    pub game_count: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CollectionRow {
    pub id: i64,
    pub name: String,
    pub kind: String,
    pub group_name: Option<String>,
    pub game_count: i64,
}

pub(crate) const SUMMARY_SELECT: &str = "SELECT g.id, g.system_id, g.name, \
    CAST(substr(g.release_date, 1, 4) AS INTEGER), g.genre, g.rating, g.players_max, \
    COALESCE(u.favorite, 0), u.last_played, COALESCE(u.playtime_s, 0), COALESCE(u.play_count, 0), \
    (SELECT path FROM media m WHERE m.game_id = g.id AND m.kind = 'cover'), \
    (SELECT path FROM media m WHERE m.game_id = g.id AND m.kind = 'fanart'), \
    (SELECT path FROM media m WHERE m.game_id = g.id AND m.kind = 'screenshot'), \
    (SELECT path FROM media m WHERE m.game_id = g.id AND m.kind = 'marquee'), \
    (SELECT path FROM media m WHERE m.game_id = g.id AND m.kind = 'video') \
    FROM games g LEFT JOIN game_user u ON u.game_id = g.id";

pub(crate) fn summary_from_row(r: &Row) -> rusqlite::Result<GameSummary> {
    let path = |i: usize| -> rusqlite::Result<Option<PathBuf>> {
        Ok(r.get::<_, Option<String>>(i)?.map(PathBuf::from))
    };
    Ok(GameSummary {
        id: r.get(0)?,
        system_id: r.get(1)?,
        name: r.get(2)?,
        year: r.get::<_, Option<i32>>(3)?.filter(|y| *y > 0),
        genre: r.get(4)?,
        rating: r.get(5)?,
        players_max: r.get(6)?,
        favorite: r.get(7)?,
        last_played: r.get(8)?,
        playtime_s: r.get(9)?,
        play_count: r.get(10)?,
        cover: path(11)?,
        fanart: path(12)?,
        screenshot: path(13)?,
        marquee: path(14)?,
        video: path(15)?,
    })
}

impl SortBy {
    fn order_sql(self, has_collection: bool) -> &'static str {
        match self {
            SortBy::Name => "g.sort_name",
            SortBy::RatingDesc => "g.rating IS NULL, g.rating DESC, g.sort_name",
            SortBy::ReleaseDesc => "g.release_date IS NULL, g.release_date DESC, g.sort_name",
            SortBy::LastPlayedDesc => "u.last_played IS NULL, u.last_played DESC, g.sort_name",
            SortBy::PlaytimeDesc => "COALESCE(u.playtime_s, 0) DESC, g.sort_name",
            SortBy::PlayCountDesc => "COALESCE(u.play_count, 0) DESC, g.sort_name",
            SortBy::AddedDesc => "g.added_at DESC, g.sort_name",
            SortBy::Position if has_collection => "cg.position",
            SortBy::Position => "g.sort_name",
            SortBy::Random => "random()",
        }
    }
}

impl GameQuery {
    /// `(join, where, params)` in placeholder order.
    fn filter_sql(&self) -> (String, String, Vec<Value>) {
        let mut join = String::new();
        let mut conds: Vec<&str> = vec!["1 = 1"];
        let mut params = Vec::new();
        if let Some(c) = self.collection {
            join.push_str(
                " JOIN collection_games cg ON cg.game_id = g.id AND cg.collection_id = ?",
            );
            params.push(Value::Integer(c));
        }
        if !self.include_hidden {
            conds.push("g.hidden = 0");
            conds.push("g.system_id IN (SELECT id FROM systems WHERE hidden = 0)");
        }
        if let Some(s) = &self.system {
            conds.push("g.system_id = ?");
            params.push(Value::Text(s.clone()));
        }
        if self.favorites_only {
            conds.push("COALESCE(u.favorite, 0) = 1");
        }
        if self.never_played {
            conds.push("COALESCE(u.play_count, 0) = 0");
        }
        if self.played_only {
            conds.push("u.last_played IS NOT NULL");
        }
        if let Some(r) = self.min_rating {
            conds.push("g.rating >= ?");
            params.push(Value::Real(r as f64));
        }
        if let Some(p) = self.min_players {
            conds.push("g.players_max >= ?");
            params.push(Value::Integer(p as i64));
        }
        if let Some(g) = &self.genre {
            conds.push("g.genre LIKE ?");
            params.push(Value::Text(format!("%{g}%")));
        }
        (join, conds.join(" AND "), params)
    }
}

impl Library {
    pub fn list_games(&self, q: &GameQuery) -> Result<Vec<GameSummary>> {
        let (join, cond, mut params) = q.filter_sql();
        let sql = format!(
            "{SUMMARY_SELECT}{join} WHERE {cond} ORDER BY {} LIMIT ? OFFSET ?",
            q.sort.order_sql(q.collection.is_some())
        );
        params.push(Value::Integer(q.limit as i64));
        params.push(Value::Integer(q.offset as i64));
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map(params_from_iter(params), summary_from_row)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn count_games(&self, q: &GameQuery) -> Result<i64> {
        let (join, cond, params) = q.filter_sql();
        let sql = format!("SELECT COUNT(*) FROM games g LEFT JOIN game_user u ON u.game_id = g.id{join} WHERE {cond}");
        Ok(self
            .conn
            .query_row(&sql, params_from_iter(params), |r| r.get(0))?)
    }

    pub fn summary(&self, id: GameId) -> Result<Option<GameSummary>> {
        let sql = format!("{SUMMARY_SELECT} WHERE g.id = ?1");
        Ok(self
            .conn
            .query_row(&sql, [id], summary_from_row)
            .optional()?)
    }

    pub fn game_id(&self, system: &str, path: &str) -> Result<Option<GameId>> {
        Ok(self
            .conn
            .query_row(
                "SELECT id FROM games WHERE system_id = ?1 AND path = ?2",
                [system, path],
                |r| r.get(0),
            )
            .optional()?)
    }

    pub fn game(&self, id: GameId) -> Result<Option<GameDetail>> {
        let Some(summary) = self.summary(id)? else {
            return Ok(None);
        };
        let mut detail = self.conn.query_row(
            "SELECT path, is_dir, description, release_date, developer, publisher, players_min, launch_uri, \
             alt_emulator, folderlink, install_dir FROM games WHERE id = ?1",
            [id],
            |r| {
                Ok(GameDetail {
                    summary: summary.clone(),
                    path: r.get(0)?,
                    is_dir: r.get(1)?,
                    description: r.get(2)?,
                    release_date: r.get(3)?,
                    developer: r.get(4)?,
                    publisher: r.get(5)?,
                    players_min: r.get(6)?,
                    launch_uri: r.get(7)?,
                    alt_emulator: r.get(8)?,
                    folderlink: r.get(9)?,
                    install_dir: r.get(10)?,
                    media: Vec::new(),
                    collections: Vec::new(),
                })
            },
        )?;
        let mut stmt = self
            .conn
            .prepare("SELECT kind, path FROM media WHERE game_id = ?1")?;
        detail.media = stmt
            .query_map([id], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
            })?
            .filter_map(|row| row.ok())
            .filter_map(|(k, p)| Some((MediaKind::parse(&k)?, PathBuf::from(p))))
            .collect();
        let mut stmt = self.conn.prepare(
            "SELECT c.id, c.name FROM collection_games cg JOIN collections c ON c.id = cg.collection_id \
             WHERE cg.game_id = ?1 ORDER BY c.sort_order",
        )?;
        detail.collections = stmt
            .query_map([id], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(Some(detail))
    }

    /// `(system <alternativeEmulator>, game <altemulator>)` as read from ES-DE.
    pub fn alt_emulators(
        &self,
        system: &str,
        path: &str,
    ) -> Result<(Option<String>, Option<String>)> {
        let sys: Option<String> = self
            .conn
            .query_row(
                "SELECT alt_emulator FROM systems WHERE id = ?1",
                [system],
                |r| r.get(0),
            )
            .optional()?
            .flatten();
        let game: Option<String> = self
            .conn
            .query_row(
                "SELECT alt_emulator FROM games WHERE system_id = ?1 AND path = ?2",
                [system, path],
                |r| r.get(0),
            )
            .optional()?
            .flatten();
        Ok((sys, game))
    }

    pub fn systems(&self) -> Result<Vec<SystemRow>> {
        let mut stmt = self.conn.prepare(
            "SELECT s.id, s.name, s.full_name, s.manufacturer, s.year, s.rom_dir, s.extensions, s.platform_ids, \
             s.sort_order, s.alt_emulator, \
             (SELECT COUNT(*) FROM games g WHERE g.system_id = s.id AND g.hidden = 0) \
             FROM systems s WHERE s.hidden = 0 ORDER BY s.sort_order",
        )?;
        let rows = stmt.query_map([], |r| {
            let split = |s: String, sep: char| -> Vec<String> {
                s.split(sep)
                    .filter(|x| !x.is_empty())
                    .map(str::to_string)
                    .collect()
            };
            Ok(SystemRow {
                info: SystemInfo {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    full_name: r.get(2)?,
                    manufacturer: r.get(3)?,
                    year: r.get(4)?,
                    rom_dir: PathBuf::from(r.get::<_, String>(5)?),
                    extensions: split(r.get(6)?, ' '),
                    platform_ids: split(r.get(7)?, ','),
                    sort_order: r.get(8)?,
                    hidden: false,
                },
                alt_emulator: r.get(9)?,
                game_count: r.get(10)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn collections(&self) -> Result<Vec<CollectionRow>> {
        let mut stmt = self.conn.prepare(
            "SELECT c.id, c.name, c.kind, c.group_name, \
             (SELECT COUNT(*) FROM collection_games cg JOIN games g ON g.id = cg.game_id \
              WHERE cg.collection_id = c.id AND g.hidden = 0 \
              AND g.system_id IN (SELECT id FROM systems WHERE hidden = 0)) \
             FROM collections c ORDER BY c.sort_order, c.name",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(CollectionRow {
                id: r.get(0)?,
                name: r.get(1)?,
                kind: r.get(2)?,
                group_name: r.get(3)?,
                game_count: r.get(4)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Returns the new favorite state.
    pub fn toggle_favorite(&mut self, id: GameId) -> Result<bool> {
        Ok(self.conn.query_row(
            "INSERT INTO game_user (game_id, favorite) VALUES (?1, 1) \
             ON CONFLICT(game_id) DO UPDATE SET favorite = 1 - favorite RETURNING favorite",
            params![id],
            |r| r.get(0),
        )?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ImportBatch, ImportCollection, ImportGame, ImportSystem, Library, SeedUser};
    use gu_core::{MediaKind, SystemInfo};

    fn lib() -> Library {
        let mut lib = Library::open_in_memory().unwrap();
        let info = |id: &str, order| SystemInfo {
            id: id.into(),
            name: id.to_uppercase(),
            full_name: id.into(),
            manufacturer: Some("Nintendo".into()),
            year: Some(1990),
            rom_dir: PathBuf::from("D:/roms"),
            extensions: vec![".zip".into()],
            platform_ids: vec![],
            sort_order: order,
            hidden: false,
        };
        let mut a = ImportGame::new("Zelda.zip", "Zelda", "esde");
        a.meta.rating = Some(0.9);
        a.meta.release_date = Some("1992-11-21".into());
        a.meta.players_max = Some(1);
        a.meta.genre = Some("Action / Aventure".into());
        a.media = vec![(MediaKind::Cover, PathBuf::from("D:/m/zelda.png"))];
        a.seed_user = Some(SeedUser {
            favorite: true,
            play_count: 4,
            playtime_s: 7200,
            last_played: Some(50),
        });
        let mut b = ImportGame::new("Bomberman.zip", "Bomberman", "esde");
        b.meta.rating = Some(0.7);
        b.meta.players_max = Some(4);
        let mut c = ImportGame::new("Hidden.zip", "Hidden", "esde");
        c.meta.hidden = true;
        let d = ImportGame::new("Mario.zip", "Mario 64", "esde");
        lib.apply_import(
            &ImportBatch {
                systems: vec![
                    ImportSystem {
                        info: info("snes", 0),
                        alt_emulator: Some("Snes9x 2010".into()),
                        games: vec![a, b, c],
                    },
                    ImportSystem {
                        info: info("n64", 1),
                        alt_emulator: None,
                        games: vec![d],
                    },
                ],
                collections: vec![ImportCollection {
                    name: "Canapé".into(),
                    games: vec![
                        ("snes".into(), "Bomberman.zip".into()),
                        ("n64".into(), "Mario.zip".into()),
                    ],
                }],
            },
            1,
        )
        .unwrap();
        lib
    }

    fn names(v: &[GameSummary]) -> Vec<&str> {
        v.iter().map(|g| g.name.as_str()).collect()
    }

    #[test]
    fn lists_with_filters_and_sorts() {
        let lib = lib();
        let all = lib.list_games(&GameQuery::default()).unwrap();
        assert_eq!(
            names(&all),
            vec!["Bomberman", "Mario 64", "Zelda"],
            "hidden excluded, by name"
        );
        let snes = lib
            .list_games(&GameQuery {
                system: Some("snes".into()),
                sort: SortBy::RatingDesc,
                ..GameQuery::default()
            })
            .unwrap();
        assert_eq!(names(&snes), vec!["Zelda", "Bomberman"]);
        let fav = lib
            .list_games(&GameQuery {
                favorites_only: true,
                ..GameQuery::default()
            })
            .unwrap();
        assert_eq!(names(&fav), vec!["Zelda"]);
        assert_eq!(fav[0].year, Some(1992));
        assert_eq!(fav[0].cover, Some(PathBuf::from("D:/m/zelda.png")));
        assert_eq!(fav[0].playtime_s, 7200);
        let multi = lib
            .list_games(&GameQuery {
                min_players: Some(3),
                ..GameQuery::default()
            })
            .unwrap();
        assert_eq!(names(&multi), vec!["Bomberman"]);
        let never = lib
            .list_games(&GameQuery {
                never_played: true,
                ..GameQuery::default()
            })
            .unwrap();
        assert_eq!(names(&never), vec!["Bomberman", "Mario 64"]);
        let recent = lib
            .list_games(&GameQuery {
                played_only: true,
                sort: SortBy::LastPlayedDesc,
                ..GameQuery::default()
            })
            .unwrap();
        assert_eq!(names(&recent), vec!["Zelda"]);
        let paged = lib
            .list_games(&GameQuery {
                offset: 1,
                limit: 1,
                ..GameQuery::default()
            })
            .unwrap();
        assert_eq!(names(&paged), vec!["Mario 64"]);
        assert_eq!(lib.count_games(&GameQuery::default()).unwrap(), 3);
    }

    #[test]
    fn collection_keeps_its_order() {
        let lib = lib();
        let cols = lib.collections().unwrap();
        assert_eq!(cols.len(), 1);
        assert_eq!(cols[0].game_count, 2);
        let q = GameQuery {
            collection: Some(cols[0].id),
            sort: SortBy::Position,
            ..GameQuery::default()
        };
        assert_eq!(
            names(&lib.list_games(&q).unwrap()),
            vec!["Bomberman", "Mario 64"]
        );
    }

    #[test]
    fn detail_systems_alt_and_favorite() {
        let mut lib = lib();
        let id = lib.game_id("snes", "Zelda.zip").unwrap().unwrap();
        let d = lib.game(id).unwrap().unwrap();
        assert_eq!(d.path, "Zelda.zip");
        assert_eq!(d.release_date.as_deref(), Some("1992-11-21"));
        assert_eq!(d.media.len(), 1);
        assert_eq!(
            lib.alt_emulators("snes", "Zelda.zip").unwrap(),
            (Some("Snes9x 2010".into()), None)
        );

        let systems = lib.systems().unwrap();
        assert_eq!(
            systems
                .iter()
                .map(|s| (s.info.id.as_str(), s.game_count))
                .collect::<Vec<_>>(),
            vec![("snes", 2), ("n64", 1)]
        );

        assert!(!lib.toggle_favorite(id).unwrap());
        assert!(lib.toggle_favorite(id).unwrap());
        let bomber = lib.game_id("snes", "Bomberman.zip").unwrap().unwrap();
        assert!(
            lib.toggle_favorite(bomber).unwrap(),
            "a game without user row becomes favorite"
        );
        assert!(lib.game(999).unwrap().is_none());
    }
}
