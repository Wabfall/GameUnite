//! Merging another frontend's snapshot into the library in one transaction (S5).

use crate::edit::{queue_meta, refresh_fts};
use crate::scrape::{is_default_name, ScrapeField, ScrapedFields};
use crate::{valid_collection_name, Library, Result};
use gu_core::{GameId, MediaKind};
use rusqlite::{params, OptionalExtension, Transaction};
use std::collections::HashSet;
use std::path::PathBuf;

/// One snapshot game already matched to a library game.
#[derive(Debug, Clone, PartialEq)]
pub struct FrontendGame {
    pub id: GameId,
    pub fields: ScrapedFields,
    pub favorite: bool,
    pub play_count: u32,
    pub playtime_s: u64,
    pub last_played: Option<i64>,
    /// New media rows; a kind already present on the game is kept.
    pub media: Vec<(MediaKind, PathBuf)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FrontendCollection {
    pub name: String,
    /// Matched library games, in order.
    pub games: Vec<GameId>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FrontendMergeReport {
    pub matched: usize,
    pub updated_fields: usize,
    pub descriptions: usize,
    pub favorites: usize,
    pub media_added: usize,
    pub collections: usize,
}

const FIELDS: [ScrapeField; 8] = [
    ScrapeField::Name,
    ScrapeField::Description,
    ScrapeField::ReleaseDate,
    ScrapeField::Developer,
    ScrapeField::Publisher,
    ScrapeField::Genre,
    ScrapeField::Players,
    ScrapeField::Rating,
];

struct Current {
    name: String,
    path: String,
    description: Option<String>,
    release_date: Option<String>,
    developer: Option<String>,
    publisher: Option<String>,
    genre: Option<String>,
    players_max: Option<i64>,
    rating: Option<f64>,
    locked: HashSet<String>,
    media: HashSet<String>,
}

fn current(tx: &Transaction, id: GameId) -> Result<Option<Current>> {
    let row = tx
        .query_row(
            "SELECT g.name, g.path, g.description, g.release_date, g.developer, g.publisher, \
             g.genre, g.players_max, g.rating, \
             (SELECT group_concat(field, ',') FROM game_locks WHERE game_id = g.id), \
             (SELECT group_concat(kind, ',') FROM media WHERE game_id = g.id) \
             FROM games g WHERE g.id = ?1",
            [id],
            |r| {
                let split = |s: Option<String>| -> HashSet<String> {
                    s.map(|s| s.split(',').map(String::from).collect())
                        .unwrap_or_default()
                };
                Ok((
                    Current {
                        name: r.get(0)?,
                        path: r.get(1)?,
                        description: r.get(2)?,
                        release_date: r.get(3)?,
                        developer: r.get(4)?,
                        publisher: r.get(5)?,
                        genre: r.get(6)?,
                        players_max: r.get(7)?,
                        rating: r.get(8)?,
                        locked: HashSet::new(),
                        media: HashSet::new(),
                    },
                    split(r.get(9)?),
                    split(r.get(10)?),
                ))
            },
        )
        .optional()?;
    Ok(row.map(|(mut c, locked, media)| {
        c.locked = locked;
        c.media = media;
        c
    }))
}

fn is_empty(c: &Current, field: ScrapeField) -> bool {
    match field {
        ScrapeField::Name => is_default_name(&c.name, &c.path),
        ScrapeField::Description => c.description.is_none(),
        ScrapeField::ReleaseDate => c.release_date.is_none(),
        ScrapeField::Developer => c.developer.is_none(),
        ScrapeField::Publisher => c.publisher.is_none(),
        ScrapeField::Genre => c.genre.is_none(),
        ScrapeField::Players => c.players_max.is_none(),
        ScrapeField::Rating => c.rating.is_none(),
        ScrapeField::AgeRating => true,
    }
}

fn write_field(tx: &Transaction, id: GameId, field: ScrapeField, f: &ScrapedFields) -> Result<()> {
    match field {
        ScrapeField::Name => {
            let name = f.name.as_deref().unwrap_or_default();
            tx.execute(
                "UPDATE games SET name = ?2, sort_name = ?3 WHERE id = ?1",
                params![id, name, crate::sort_name(name)],
            )?;
        }
        ScrapeField::Players => {
            let (min, max) = f.players.unwrap_or((1, 1));
            tx.execute(
                "UPDATE games SET players_min = ?2, players_max = ?3 WHERE id = ?1",
                params![id, min, max],
            )?;
        }
        ScrapeField::Rating => {
            tx.execute(
                "UPDATE games SET rating = ?2 WHERE id = ?1",
                params![id, f.rating.map(f64::from)],
            )?;
        }
        text => {
            let value = match text {
                ScrapeField::Description => &f.description,
                ScrapeField::ReleaseDate => &f.release_date,
                ScrapeField::Developer => &f.developer,
                ScrapeField::Publisher => &f.publisher,
                _ => &f.genre,
            };
            tx.execute(
                &format!("UPDATE games SET {} = ?2 WHERE id = ?1", text.columns()[0]),
                params![id, value],
            )?;
        }
    }
    Ok(())
}

fn merge_user(tx: &Transaction, g: &FrontendGame, report: &mut FrontendMergeReport) -> Result<()> {
    let existing: Option<(bool, u32, u64, Option<i64>)> = tx
        .query_row(
            "SELECT favorite, play_count, playtime_s, last_played FROM game_user WHERE game_id = ?1",
            [g.id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()?;
    let (favorite, play_count, playtime_s, last_played) = existing.unwrap_or((false, 0, 0, None));
    let favorite = favorite || g.favorite;
    let play_count = play_count.max(g.play_count);
    let playtime_s = playtime_s.max(g.playtime_s);
    let last_played = match (last_played, g.last_played) {
        (Some(a), Some(b)) => Some(a.max(b)),
        (Some(a), None) => Some(a),
        (None, b) => b,
    };
    if (favorite, play_count, playtime_s, last_played) == existing.unwrap_or((false, 0, 0, None)) {
        return Ok(());
    }
    tx.execute(
        "INSERT INTO game_user (game_id, favorite, play_count, playtime_s, last_played) \
         VALUES (?1, ?2, ?3, ?4, ?5) ON CONFLICT(game_id) DO UPDATE SET \
         favorite = excluded.favorite, play_count = excluded.play_count, \
         playtime_s = excluded.playtime_s, last_played = excluded.last_played",
        params![g.id, favorite, play_count, playtime_s as i64, last_played],
    )?;
    if g.favorite && !existing.is_some_and(|e| e.0) {
        report.favorites += 1;
        tx.execute(
            "INSERT OR IGNORE INTO esde_dirty (game_id, field) VALUES (?1, 'favorite')",
            [g.id],
        )?;
    }
    let play_changed =
        !existing.is_some_and(|e| play_count == e.1 && playtime_s == e.2 && last_played == e.3);
    if play_changed {
        tx.execute(
            "INSERT OR IGNORE INTO esde_dirty (game_id, field) VALUES (?1, 'play')",
            [g.id],
        )?;
    }
    Ok(())
}

fn merge_collections(
    tx: &Transaction,
    collections: &[FrontendCollection],
    report: &mut FrontendMergeReport,
) -> Result<()> {
    let mut next_order: Option<i64> = None;
    for c in collections {
        if c.games.is_empty() {
            continue;
        }
        let row: Option<(i64, String)> = tx
            .query_row(
                "SELECT id, kind FROM collections WHERE lower(name) = lower(?1)",
                [&c.name],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let (id, created) = match row {
            Some((id, kind)) if kind == "custom" => (id, false),
            Some(_) => continue,
            None => {
                if !valid_collection_name(&c.name) {
                    continue;
                }
                let order = match next_order {
                    Some(order) => order,
                    None => tx.query_row(
                        "SELECT COALESCE(MAX(sort_order), -1) + 1 FROM collections",
                        [],
                        |r| r.get(0),
                    )?,
                };
                let id = tx.query_row(
                    "INSERT INTO collections (name, kind, sort_order, source, follows_name) \
                     VALUES (?1, 'custom', ?2, 'gameunite', 0) RETURNING id",
                    params![c.name, order],
                    |r| r.get(0),
                )?;
                next_order = Some(order + 1);
                (id, true)
            }
        };
        let mut touched = created;
        for game in &c.games {
            let exists: bool = tx.query_row(
                "SELECT EXISTS (SELECT 1 FROM games WHERE id = ?1)",
                [game],
                |r| r.get(0),
            )?;
            if !exists {
                continue;
            }
            touched |= tx.execute(
                "INSERT OR IGNORE INTO collection_games (collection_id, game_id, position) \
                 VALUES (?1, ?2, (SELECT COALESCE(MAX(position), -1) + 1 \
                 FROM collection_games WHERE collection_id = ?1))",
                params![id, game],
            )? > 0;
        }
        if touched {
            tx.execute(
                "INSERT OR IGNORE INTO esde_dirty_collections (name) VALUES (?1)",
                [&c.name],
            )?;
            report.collections += 1;
        }
    }
    Ok(())
}

impl Library {
    /// Fills empty, unlocked metadata; merges favourites and play data with the larger
    /// value; adds media rows for kinds the game lacks; creates or extends collections.
    /// `dry_run` rolls the transaction back.
    pub fn merge_frontend(
        &mut self,
        games: &[FrontendGame],
        collections: &[FrontendCollection],
        dry_run: bool,
    ) -> Result<FrontendMergeReport> {
        let tx = self
            .conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let mut report = FrontendMergeReport::default();
        for g in games {
            let Some(c) = current(&tx, g.id)? else {
                continue;
            };
            report.matched += 1;
            let mut refresh = false;
            for field in FIELDS {
                if !g.fields.has(field)
                    || c.locked.contains(field.columns()[0])
                    || !is_empty(&c, field)
                {
                    continue;
                }
                write_field(&tx, g.id, field, &g.fields)?;
                if let Some(el) = field.esde() {
                    queue_meta(&tx, g.id, el)?;
                }
                report.updated_fields += 1;
                if field == ScrapeField::Description {
                    report.descriptions += 1;
                }
                refresh |= matches!(
                    field,
                    ScrapeField::Name
                        | ScrapeField::Description
                        | ScrapeField::Developer
                        | ScrapeField::Publisher
                        | ScrapeField::Genre
                );
            }
            merge_user(&tx, g, &mut report)?;
            let mut seen = HashSet::new();
            for (kind, path) in &g.media {
                if c.media.contains(kind.as_str()) || !seen.insert(*kind) {
                    continue;
                }
                tx.execute(
                    "INSERT OR IGNORE INTO media (game_id, kind, path) VALUES (?1, ?2, ?3)",
                    params![g.id, kind.as_str(), path.to_string_lossy().into_owned()],
                )?;
                report.media_added += 1;
            }
            if refresh {
                refresh_fts(&tx, g.id)?;
            }
        }
        merge_collections(&tx, collections, &mut report)?;
        crate::copies::group(&tx)?;
        if dry_run {
            tx.rollback()?;
        } else {
            tx.commit()?;
        }
        Ok(report)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        EditField, EditValue, GameQuery, ImportBatch, ImportCollection, ImportGame, ImportSystem,
    };
    use gu_core::SystemInfo;

    fn setup() -> (Library, GameId, GameId) {
        let mut lib = Library::open_in_memory().unwrap();
        let game = |path: &str, name: &str| ImportGame::new(path, name, "esde");
        lib.apply_import(
            &ImportBatch {
                systems: vec![ImportSystem {
                    info: SystemInfo {
                        id: "snes".into(),
                        name: "SNES".into(),
                        full_name: "Super Nintendo".into(),
                        manufacturer: None,
                        year: None,
                        rom_dir: PathBuf::from("C:/r/snes"),
                        extensions: vec![".sfc".into()],
                        platform_ids: vec!["snes".into()],
                        sort_order: 0,
                        hidden: false,
                    },
                    alt_emulator: None,
                    games: vec![game("a.sfc", "Alpha"), game("b.sfc", "Bravo")],
                }],
                collections: vec![ImportCollection {
                    name: "RPG".into(),
                    games: vec![("snes".into(), "b.sfc".into())],
                }],
            },
            1,
        )
        .unwrap();
        let a = lib.game_id("snes", "a.sfc").unwrap().unwrap();
        let b = lib.game_id("snes", "b.sfc").unwrap().unwrap();
        lib.conn.execute("DELETE FROM esde_dirty", []).unwrap();
        lib.conn
            .execute("DELETE FROM esde_dirty_collections", [])
            .unwrap();
        (lib, a, b)
    }

    fn count(lib: &Library, sql: &str) -> i64 {
        lib.conn.query_row(sql, [], |r| r.get(0)).unwrap()
    }

    fn members(lib: &Library, name: &str) -> Vec<String> {
        let id: i64 = lib
            .conn
            .query_row("SELECT id FROM collections WHERE name = ?1", [name], |r| {
                r.get(0)
            })
            .unwrap();
        let mut v: Vec<String> = lib
            .list_games(&GameQuery {
                collection: Some(id),
                ..GameQuery::default()
            })
            .unwrap()
            .into_iter()
            .map(|g| g.key)
            .collect();
        v.sort();
        v
    }

    fn fields(name: Option<&str>, description: Option<&str>) -> ScrapedFields {
        ScrapedFields {
            name: name.map(String::from),
            description: description.map(String::from),
            genre: Some("RPG".into()),
            ..ScrapedFields::default()
        }
    }

    #[test]
    fn fills_empty_unlocked_fields_and_keeps_locks() {
        let (mut lib, a, b) = setup();
        lib.edit_game(
            a,
            EditField::Description,
            EditValue::Text(Some("Mine".into())),
        )
        .unwrap();
        lib.set_media(a, MediaKind::Cover, std::path::Path::new("C:/m/a.png"))
            .unwrap();
        lib.conn.execute("DELETE FROM esde_dirty", []).unwrap();
        let games = vec![FrontendGame {
            id: a,
            fields: fields(Some("Other"), Some("Theirs")),
            favorite: true,
            play_count: 3,
            playtime_s: 500,
            last_played: Some(10),
            media: vec![
                (MediaKind::Cover, PathBuf::from("C:/m/a2.png")),
                (MediaKind::Screenshot, PathBuf::from("C:/m/s.png")),
            ],
        }];
        let collections = vec![FrontendCollection {
            name: "RPG".into(),
            games: vec![a, b],
        }];
        let report = lib.merge_frontend(&games, &collections, false).unwrap();
        assert_eq!(report.matched, 1);
        assert_eq!(report.updated_fields, 1, "only the genre is empty");
        assert_eq!(report.descriptions, 0, "locked");
        assert_eq!(report.favorites, 1);
        assert_eq!(report.media_added, 1, "the cover already exists");
        assert_eq!(report.collections, 1);

        let f = lib.game_fields(a).unwrap().unwrap();
        assert_eq!(f.name, "Alpha", "not a default name: kept");
        assert_eq!(f.description.as_deref(), Some("Mine"));
        assert_eq!(f.genre.as_deref(), Some("RPG"));
        assert_eq!(f.locked, vec![EditField::Description], "no new lock");
        assert_eq!(count(&lib, "SELECT count(*) FROM game_locks"), 1);
        let d = lib.game(a).unwrap().unwrap();
        assert!(d.summary.favorite);
        assert_eq!(d.summary.play_count, 3);
        assert_eq!(d.summary.playtime_s, 500);
        assert_eq!(d.summary.last_played, Some(10));
        assert_eq!(
            lib.media_path(a, MediaKind::Screenshot).unwrap().unwrap(),
            PathBuf::from("C:/m/s.png")
        );
        assert_eq!(
            lib.media_path(a, MediaKind::Cover).unwrap().unwrap(),
            PathBuf::from("C:/m/a.png")
        );
        assert_eq!(members(&lib, "RPG"), vec!["a.sfc", "b.sfc"]);
        assert_eq!(
            count(
                &lib,
                "SELECT count(*) FROM esde_dirty WHERE field IN ('favorite', 'play')"
            ),
            2
        );
        assert_eq!(
            count(&lib, "SELECT count(*) FROM esde_dirty_collections"),
            1
        );
        assert_eq!(
            count(
                &lib,
                "SELECT count(*) FROM games_fts WHERE games_fts MATCH 'rpg'"
            ),
            1,
            "FTS refreshed"
        );
    }

    #[test]
    fn a_dry_run_rolls_everything_back() {
        let (mut lib, a, b) = setup();
        let games = vec![FrontendGame {
            id: a,
            fields: fields(None, Some("D")),
            favorite: true,
            play_count: 2,
            playtime_s: 400,
            last_played: Some(9),
            media: vec![(MediaKind::Cover, PathBuf::from("C:/m/a.png"))],
        }];
        let collections = vec![FrontendCollection {
            name: "RPG".into(),
            games: vec![a, b],
        }];
        let report = lib.merge_frontend(&games, &collections, true).unwrap();
        assert_eq!(
            (
                report.matched,
                report.descriptions,
                report.favorites,
                report.media_added,
                report.collections
            ),
            (1, 1, 1, 1, 1)
        );
        let f = lib.game_fields(a).unwrap().unwrap();
        assert_eq!(f.description, None);
        assert!(!f.locked.contains(&EditField::Description));
        assert!(!lib.game(a).unwrap().unwrap().summary.favorite);
        assert_eq!(lib.media_path(a, MediaKind::Cover).unwrap(), None);
        assert_eq!(members(&lib, "RPG"), vec!["b.sfc"]);
        assert_eq!(count(&lib, "SELECT count(*) FROM esde_dirty"), 0);
        assert_eq!(
            count(&lib, "SELECT count(*) FROM esde_dirty_collections"),
            0
        );
    }
}
