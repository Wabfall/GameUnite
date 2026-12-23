//! Full-text search and "in the same spirit" recommendations.

use crate::loose::Title;
use crate::query::{summary_from_row, GameSummary, SUMMARY_SELECT};
use crate::{Library, Result};
use gu_core::GameId;
use std::collections::{HashMap, HashSet};

/// Every word becomes a prefix term; words are ANDed.
pub fn fts_query(text: &str) -> Option<String> {
    let terms: Vec<String> = text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| !t.is_empty())
        .map(|t| format!("\"{}\"*", t.to_lowercase()))
        .collect();
    (!terms.is_empty()).then(|| terms.join(" "))
}

fn genres(genre: &str) -> HashSet<String> {
    crate::genre::parts(genre)
        .iter()
        .map(|p| crate::genre::key(p))
        .collect()
}

struct Candidate {
    id: i64,
    system: String,
    genres: HashSet<String>,
    rating: f64,
    favorite: bool,
}

impl Library {
    pub fn search(&self, text: &str, offset: u32, limit: u32) -> Result<Vec<GameSummary>> {
        let Some(query) = fts_query(text) else {
            return Ok(Vec::new());
        };
        let visible = crate::query::visible_sql(self.restriction, false);
        let sql = format!(
            "{SUMMARY_SELECT} JOIN games_fts ON games_fts.rowid = g.id \
             WHERE games_fts MATCH ?1 AND {visible} \
             ORDER BY bm25(games_fts, 10.0, 4.0, 2.0, 2.0, 1.0, 1.0) LIMIT ?2 OFFSET ?3"
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let mut page: Vec<GameSummary> = stmt
            .query_map(rusqlite::params![query, limit, offset], summary_from_row)?
            .collect::<rusqlite::Result<_>>()?;
        let room = (limit as usize).saturating_sub(page.len());
        if room > 0 {
            let exact: HashSet<i64> = self
                .conn
                .prepare(&format!(
                    "SELECT g.id FROM games g JOIN games_fts ON games_fts.rowid = g.id \
                     WHERE games_fts MATCH ?1 AND {visible}"
                ))?
                .query_map([&query], |r| r.get(0))?
                .collect::<rusqlite::Result<_>>()?;
            let skip = (offset as usize).saturating_sub(exact.len());
            for id in self
                .loose_search(text, &visible, &exact)?
                .into_iter()
                .skip(skip)
                .take(room)
            {
                page.extend(self.summary(id)?);
            }
        }
        Ok(page)
    }

    /// Games the full-text search does not find, after the ones it does: words written
    /// together, initials, years; near words only when nothing else matches.
    fn loose_search(&self, text: &str, visible: &str, exact: &HashSet<i64>) -> Result<Vec<GameId>> {
        let query = gu_core::title::words(text);
        let titles: Vec<Title> = self
            .conn
            .prepare(&format!(
                "SELECT g.id, g.name, s.full_name, COALESCE(substr(g.release_date, 1, 4), '') \
                 FROM games g JOIN systems s ON s.id = g.system_id WHERE {visible} \
                 ORDER BY g.sort_name, g.id"
            ))?
            .query_map([], |r| {
                Ok(Title::new(
                    r.get(0)?,
                    &r.get::<_, String>(1)?,
                    &r.get::<_, String>(2)?,
                    &r.get::<_, String>(3)?,
                ))
            })?
            .collect::<rusqlite::Result<_>>()?;
        let find = |typo: bool| {
            let mut found: Vec<(u32, i64)> = titles
                .iter()
                .filter(|t| !exact.contains(&t.id))
                .filter_map(|t| Some((t.rank(&query, typo)?, t.id)))
                .collect();
            found.sort_by_key(|(rank, _)| *rank);
            found.into_iter().map(|(_, id)| id).collect::<Vec<_>>()
        };
        let found = find(false);
        if found.is_empty() && exact.is_empty() {
            return Ok(find(true));
        }
        Ok(found)
    }

    /// Score: shared collections × 3, shared genres × 2, rating × 2,
    /// same system + 0.5, favorite + 0.5. Needs at least one shared collection or genre.
    pub fn similar(&self, id: GameId, limit: usize) -> Result<Vec<GameSummary>> {
        let visible = crate::query::visible_sql(self.restriction, false);
        let sql = format!(
            "SELECT g.id, g.system_id, COALESCE(g.genre, ''), COALESCE(g.rating, 0), COALESCE(u.favorite, 0) \
             FROM games g LEFT JOIN shared_user u ON u.game_id = g.id WHERE {visible}"
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let cands: Vec<Candidate> = stmt
            .query_map([], |r| {
                Ok(Candidate {
                    id: r.get(0)?,
                    system: r.get(1)?,
                    genres: genres(&r.get::<_, String>(2)?),
                    rating: r.get(3)?,
                    favorite: r.get(4)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        let mut member: HashMap<i64, HashSet<i64>> = HashMap::new();
        let mut stmt = self
            .conn
            .prepare("SELECT COALESCE(g.copy_of, g.id), c.collection_id FROM collection_games c JOIN games g ON g.id = c.game_id")?;
        for row in stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))? {
            let (g, c) = row?;
            member.entry(g).or_default().insert(c);
        }
        let Some(target) = cands.iter().find(|c| c.id == id) else {
            return Ok(Vec::new());
        };
        let empty = HashSet::new();
        let target_cols = member.get(&id).unwrap_or(&empty);
        let mut scored: Vec<(f64, i64)> = cands
            .iter()
            .filter(|c| c.id != id)
            .filter_map(|c| {
                let cols = member
                    .get(&c.id)
                    .unwrap_or(&empty)
                    .intersection(target_cols)
                    .count() as f64;
                let gen = c.genres.intersection(&target.genres).count() as f64;
                if cols + gen == 0.0 {
                    return None;
                }
                let mut score = cols * 3.0 + gen * 2.0 + c.rating * 2.0;
                if c.system == target.system {
                    score += 0.5;
                }
                if c.favorite {
                    score += 0.5;
                }
                Some((score, c.id))
            })
            .collect();
        scored.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        scored
            .into_iter()
            .take(limit)
            .filter_map(|(_, gid)| self.summary(gid).transpose())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ImportBatch, ImportCollection, ImportGame, ImportSystem, Library};
    use gu_core::SystemInfo;
    use std::path::PathBuf;

    fn lib() -> Library {
        let mut lib = Library::open_in_memory().unwrap();
        let g = |p: &str, n: &str, genre: &str, dev: &str, rating: f32| {
            let mut g = ImportGame::new(p, n, "esde");
            g.meta.genre = Some(genre.into());
            g.meta.developer = Some(dev.into());
            g.meta.rating = Some(rating);
            g
        };
        lib.apply_import(
            &ImportBatch {
                systems: vec![ImportSystem {
                    info: SystemInfo {
                        id: "gba".into(),
                        name: "Game Boy Advance".into(),
                        full_name: "Nintendo Game Boy Advance".into(),
                        manufacturer: None,
                        year: None,
                        rom_dir: PathBuf::new(),
                        extensions: vec![],
                        platform_ids: vec![],
                        sort_order: 0,
                        hidden: false,
                    },
                    alt_emulator: None,
                    games: vec![
                        g("E.zip", "Pokémon Émeraude", "RPG", "Game Freak", 0.9),
                        g("R.zip", "Pokémon Rubis", "RPG", "Game Freak", 0.8),
                        g("G.zip", "Golden Sun", "RPG / Aventure", "Camelot", 0.85),
                        g("M.zip", "Mario Kart", "Course", "Nintendo", 0.95),
                    ],
                }],
                collections: vec![ImportCollection {
                    name: "Pokémon".into(),
                    games: vec![
                        ("gba".into(), "E.zip".into()),
                        ("gba".into(), "R.zip".into()),
                    ],
                }],
            },
            1,
        )
        .unwrap();
        lib
    }

    #[test]
    fn search_prefix_diacritics_and_fields() {
        let lib = lib();
        let names = |q: &str| {
            lib.search(q, 0, 10)
                .unwrap()
                .into_iter()
                .map(|g| g.name)
                .collect::<Vec<_>>()
        };
        assert_eq!(names("emer"), vec!["Pokémon Émeraude"]);
        let mut pok = names("pok");
        pok.sort();
        assert_eq!(pok, vec!["Pokémon Rubis", "Pokémon Émeraude"]);
        assert_eq!(
            names("camelot"),
            vec!["Golden Sun"],
            "developer is searchable"
        );
        assert_eq!(
            names("advance mario"),
            vec!["Mario Kart"],
            "system name is searchable, words are ANDed"
        );
        assert!(names("  \"* ").is_empty());
    }

    #[test]
    fn search_finds_what_players_type() {
        let lib = lib();
        let names = |q: &str, offset: u32| {
            lib.search(q, offset, 10)
                .unwrap()
                .into_iter()
                .map(|g| g.name)
                .collect::<Vec<_>>()
        };
        assert_eq!(names("mariokart", 0), vec!["Mario Kart"]);
        assert_eq!(names("gs", 0), vec!["Golden Sun"]);
        assert_eq!(names("goldne sun", 0), vec!["Golden Sun"]);
        assert!(names("mariokart", 1).is_empty(), "the next page is empty");
        assert_eq!(names("pok", 1).len(), 1, "no game twice over the pages");
    }

    #[test]
    fn search_is_paged() {
        let lib = lib();
        let all = lib.search("pok", 0, 10).unwrap();
        assert_eq!(all.len(), 2);
        let second = lib.search("pok", 1, 10).unwrap();
        assert_eq!(second.len(), 1);
        assert_eq!(second[0].id, all[1].id);
    }

    #[test]
    fn search_matches_file_names() {
        let mut lib = Library::open_in_memory().unwrap();
        lib.apply_import(
            &ImportBatch {
                systems: vec![ImportSystem {
                    info: SystemInfo {
                        id: "gba".into(),
                        name: "Game Boy Advance".into(),
                        full_name: "Nintendo Game Boy Advance".into(),
                        manufacturer: None,
                        year: None,
                        rom_dir: PathBuf::new(),
                        extensions: vec![],
                        platform_ids: vec![],
                        sort_order: 0,
                        hidden: false,
                    },
                    alt_emulator: None,
                    games: vec![ImportGame::new(
                        "sub/Pokemon - Version Emeraude (France).gba",
                        "Pokémon : Emerald Version",
                        "esde",
                    )],
                }],
                collections: vec![],
            },
            1,
        )
        .unwrap();
        let found = lib.search("emeraude", 0, 5).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].name, "Pokémon : Emerald Version");
        assert!(lib.search("emerald", 0, 5).unwrap().len() == 1);
    }

    #[test]
    fn similar_prefers_shared_collections_then_genres() {
        let lib = lib();
        let e = lib.game_id("gba", "E.zip").unwrap().unwrap();
        let sim: Vec<String> = lib
            .similar(e, 10)
            .unwrap()
            .into_iter()
            .map(|g| g.name)
            .collect();
        assert_eq!(
            sim,
            vec!["Pokémon Rubis", "Golden Sun"],
            "Mario Kart shares nothing"
        );
    }

    #[test]
    fn hidden_systems_are_not_searched() {
        let mut lib = lib();
        lib.apply_import(&ImportBatch::default(), 2).unwrap();
        assert!(lib.search("pok", 0, 10).unwrap().is_empty());
        assert!(lib
            .collections(false)
            .unwrap()
            .iter()
            .all(|c| c.game_count == 0));
    }

    #[test]
    fn fts_query_building() {
        assert_eq!(
            fts_query("Zelda  oot").as_deref(),
            Some("\"zelda\"* \"oot\"*")
        );
        assert_eq!(fts_query("--"), None);
    }
}
