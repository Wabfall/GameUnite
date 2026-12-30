//! Smart collections: made from the games' titles (series) and metadata (genres, themes, decades,
//! studios, the best rated, the never played), refreshed each time the collections are listed. A smart collection
//! with too few games is removed; one the user hid stays hidden while it exists.

use crate::{genre, series, Library, Result};
use rusqlite::params;
use serde_json::json;
use std::collections::{BTreeMap, HashMap, HashSet};

/// Prefix of every smart collection's name (`:` cannot appear in a user's collection).
pub const SMART_PREFIX: &str = "smart:";
/// A smart collection needs at least this many games.
pub const SMART_MIN: usize = 4;
/// A series needs this many different games.
pub const SERIES_MIN: usize = 3;
/// At most this many series, genres, themes and studios (the biggest ones).
const MAX_SERIES: usize = 16;
const MAX_GENRES: usize = 12;
const MAX_THEMES: usize = 12;
const MAX_STUDIOS: usize = 8;
/// "Best rated" starts at this rating (0 to 1).
pub const TOP_RATING: f32 = 0.8;
/// Smart collections come after the automatic and the user's own ones.
const ORDER_BASE: i64 = 1_000_000;

/// One smart collection to have: its name, group, rules and place.
#[derive(Debug, Clone, PartialEq)]
struct Smart {
    name: String,
    group: &'static str,
    rules: serde_json::Value,
}

/// Counts spellings by a key they share; keeps the most used spelling.
#[derive(Default)]
struct Tally {
    by_key: HashMap<String, (usize, HashMap<String, usize>)>,
}

impl Tally {
    fn add(&mut self, key: String, s: &str) {
        let e = self.by_key.entry(key).or_default();
        e.0 += 1;
        *e.1.entry(s.to_string()).or_default() += 1;
    }

    /// `(display, count)` with at least `min`, biggest first, at most `max`.
    fn top(&self, min: usize, max: usize) -> Vec<(String, String, usize)> {
        let mut v: Vec<(String, String, usize)> = self
            .by_key
            .iter()
            .filter(|(_, (n, _))| *n >= min)
            .map(|(k, (n, spell))| {
                let best = spell
                    .iter()
                    .max_by(|a, b| a.1.cmp(b.1).then_with(|| b.0.cmp(a.0)))
                    .map(|(s, _)| s.clone())
                    .unwrap_or_default();
                (k.clone(), best, *n)
            })
            .collect();
        v.sort_by(|a, b| b.2.cmp(&a.2).then_with(|| a.1.cmp(&b.1)));
        v.truncate(max);
        v
    }
}

/// How many games there are of each kind.
#[derive(Default)]
struct Counts {
    /// By the first part of a genre text, and by all of them.
    firsts: Tally,
    all_parts: Tally,
    studios: Tally,
    by_series: BTreeMap<&'static str, HashSet<String>>,
    decades: BTreeMap<i64, usize>,
    top: usize,
    unplayed: usize,
    played: usize,
}

impl Counts {
    fn add(
        &mut self,
        genre: Option<&str>,
        year: Option<i64>,
        developer: Option<&str>,
        rating: Option<f64>,
        plays: i64,
        title: &str,
    ) {
        for s in series::of(title) {
            // The copies of a game on several consoles are one game.
            let key = gu_core::title::copy_key(title);
            self.by_series.entry(s.name).or_default().insert(key);
        }
        let parts = genre.map(genre::parts).unwrap_or_default();
        if let Some(first) = parts.first() {
            self.firsts.add(genre::key(first), first);
        }
        for p in &parts {
            self.all_parts.add(genre::key(p), p);
        }
        if let Some(y) = year.filter(|y| (1950..=2100).contains(y)) {
            *self.decades.entry(y / 10 * 10).or_default() += 1;
        }
        if let Some(d) = developer.map(str::trim).filter(|d| !d.is_empty()) {
            self.studios.add(d.to_lowercase(), d);
        }
        if rating.is_some_and(|r| r >= TOP_RATING as f64) {
            self.top += 1;
        }
        if plays == 0 {
            self.unplayed += 1;
        } else {
            self.played += 1;
        }
    }

