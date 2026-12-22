//! The scraper's side of the library (spec §9): what is missing, the work queue, what each
//! source found, the daily quota, and applying a result without touching locked fields.

use crate::edit::{queue_meta, refresh_fts};
use crate::{Library, LibraryError, Result};
use gu_core::{GameId, MediaKind};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ScrapeField {
    Name,
    Description,
    ReleaseDate,
    Developer,
    Publisher,
    Genre,
    Players,
    Rating,
    AgeRating,
}

impl ScrapeField {
    pub const ALL: [ScrapeField; 9] = [
        ScrapeField::Name,
        ScrapeField::Description,
        ScrapeField::ReleaseDate,
        ScrapeField::Developer,
        ScrapeField::Publisher,
        ScrapeField::Genre,
        ScrapeField::Players,
        ScrapeField::Rating,
        ScrapeField::AgeRating,
    ];

    pub fn columns(self) -> &'static [&'static str] {
        match self {
            ScrapeField::Name => &["name"],
            ScrapeField::Description => &["description"],
            ScrapeField::ReleaseDate => &["release_date"],
            ScrapeField::Developer => &["developer"],
            ScrapeField::Publisher => &["publisher"],
            ScrapeField::Genre => &["genre"],
            ScrapeField::Players => &["players_min", "players_max"],
            ScrapeField::Rating => &["rating"],
            ScrapeField::AgeRating => &["age_rating"],
        }
    }

    /// Gamelist element; ES-DE has none for the age rating.
    pub fn esde(self) -> Option<&'static str> {
        Some(match self {
            ScrapeField::Name => "name",
            ScrapeField::Description => "desc",
            ScrapeField::ReleaseDate => "releasedate",
            ScrapeField::Developer => "developer",
            ScrapeField::Publisher => "publisher",
            ScrapeField::Genre => "genre",
            ScrapeField::Players => "players",
            ScrapeField::Rating => "rating",
            ScrapeField::AgeRating => return None,
        })
    }
}

/// Descriptive fields found by the scraper.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ScrapedFields {
    pub name: Option<String>,
    pub description: Option<String>,
    /// `YYYY-MM-DD`
    pub release_date: Option<String>,
    pub developer: Option<String>,
    pub publisher: Option<String>,
    pub genre: Option<String>,
    pub players: Option<(u8, u8)>,
    /// 0 to 1.
    pub rating: Option<f32>,
    /// Minimum age (PEGI or equivalent).
    pub age_rating: Option<u8>,
}

impl ScrapedFields {
    pub fn has(&self, f: ScrapeField) -> bool {
        match f {
            ScrapeField::Name => self.name.is_some(),
            ScrapeField::Description => self.description.is_some(),
            ScrapeField::ReleaseDate => self.release_date.is_some(),
            ScrapeField::Developer => self.developer.is_some(),
            ScrapeField::Publisher => self.publisher.is_some(),
            ScrapeField::Genre => self.genre.is_some(),
            ScrapeField::Players => self.players.is_some(),
            ScrapeField::Rating => self.rating.is_some(),
            ScrapeField::AgeRating => self.age_rating.is_some(),
        }
    }

    pub fn is_empty(&self) -> bool {
        !ScrapeField::ALL.into_iter().any(|f| self.has(f))
    }

    /// Takes from `other` what is still missing here.
    pub fn fill_from(&mut self, other: &ScrapedFields) {
        fn take<T: Clone>(a: &mut Option<T>, b: &Option<T>) {
            if a.is_none() {
                a.clone_from(b);
            }
        }
        take(&mut self.name, &other.name);
        take(&mut self.description, &other.description);
        take(&mut self.release_date, &other.release_date);
        take(&mut self.developer, &other.developer);
        take(&mut self.publisher, &other.publisher);
        take(&mut self.genre, &other.genre);
        take(&mut self.players, &other.players);
        take(&mut self.rating, &other.rating);
        take(&mut self.age_rating, &other.age_rating);
    }
}

