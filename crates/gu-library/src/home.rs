//! Home rows described by `home.json` (spec §10.1).

use crate::query::{CollectionRow, GameQuery, GameSummary, SortBy, SystemRow};
use crate::{Library, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Shape {
    Poster,
    Wide,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(default, rename_all = "camelCase")]
#[ts(export)]
pub struct RowFilter {
    /// Any of these, matched inside the genre text, case-insensitive.
    pub genre: Vec<String>,
    pub manufacturer: Vec<String>,
    pub system: Vec<String>,
    pub min_rating: Option<f32>,
    pub min_players: Option<u8>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(default, rename_all = "camelCase")]
#[ts(export)]
pub struct RowSpec {
    #[serde(rename = "type")]
    pub kind: String,
    pub title: Option<String>,
    pub shape: Option<Shape>,
    pub limit: Option<u32>,
    /// `because_you_played`: 1 = the last game played, 2 = the one before…
    pub based_on: Option<u32>,
    pub exclude_played: bool,
    pub per_system_max: Option<u32>,
    pub collection: Option<String>,
    pub min_rating: Option<f32>,
    pub filter: Option<RowFilter>,
    pub system: Option<String>,
    /// `system` rows: `rating` (default), `recent`, `name`, `added`.
    pub sort: Option<String>,
    pub days: Option<u32>,
    pub visible_in_kid_mode: bool,
    pub reshuffle: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(default)]
#[ts(export)]
pub struct HomeSpec {
    pub rows: Vec<RowSpec>,
}

/// Row types understood by `home_rows` (spec §10.1).
pub const ROW_TYPES: [&str; 14] = [
    "continue",
    "remote",
    "favorites",
    "because_you_played",
    "systems",
    "top_rated",
    "collection",
    "collections",
    "never_played",
    "random",
    "filter",
    "system",
    "recently_added",
    "cheevos_in_progress",
];

pub const MAX_ROWS: usize = 30;

impl HomeSpec {
    /// Refusals: `home_empty`, `home_too_many`, then `<code>:<row index>` with `row_type`,
    /// `row_collection`, `row_system`, `row_filter`, `row_limit` (1 to 60), `row_rating` (0 to 1).
    pub fn check(&self) -> std::result::Result<(), String> {
        if self.rows.is_empty() {
            return Err("home_empty".into());
        }
        if self.rows.len() > MAX_ROWS {
            return Err("home_too_many".into());
        }
        for (i, r) in self.rows.iter().enumerate() {
            let e = |code: &str| Err(format!("{code}:{i}"));
            if !ROW_TYPES.contains(&r.kind.as_str()) {
                return e("row_type");
            }
            let blank = |v: &Option<String>| v.as_deref().is_none_or(|s| s.trim().is_empty());
            match r.kind.as_str() {
                "collection" if blank(&r.collection) => return e("row_collection"),
                "system" if blank(&r.system) => return e("row_system"),
                "filter" if r.filter.is_none() => return e("row_filter"),
                _ => {}
            }
            if r.limit.is_some_and(|l| !(1..=60).contains(&l)) {
                return e("row_limit");
            }
            let out = |x: Option<f32>| x.is_some_and(|v| !(0.0..=1.0).contains(&v));
            if out(r.min_rating) || out(r.filter.as_ref().and_then(|f| f.min_rating)) {
                return e("row_rating");
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct HomeRow {
    pub kind: String,
    /// Title from `home.json`; when absent the interface shows `home.row.<kind>`.
    pub title: Option<String>,
    /// Name to put in a default title: game played, collection, system.
    pub subject: Option<String>,
    pub shape: Shape,
    pub games: Vec<GameSummary>,
    pub systems: Vec<SystemRow>,
    pub collections: Vec<CollectionRow>,
    /// Number of games behind a "see all" tile.
    #[ts(type = "number | null")]
    pub total: Option<i64>,
    #[ts(type = "number | null")]
    pub collection_id: Option<i64>,
    pub system_id: Option<String>,
}

impl HomeRow {
    fn new(spec: &RowSpec, default_shape: Shape) -> Self {
        Self {
            kind: spec.kind.clone(),
            title: spec.title.clone(),
            subject: None,
            shape: spec.shape.unwrap_or(default_shape),
            games: Vec::new(),
            systems: Vec::new(),
            collections: Vec::new(),
            total: None,
            collection_id: None,
            system_id: None,
        }
    }

    fn is_empty(&self) -> bool {
        if self.kind == "cheevos_in_progress" {
            // Filled by the application layer (RetroAchievements), which may remove it.
            return false;
        }
        self.games.is_empty() && self.systems.is_empty() && self.collections.is_empty()
    }
}

impl Library {
    /// Evaluates every row; unknown types and empty rows are left out.
    pub fn home_rows(&self, spec: &HomeSpec, now: i64) -> Result<Vec<HomeRow>> {
        let mut out = Vec::new();
        for row in &spec.rows {
            if self.restriction.kid_only && !row.visible_in_kid_mode {
                continue;
            }
            if let Some(r) = self.home_row(row, now)? {
                if !r.is_empty() {
                    out.push(r);
                }
            }
        }
        Ok(out)
    }

    fn home_row(&self, spec: &RowSpec, now: i64) -> Result<Option<HomeRow>> {
        let limit = |default: u32| spec.limit.unwrap_or(default);
        let q = |f: &dyn Fn(&mut GameQuery)| {
            let mut q = GameQuery::default();
            f(&mut q);
            q
        };
        let row = match spec.kind.as_str() {
            "continue" => {
                let mut r = HomeRow::new(spec, Shape::Wide);
                r.games = self.list_games(&q(&|q| {
                    q.played_only = true;
                    q.sort = SortBy::LastPlayedDesc;
                    q.limit = limit(12);
                }))?;
                r
            }
            "remote" => {
                let mut r = HomeRow::new(spec, Shape::Wide);
                r.games = self.list_games(&q(&|q| {
                    q.remote_only = true;
                    q.sort = SortBy::LastPlayedDesc;
                    q.limit = limit(12);
                }))?;
                r
            }
            "favorites" => {
                let mut r = HomeRow::new(spec, Shape::Poster);
                let query = q(&|q| {
                    q.favorites_only = true;
                    q.sort = SortBy::RatingDesc;
                    q.limit = limit(18);
                });
                r.games = self.list_games(&query)?;
                r.total = Some(self.count_games(&query)?);
                r
            }
            "because_you_played" => {
                let nth = spec.based_on.unwrap_or(1).max(1);
                let recent = self.list_games(&q(&|q| {
                    q.played_only = true;
                    q.sort = SortBy::LastPlayedDesc;
                    q.limit = nth;
                }))?;
                let Some(base) = recent.into_iter().nth(nth as usize - 1) else {
                    return Ok(None);
                };
                let mut r = HomeRow::new(spec, Shape::Poster);
                r.subject = Some(base.name.clone());
                r.games = self
                    .similar(base.id, 200)?
                    .into_iter()
                    .filter(|g| {
                        !spec.exclude_played || (g.play_count == 0 && g.last_played.is_none())
                    })
                    .take(limit(16) as usize)
                    .collect();
                r
            }
            "systems" => {
                let mut r = HomeRow::new(spec, Shape::Poster);
                r.systems = self
                    .systems()?
                    .into_iter()
                    .filter(|s| s.game_count > 0)
                    .collect();
                r
            }
            "collections" => {
                let mut r = HomeRow::new(spec, Shape::Wide);
                r.collections = self
                    .collections(false)?
                    .into_iter()
                    .filter(|c| c.game_count > 0)
                    .collect();
                r
            }
            "top_rated" => {
                let mut r = HomeRow::new(spec, Shape::Wide);
                let per = spec.per_system_max.map(|n| n as usize);
                let mut count: HashMap<String, usize> = HashMap::new();
                r.games = self
                    .list_games(&q(&|q| {
                        q.sort = SortBy::RatingDesc;
                        q.min_rating = Some(0.01);
                        q.limit = 2000;
                    }))?
                    .into_iter()
                    .filter(|g| {
                        let n = count.entry(g.system_id.clone()).or_default();
                        *n += 1;
                        per.is_none_or(|max| *n <= max)
                    })
                    .take(limit(16) as usize)
                    .collect();
                r
            }
            "collection" => {
                let Some(name) = &spec.collection else {
                    return Ok(None);
                };
                let Some(col) = self
                    .collections(true)?
                    .into_iter()
                    .find(|c| &c.name == name)
                else {
                    return Ok(None);
                };
                let mut r = HomeRow::new(spec, Shape::Poster);
                r.subject = Some(col.name.clone());
                r.collection_id = Some(col.id);
                r.total = Some(col.game_count);
                r.games = self.list_games(&q(&|q| {
                    q.collection = Some(col.id);
                    q.sort = SortBy::Position;
                    q.limit = limit(18);
                }))?;
                r
            }
            "system" => {
                let Some(id) = &spec.system else {
                    return Ok(None);
                };
                let Some(sys) = self.systems()?.into_iter().find(|s| &s.id == id) else {
                    return Ok(None);
                };
                let sort = match spec.sort.as_deref() {
                    Some("recent") => SortBy::ReleaseDesc,
                    Some("name") => SortBy::Name,
                    Some("added") => SortBy::AddedDesc,
                    _ => SortBy::RatingDesc,
                };
                let mut r = HomeRow::new(spec, Shape::Poster);
                r.subject = Some(sys.name.clone());
                r.system_id = Some(sys.id.clone());
                r.total = Some(sys.game_count);
                r.games = self.list_games(&q(&|q| {
                    q.system = Some(sys.id.clone());
                    q.sort = sort;
                    q.limit = limit(18);
                }))?;
                r
            }
            "never_played" => {
                let mut r = HomeRow::new(spec, Shape::Wide);
                r.games = self.list_games(&q(&|q| {
                    q.never_played = true;
                    q.min_rating = spec.min_rating;
                    q.sort = SortBy::RatingDesc;
                    q.limit = limit(16);
                }))?;
                r
            }
            "random" => {
                let mut r = HomeRow::new(spec, Shape::Poster);
                r.games = self.list_games(&q(&|q| {
                    q.sort = SortBy::Random;
                    q.limit = limit(12);
                }))?;
                r
            }
            "cheevos_in_progress" => HomeRow::new(spec, Shape::Poster),
            "recently_added" => {
                let since = now - i64::from(spec.days.unwrap_or(14)) * 86_400;
                let recent = q(&|q| {
                    q.added_since = Some(since);
                    q.sort = SortBy::AddedDesc;
                    q.limit = limit(30);
                });
                // Right after the first import every game looks new: nothing to show.
                if self.count_games(&recent)? >= self.count_games(&GameQuery::default())? {
                    return Ok(None);
                }
                let mut r = HomeRow::new(spec, Shape::Poster);
                r.games = self.list_games(&recent)?;
                r
            }
            "filter" => {
                let f = spec.filter.clone().unwrap_or_default();
                let makers: HashMap<String, String> = self
                    .systems()?
                    .into_iter()
                    .map(|s| (s.id, s.manufacturer.unwrap_or_default().to_lowercase()))
                    .collect();
                let genres: Vec<String> = f.genre.iter().map(|g| g.to_lowercase()).collect();
                let wanted_makers: Vec<String> =
                    f.manufacturer.iter().map(|m| m.to_lowercase()).collect();
                let mut r = HomeRow::new(spec, Shape::Poster);
                r.games = self
                    .list_games(&q(&|q| {
                        q.min_rating = f.min_rating;
                        q.min_players = f.min_players;
                        q.sort = SortBy::RatingDesc;
                        q.limit = 5000;
                    }))?
                    .into_iter()
                    .filter(|g| f.system.is_empty() || f.system.contains(&g.system_id))
                    .filter(|g| {
                        wanted_makers.is_empty()
                            || makers
                                .get(&g.system_id)
                                .is_some_and(|m| wanted_makers.contains(m))
                    })
                    .filter(|g| {
                        let genre = g.genre.clone().unwrap_or_default().to_lowercase();
                        genres.is_empty() || genres.iter().any(|w| genre.contains(w.as_str()))
                    })
                    .take(limit(18) as usize)
                    .collect();
                r
            }
            _ => return Ok(None),
        };
        Ok(Some(row))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ImportBatch, ImportCollection, ImportGame, ImportSystem, Library, SeedUser};
    use gu_core::SystemInfo;
    use std::path::PathBuf;

    fn sys(id: &str, maker: &str, order: i64, games: Vec<ImportGame>) -> ImportSystem {
        ImportSystem {
            info: SystemInfo {
                id: id.into(),
                name: id.to_uppercase(),
                full_name: id.into(),
                manufacturer: Some(maker.into()),
                year: None,
                rom_dir: PathBuf::new(),
                extensions: vec![],
                platform_ids: vec![],
                sort_order: order,
                hidden: false,
            },
            alt_emulator: None,
            games,
        }
    }

    fn game(path: &str, rating: f32, genre: &str) -> ImportGame {
        let mut g = ImportGame::new(path, path.trim_end_matches(".zip"), "esde");
        g.meta.rating = Some(rating);
        g.meta.genre = Some(genre.into());
        g
    }

    fn lib() -> Library {
        let mut lib = Library::open_in_memory().unwrap();
        let mut played = game("Zelda.zip", 0.9, "Aventure");
        played.seed_user = Some(SeedUser {
            favorite: true,
            play_count: 3,
            playtime_s: 600,
            last_played: Some(100),
        });
        lib.apply_import(
            &ImportBatch {
                systems: vec![
                    sys(
                        "snes",
                        "Nintendo",
                        0,
                        vec![
                            played,
                            game("Mana.zip", 0.95, "RPG / Aventure"),
                            game("Mario.zip", 0.85, "Plateforme"),
                            game("Bad.zip", 0.2, "Plateforme"),
                        ],
                    ),
                    sys("md", "Sega", 1, vec![game("Sonic.zip", 0.8, "Plateforme")]),
                ],
                collections: vec![ImportCollection {
                    name: "Canapé".into(),
                    games: vec![("snes".into(), "Mario.zip".into())],
                }],
            },
            1000,
        )
        .unwrap();
        lib
    }

    fn spec(json: &str) -> HomeSpec {
        serde_json::from_str(json).unwrap()
    }

    fn names(r: &HomeRow) -> Vec<&str> {
        r.games.iter().map(|g| g.name.as_str()).collect()
    }

    #[test]
    fn default_shapes_titles_and_skips() {
        let lib = lib();
        let rows = lib
            .home_rows(
                &spec(
                    r#"{"rows":[
                    {"type":"continue"},
                    {"type":"favorites","title":"Mes favoris"},
                    {"type":"nope"},
                    {"type":"collection","collection":"Absente"},
                    {"type":"systems"},
                    {"type":"collections"}]}"#,
                ),
                2000,
            )
            .unwrap();
        let kinds: Vec<&str> = rows.iter().map(|r| r.kind.as_str()).collect();
        assert_eq!(
            kinds,
            vec!["continue", "favorites", "systems", "collections"]
        );
        assert_eq!(rows[0].shape, Shape::Wide);
        assert_eq!(names(&rows[0]), vec!["Zelda"]);
        assert_eq!(rows[1].title.as_deref(), Some("Mes favoris"));
        assert_eq!(rows[1].shape, Shape::Poster);
        assert_eq!(rows[1].total, Some(1));
        assert_eq!(rows[2].systems.len(), 2);
        assert!(rows[3].collections.iter().any(|c| c.name == "Canapé"));
    }

    #[test]
    fn top_rated_caps_games_per_system() {
        let lib = lib();
        let rows = lib
            .home_rows(
                &spec(r#"{"rows":[{"type":"top_rated","perSystemMax":2,"limit":10}]}"#),
                2000,
            )
            .unwrap();
        assert_eq!(names(&rows[0]), vec!["Mana", "Zelda", "Sonic"]);
    }

    #[test]
    fn because_you_played_excludes_played_games() {
        let lib = lib();
        let rows = lib
            .home_rows(
                &spec(
                    r#"{"rows":[{"type":"because_you_played","basedOn":1,"excludePlayed":true}]}"#,
                ),
                2000,
            )
            .unwrap();
        assert_eq!(rows[0].subject.as_deref(), Some("Zelda"));
        assert_eq!(names(&rows[0]), vec!["Mana"], "shares the Aventure genre");
    }

    #[test]
    fn collection_system_filter_and_never_played() {
        let lib = lib();
        let rows = lib
            .home_rows(
                &spec(
                    r#"{"rows":[
                    {"type":"collection","collection":"Canapé"},
                    {"type":"system","system":"md"},
                    {"type":"filter","title":"Plateformes Nintendo","filter":{"genre":["plateforme"],"manufacturer":["Nintendo"],"minRating":0.5}},
                    {"type":"never_played","minRating":0.9}]}"#,
                ),
                2000,
            )
            .unwrap();
        assert_eq!(names(&rows[0]), vec!["Mario"]);
        assert_eq!(rows[0].subject.as_deref(), Some("Canapé"));
        assert!(rows[0].collection_id.is_some());
        assert_eq!(rows[0].total, Some(1));
        assert_eq!(names(&rows[1]), vec!["Sonic"]);
        assert_eq!(rows[1].subject.as_deref(), Some("MD"));
        assert_eq!(names(&rows[2]), vec!["Mario"]);
        assert_eq!(names(&rows[3]), vec!["Mana"]);
    }

    #[test]
    fn recently_added_is_skipped_when_everything_is_new() {
        let lib = lib();
        let spec = spec(r#"{"rows":[{"type":"recently_added","days":14}]}"#);
        assert!(
            lib.home_rows(&spec, 2000).unwrap().is_empty(),
            "first import"
        );
    }

    #[test]
    fn kid_mode_keeps_only_allowed_rows() {
        let mut lib = lib();
        lib.conn
            .execute("UPDATE games SET kid_friendly = 1", [])
            .unwrap();
        lib.set_restriction(crate::Restriction {
            kid_only: true,
            max_age: None,
            show_hidden_games: false,
        });
        let rows = lib
            .home_rows(
                &spec(r#"{"rows":[{"type":"systems","visibleInKidMode":true},{"type":"random"}]}"#),
                2000,
            )
            .unwrap();
        let kinds: Vec<&str> = rows.iter().map(|r| r.kind.as_str()).collect();
        assert_eq!(kinds, vec!["systems"]);
    }

    #[test]
    fn random_respects_the_limit() {
        let lib = lib();
        let rows = lib
            .home_rows(&spec(r#"{"rows":[{"type":"random","limit":2}]}"#), 2000)
            .unwrap();
        assert_eq!(rows[0].games.len(), 2);
    }

    #[test]
    fn spec_check_refuses_broken_rows() {
        assert_eq!(spec(r#"{"rows":[{"type":"favorites"}]}"#).check(), Ok(()));
        assert_eq!(spec(r#"{"rows":[]}"#).check(), Err("home_empty".into()));
        assert_eq!(
            spec(r#"{"rows":[{"type":"x"}]}"#).check(),
            Err("row_type:0".into())
        );
        assert_eq!(
            spec(r#"{"rows":[{"type":"favorites"},{"type":"collection"}]}"#).check(),
            Err("row_collection:1".into())
        );
        assert_eq!(
            spec(r#"{"rows":[{"type":"system","system":""}]}"#).check(),
            Err("row_system:0".into())
        );
        assert_eq!(
            spec(r#"{"rows":[{"type":"filter"}]}"#).check(),
            Err("row_filter:0".into())
        );
        assert_eq!(
            spec(r#"{"rows":[{"type":"random","limit":0}]}"#).check(),
            Err("row_limit:0".into())
        );
        assert_eq!(
            spec(r#"{"rows":[{"type":"filter","filter":{"minRating":4}}]}"#).check(),
            Err("row_rating:0".into())
        );
        let many = format!(
            r#"{{"rows":[{}]}}"#,
            vec![r#"{"type":"random"}"#; 31].join(",")
        );
        assert_eq!(spec(&many).check(), Err("home_too_many".into()));
        assert_eq!(ROW_TYPES.len(), 14);
    }
}
