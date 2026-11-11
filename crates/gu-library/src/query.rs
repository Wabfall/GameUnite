//! Library queries.

use crate::{Library, Result};
use gu_core::{GameId, MediaKind};
use rusqlite::types::Value;
use rusqlite::{params, params_from_iter, OptionalExtension, Row};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use ts_rs::TS;

/// What a list or a row needs to show a game. Images are asked by kind to the media protocol.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct GameSummary {
    #[ts(type = "number")]
    pub id: GameId,
    pub system_id: String,
    pub system_name: String,
    pub name: String,
    pub year: Option<i32>,
    pub genre: Option<String>,
    pub rating: Option<f64>,
    #[ts(type = "number | null")]
    pub players_max: Option<i64>,
    pub favorite: bool,
    /// Unix seconds.
    #[ts(type = "number | null")]
    pub last_played: Option<i64>,
    #[ts(type = "number")]
    pub playtime_s: i64,
    #[ts(type = "number")]
    pub play_count: i64,
    /// Media kinds present for this game.
    pub media: Vec<MediaKind>,
    /// Start of the description (280 characters, cut at a word).
    pub excerpt: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CollectionRef {
    #[ts(type = "number")]
    pub id: i64,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct GameDetail {
    pub summary: GameSummary,
    pub path: String,
    pub is_dir: bool,
    pub description: Option<String>,
    pub release_date: Option<String>,
    pub developer: Option<String>,
    pub publisher: Option<String>,
    #[ts(type = "number | null")]
    pub players_min: Option<i64>,
    pub launch_uri: Option<String>,
    pub alt_emulator: Option<String>,
    pub folderlink: Option<String>,
    pub install_dir: Option<String>,
    /// Emulator chosen in GameUnite for this game.
    pub emulator_override: Option<String>,
    /// Disc chosen for a `.m3u` game.
    pub disc_choice: Option<String>,
    pub collections: Vec<CollectionRef>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(default, rename_all = "camelCase")]
#[ts(export)]
pub struct GameQuery {
    pub system: Option<String>,
    #[ts(type = "number | null")]
    pub collection: Option<i64>,
    pub favorites_only: bool,
    pub never_played: bool,
    pub played_only: bool,
    pub min_rating: Option<f32>,
    pub min_players: Option<u8>,
    pub genre: Option<String>,
    /// Unix seconds: games added at or after.
    #[ts(type = "number | null")]
    pub added_since: Option<i64>,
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
            added_since: None,
            include_hidden: false,
            sort: SortBy::Name,
            offset: 0,
            limit: 100,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SystemRow {
    pub id: String,
    pub name: String,
    pub full_name: String,
    pub manufacturer: Option<String>,
    pub year: Option<u16>,
    #[ts(type = "number")]
    pub sort_order: i64,
    pub alt_emulator: Option<String>,
    #[ts(type = "number")]
    pub game_count: i64,
    /// Best-rated game with a fanart or a screenshot, for the tile and the background.
    #[ts(type = "number | null")]
    pub art_game: Option<GameId>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CollectionRow {
    #[ts(type = "number")]
    pub id: i64,
    pub name: String,
    pub kind: String,
    pub group_name: Option<String>,
    #[ts(type = "number")]
    pub game_count: i64,
    #[ts(type = "number | null")]
    pub art_game: Option<GameId>,
}

pub(crate) const SUMMARY_SELECT: &str = "SELECT g.id, g.system_id, s.name, g.name, \
    CAST(substr(g.release_date, 1, 4) AS INTEGER), g.genre, g.rating, g.players_max, \
    COALESCE(u.favorite, 0), u.last_played, COALESCE(u.playtime_s, 0), COALESCE(u.play_count, 0), \
    (SELECT group_concat(kind, ',') FROM media m WHERE m.game_id = g.id), \
    substr(g.description, 1, 400) \
    FROM games g JOIN systems s ON s.id = g.system_id LEFT JOIN game_user u ON u.game_id = g.id";

pub(crate) fn summary_from_row(r: &Row) -> rusqlite::Result<GameSummary> {
    let media: Option<String> = r.get(12)?;
    let mut media: Vec<MediaKind> = media
        .unwrap_or_default()
        .split(',')
        .filter_map(MediaKind::parse)
        .collect();
    media.sort_by_key(|k| MediaKind::ALL.iter().position(|x| x == k));
    let desc: Option<String> = r.get(13)?;
    Ok(GameSummary {
        id: r.get(0)?,
        system_id: r.get(1)?,
        system_name: r.get(2)?,
        name: r.get(3)?,
        year: r.get::<_, Option<i32>>(4)?.filter(|y| *y > 0),
        genre: r.get(5)?,
        rating: r.get(6)?,
        players_max: r.get(7)?,
        favorite: r.get(8)?,
        last_played: r.get(9)?,
        playtime_s: r.get(10)?,
        play_count: r.get(11)?,
        media,
        excerpt: desc
            .map(|d| crate::excerpt(&d, 280))
            .filter(|d| !d.is_empty()),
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
        conds.push("g.missing_since IS NULL");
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
        if let Some(t) = self.added_since {
            conds.push("g.added_at >= ?");
            params.push(Value::Integer(t));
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
            "SELECT g.path, g.is_dir, g.description, g.release_date, g.developer, g.publisher, g.players_min, \
             g.launch_uri, g.alt_emulator, g.folderlink, g.install_dir, u.emulator_override, u.disc_choice \
             FROM games g LEFT JOIN game_user u ON u.game_id = g.id WHERE g.id = ?1",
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
                    emulator_override: r.get(11)?,
                    disc_choice: r.get(12)?,
                    collections: Vec::new(),
                })
            },
        )?;
        let mut stmt = self.conn.prepare(
            "SELECT c.id, c.name FROM collection_games cg JOIN collections c ON c.id = cg.collection_id \
             WHERE cg.game_id = ?1 ORDER BY c.sort_order",
        )?;
        detail.collections = stmt
            .query_map([id], |r| {
                Ok(CollectionRef {
                    id: r.get(0)?,
                    name: r.get(1)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        Ok(Some(detail))
    }

    pub fn media_path(&self, id: GameId, kind: MediaKind) -> Result<Option<PathBuf>> {
        Ok(self
            .conn
            .query_row(
                "SELECT path FROM media WHERE game_id = ?1 AND kind = ?2",
                params![id, kind.as_str()],
                |r| r.get::<_, String>(0),
            )
            .optional()?
            .map(PathBuf::from))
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
            "SELECT s.id, s.name, s.full_name, s.manufacturer, s.year, s.sort_order, s.alt_emulator, \
             (SELECT COUNT(*) FROM games g WHERE g.system_id = s.id AND g.hidden = 0 AND g.missing_since IS NULL), \
             (SELECT g.id FROM games g WHERE g.system_id = s.id AND g.hidden = 0 AND g.missing_since IS NULL \
              AND EXISTS (SELECT 1 FROM media m WHERE m.game_id = g.id AND m.kind IN ('fanart', 'screenshot')) \
              ORDER BY g.rating IS NULL, g.rating DESC, g.sort_name LIMIT 1) \
             FROM systems s WHERE s.hidden = 0 ORDER BY s.sort_order",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(SystemRow {
                id: r.get(0)?,
                name: r.get(1)?,
                full_name: r.get(2)?,
                manufacturer: r.get(3)?,
                year: r.get(4)?,
                sort_order: r.get(5)?,
                alt_emulator: r.get(6)?,
                game_count: r.get(7)?,
                art_game: r.get(8)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn collections(&self) -> Result<Vec<CollectionRow>> {
        let mut stmt = self.conn.prepare(
            "SELECT c.id, c.name, c.kind, c.group_name, \
             (SELECT COUNT(*) FROM collection_games cg JOIN games g ON g.id = cg.game_id \
              WHERE cg.collection_id = c.id AND g.hidden = 0 AND g.missing_since IS NULL \
              AND g.system_id IN (SELECT id FROM systems WHERE hidden = 0)), \
             (SELECT g.id FROM collection_games cg JOIN games g ON g.id = cg.game_id \
              WHERE cg.collection_id = c.id AND g.hidden = 0 AND g.missing_since IS NULL \
              AND g.system_id IN (SELECT id FROM systems WHERE hidden = 0) \
              AND EXISTS (SELECT 1 FROM media m WHERE m.game_id = g.id AND m.kind IN ('fanart', 'screenshot')) \
              ORDER BY g.rating IS NULL, g.rating DESC, g.sort_name LIMIT 1) \
             FROM collections c ORDER BY c.sort_order, c.name",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(CollectionRow {
                id: r.get(0)?,
                name: r.get(1)?,
                kind: r.get(2)?,
                group_name: r.get(3)?,
                game_count: r.get(4)?,
                art_game: r.get(5)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Returns the new favorite state.
    pub fn toggle_favorite(&mut self, id: GameId) -> Result<bool> {
        let on = self.conn.query_row(
            "INSERT INTO game_user (game_id, favorite) VALUES (?1, 1) \
             ON CONFLICT(game_id) DO UPDATE SET favorite = 1 - favorite RETURNING favorite",
            params![id],
            |r| r.get(0),
        )?;
        self.mark_dirty(id, "favorite")?;
        Ok(on)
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
        assert_eq!(fav[0].media, vec![MediaKind::Cover]);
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
    fn summaries_carry_media_kinds_system_name_and_excerpt() {
        let lib = lib();
        let id = lib.game_id("snes", "Zelda.zip").unwrap().unwrap();
        let s = lib.summary(id).unwrap().unwrap();
        assert_eq!(s.system_name, "SNES");
        assert_eq!(s.media, vec![MediaKind::Cover]);
        assert_eq!(s.excerpt, None);
        assert_eq!(
            lib.media_path(id, MediaKind::Cover).unwrap(),
            Some(PathBuf::from("D:/m/zelda.png"))
        );
        assert_eq!(lib.media_path(id, MediaKind::Video).unwrap(), None);
        let systems = lib.systems().unwrap();
        assert_eq!(systems[0].id, "snes");
        assert_eq!(systems[0].art_game, None, "no fanart nor screenshot");
        let json = serde_json::to_value(&s).unwrap();
        assert!(json.get("systemName").is_some(), "camelCase: {json}");
    }

    #[test]
    fn art_game_is_the_best_rated_with_an_illustration() {
        let mut lib = lib();
        let mut batch_game = ImportGame::new("Zelda.zip", "Zelda", "esde");
        batch_game.meta.rating = Some(0.9);
        batch_game.media = vec![(MediaKind::Fanart, PathBuf::from("D:/m/zelda-fan.jpg"))];
        let mut other = ImportGame::new("Bomberman.zip", "Bomberman", "esde");
        other.meta.rating = Some(0.7);
        other.media = vec![(MediaKind::Screenshot, PathBuf::from("D:/m/bomb.png"))];
        lib.apply_import(
            &ImportBatch {
                systems: vec![ImportSystem {
                    info: SystemInfo {
                        id: "snes".into(),
                        name: "SNES".into(),
                        full_name: "snes".into(),
                        manufacturer: Some("Nintendo".into()),
                        year: None,
                        rom_dir: PathBuf::from("D:/roms"),
                        extensions: vec![".zip".into()],
                        platform_ids: vec![],
                        sort_order: 0,
                        hidden: false,
                    },
                    alt_emulator: None,
                    games: vec![batch_game, other],
                }],
                collections: vec![ImportCollection {
                    name: "Canapé".into(),
                    games: vec![("snes".into(), "Bomberman.zip".into())],
                }],
            },
            2,
        )
        .unwrap();
        let zelda = lib.game_id("snes", "Zelda.zip").unwrap();
        let bomber = lib.game_id("snes", "Bomberman.zip").unwrap();
        assert_eq!(lib.systems().unwrap()[0].art_game, zelda);
        assert_eq!(
            lib.collections()
                .unwrap()
                .into_iter()
                .find(|c| c.name == "Canapé")
                .unwrap()
                .art_game,
            bomber
        );
    }

    #[test]
    fn added_since_filters_new_games() {
        let lib = lib();
        let q = GameQuery {
            added_since: Some(2),
            ..GameQuery::default()
        };
        assert_eq!(lib.count_games(&q).unwrap(), 0, "all were added at 1");
        let q = GameQuery {
            added_since: Some(1),
            ..GameQuery::default()
        };
        assert_eq!(lib.count_games(&q).unwrap(), 3);
    }

    #[test]
    fn game_query_deserializes_partially_from_camel_case() {
        let q: GameQuery =
            serde_json::from_str(r#"{"system":"snes","sort":"ratingDesc","favoritesOnly":true}"#)
                .unwrap();
        assert_eq!(q.system.as_deref(), Some("snes"));
        assert_eq!(q.sort, SortBy::RatingDesc);
        assert!(q.favorites_only);
        assert_eq!(q.limit, 100);
    }

    #[test]
    fn collection_keeps_its_order() {
        let lib = lib();
        let cols: Vec<_> = lib
            .collections()
            .unwrap()
            .into_iter()
            .filter(|c| c.kind == "custom")
            .collect();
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
        assert_eq!(d.summary.media, vec![MediaKind::Cover]);
        assert_eq!(
            lib.alt_emulators("snes", "Zelda.zip").unwrap(),
            (Some("Snes9x 2010".into()), None)
        );

        let systems = lib.systems().unwrap();
        assert_eq!(
            systems
                .iter()
                .map(|s| (s.id.as_str(), s.game_count))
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