/// What the scraper is asked to do.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export)]
pub enum ScrapeScope {
    Game {
        #[ts(type = "number")]
        id: GameId,
    },
    System {
        id: String,
    },
    All,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScrapeJob {
    pub game_id: GameId,
    pub overwrite: bool,
    /// Asked for this game alone: sources are asked again whatever they answered before.
    pub forced: bool,
    /// Only these media kinds, and no field.
    pub kinds: Option<Vec<MediaKind>>,
}

/// What the scraper needs to know about a game.
#[derive(Debug, Clone, PartialEq)]
pub struct ScrapeTarget {
    pub id: GameId,
    pub system_id: String,
    pub platform_ids: Vec<String>,
    pub rom_dir: PathBuf,
    pub path: String,
    pub is_dir: bool,
    pub name: String,
    /// Fields without a value (a name equal to the file name counts as none).
    pub empty: Vec<ScrapeField>,
    pub locked: Vec<ScrapeField>,
    pub media: Vec<MediaKind>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceState {
    /// `found` or `not_found`.
    pub status: String,
    pub last_try: Option<i64>,
    pub retry_after: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QuotaRow {
    pub used: u32,
    pub max: u32,
    pub blocked_until: Option<i64>,
}

/// The name a game gets without a gamelist entry (with and without a folder extension).
pub(crate) fn is_default_name(name: &str, path: &str) -> bool {
    let file = path.rsplit('/').next().unwrap_or(path);
    let stem = match file.rfind('.') {
        Some(i) if i > 0 => &file[..i],
        _ => file,
    };
    let clean = gu_core::title::clean(gu_core::title::stem(file));
    // The importer adds a tag to tell two copies apart: `God of War II (USA)`.
    let copy = name
        .strip_prefix(clean.as_str())
        .is_some_and(|rest| rest.starts_with(" (") && rest.ends_with(')'));
    name == file || name == stem || name == clean || copy
}

impl Library {
    /// Queues the present games of `scope` (hidden ones too). A game asked alone goes first
    /// and is `forced`; a game already queued takes the new options.
    pub fn enqueue_scrape(
        &mut self,
        scope: &ScrapeScope,
        overwrite: bool,
        kinds: Option<&[MediaKind]>,
        now: i64,
    ) -> Result<usize> {
        let kinds = kinds.map(|k| serde_json::to_string(k).expect("media kinds"));
        let tx = self
            .conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let ids: Vec<GameId> = match scope {
            ScrapeScope::Game { id } => tx
                .query_row(
                    "SELECT id FROM games WHERE id = ?1 AND missing_since IS NULL",
                    [id],
                    |r| r.get(0),
                )
                .optional()?
                .into_iter()
                .collect(),
            ScrapeScope::System { id } => tx
                .prepare(
                    "SELECT id FROM games WHERE system_id = ?1 AND missing_since IS NULL ORDER BY sort_name",
                )?
                .query_map([id], |r| r.get(0))?
                .collect::<rusqlite::Result<_>>()?,
            ScrapeScope::All => tx
                .prepare(
                    "SELECT g.id FROM games g JOIN systems s ON s.id = g.system_id \
                     WHERE g.missing_since IS NULL AND s.hidden = 0 ORDER BY s.sort_order, g.sort_name",
                )?
                .query_map([], |r| r.get(0))?
                .collect::<rusqlite::Result<_>>()?,
        };
        let forced = matches!(scope, ScrapeScope::Game { .. });
        let seq: i64 = tx.query_row(
            if forced {
                "SELECT COALESCE(MIN(seq), 1) - 1 FROM scrape_jobs"
            } else {
                "SELECT COALESCE(MAX(seq), 0) + 1 FROM scrape_jobs"
            },
            [],
            |r| r.get(0),
        )?;
        for (id, seq) in ids.iter().zip(seq..) {
            tx.execute(
                "INSERT INTO scrape_jobs (game_id, queued_at, seq, overwrite, forced, kinds) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6) \
                 ON CONFLICT(game_id) DO UPDATE SET overwrite = excluded.overwrite, \
                 forced = MAX(forced, excluded.forced), kinds = excluded.kinds, \
                 seq = CASE WHEN excluded.forced = 1 THEN excluded.seq ELSE seq END",
                params![id, now, seq, overwrite, forced, kinds],
            )?;
        }
        tx.commit()?;
        Ok(ids.len())
    }

    pub fn next_scrape_job(&self) -> Result<Option<ScrapeJob>> {
        Ok(self
            .conn
            .query_row(
                "SELECT game_id, overwrite, forced, kinds FROM scrape_jobs ORDER BY seq LIMIT 1",
                [],
                |r| {
                    let kinds: Option<String> = r.get(3)?;
                    Ok(ScrapeJob {
                        game_id: r.get(0)?,
                        overwrite: r.get(1)?,
                        forced: r.get(2)?,
                        kinds: kinds.and_then(|k| serde_json::from_str(&k).ok()),
                    })
                },
            )
            .optional()?)
    }

    pub fn finish_scrape_job(&mut self, id: GameId) -> Result<()> {
        self.conn
            .execute("DELETE FROM scrape_jobs WHERE game_id = ?1", [id])?;
        Ok(())
    }

    pub fn clear_scrape_jobs(&mut self) -> Result<usize> {
        Ok(self.conn.execute("DELETE FROM scrape_jobs", [])?)
    }

    pub fn scrape_queue_len(&self) -> Result<i64> {
        Ok(self
            .conn
            .query_row("SELECT count(*) FROM scrape_jobs", [], |r| r.get(0))?)
    }

    pub fn scrape_target(&self, id: GameId) -> Result<Option<ScrapeTarget>> {
        type Row = (String, String, String, String, bool, String, [bool; 8]);
        let row: Option<Row> = self
            .conn
            .query_row(
                "SELECT g.system_id, s.platform_ids, COALESCE(h.rom_dir, s.rom_dir), g.path, g.is_dir, g.name, \
                 g.description IS NULL, g.release_date IS NULL, g.developer IS NULL, \
                 g.publisher IS NULL, g.genre IS NULL, g.players_max IS NULL, g.rating IS NULL, \
                 g.age_rating IS NULL \
                 FROM games g JOIN systems s ON s.id = g.system_id \
                 LEFT JOIN systems h ON h.id = g.kept_in WHERE g.id = ?1",
                [id],
                |r| {
                    let mut nulls = [false; 8];
                    for (i, e) in nulls.iter_mut().enumerate() {
                        *e = r.get(6 + i)?;
                    }
                    Ok((
                        r.get(0)?,
                        r.get(1)?,
                        r.get(2)?,
                        r.get(3)?,
                        r.get(4)?,
                        r.get(5)?,
                        nulls,
                    ))
                },
            )
            .optional()?;
        let Some((system_id, platforms, rom_dir, path, is_dir, name, nulls)) = row else {
            return Ok(None);
        };
        let mut empty = Vec::new();
        if is_default_name(&name, &path) {
            empty.push(ScrapeField::Name);
        }
        // Same order as ScrapeField::ALL after Name.
        empty.extend(
            ScrapeField::ALL[1..]
                .iter()
                .zip(nulls)
                .filter(|(_, null)| *null)
                .map(|(f, _)| *f),
        );
        let locks: Vec<String> = self
            .conn
            .prepare("SELECT field FROM game_locks WHERE game_id = ?1")?
            .query_map([id], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        let locked = ScrapeField::ALL
            .into_iter()
            .filter(|f| f.columns().iter().any(|c| locks.iter().any(|l| l == c)))
            .collect();
        let kinds: Vec<String> = self
            .conn
            .prepare("SELECT kind FROM media WHERE game_id = ?1")?
            .query_map([id], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(Some(ScrapeTarget {
            id,
            system_id,
            platform_ids: platforms
                .split(',')
                .filter(|p| !p.is_empty())
                .map(String::from)
                .collect(),
            rom_dir: PathBuf::from(rom_dir),
            path,
            is_dir,
            name,
            empty,
            locked,
            media: MediaKind::ALL
                .into_iter()
                .filter(|k| kinds.iter().any(|x| x == k.as_str()))
                .collect(),
        }))
    }

    pub fn source_states(&self, id: GameId) -> Result<HashMap<String, SourceState>> {
        let mut stmt = self.conn.prepare(
            "SELECT source, status, last_try, retry_after FROM scrape_state WHERE game_id = ?1",
        )?;
        let rows = stmt.query_map([id], |r| {
            Ok((
                r.get::<_, String>(0)?,
                SourceState {
                    status: r.get(1)?,
                    last_try: r.get(2)?,
                    retry_after: r.get(3)?,
                },
            ))
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn record_source(
        &mut self,
        id: GameId,
        source: &str,
        status: &str,
        matched_by: Option<&str>,
        detail: Option<&str>,
        now: i64,
        retry_after: Option<i64>,
    ) -> Result<()> {
        self.conn.execute(
            "INSERT OR REPLACE INTO scrape_state \
             (game_id, source, status, matched_by, last_try, retry_after, detail) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![id, source, status, matched_by, now, retry_after, detail],
        )?;
        Ok(())
    }

    /// Writes the found fields: only empty ones unless `overwrite`, never locked ones, only
    /// those in `allowed`. Each written field is queued for ES-DE. Returns them.
    pub fn apply_scrape(
        &mut self,
        id: GameId,
        f: &ScrapedFields,
        overwrite: bool,
        allowed: &[ScrapeField],
    ) -> Result<Vec<ScrapeField>> {
        let t = self
            .scrape_target(id)?
            .ok_or(LibraryError::Invalid("not_found"))?;
        let tx = self
            .conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let mut filled = Vec::new();
        for &field in allowed {
            if t.locked.contains(&field)
                || !f.has(field)
                || (!overwrite && !t.empty.contains(&field))
            {
                continue;
            }
            match field {
                ScrapeField::Name => {
                    let n = f.name.as_deref().unwrap_or_default();
                    // The sites only know the game a ROM hack is made from.
                    let own = gu_core::title::hack_name(gu_core::title::stem(&t.path), n);
                    let n = own.as_deref().unwrap_or(n);
                    tx.execute(
                        "UPDATE games SET name = ?2, sort_name = ?3 WHERE id = ?1",
                        params![id, n, crate::sort_name(n)],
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
                ScrapeField::AgeRating => {
                    tx.execute(
                        "UPDATE games SET age_rating = ?2 WHERE id = ?1",
                        params![id, f.age_rating],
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
            if let Some(el) = field.esde() {
                queue_meta(&tx, id, el)?;
            }
            filled.push(field);
        }
        let searchable = |f: &ScrapeField| {
            matches!(
                f,
                ScrapeField::Name
                    | ScrapeField::Genre
                    | ScrapeField::Developer
                    | ScrapeField::Publisher
            )
        };
        if filled.iter().any(searchable) {
            refresh_fts(&tx, id)?;
        }
        tx.commit()?;
        Ok(filled)
    }

    pub fn quota(&self, source: &str) -> Result<Option<QuotaRow>> {
        Ok(self
            .conn
            .query_row(
                "SELECT used, max, blocked_until FROM scrape_quota WHERE source = ?1",
                [source],
                |r| {
                    Ok(QuotaRow {
                        used: r.get(0)?,
                        max: r.get(1)?,
                        blocked_until: r.get(2)?,
                    })
                },
            )
            .optional()?)
    }

    pub fn set_quota(
        &mut self,
        source: &str,
        used: u32,
        max: u32,
        blocked_until: Option<i64>,
    ) -> Result<()> {
        self.conn.execute(
            "INSERT INTO scrape_quota (source, used, max, blocked_until) VALUES (?1, ?2, ?3, ?4) \
             ON CONFLICT(source) DO UPDATE SET used = excluded.used, max = excluded.max, \
             blocked_until = excluded.blocked_until",
            params![source, used, max, blocked_until],
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{EditField, EditValue, ImportBatch, ImportGame, ImportSystem, Library};
    use gu_core::SystemInfo;

    fn setup() -> (Library, GameId, GameId) {
        let mut lib = Library::open_in_memory().unwrap();
        let mut a = ImportGame::new("A (Europe).zip", "Alpha", "esde");
        a.meta.genre = Some("Action".into());
        let b = ImportGame::new("Bravo (USA).zip", "Bravo (USA)", "esde");
        lib.apply_import(
            &ImportBatch {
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
                    games: vec![a, b],
                }],
                collections: vec![],
            },
            1,
        )
        .unwrap();
        let a = lib.game_id("snes", "A (Europe).zip").unwrap().unwrap();
        let b = lib.game_id("snes", "Bravo (USA).zip").unwrap().unwrap();
        (lib, a, b)
    }

    #[test]
    fn queue_order_and_forced_games_first() {
        let (mut lib, a, b) = setup();
        let snes = ScrapeScope::System { id: "snes".into() };
        assert_eq!(lib.enqueue_scrape(&snes, false, None, 5).unwrap(), 2);
        assert_eq!(
            lib.next_scrape_job().unwrap().unwrap().game_id,
            a,
            "sorted by name"
        );
        lib.enqueue_scrape(
            &ScrapeScope::Game { id: b },
            false,
            Some(&[MediaKind::Cover]),
            6,
        )
        .unwrap();
        let job = lib.next_scrape_job().unwrap().unwrap();
        assert_eq!(
            job,
            ScrapeJob {
                game_id: b,
                overwrite: false,
                forced: true,
                kinds: Some(vec![MediaKind::Cover])
            }
        );
        assert_eq!(lib.scrape_queue_len().unwrap(), 2);
        lib.finish_scrape_job(b).unwrap();
        assert_eq!(lib.next_scrape_job().unwrap().unwrap().game_id, a);
        assert_eq!(lib.clear_scrape_jobs().unwrap(), 1);
        assert!(lib.next_scrape_job().unwrap().is_none());
        assert_eq!(
            lib.enqueue_scrape(&ScrapeScope::All, true, None, 7)
                .unwrap(),
            2
        );
    }

    #[test]
    fn target_tells_what_is_empty_and_locked() {
        let (mut lib, a, b) = setup();
        lib.edit_game(
            a,
            EditField::Developer,
            EditValue::Text(Some("Quintet".into())),
        )
        .unwrap();
        let t = lib.scrape_target(a).unwrap().unwrap();
        assert_eq!(t.platform_ids, vec!["snes"]);
        assert_eq!(t.rom_dir, PathBuf::from("D:/roms/snes"));
        assert!(!t.empty.contains(&ScrapeField::Name));
        assert!(!t.empty.contains(&ScrapeField::Genre));
        assert!(t.empty.contains(&ScrapeField::Description));
        assert_eq!(t.locked, vec![ScrapeField::Developer]);
        let t = lib.scrape_target(b).unwrap().unwrap();
        assert!(
            t.empty.contains(&ScrapeField::Name),
            "the file name counts as no name"
        );
    }

    #[test]
    fn applying_fills_empty_unlocked_fields_and_queues_them() {
        let (mut lib, a, _) = setup();
        lib.edit_game(
            a,
            EditField::Description,
            EditValue::Text(Some("Mine".into())),
        )
        .unwrap();
        lib.conn.execute("DELETE FROM esde_dirty", []).unwrap();
        let found = ScrapedFields {
            name: Some("Alpha Prime".into()),
            description: Some("Theirs".into()),
            genre: Some("RPG".into()),
            developer: Some("Studio".into()),
            players: Some((1, 2)),
            rating: Some(0.9),
            age_rating: Some(12),
            ..ScrapedFields::default()
        };
        let filled = lib
            .apply_scrape(a, &found, false, &ScrapeField::ALL)
            .unwrap();
        assert_eq!(
            filled,
            vec![
                ScrapeField::Developer,
                ScrapeField::Players,
                ScrapeField::Rating,
                ScrapeField::AgeRating
            ]
        );
        let f = lib.game_fields(a).unwrap().unwrap();
        assert_eq!(f.name, "Alpha");
        assert_eq!(f.description.as_deref(), Some("Mine"), "locked");
        assert_eq!(f.genre.as_deref(), Some("Action"), "not empty");
        let dirty: i64 = lib
            .conn
            .query_row(
                "SELECT count(*) FROM esde_dirty WHERE game_id = ?1 AND field LIKE 'meta:%'",
                [a],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(
            dirty, 3,
            "developer, players, rating; no ES-DE element for the age"
        );

        let some = [
            ScrapeField::Name,
            ScrapeField::Genre,
            ScrapeField::Description,
        ];
        let filled = lib.apply_scrape(a, &found, true, &some).unwrap();
        assert_eq!(filled, vec![ScrapeField::Name, ScrapeField::Genre]);
        assert_eq!(lib.search("prime", 0, 5).unwrap().len(), 1);
    }

    #[test]
    fn source_states_and_quota() {
        let (mut lib, a, _) = setup();
        lib.record_source(a, "launchbox", "not_found", None, None, 10, Some(100))
            .unwrap();
        lib.record_source(
            a,
            "screenscraper",
            "found",
            Some("checksum"),
            Some("fields, cover"),
            10,
            None,
        )
        .unwrap();
        let s = lib.source_states(a).unwrap();
        assert_eq!(s.len(), 2);
        assert_eq!(
            s["launchbox"],
            SourceState {
                status: "not_found".into(),
                last_try: Some(10),
                retry_after: Some(100)
            }
        );
        assert!(lib.quota("screenscraper").unwrap().is_none());
        lib.set_quota("screenscraper", 15, 20_000, Some(99))
            .unwrap();
        lib.set_quota("screenscraper", 16, 20_000, None).unwrap();
        assert_eq!(
            lib.quota("screenscraper").unwrap(),
            Some(QuotaRow {
                used: 16,
                max: 20_000,
                blocked_until: None
            })
        );
    }
}