    /// The collections with enough games. `own`: the player's, in lowercase.
    fn collections(&self, own: &HashSet<String>) -> Vec<Smart> {
        let smart = |kind: String, group, rules| Smart {
            name: format!("{SMART_PREFIX}{kind}"),
            group,
            rules,
        };
        let mut out = Vec::new();
        if self.top >= SMART_MIN {
            let rules = json!({ "filter": { "minRating": TOP_RATING }, "sort": "ratingDesc" });
            out.push(smart("top".into(), "picks", rules));
        }
        // Only once something was played: before that, every game would be in it.
        if self.played > 0 && self.unplayed >= SMART_MIN {
            let rules = json!({ "filter": { "neverPlayed": true } });
            out.push(smart("unplayed".into(), "picks", rules));
        }
        let mut series: Vec<(&str, usize)> = self
            .by_series
            .iter()
            .map(|(name, titles)| (*name, titles.len()))
            .filter(|(name, n)| *n >= SERIES_MIN && !own.contains(&name.to_lowercase()))
            .collect();
        series.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
        for (name, _) in series.into_iter().take(MAX_SERIES) {
            let rules = json!({ "auto": "series", "series": name });
            out.push(smart(format!("series:{name}"), "series", rules));
        }
        // Genres: the first part of a genre text; themes: the other parts (Football, Kart…).
        for (_, name, _) in self.firsts.top(SMART_MIN, MAX_GENRES) {
            let rules = json!({ "filter": { "genres": [name] } });
            out.push(smart(format!("genre:{name}"), "genres", rules));
        }
        let themes = self.all_parts.top(SMART_MIN, usize::MAX).into_iter();
        let themes = themes.filter(|(k, _, _)| !self.firsts.by_key.contains_key(k));
        for (_, name, _) in themes.take(MAX_THEMES) {
            let rules = json!({ "filter": { "genres": [name] } });
            out.push(smart(format!("theme:{name}"), "themes", rules));
        }
        for (decade, _) in self.decades.iter().rev().filter(|(_, n)| **n >= SMART_MIN) {
            let rules = json!({ "auto": "decade", "decade": decade });
            out.push(smart(format!("decade:{decade}"), "decades", rules));
        }
        for (_, name, _) in self.studios.top(SMART_MIN, MAX_STUDIOS) {
            let rules = json!({ "auto": "studio", "studio": name });
            out.push(smart(format!("studio:{name}"), "studios", rules));
        }
        out
    }
}

impl Library {
    /// The smart collections the library's metadata gives now.
    fn wanted_smart(&self) -> Result<Vec<Smart>> {
        let counts = self.count_for_smart()?;
        // The player's own collection of that name (ES-DE's `Mario`) does the job already.
        let own: HashSet<String> = self
            .conn
            .prepare("SELECT lower(name) FROM collections WHERE kind <> 'auto'")?
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(counts.collections(&own))
    }

    fn count_for_smart(&self) -> Result<Counts> {
        let mut stmt = self.conn.prepare(
            "SELECT g.genre, CAST(substr(g.release_date, 1, 4) AS INTEGER), g.developer, g.rating, \
             COALESCE(u.play_count, 0), g.name FROM games g LEFT JOIN shared_user u ON u.game_id = g.id \
             WHERE g.hidden = 0 AND g.missing_since IS NULL AND g.copy_of IS NULL",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, Option<String>>(0)?,
                r.get::<_, Option<i64>>(1)?,
                r.get::<_, Option<String>>(2)?,
                r.get::<_, Option<f64>>(3)?,
                r.get::<_, i64>(4)?,
                r.get::<_, String>(5)?,
            ))
        })?;
        let mut counts = Counts::default();
        for row in rows {
            let (genre, year, dev, rating, plays, title) = row?;
            counts.add(
                genre.as_deref(),
                year,
                dev.as_deref(),
                rating,
                plays,
                &title,
            );
        }
        Ok(counts)
    }

    /// Brings the smart collections in line with the metadata: adds the new ones, updates
    /// their rules and order, removes the ones with too few games. Ids (and hidden) stay.
    pub fn refresh_smart_collections(&mut self) -> Result<()> {
        let wanted = self.wanted_smart()?;
        let tx = self.conn.transaction()?;
        let existing: Vec<String> = tx
            .prepare("SELECT name FROM collections WHERE name LIKE 'smart:%'")?
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        for name in &existing {
            if !wanted.iter().any(|w| &w.name == name) {
                tx.execute("DELETE FROM collections WHERE name = ?1", [name])?;
            }
        }
        for (i, w) in wanted.iter().enumerate() {
            let group = format!("{SMART_PREFIX}{}", w.group);
            tx.execute(
                "INSERT INTO collections (name, kind, rules_json, sort_order, source, group_name) \
                 VALUES (?1, 'auto', ?2, ?3, 'gameunite', ?4) \
                 ON CONFLICT(name) DO UPDATE SET rules_json = excluded.rules_json, \
                 sort_order = excluded.sort_order, group_name = excluded.group_name",
                params![w.name, w.rules.to_string(), ORDER_BASE + i as i64, group],
            )?;
        }
        tx.commit()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{GameQuery, ImportBatch, ImportGame, ImportSystem};
    use gu_core::SystemInfo;
    use std::path::PathBuf;

    fn game(name: &str, genre: &str, date: &str, dev: &str, rating: f32) -> ImportGame {
        let mut g = ImportGame::new(format!("{name}.zip"), name, "esde");
        g.meta.genre = Some(genre.into());
        g.meta.release_date = Some(date.into());
        g.meta.developer = Some(dev.into());
        g.meta.rating = Some(rating);
        g
    }

    fn lib(games: Vec<ImportGame>) -> Library {
        let mut lib = Library::open_in_memory().unwrap();
        lib.apply_import(
            &ImportBatch {
                systems: vec![ImportSystem {
                    info: SystemInfo {
                        id: "snes".into(),
                        name: "snes".into(),
                        full_name: "snes".into(),
                        manufacturer: None,
                        year: None,
                        rom_dir: PathBuf::new(),
                        extensions: vec![],
                        platform_ids: vec![],
                        sort_order: 0,
                        hidden: false,
                    },
                    alt_emulator: None,
                    games,
                }],
                ..ImportBatch::default()
            },
            0,
        )
        .unwrap();
        lib
    }

    fn smart(lib: &Library) -> Vec<(String, i64)> {
        lib.collections(false)
            .unwrap()
            .into_iter()
            .filter(|c| c.name.starts_with(SMART_PREFIX))
            .map(|c| (c.name, c.game_count))
            .collect()
    }

    #[test]
    fn three_games_of_a_series_make_a_collection() {
        let g = |name: &str| game(name, "", "", "", 0.0);
        let mut lib = lib(vec![
            g("Super Mario World"),
            g("Mario Kart: Double Dash!!"),
            g("New SUPER MARIO BROS. 2"),
            g("Marionette"),
            g("Yoshi's Island"),
            g("Yoshi's Story"),
            g("Pokémon Émeraude"),
            g("Pokémon Diamant"),
            g("Pokémon - Platine"),
            g("Tetris"),
            g("Tetris (JUE)"),
        ]);
        lib.refresh_smart_collections().unwrap();
        let series = |lib: &Library| -> Vec<(String, i64)> {
            let mut v = smart(lib);
            v.retain(|(n, _)| n.starts_with("smart:series:"));
            v
        };
        let both = [
            ("smart:series:Mario".to_string(), 3),
            ("smart:series:Pokémon".to_string(), 3),
        ];
        assert_eq!(series(&lib), both);

        // The player's own Mario collection: no second one beside it.
        lib.create_collection("Mario").unwrap();
        lib.refresh_smart_collections().unwrap();
        assert_eq!(series(&lib), both[1..]);
    }

    #[test]
    fn spellings_of_a_genre_make_one_collection() {
        let g = |n: &str, genre: &str| game(n, genre, "1994-01-01", n, 0.1);
        let mut lib = lib(vec![
            g("a", "Plates-formes"),
            g("b", "Plates-formes / Run & Jump"),
            g("c", "Plateforme"),
            g("d", "Platform"),
            g("e", "Course"),
        ]);
        lib.refresh_smart_collections().unwrap();
        let genres: Vec<_> = smart(&lib)
            .into_iter()
            .filter(|(n, _)| n.starts_with("smart:genre:") || n.starts_with("smart:theme:"))
            .collect();
        assert_eq!(genres, [("smart:genre:Plates-formes".to_string(), 4)]);
    }

    #[test]
    fn genres_themes_decades_studios_from_metadata() {
        let mut games: Vec<ImportGame> = (0..5)
            .map(|i| {
                game(
                    &format!("Foot{i}"),
                    "Sports / Football",
                    "1994-01-01",
                    "Konami",
                    0.9,
                )
            })
            .collect();
        games.extend((0..4).map(|i| game(&format!("Rpg{i}"), "RPG", "2001-06-01", "Square", 0.5)));
        games.push(game("Lone", "Puzzle", "1985-01-01", "Solo", 0.1));
        let mut lib = lib(games);
        lib.refresh_smart_collections().unwrap();
        let s = smart(&lib);
        let names: Vec<&str> = s.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(
            names,
            vec![
                "smart:top",
                "smart:genre:Sports",
                "smart:genre:RPG",
                "smart:theme:Football",
                "smart:decade:2000",
                "smart:decade:1990",
                "smart:studio:Konami",
                "smart:studio:Square",
            ]
        );
        let count = |n: &str| s.iter().find(|(x, _)| x == n).unwrap().1;
        assert_eq!(count("smart:theme:Football"), 5);
        assert_eq!(count("smart:decade:2000"), 4);
        assert_eq!(count("smart:studio:Square"), 4);
        assert_eq!(count("smart:top"), 5);
        // The lists follow: a decade lists its games.
        let id = lib
            .collections(false)
            .unwrap()
            .into_iter()
            .find(|c| c.name == "smart:decade:1990")
            .unwrap()
            .id;
        let list = lib
            .list_games(&GameQuery {
                collection: Some(id),
                ..GameQuery::default()
            })
            .unwrap();
        assert_eq!(list.len(), 5);
    }

    #[test]
    fn a_collection_that_gets_too_small_goes_away_and_ids_stay() {
        let games: Vec<ImportGame> = (0..4)
            .map(|i| game(&format!("Rpg{i}"), "RPG", "2001-06-01", "Square", 0.5))
            .collect();
        let mut lib = lib(games);
        lib.refresh_smart_collections().unwrap();
        let id = |lib: &Library| {
            lib.collections(true)
                .unwrap()
                .into_iter()
                .find(|c| c.name == "smart:genre:RPG")
                .map(|c| c.id)
        };
        let first = id(&lib).unwrap();
        lib.refresh_smart_collections().unwrap();
        assert_eq!(id(&lib), Some(first));
        lib.conn
            .execute("UPDATE games SET hidden = 1 WHERE name = 'Rpg0'", [])
            .unwrap();
        lib.refresh_smart_collections().unwrap();
        assert_eq!(id(&lib), None);
    }

    #[test]
    fn unplayed_only_once_something_was_played() {
        let games: Vec<ImportGame> = (0..6)
            .map(|i| game(&format!("G{i}"), "", "", "", 0.0))
            .collect();
        let mut lib = lib(games);
        lib.refresh_smart_collections().unwrap();
        assert!(!smart(&lib).iter().any(|(n, _)| n == "smart:unplayed"));
        lib.conn
            .execute(
                "INSERT INTO game_user (game_id, play_count) SELECT id, 1 FROM games WHERE name = 'G0'",
                [],
            )
            .unwrap();
        lib.refresh_smart_collections().unwrap();
        assert!(smart(&lib)
            .iter()
            .any(|(n, c)| n == "smart:unplayed" && *c == 5));
    }
}
