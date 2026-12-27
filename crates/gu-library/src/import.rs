//! Import into the library. Never touches `game_user` rows that exist, nor locked fields.

use crate::scrape::is_default_name;
use crate::{sort_name, Library, Result};
use gu_core::{GameMeta, MediaKind, SystemInfo};
use rusqlite::{params, OptionalExtension, Transaction};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

/// User data read from ES-DE, used only for games without GameUnite user data.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SeedUser {
    pub favorite: bool,
    pub play_count: u32,
    pub playtime_s: u64,
    pub last_played: Option<i64>,
}

/// `(root_id, absolute path, is_dir, guess)` of a "Not recognised" row.
pub type UnrecognisedEntry = (String, PathBuf, bool, Option<String>);

/// The same row as text, for the interface.
pub type UnrecognisedRow = (String, String, bool, Option<String>);

#[derive(Debug, Clone, PartialEq)]
pub struct ImportGame {
    /// Relative to the system folder (`/` separators), or `steam:<appid>`… for PC games.
    pub path: String,
    pub is_dir: bool,
    pub meta: GameMeta,
    /// `esde`, `steam`, `epic`, `ubisoft`
    pub source: String,
    pub launch_uri: Option<String>,
    pub alt_emulator: Option<String>,
    pub folderlink: Option<String>,
    /// Install folder of a PC store game (process monitoring, milestone 2).
    pub install_dir: Option<PathBuf>,
    /// False for an owned PC game that is not installed.
    pub installed: bool,
    /// Opens the store client on a game the user owns but has not installed.
    pub install_uri: Option<String>,
    /// The library root the file was found in (`main` when there is only one root).
    pub root_id: String,
    /// The host this game comes from (remote games only).
    pub remote_host: Option<String>,
    /// The host's game id (remote games only).
    pub remote_game: Option<String>,
    /// A local game also playable on this host.
    pub remote_alt_host: Option<String>,
    pub remote_alt_game: Option<String>,
    /// The system whose folder holds the file, when it is not the game's own: `path` is
    /// relative to that folder.
    pub kept_in: Option<String>,
    pub media: Vec<(MediaKind, PathBuf)>,
    pub seed_user: Option<SeedUser>,
}

impl ImportGame {
    pub fn new(path: impl Into<String>, name: impl Into<String>, source: &str) -> Self {
        Self {
            path: path.into(),
            is_dir: false,
            meta: GameMeta::named(name),
            source: source.to_string(),
            launch_uri: None,
            alt_emulator: None,
            folderlink: None,
            install_dir: None,
            installed: true,
            install_uri: None,
            root_id: "main".into(),
            remote_host: None,
            remote_game: None,
            remote_alt_host: None,
            remote_alt_game: None,
            kept_in: None,
            media: Vec::new(),
            seed_user: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ImportSystem {
    pub info: SystemInfo,
    /// `<alternativeEmulator>` of the system's gamelist.
    pub alt_emulator: Option<String>,
    pub games: Vec<ImportGame>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ImportCollection {
    pub name: String,
    /// `(system, path)`, in display order.
    pub games: Vec<(String, String)>,
}

/// A full picture of the sources: systems absent from it are hidden, games absent from
/// an imported system are removed, custom collections absent from it are deleted.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ImportBatch {
    pub systems: Vec<ImportSystem>,
    pub collections: Vec<ImportCollection>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ImportReport {
    pub added: usize,
    pub updated: usize,
    /// Games newly missing from their folder (kept, hidden).
    pub removed: usize,
    pub reattached: usize,
    /// Games missing for too long, deleted with their data.
    pub purged: usize,
    /// The same `(system, path)` found in a later root of the same batch.
    pub duplicates: usize,
}

const META_FIELDS: [&str; 11] = [
    "name",
    "description",
    "release_date",
    "developer",
    "publisher",
    "genre",
    "players_min",
    "players_max",
    "rating",
    "kid_friendly",
    "hidden",
];

fn dir_text(p: &Option<PathBuf>) -> Option<String> {
    p.as_ref().map(|p| p.to_string_lossy().into_owned())
}

/// Writes only when a value differs: an import runs at every start, usually to find nothing new.
fn update_sql() -> String {
    let locked =
        |f: &str| format!("EXISTS (SELECT 1 FROM game_locks WHERE game_id = ?1 AND field = '{f}')");
    let mut values: Vec<(&str, String)> = META_FIELDS
        .iter()
        .enumerate()
        .map(|(i, f)| {
            // What a source does not know is not erased: the scraper may have found it.
            let new = match *f {
                "name" | "kid_friendly" | "hidden" => format!("?{}", i + 2),
                _ => format!("COALESCE(?{}, {f})", i + 2),
            };
            (
                *f,
                format!("CASE WHEN {} THEN {f} ELSE {new} END", locked(f)),
            )
        })
        .collect();
    values.push((
        "sort_name",
        format!("CASE WHEN {} THEN sort_name ELSE ?13 END", locked("name")),
    ));
    let told = [
        ("is_dir", 14),
        ("source", 15),
        ("launch_uri", 16),
        ("alt_emulator", 17),
        ("folderlink", 18),
        ("install_dir", 20),
        ("installed", 21),
        ("install_uri", 22),
        ("root_id", 23),
        ("kept_in", 28),
    ];
    values.extend(told.map(|(f, i)| (f, format!("?{i}"))));
    // A paired host fills these in: an import that knows nothing of it leaves them.
    let host = [
        ("remote_host", 24),
        ("remote_game", 25),
        ("remote_alt_host", 26),
        ("remote_alt_game", 27),
    ];
    values.extend(host.map(|(f, i)| (f, format!("COALESCE(?{i}, {f})"))));
    values.push(("missing_since", "NULL".into()));
    let sets: Vec<String> = values.iter().map(|(f, v)| format!("{f} = {v}")).collect();
    let differs: Vec<String> = values
        .iter()
        .map(|(f, v)| format!("{f} IS NOT ({v})"))
        .collect();
    format!(
        "UPDATE games SET {}, updated_at = ?19 WHERE id = ?1 AND ({})",
        sets.join(", "),
        differs.join(" OR ")
    )
}

const INSERT_SQL: &str = "INSERT INTO games (system_id, path, name, description, release_date, developer, publisher, \
    genre, players_min, players_max, rating, kid_friendly, hidden, sort_name, is_dir, source, launch_uri, \
    alt_emulator, folderlink, install_dir, installed, install_uri, root_id, remote_host, remote_game, \
    remote_alt_host, remote_alt_game, kept_in, added_at, updated_at) \
    VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?21, ?22, ?23, ?24, ?25, ?26, ?27, ?28, ?29, ?20, ?20)";

impl Library {
    /// Marks the store games whose tools report an update (D2). Other games keep `0`.
    pub fn set_updates(&mut self, keys: &[String]) -> Result<()> {
        let tx = self
            .conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let keys = serde_json::to_string(keys).expect("a list of texts");
        tx.execute(
            "UPDATE games SET update_available = NOT update_available WHERE system_id = 'pcgames' \
             AND update_available <> (path IN (SELECT value FROM json_each(?1)))",
            [keys],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn apply_import(&mut self, batch: &ImportBatch, now: i64) -> Result<ImportReport> {
        let update = update_sql();
        let tx = self
            .conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let mut report = ImportReport::default();
        let ids: HashSet<&str> = batch.systems.iter().map(|s| s.info.id.as_str()).collect();
        hide_absent_systems(&tx, &ids, now)?;
        for (order, sys) in batch.systems.iter().enumerate() {
            upsert_system(&tx, &sys.info, sys.alt_emulator.as_deref(), order as i64)?;
        }
        change_systems(&tx, &batch.systems)?;
        for sys in &batch.systems {
            let existing = existing_games(&tx, &sys.info.id)?;
            let mut seen = HashSet::new();
            let mut paths = HashSet::new();
            let mut new_games: Vec<(i64, String)> = Vec::new();
            let media = media_of(&tx, &sys.info.id)?;
            for g in &sys.games {
                if !paths.insert(g.path.as_str()) {
                    report.duplicates += 1;
                    continue;
                }
                let id = match existing.get(&g.path) {
                    Some((id, name)) => {
                        let told = update_game(&tx, &update, *id, g, name, now)?;
                        let pictures = !same_media(media.get(id), &g.media);
                        if pictures {
                            replace_media(&tx, *id, &g.media)?;
                        }
                        report.updated += usize::from(told || pictures);
                        *id
                    }
                    None => {
                        let id = insert_game(&tx, &sys.info.id, g, now)?;
                        replace_media(&tx, id, &g.media)?;
                        report.added += 1;
                        new_games.push((id, stem_key(&g.path)));
                        id
                    }
                };
                seen.insert(id);
                if let Some(seed) = &g.seed_user {
                    tx.prepare_cached(
                        "INSERT OR IGNORE INTO game_user (game_id, favorite, play_count, playtime_s, last_played) \
                         VALUES (?1, ?2, ?3, ?4, ?5)",
                    )?
                    .execute(
                        params![id, seed.favorite, seed.play_count, seed.playtime_s as i64, seed.last_played],
                    )?;
                }
            }
            for (path, (old_id, _)) in &existing {
                let old_id = *old_id;
                if seen.contains(&old_id) {
                    continue;
                }
                let stem = stem_key(path);
                if let Some(pos) = new_games.iter().position(|(_, s)| *s == stem) {
                    let (new_id, _) = new_games.remove(pos);
                    reattach(&tx, old_id, new_id)?;
                    tx.prepare_cached("DELETE FROM games WHERE id = ?1")?
                        .execute([old_id])?;
                    report.reattached += 1;
                    report.removed += 1;
                    continue;
                }
                // Kept with its data: the file may come back (ROM pool changes, unplugged drive).
                report.removed += tx
                    .prepare_cached(
                        "UPDATE games SET missing_since = ?2 WHERE id = ?1 AND missing_since IS NULL",
                    )?
                    .execute(params![old_id, now])?;
            }
        }
        sync_collections(&tx, &batch.collections)?;
        follow_names(&tx)?;
        rebuild_fts(&tx)?;
        crate::copies::group(&tx)?;
        tx.commit()?;
        Ok(report)
    }

    /// Deletes games missing since before `before` (Unix seconds), with their data.
    pub fn purge_missing(&mut self, before: i64) -> Result<usize> {
        Ok(self.conn.execute(
            "DELETE FROM games WHERE missing_since IS NOT NULL AND missing_since < ?1",
            [before],
        )?)
    }

    /// Replaces the "Not recognised" list with what the last scan found.
    pub fn replace_unrecognised(&mut self, rows: &[UnrecognisedEntry], now: i64) -> Result<()> {
        let mut found: Vec<UnrecognisedRow> = rows
            .iter()
            .map(|(root, path, dir, guess)| {
                let path = path.to_string_lossy().into_owned();
                (root.clone(), path, *dir, guess.clone())
            })
            .collect();
        found.sort();
        if found == self.unrecognised_rows()? {
            return Ok(());
        }
        let tx = self
            .conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        tx.execute("DELETE FROM unrecognised", [])?;
        {
            let mut stmt = tx.prepare(
                "INSERT OR REPLACE INTO unrecognised (root_id, path, is_dir, guess, seen_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5)",
            )?;
            for (root_id, path, is_dir, guess) in rows {
                stmt.execute(params![
                    root_id,
                    path.to_string_lossy().into_owned(),
                    is_dir,
                    guess,
                    now
                ])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    /// `(root_id, system_id, count)` of the games not missing.
    pub fn root_counts(&self) -> Result<Vec<(String, String, i64)>> {
        let mut stmt = self.conn.prepare(
            "SELECT root_id, system_id, count(*) FROM games WHERE missing_since IS NULL \
             GROUP BY root_id, system_id",
        )?;
        let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// `(root_id, absolute path, is_dir, guess)` of what the last scan could not recognise.
    pub fn unrecognised_rows(&self) -> Result<Vec<UnrecognisedRow>> {
        let mut stmt = self.conn.prepare(
            "SELECT root_id, path, is_dir, guess FROM unrecognised ORDER BY root_id, path",
        )?;
        let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}

/// Hides the systems without games any more. One a paired host still fills is shown; the
/// consoles hidden in the settings are hidden again after the import (`apply_system_prefs`).
fn hide_absent_systems(tx: &Transaction, keep: &HashSet<&str>, now: i64) -> Result<()> {
    let all: Vec<(String, bool)> = tx
        .prepare(
            "SELECT s.id, EXISTS (SELECT 1 FROM games g WHERE g.system_id = s.id \
             AND g.remote_host IS NOT NULL AND g.missing_since IS NULL) FROM systems s",
        )?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (id, on_a_host) in all.iter().filter(|(id, _)| !keep.contains(id.as_str())) {
        tx.execute(
            "UPDATE systems SET hidden = ?2 WHERE id = ?1 AND hidden <> ?2",
            params![id, !on_a_host],
        )?;
        // Its folder is gone: so are its games, kept with their data like any missing file.
        tx.execute(
            "UPDATE games SET missing_since = ?2 WHERE system_id = ?1 \
             AND remote_host IS NULL AND missing_since IS NULL",
            params![id, now],
        )?;
    }
    Ok(())
}

fn upsert_system(tx: &Transaction, s: &SystemInfo, alt: Option<&str>, order: i64) -> Result<()> {
    tx.execute(
        "INSERT INTO systems (id, name, full_name, manufacturer, year, rom_dir, extensions, platform_ids, \
         alt_emulator, sort_order, hidden) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, 0) \
         ON CONFLICT(id) DO UPDATE SET name = excluded.name, full_name = excluded.full_name, \
         manufacturer = excluded.manufacturer, year = excluded.year, rom_dir = excluded.rom_dir, \
         extensions = excluded.extensions, platform_ids = excluded.platform_ids, \
         alt_emulator = excluded.alt_emulator, sort_order = excluded.sort_order, hidden = 0 \
         WHERE (name, full_name, manufacturer, year, rom_dir, extensions, platform_ids, alt_emulator, \
         sort_order, hidden) IS NOT (excluded.name, excluded.full_name, excluded.manufacturer, \
         excluded.year, excluded.rom_dir, excluded.extensions, excluded.platform_ids, \
         excluded.alt_emulator, excluded.sort_order, 0)",
        params![
            s.id,
            s.name,
            s.full_name,
            s.manufacturer,
            s.year,
            s.rom_dir.to_string_lossy().into_owned(),
            s.extensions.join(" "),
            s.platform_ids.join(","),
            alt,
            order
        ],
    )?;
    Ok(())
}

/// The local games of a system. Those of a paired host are not the import's: only
/// `sync_remote` says when they are gone, so a host asleep loses nothing.
fn existing_games(tx: &Transaction, system: &str) -> Result<HashMap<String, (i64, String)>> {
    let mut stmt = tx
        .prepare("SELECT path, id, name FROM games WHERE system_id = ?1 AND remote_host IS NULL")?;
    let rows = stmt.query_map([system], |r| Ok((r.get(0)?, (r.get(1)?, r.get(2)?))))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

fn insert_game(tx: &Transaction, system: &str, g: &ImportGame, now: i64) -> Result<i64> {
    let m = &g.meta;
    tx.prepare_cached(INSERT_SQL)?.execute(params![
        system,
        g.path,
        m.name,
        m.description,
        m.release_date,
        m.developer,
        m.publisher,
        m.genre,
        m.players_min,
        m.players_max,
        m.rating,
        m.kid_friendly,
        m.hidden,
        sort_name(&m.name),
        g.is_dir,
        g.source,
        g.launch_uri,
        g.alt_emulator,
        g.folderlink,
        now,
        dir_text(&g.install_dir),
        g.installed,
        g.install_uri,
        g.root_id,
        g.remote_host,
        g.remote_game,
        g.remote_alt_host,
        g.remote_alt_game,
        g.kept_in
    ])?;
    Ok(tx.last_insert_rowid())
}

/// The name after an import: a name made from the file gives way to the one the scraper found,
/// except on a ROM hack (sites only know the original game) and on a copy told apart by a tag.
fn kept_name<'a>(g: &'a ImportGame, known: &'a str) -> &'a str {
    let new = g.meta.name.as_str();
    let found = is_default_name(new, &g.path)
        && !is_default_name(known, &g.path)
        && gu_core::title::hack_name(gu_core::title::stem(&g.path), known).is_none();
    let tagged = new
        .strip_prefix(known)
        .is_some_and(|rest| rest.starts_with(" ("));
    if found && !tagged {
        known
    } else {
        new
    }
}

/// A file whose console was corrected since the last import keeps its game: play time,
/// favourite, collections. What the scraper asked for the wrong console is asked again.
fn change_systems(tx: &Transaction, systems: &[ImportSystem]) -> Result<()> {
    let mut corrected: HashMap<(String, String), String> = HashMap::new();
    for sys in systems {
        for g in &sys.games {
            if let Some(folder) = &g.kept_in {
                corrected.insert((folder.clone(), g.path.clone()), sys.info.id.clone());
            }
        }
    }
    let known: Vec<(i64, String, String, Option<String>)> = tx
        .prepare(
            "SELECT id, system_id, path, kept_in FROM games WHERE remote_host IS NULL \
             AND (kept_in IS NOT NULL OR ?1)",
        )?
        .query_map([!corrected.is_empty()], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
        })?
        .collect::<rusqlite::Result<_>>()?;
    let listed: HashSet<(&str, &str)> = systems
        .iter()
        .flat_map(|s| {
            s.games
                .iter()
                .filter(|g| g.kept_in.is_none())
                .map(|g| (s.info.id.as_str(), g.path.as_str()))
        })
        .collect();
    for (id, system, path, kept_in) in known {
        let folder = kept_in.as_deref().unwrap_or(&system);
        let to = match corrected.get(&(folder.to_string(), path.clone())) {
            Some(to) => to.as_str(),
            // Back in its folder's console.
            None if kept_in.is_some() && listed.contains(&(folder, path.as_str())) => folder,
            None => continue,
        };
        if to == system {
            continue;
        }
        let moved = tx.execute(
            "UPDATE OR IGNORE games SET system_id = ?2, kept_in = ?3 WHERE id = ?1",
            params![id, to, (to != folder).then_some(folder)],
        )?;
        if moved > 0 {
            tx.execute("DELETE FROM scrape_state WHERE game_id = ?1", [id])?;
        }
    }
    Ok(())
}

/// True when something differed.
fn update_game(
    tx: &Transaction,
    sql: &str,
    id: i64,
    g: &ImportGame,
    known: &str,
    now: i64,
) -> Result<bool> {
    let m = &g.meta;
    let name = kept_name(g, known);
    let changed = tx.prepare_cached(sql)?.execute(params![
        id,
        name,
        m.description,
        m.release_date,
        m.developer,
        m.publisher,
        m.genre,
        m.players_min,
        m.players_max,
        m.rating,
        m.kid_friendly,
        m.hidden,
        sort_name(name),
        g.is_dir,
        g.source,
        g.launch_uri,
        g.alt_emulator,
        g.folderlink,
        now,
        dir_text(&g.install_dir),
        g.installed,
        g.install_uri,
        g.root_id,
        g.remote_host,
        g.remote_game,
        g.remote_alt_host,
        g.remote_alt_game,
        g.kept_in
    ])?;
    Ok(changed > 0)
}

/// The media known for each local game of a system, by kind.
fn media_of(tx: &Transaction, system: &str) -> Result<HashMap<i64, HashMap<String, String>>> {
    let mut stmt = tx.prepare_cached(
        "SELECT m.game_id, m.kind, m.path FROM media m JOIN games g ON g.id = m.game_id \
         WHERE g.system_id = ?1 AND g.remote_host IS NULL",
    )?;
    let mut out: HashMap<i64, HashMap<String, String>> = HashMap::new();
    for row in stmt.query_map([system], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))? {
        let (id, kind, path): (i64, String, String) = row?;
        out.entry(id).or_default().insert(kind, path);
    }
    Ok(out)
}

fn same_media(known: Option<&HashMap<String, String>>, media: &[(MediaKind, PathBuf)]) -> bool {
    // The last path of a kind is the one kept.
    let wanted: HashMap<&str, _> = media
        .iter()
        .map(|(k, p)| (k.as_str(), p.to_string_lossy()))
        .collect();
    known.map_or(0, HashMap::len) == wanted.len()
        && known.is_none_or(|known| {
            known
                .iter()
                .all(|(k, p)| wanted.get(k.as_str()).is_some_and(|w| w == p))
        })
}

pub(crate) fn replace_media(
    tx: &Transaction,
    id: i64,
    media: &[(MediaKind, PathBuf)],
) -> Result<()> {
    tx.prepare_cached("DELETE FROM media WHERE game_id = ?1")?
        .execute([id])?;
    let mut stmt = tx
        .prepare_cached("INSERT OR REPLACE INTO media (game_id, kind, path) VALUES (?1, ?2, ?3)")?;
    for (kind, path) in media {
        stmt.execute(params![
            id,
            kind.as_str(),
            path.to_string_lossy().into_owned()
        ])?;
    }
    Ok(())
}

/// Moves GameUnite's own data from a vanished game to its renamed file.
fn reattach(tx: &Transaction, old: i64, new: i64) -> Result<()> {
    // Locked values survive the rename.
    let locked: Vec<String> = tx
        .prepare("SELECT field FROM game_locks WHERE game_id = ?1")?
        .query_map([old], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for field in locked {
        if META_FIELDS.contains(&field.as_str()) {
            let extra = if field == "name" {
                ", sort_name = (SELECT sort_name FROM games WHERE id = ?1)"
            } else {
                ""
            };
            tx.execute(
                &format!(
                    "UPDATE games SET {field} = (SELECT {field} FROM games WHERE id = ?1){extra} WHERE id = ?2"
                ),
                [old, new],
            )?;
        }
    }
    // So does the name the scraper found, when the new file only gives its own.
    let mut known = tx.prepare_cached("SELECT name, path, sort_name FROM games WHERE id = ?1")?;
    let mut read = |id: i64| {
        known.query_row([id], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })
    };
    let (before, after) = (read(old)?, read(new)?);
    if is_default_name(&after.0, &after.1) && !is_default_name(&before.0, &before.1) {
        tx.execute(
            "UPDATE games SET name = ?2, sort_name = ?3 WHERE id = ?1",
            params![new, before.0, before.2],
        )?;
    }
    // So does what the scraper found, which it will not be asked again.
    let found: Vec<String> = META_FIELDS
        .iter()
        .filter(|f| !matches!(**f, "name" | "kid_friendly" | "hidden"))
        .map(|f| format!("{f} = COALESCE({f}, (SELECT {f} FROM games WHERE id = ?1))"))
        .collect();
    tx.execute(
        &format!("UPDATE games SET {} WHERE id = ?2", found.join(", ")),
        [old, new],
    )?;
    tx.execute(
        "UPDATE games SET added_at = (SELECT added_at FROM games WHERE id = ?1) WHERE id = ?2",
        [old, new],
    )?;
    tx.execute(
        "DELETE FROM game_user WHERE game_id = ?2 \
         AND EXISTS (SELECT 1 FROM game_user WHERE game_id = ?1)",
        [old, new],
    )?;
    tx.execute(
        "UPDATE game_user SET game_id = ?2 WHERE game_id = ?1",
        [old, new],
    )?;
    tx.execute(
        "UPDATE OR IGNORE collection_games SET game_id = ?2 WHERE game_id = ?1",
        [old, new],
    )?;
    tx.execute(
        "UPDATE play_sessions SET game_id = ?2 WHERE game_id = ?1",
        [old, new],
    )?;
    tx.execute(
        "UPDATE OR IGNORE game_locks SET game_id = ?2 WHERE game_id = ?1",
        [old, new],
    )?;
    tx.execute(
        "UPDATE OR IGNORE scrape_state SET game_id = ?2 WHERE game_id = ?1",
        [old, new],
    )?;
    Ok(())
}

fn stem_key(path: &str) -> String {
    Path::new(path)
        .file_stem()
        .map(|s| s.to_string_lossy().to_lowercase())
        .unwrap_or_default()
}

/// ES-DE's custom collections. Only collections that live in ES-DE (`source = 'esde'`) are
/// replaced or removed; those with a write to ES-DE pending are left alone; members ES-DE cannot
/// list (store games) stay. The order is read only when a collection is created.
fn sync_collections(tx: &Transaction, cols: &[ImportCollection]) -> Result<()> {
    let names: HashSet<&str> = cols.iter().map(|c| c.name.as_str()).collect();
    let pending: HashSet<String> = tx
        .prepare("SELECT name FROM esde_dirty_collections")?
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let existing: Vec<(i64, String)> = tx
        .prepare("SELECT id, name FROM collections WHERE kind = 'custom' AND source = 'esde'")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (id, name) in &existing {
        if !names.contains(name.as_str()) && !pending.contains(name) {
            tx.execute("DELETE FROM collections WHERE id = ?1", [id])?;
        }
    }
    let mut next_order: i64 = tx.query_row(
        "SELECT COALESCE(MAX(sort_order), -1) + 1 FROM collections",
        [],
        |r| r.get(0),
    )?;
    let mut find = tx.prepare_cached(
        "SELECT id FROM games WHERE path = ?2 AND (system_id = ?1 OR kept_in = ?1) \
         ORDER BY system_id = ?1 DESC",
    )?;
    let mut renamed = Renamed::default();
    let mut add = tx.prepare_cached(
        "INSERT OR IGNORE INTO collection_games (collection_id, game_id, position) VALUES (?1, ?2, ?3)",
    )?;
    let mut members = tx.prepare_cached(
        "SELECT game_id, position FROM collection_games WHERE collection_id = ?1 ORDER BY position",
    )?;
    for c in cols {
        if pending.contains(&c.name) {
            continue;
        }
        let row: Option<(i64, String, String)> = tx
            .query_row(
                "SELECT id, kind, source FROM collections WHERE name = ?1",
                [&c.name],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;
        let id = match row {
            None => {
                let id = tx.query_row(
                    "INSERT INTO collections (name, kind, sort_order, source) \
                     VALUES (?1, 'custom', ?2, 'esde') RETURNING id",
                    params![c.name, next_order],
                    |r| r.get::<_, i64>(0),
                )?;
                next_order += 1;
                id
            }
            Some((id, kind, source)) if kind == "custom" && source == "esde" => id,
            // A GameUnite collection or filter of the same name wins.
            Some(_) => continue,
        };
        let mut listed: Vec<(i64, i64)> = Vec::new();
        for (pos, (system, path)) in c.games.iter().enumerate() {
            let there = find
                .query_row(params![system, path], |r| r.get::<_, i64>(0))
                .optional()?;
            let game = match there {
                Some(game) => Some(game),
                None => renamed.find(tx, system, path)?,
            };
            // The first place of a game listed twice.
            if let Some(game) = game.filter(|g| listed.iter().all(|(l, _)| l != g)) {
                listed.push((game, pos as i64));
            }
        }
        // As the file says already: nothing to write. A collection that also follows its name
        // holds more than the file, and is written again.
        let known: Vec<(i64, i64)> = members
            .query_map([id], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        if known == listed {
            continue;
        }
        tx.execute(
            "DELETE FROM collection_games WHERE collection_id = ?1 \
             AND game_id IN (SELECT id FROM games WHERE source = 'esde')",
            [id],
        )?;
        for (game, pos) in listed {
            add.execute(params![id, game, pos])?;
        }
    }
    Ok(())
}

/// Games of the systems asked for, by title: a collection line whose file has another name now
/// (another region, dump or extension) still finds its game.
#[derive(Default)]
struct Renamed {
    systems: HashMap<String, HashMap<String, i64>>,
}

impl Renamed {
    fn find(&mut self, tx: &Transaction, system: &str, path: &str) -> Result<Option<i64>> {
        use gu_core::title::{key, stem};
        if !self.systems.contains_key(system) {
            let rows: Vec<(i64, String)> = tx
                .prepare_cached(
                    "SELECT id, path FROM games WHERE system_id = ?1 AND source = 'esde' \
                     AND missing_since IS NULL ORDER BY id DESC",
                )?
                .query_map([system], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<rusqlite::Result<_>>()?;
            let titles = rows
                .into_iter()
                .map(|(id, path)| (key(stem(&path)), id))
                .collect();
            self.systems.insert(system.to_string(), titles);
        }
        let key = key(stem(path));
        Ok(self.systems[system]
            .get(&key)
            .filter(|_| !key.is_empty())
            .copied())
    }
}

/// Collections read from ES-DE and named after what they hold (at least half of the games of
/// `Mario` have Mario in their title) take the other games of that name: those added since the
/// file was written, and those of the paired hosts. Never one the player took out.
pub(crate) fn follow_names(tx: &Transaction) -> Result<()> {
    use gu_core::title::{clean, stem, words};
    let cols: Vec<(i64, String)> = tx
        .prepare(
            "SELECT id, name FROM collections WHERE kind = 'custom' AND source = 'esde' \
             AND follows_name = 1",
        )?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    if cols.is_empty() {
        return Ok(());
    }
    struct Named {
        id: i64,
        /// The title shown and the one of the file.
        titles: [Vec<String>; 2],
    }
    let games: Vec<Named> = tx
        .prepare(
            "SELECT id, name, path FROM games WHERE missing_since IS NULL AND hidden = 0 \
             ORDER BY sort_name, id",
        )?
        .query_map([], |r| {
            let (name, path): (String, String) = (r.get(1)?, r.get(2)?);
            // Store keys and remote paths are not titles.
            let file = if path.contains(':') || path.starts_with("remote/") {
                Vec::new()
            } else {
                words(&clean(stem(&path)))
            };
            Ok(Named {
                id: r.get(0)?,
                titles: [words(&name), file],
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    let mut add = tx.prepare_cached(
        "INSERT OR IGNORE INTO collection_games (collection_id, game_id, position) \
         SELECT ?1, ?2, (SELECT COALESCE(MAX(position), -1) + 1 FROM collection_games \
         WHERE collection_id = ?1) WHERE NOT EXISTS (SELECT 1 FROM collection_removed \
         WHERE collection_id = ?1 AND game_id = ?2)",
    )?;
    for (id, name) in cols {
        let wanted = words(&name);
        if wanted.concat().chars().count() < 3 {
            continue;
        }
        let named = |g: &Named| {
            g.titles
                .iter()
                .any(|t| t.windows(wanted.len()).any(|w| w == wanted.as_slice()))
        };
        let members: HashSet<i64> = tx
            .prepare_cached("SELECT game_id FROM collection_games WHERE collection_id = ?1")?
            .query_map([id], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        let (mut of_name, mut present) = (0, 0);
        for g in games.iter().filter(|g| members.contains(&g.id)) {
            present += 1;
            of_name += usize::from(named(g));
        }
        if of_name == 0 || of_name * 2 < present {
            continue;
        }
        for g in games
            .iter()
            .filter(|g| !members.contains(&g.id) && named(g))
        {
            add.execute(params![id, g.id])?;
        }
    }
    Ok(())
}

/// Last path component without its extension; empty for store games (`steam:123`).
pub(crate) fn file_stem(path: &str) -> String {
    if path.contains(':') {
        return String::new();
    }
    let last = path.rsplit('/').next().unwrap_or(path);
    match last.rfind('.') {
        Some(i) if i > 0 => last[..i].to_string(),
        _ => last.to_string(),
    }
}

/// Brings the full-text index in line with the games present: only the lines that differ are
/// written, whoever changed the game.
pub(crate) fn rebuild_fts(tx: &Transaction) -> Result<()> {
    type Line = [String; 6];
    let line = |r: &rusqlite::Row| -> rusqlite::Result<(i64, Line)> {
        Ok((
            r.get(0)?,
            [
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
                r.get(6)?,
            ],
        ))
    };
    let mut indexed: HashMap<i64, Line> = tx
        .prepare_cached(
            "SELECT rowid, name, file, developer, publisher, genre, system FROM games_fts",
        )?
        .query_map([], line)?
        .collect::<rusqlite::Result<_>>()?;
    let games: Vec<(i64, Line)> = tx
        .prepare_cached(
            "SELECT g.id, g.name, g.path, COALESCE(g.developer, ''), COALESCE(g.publisher, ''), \
             COALESCE(g.genre, ''), s.name || ' ' || s.full_name \
             FROM games g JOIN systems s ON s.id = g.system_id WHERE g.missing_since IS NULL",
        )?
        .query_map([], line)?
        .collect::<rusqlite::Result<_>>()?;
    let mut del = tx.prepare_cached("DELETE FROM games_fts WHERE rowid = ?1")?;
    let mut ins = tx.prepare_cached(
        "INSERT INTO games_fts (rowid, name, file, developer, publisher, genre, system) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
    )?;
    for (id, mut l) in games {
        l[1] = file_stem(&l[1]);
        match indexed.remove(&id) {
            Some(known) if known == l => continue,
            Some(_) => {
                del.execute([id])?;
            }
            None => {}
        }
        let [name, file, dev, publ, genre, system] = l;
        ins.execute(params![id, name, file, dev, publ, genre, system])?;
    }
    for id in indexed.keys() {
        del.execute([id])?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{GameQuery, Library};

    fn system(id: &str, games: Vec<ImportGame>) -> ImportSystem {
        ImportSystem {
            info: SystemInfo {
                id: id.into(),
                name: id.into(),
                full_name: id.into(),
                manufacturer: None,
                year: None,
                rom_dir: PathBuf::from(format!("D:/roms/{id}")),
                extensions: vec![".zip".into()],
                platform_ids: vec![],
                sort_order: 0,
                hidden: false,
            },
            alt_emulator: None,
            games,
        }
    }

    fn game(path: &str, name: &str) -> ImportGame {
        ImportGame::new(path, name, "esde")
    }

    fn count(lib: &Library, sql: &str) -> i64 {
        lib.conn.query_row(sql, [], |r| r.get(0)).unwrap()
    }

    #[test]
    fn an_import_keeps_what_the_scraper_found() {
        use crate::{ScrapeField, ScrapedFields};
        let mut lib = Library::open_in_memory().unwrap();
        let hack = "Pokemon - Renegade Platinum (USA) (Hack).nds";
        let batch = |epic: ImportGame| ImportBatch {
            systems: vec![
                system("pcgames", vec![epic]),
                system(
                    "nds",
                    vec![
                        game("mkds (Europe).nds", "mkds"),
                        game(hack, "Pokémon Renegade Platinum"),
                        game("Tetris (USA).nds", "Tetris (USA)"),
                    ],
                ),
            ],
            collections: vec![],
        };
        let epic = ImportGame::new("epic:Min", "Hades", "epic");
        lib.apply_import(&batch(epic.clone()), 1).unwrap();
        let ids: Vec<i64> = ["mkds (Europe).nds", hack, "Tetris (USA).nds"]
            .iter()
            .map(|p| lib.game_id("nds", p).unwrap().unwrap())
            .chain(lib.game_id("pcgames", "epic:Min").unwrap())
            .collect();
        let found = |name: &str| ScrapedFields {
            name: Some(name.into()),
            description: Some("Found.".into()),
            developer: Some("Studio".into()),
            players: Some((1, 4)),
            ..ScrapedFields::default()
        };
        for (id, name) in ids
            .iter()
            .zip(["Mario Kart DS", "Pokémon Platinum", "Tetris", "Hades"])
        {
            lib.apply_scrape(*id, &found(name), false, &ScrapeField::ALL)
                .unwrap();
        }
        lib.apply_import(&batch(epic.clone()), 2).unwrap();
        let now = |lib: &Library, id: i64| lib.game_fields(id).unwrap().unwrap();
        for (id, name) in ids.iter().zip([
            "Mario Kart DS",
            "Pokémon Renegade Platinum",
            // The tag that tells two copies apart stays.
            "Tetris (USA)",
            "Hades",
        ]) {
            let f = now(&lib, *id);
            assert_eq!(f.name, name);
            assert_eq!(f.description.as_deref(), Some("Found."), "{name}");
            assert_eq!(f.developer.as_deref(), Some("Studio"));
            assert_eq!(f.players.map(|p| p.max), Some(4));
        }
        // What a source does know wins.
        let mut told = epic;
        told.meta.description = Some("From the store.".into());
        lib.apply_import(&batch(told), 3).unwrap();
        assert_eq!(
            now(&lib, ids[3]).description.as_deref(),
            Some("From the store.")
        );
    }

    #[test]
    fn a_game_whose_console_is_corrected_keeps_its_data() {
        let mut lib = Library::open_in_memory().unwrap();
        let file = "Crisis Core.iso";
        let wrong = ImportBatch {
            systems: vec![system("psx", vec![game(file, "Crisis Core")])],
            collections: vec![ImportCollection {
                name: "FF".into(),
                games: vec![("psx".into(), file.into())],
            }],
        };
        lib.apply_import(&wrong, 1).unwrap();
        let id = lib.game_id("psx", file).unwrap().unwrap();
        lib.toggle_favorite(id).unwrap();
        lib.record_source(id, "launchbox", "not_found", None, None, 1, None)
            .unwrap();
        let mut moved = game(file, "Crisis Core");
        moved.kept_in = Some("psx".into());
        let right = ImportBatch {
            systems: vec![system("psx", vec![]), system("psp", vec![moved])],
            collections: wrong.collections.clone(),
        };
        for now in [2, 3] {
            lib.apply_import(&right, now).unwrap();
            assert_eq!(count(&lib, "SELECT count(*) FROM games"), 1);
            let p = lib.launch_prefs(id).unwrap().unwrap();
            assert_eq!(
                (p.system_id.as_str(), p.kept_in.as_deref()),
                ("psp", Some("psx"))
            );
            assert_eq!(count(&lib, "SELECT favorite FROM game_user"), 1);
            assert_eq!(count(&lib, "SELECT count(*) FROM collection_games"), 1);
        }
        assert!(lib.source_states(id).unwrap().is_empty(), "asked again");
        assert_eq!(lib.game_id("psx", file).unwrap(), Some(id));
        let t = lib.scrape_target(id).unwrap().unwrap();
        assert_eq!(t.rom_dir, PathBuf::from("D:/roms/psx"), "where the file is");
        // ES-DE only knows the folder it is in.
        lib.toggle_favorite(id).unwrap();
        assert_eq!(lib.esde_dirty().unwrap().games[0].system_id, "psx");
        // The player moved the file, then put another disc under the old name.
        lib.apply_import(&wrong, 4).unwrap();
        let p = lib.launch_prefs(id).unwrap().unwrap();
        assert_eq!((p.system_id.as_str(), p.kept_in), ("psx", None));
    }

    #[test]
    fn a_collection_line_finds_its_renamed_file() {
        let mut lib = Library::open_in_memory().unwrap();
        let games = vec![
            game("Tetris (World) (Rev 1).gb", "Tetris"),
            game("Kwirk (USA).gb", "Kwirk"),
        ];
        let batch = ImportBatch {
            systems: vec![system("gb", games)],
            collections: vec![ImportCollection {
                name: "Réflexion".into(),
                games: vec![("gb".into(), "Tetris (JUE) [!].zip".into())],
            }],
        };
        lib.apply_import(&batch, 1).unwrap();
        assert_eq!(count(&lib, "SELECT COUNT(*) FROM collection_games"), 1);
    }

    #[test]
    fn a_collection_named_after_a_series_takes_its_new_games() {
        let mut lib = Library::open_in_memory().unwrap();
        let batch = ImportBatch {
            systems: vec![system(
                "snes",
                vec![
                    game("Super Mario World.zip", "Super Mario World"),
                    game("Mario Paint.zip", "Mario Paint"),
                    game("Yoshi's Island.zip", "Yoshi's Island"),
                    game("Marionette.zip", "Marionette"),
                    game("SMRPG.zip", "Super Mario RPG"),
                    game("F-Zero.zip", "F-Zero"),
                ],
            )],
            collections: vec![
                ImportCollection {
                    name: "Mario".into(),
                    games: vec![
                        ("snes".into(), "Super Mario World.zip".into()),
                        ("snes".into(), "Yoshi's Island.zip".into()),
                    ],
                },
                ImportCollection {
                    name: "Super".into(),
                    games: vec![("snes".into(), "F-Zero.zip".into())],
                },
            ],
        };
        let names = |lib: &Library| -> Vec<String> {
            lib.conn
                .prepare(
                    "SELECT g.name FROM collection_games cg JOIN games g ON g.id = cg.game_id \
                     JOIN collections c ON c.id = cg.collection_id WHERE c.name = 'Mario' \
                     ORDER BY g.name",
                )
                .unwrap()
                .query_map([], |r| r.get(0))
                .unwrap()
                .collect::<rusqlite::Result<_>>()
                .unwrap()
        };
        lib.apply_import(&batch, 1).unwrap();
        let all = [
            "Mario Paint",
            "Super Mario RPG",
            "Super Mario World",
            "Yoshi's Island",
        ];
        assert_eq!(names(&lib), all);
        // `Super` holds nothing of that name: only what its file lists.
        assert_eq!(count(&lib, "SELECT COUNT(*) FROM collection_games"), 5);
        // Taken out by the player: the next import leaves it out.
        let paint = lib.game_id("snes", "Mario Paint.zip").unwrap().unwrap();
        let id = count(&lib, "SELECT id FROM collections WHERE name = 'Mario'");
        lib.set_in_collection(id, paint, false).unwrap();
        lib.clear_esde_dirty_collections(&["Mario".into()]).unwrap();
        lib.apply_import(&batch, 2).unwrap();
        assert_eq!(names(&lib), [all[1], all[2], all[3]]);
        // One made in GameUnite is left as the player filled it, even once written to ES-DE.
        let mine = lib.create_collection("Paint").unwrap();
        lib.set_in_collection(mine, paint, true).unwrap();
        lib.clear_esde_dirty_collections(&["Paint".into()]).unwrap();
        let before = count(
            &lib,
            "SELECT follows_name FROM collections WHERE name = 'Paint'",
        );
        assert_eq!(before, 0);
    }

    #[test]
    fn games_of_a_removed_system_are_missing() {
        let mut lib = Library::open_in_memory().unwrap();
        let batch = |ids: &[&str]| ImportBatch {
            systems: ids
                .iter()
                .map(|id| system(id, vec![game("A.zip", "A")]))
                .collect(),
            collections: vec![],
        };
        lib.apply_import(&batch(&["snes", "zx81"]), 1).unwrap();
        lib.apply_import(&batch(&["snes"]), 5).unwrap();
        let missing = "SELECT missing_since FROM games WHERE system_id = 'zx81'";
        assert_eq!(count(&lib, missing), 5);
        lib.apply_import(&batch(&["snes", "zx81"]), 6).unwrap();
        assert_eq!(
            count(
                &lib,
                "SELECT COUNT(*) FROM games WHERE missing_since IS NULL"
            ),
            2
        );
    }

    #[test]
    fn stores_install_dir() {
        let mut lib = Library::open_in_memory().unwrap();
        let mut g = ImportGame::new("steam:42", "Hades", "steam");
        g.install_dir = Some(PathBuf::from(r"D:\SteamLibrary\steamapps\common\Hades"));
        let batch = ImportBatch {
            systems: vec![system("pcgames", vec![g])],
            collections: vec![],
        };
        lib.apply_import(&batch, 1).unwrap();
        let id = lib.game_id("pcgames", "steam:42").unwrap().unwrap();
        assert_eq!(
            lib.game(id).unwrap().unwrap().install_dir.as_deref(),
            Some(r"D:\SteamLibrary\steamapps\common\Hades")
        );
        // An update rewrites it.
        let mut g2 = ImportGame::new("steam:42", "Hades", "steam");
        g2.install_dir = Some(PathBuf::from(r"E:\Hades"));
        let batch = ImportBatch {
            systems: vec![system("pcgames", vec![g2])],
            collections: vec![],
        };
        lib.apply_import(&batch, 2).unwrap();
        assert_eq!(
            lib.game(id).unwrap().unwrap().install_dir.as_deref(),
            Some(r"E:\Hades")
        );
    }

    #[test]
    fn root_id_is_kept_and_duplicates_counted() {
        let mut lib = Library::open_in_memory().unwrap();
        let mut first = game("A.zip", "A");
        first.root_id = "r1".into();
        let mut copy = game("A.zip", "A copy");
        copy.root_id = "r2".into();
        let batch = ImportBatch {
            systems: vec![system("snes", vec![first, copy, game("B.zip", "B")])],
            collections: vec![],
        };
        let report = lib.apply_import(&batch, 1).unwrap();
        assert_eq!(report.duplicates, 1);
        assert_eq!(count(&lib, "SELECT count(*) FROM games"), 2);
        let id = lib.game_id("snes", "A.zip").unwrap().unwrap();
        assert_eq!(lib.launch_prefs(id).unwrap().unwrap().root_id, "r1");
    }

    #[test]
    fn adds_updates_and_removes() {
        let mut lib = Library::open_in_memory().unwrap();
        let batch = ImportBatch {
            systems: vec![system("snes", vec![game("A.zip", "A"), game("B.zip", "B")])],
            collections: vec![],
        };
        let r = lib.apply_import(&batch, 100).unwrap();
        assert_eq!((r.added, r.updated, r.removed), (2, 0, 0));

        let mut a = game("A.zip", "A renamed");
        a.media = vec![(MediaKind::Cover, PathBuf::from("D:/m/A.png"))];
        let batch = ImportBatch {
            systems: vec![system("snes", vec![a])],
            collections: vec![],
        };
        let r = lib.apply_import(&batch, 200).unwrap();
        assert_eq!((r.added, r.updated, r.removed), (0, 1, 1));
        assert_eq!(count(&lib, "SELECT count(*) FROM games"), 2, "B is kept");
        assert_eq!(
            count(
                &lib,
                "SELECT count(*) FROM games WHERE missing_since IS NULL"
            ),
            1
        );
        assert_eq!(count(&lib, "SELECT count(*) FROM media"), 1);
        assert_eq!(
            count(
                &lib,
                "SELECT count(*) FROM games_fts WHERE games_fts MATCH 'renamed'"
            ),
            1
        );
    }

    /// Every row the connection has written so far.
    fn writes(lib: &Library) -> i64 {
        count(lib, "SELECT total_changes()")
    }

    #[test]
    fn an_import_that_changes_nothing_writes_nothing() {
        let mut lib = Library::open_in_memory().unwrap();
        let mut a = game("A.zip", "A");
        a.meta.genre = Some("RPG".into());
        a.meta.rating = Some(0.7);
        a.media = vec![
            (MediaKind::Cover, PathBuf::from("D:/m/A.png")),
            (MediaKind::Video, PathBuf::from("D:/m/A.mp4")),
        ];
        a.seed_user = Some(SeedUser {
            favorite: true,
            ..SeedUser::default()
        });
        let batch = |a: &ImportGame| ImportBatch {
            systems: vec![
                system("snes", vec![a.clone(), game("B.zip", "B")]),
                system("nes", vec![game("C.zip", "C")]),
            ],
            collections: vec![ImportCollection {
                name: "Mine".into(),
                games: vec![
                    ("nes".into(), "C.zip".into()),
                    ("snes".into(), "A.zip".into()),
                ],
            }],
        };
        lib.apply_import(&batch(&a), 1).unwrap();
        // The scraper's name and a locked field are not differences either.
        let (b, c) = (
            lib.game_id("snes", "B.zip").unwrap().unwrap(),
            lib.game_id("nes", "C.zip").unwrap().unwrap(),
        );
        lib.conn
            .execute("UPDATE games SET description = 'Found.' WHERE id = ?1", [b])
            .unwrap();
        lib.conn
            .execute("UPDATE games SET genre = 'Mine' WHERE id = ?1", [c])
            .unwrap();
        lib.conn
            .execute(
                "INSERT INTO game_locks (game_id, field) VALUES (?1, 'genre')",
                [c],
            )
            .unwrap();
        lib.apply_import(&batch(&a), 2).unwrap();

        let before = writes(&lib);
        let r = lib.apply_import(&batch(&a), 3).unwrap();
        assert_eq!((r.added, r.updated, r.removed), (0, 0, 0));
        assert_eq!(writes(&lib) - before, 0, "rows written for nothing");

        // One value, one image: that game only.
        a.meta.genre = Some("Action".into());
        a.media[0].1 = PathBuf::from("D:/m/A.jpg");
        let r = lib.apply_import(&batch(&a), 4).unwrap();
        assert_eq!((r.added, r.updated, r.removed), (0, 1, 0));
        let id = lib.game_id("snes", "A.zip").unwrap().unwrap();
        assert_eq!(
            lib.media_path(id, MediaKind::Cover).unwrap(),
            Some(PathBuf::from("D:/m/A.jpg"))
        );
        assert_eq!(
            count(
                &lib,
                "SELECT count(*) FROM games_fts WHERE games_fts MATCH 'action'"
            ),
            1
        );
        assert_eq!(count(&lib, "SELECT count(*) FROM games_fts"), 3);
    }

    #[test]
    fn a_media_found_again_counts_as_an_update() {
        let mut lib = Library::open_in_memory().unwrap();
        let with = |media: Vec<(MediaKind, PathBuf)>| {
            let mut a = game("A.zip", "A");
            a.media = media;
            ImportBatch {
                systems: vec![system("snes", vec![a])],
                collections: vec![],
            }
        };
        let cover = (MediaKind::Cover, PathBuf::from("D:/m/A.png"));
        lib.apply_import(&with(vec![cover.clone()]), 1).unwrap();
        assert_eq!(lib.apply_import(&with(vec![]), 2).unwrap().updated, 1);
        assert_eq!(count(&lib, "SELECT count(*) FROM media"), 0);
        assert_eq!(lib.apply_import(&with(vec![cover]), 3).unwrap().updated, 1);
        assert_eq!(count(&lib, "SELECT count(*) FROM media"), 1);
    }

    #[test]
    fn seed_user_data_never_overwrites() {
        let mut lib = Library::open_in_memory().unwrap();
        let mut a = game("A.zip", "A");
        a.seed_user = Some(SeedUser {
            favorite: true,
            play_count: 2,
            ..SeedUser::default()
        });
        let batch = ImportBatch {
            systems: vec![system("snes", vec![a.clone()])],
            collections: vec![],
        };
        lib.apply_import(&batch, 1).unwrap();
        lib.conn
            .execute("UPDATE game_user SET favorite = 0", [])
            .unwrap();
        lib.apply_import(&batch, 2).unwrap();
        assert_eq!(
            count(&lib, "SELECT favorite FROM game_user"),
            0,
            "user choice kept"
        );
    }

    #[test]
    fn locked_fields_are_kept() {
        let mut lib = Library::open_in_memory().unwrap();
        let batch = ImportBatch {
            systems: vec![system("snes", vec![game("A.zip", "A")])],
            collections: vec![],
        };
        lib.apply_import(&batch, 1).unwrap();
        lib.conn
            .execute("UPDATE games SET name = 'Mine', sort_name = 'mine'", [])
            .unwrap();
        lib.conn
            .execute(
                "INSERT INTO game_locks (game_id, field) SELECT id, 'name' FROM games",
                [],
            )
            .unwrap();
        let mut g = game("A.zip", "From ES-DE");
        g.meta.genre = Some("RPG".into());
        lib.apply_import(
            &ImportBatch {
                systems: vec![system("snes", vec![g])],
                collections: vec![],
            },
            2,
        )
        .unwrap();
        let (name, genre): (String, String) = lib
            .conn
            .query_row("SELECT name, genre FROM games", [], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .unwrap();
        assert_eq!((name.as_str(), genre.as_str()), ("Mine", "RPG"));
    }

    #[test]
    fn renamed_file_keeps_user_data() {
        let mut lib = Library::open_in_memory().unwrap();
        let batch = ImportBatch {
            systems: vec![system("ps2", vec![game("GoW.iso", "GoW")])],
            collections: vec![],
        };
        lib.apply_import(&batch, 1).unwrap();
        lib.conn
            .execute(
                "INSERT INTO game_user(game_id, favorite, playtime_s) SELECT id, 1, 500 FROM games",
                [],
            )
            .unwrap();
        let batch = ImportBatch {
            systems: vec![system("ps2", vec![game("GoW.chd", "GoW")])],
            collections: vec![],
        };
        let r = lib.apply_import(&batch, 2).unwrap();
        assert_eq!((r.added, r.removed, r.reattached), (1, 1, 1));
        let (path, fav, time): (String, bool, i64) = lib
            .conn
            .query_row(
                "SELECT g.path, u.favorite, u.playtime_s FROM games g JOIN game_user u ON u.game_id = g.id",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .unwrap();
        assert_eq!((path.as_str(), fav, time), ("GoW.chd", true, 500));
    }

    fn members(lib: &Library, name: &str) -> Vec<String> {
        let mut v: Vec<String> = lib
            .conn
            .prepare(
                "SELECT g.path FROM collection_games cg JOIN games g ON g.id = cg.game_id \
                 JOIN collections c ON c.id = cg.collection_id WHERE c.name = ?1",
            )
            .unwrap()
            .query_map([name], |r| r.get(0))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        v.sort();
        v
    }

    #[test]
    fn imports_respect_gameunite_collections_pending_writes_and_store_games() {
        let mut lib = Library::open_in_memory().unwrap();
        let col = |name: &str, paths: &[&str]| ImportCollection {
            name: name.into(),
            games: paths
                .iter()
                .map(|p| ("snes".to_string(), p.to_string()))
                .collect(),
        };
        let mut portal = ImportGame::new("steam:400", "Portal", "steam");
        portal.launch_uri = Some("steam://rungameid/400".into());
        let batch = |cols: Vec<ImportCollection>| ImportBatch {
            systems: vec![
                system("snes", vec![game("A.zip", "A"), game("B.zip", "B")]),
                system("pcgames", vec![portal.clone()]),
            ],
            collections: cols,
        };
        lib.apply_import(
            &batch(vec![col("RPG", &["A.zip"]), col("Pending", &["A.zip"])]),
            1,
        )
        .unwrap();
        assert_eq!(
            count(&lib, "SELECT count(*) FROM collections WHERE kind = 'auto'"),
            4,
            "automatic collections come with the schema"
        );

        // Made in GameUnite, a store game added to an ES-DE collection, an edit waiting for ES-DE.
        lib.conn
            .execute_batch(
                "INSERT INTO collections (name, kind, source) VALUES ('Mine', 'custom', 'gameunite');
                 INSERT INTO collection_games (collection_id, game_id, position)
                   SELECT c.id, g.id, 9 FROM collections c, games g WHERE c.name = 'RPG' AND g.path = 'steam:400';
                 INSERT INTO collection_games (collection_id, game_id, position)
                   SELECT c.id, g.id, 1 FROM collections c, games g WHERE c.name = 'Pending' AND g.path = 'B.zip';
                 INSERT INTO esde_dirty_collections (name) VALUES ('Pending');",
            )
            .unwrap();

        lib.apply_import(
            &batch(vec![col("RPG", &["B.zip"]), col("Mine", &["A.zip"])]),
            2,
        )
        .unwrap();
        assert_eq!(
            members(&lib, "RPG"),
            vec!["B.zip", "steam:400"],
            "store game kept"
        );
        assert_eq!(
            members(&lib, "Mine"),
            Vec::<String>::new(),
            "GameUnite's wins"
        );
        assert_eq!(
            members(&lib, "Pending"),
            vec!["A.zip", "B.zip"],
            "absent from ES-DE but waiting to be written: kept as is"
        );
        let order: Vec<String> = lib
            .conn
            .prepare("SELECT name FROM collections WHERE kind = 'custom' ORDER BY sort_order, name")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        assert_eq!(order[0], "RPG", "existing collections keep their place");
    }

    #[test]
    fn collections_follow_the_batch() {
        let mut lib = Library::open_in_memory().unwrap();
        let col = |name: &str, games: &[(&str, &str)]| ImportCollection {
            name: name.into(),
            games: games
                .iter()
                .map(|(s, p)| (s.to_string(), p.to_string()))
                .collect(),
        };
        let batch = ImportBatch {
            systems: vec![system("snes", vec![game("A.zip", "A"), game("B.zip", "B")])],
            collections: vec![
                col(
                    "RPG",
                    &[
                        ("snes", "B.zip"),
                        ("snes", "Missing.zip"),
                        ("snes", "A.zip"),
                    ],
                ),
                col("Old", &[]),
            ],
        };
        lib.apply_import(&batch, 1).unwrap();
        assert_eq!(
            count(&lib, "SELECT count(*) FROM collection_games"),
            2,
            "missing games are skipped"
        );
        let first: String = lib
            .conn
            .query_row(
                "SELECT g.path FROM collection_games cg JOIN games g ON g.id = cg.game_id ORDER BY cg.position LIMIT 1",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(first, "B.zip");

        let batch = ImportBatch {
            collections: vec![col("RPG", &[])],
            ..batch
        };
        lib.apply_import(&batch, 2).unwrap();
        assert_eq!(
            count(
                &lib,
                "SELECT count(*) FROM collections WHERE kind = 'custom'"
            ),
            1,
            "absent custom collections are removed"
        );
    }

    #[test]
    fn systems_absent_from_batch_are_hidden() {
        let mut lib = Library::open_in_memory().unwrap();
        lib.apply_import(
            &ImportBatch {
                systems: vec![
                    system("snes", vec![game("A.zip", "A")]),
                    system("nes", vec![game("B.zip", "B")]),
                ],
                collections: vec![],
            },
            1,
        )
        .unwrap();
        lib.apply_import(
            &ImportBatch {
                systems: vec![system("snes", vec![game("A.zip", "A")])],
                collections: vec![],
            },
            2,
        )
        .unwrap();
        assert_eq!(
            count(&lib, "SELECT hidden FROM systems WHERE id = 'nes'"),
            1
        );
    }

    #[test]
    fn rename_keeps_locked_values_and_dates() {
        let mut lib = Library::open_in_memory().unwrap();
        let batch = ImportBatch {
            systems: vec![system("ps2", vec![game("GoW.iso", "GoW")])],
            collections: vec![],
        };
        lib.apply_import(&batch, 10).unwrap();
        lib.conn
            .execute("UPDATE games SET name = 'Mine', sort_name = 'mine'", [])
            .unwrap();
        lib.conn
            .execute(
                "INSERT INTO game_locks (game_id, field) SELECT id, 'name' FROM games",
                [],
            )
            .unwrap();
        let batch = ImportBatch {
            systems: vec![system("ps2", vec![game("GoW.chd", "GoW")])],
            collections: vec![],
        };
        lib.apply_import(&batch, 20).unwrap();
        let (name, sort, added): (String, String, i64) = lib
            .conn
            .query_row("SELECT name, sort_name, added_at FROM games", [], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?))
            })
            .unwrap();
        assert_eq!((name.as_str(), sort.as_str(), added), ("Mine", "mine", 10));
        assert_eq!(
            count(&lib, "SELECT count(*) FROM game_locks WHERE field = 'name'"),
            1
        );
    }

    #[test]
    fn rename_without_old_user_row_keeps_seed() {
        let mut lib = Library::open_in_memory().unwrap();
        let batch = ImportBatch {
            systems: vec![system("ps2", vec![game("GoW.iso", "GoW")])],
            collections: vec![],
        };
        lib.apply_import(&batch, 1).unwrap();
        let mut g = game("GoW.chd", "GoW");
        g.seed_user = Some(SeedUser {
            favorite: true,
            ..SeedUser::default()
        });
        let batch = ImportBatch {
            systems: vec![system("ps2", vec![g])],
            collections: vec![],
        };
        lib.apply_import(&batch, 2).unwrap();
        assert_eq!(count(&lib, "SELECT favorite FROM game_user"), 1);
    }

    #[test]
    fn absent_games_are_kept_hidden_then_purged() {
        let mut lib = Library::open_in_memory().unwrap();
        let both = ImportBatch {
            systems: vec![system(
                "snes",
                vec![game("Alpha.zip", "Alpha"), game("Bravo.zip", "Bravo")],
            )],
            collections: vec![],
        };
        lib.apply_import(&both, 100).unwrap();
        let bravo = lib.game_id("snes", "Bravo.zip").unwrap().unwrap();
        lib.toggle_favorite(bravo).unwrap();

        let only_alpha = ImportBatch {
            systems: vec![system("snes", vec![game("Alpha.zip", "Alpha")])],
            collections: vec![],
        };
        let r = lib.apply_import(&only_alpha, 200).unwrap();
        assert_eq!(r.removed, 1);
        assert_eq!(
            lib.list_games(&GameQuery::default()).unwrap().len(),
            1,
            "missing games are not listed"
        );
        assert_eq!(
            lib.count_games(&GameQuery {
                include_hidden: true,
                ..GameQuery::default()
            })
            .unwrap(),
            1,
            "not even with hidden games"
        );
        assert!(lib.search("bravo", 0, 10).unwrap().is_empty());
        assert_eq!(lib.systems().unwrap()[0].game_count, 1);

        let r = lib.apply_import(&only_alpha, 300).unwrap();
        assert_eq!(r.removed, 0, "already missing");
        assert_eq!(
            count(
                &lib,
                "SELECT missing_since FROM games WHERE path = 'Bravo.zip'"
            ),
            200
        );

        lib.apply_import(&both, 400).unwrap();
        let favs = lib
            .list_games(&GameQuery {
                favorites_only: true,
                ..GameQuery::default()
            })
            .unwrap();
        assert_eq!(favs.len(), 1, "back with its favorite");
        assert_eq!(favs[0].id, bravo);

        lib.apply_import(&only_alpha, 500).unwrap();
        assert_eq!(lib.purge_missing(400).unwrap(), 0, "missing since 500");
        assert_eq!(lib.purge_missing(501).unwrap(), 1);
        assert_eq!(count(&lib, "SELECT count(*) FROM games"), 1);
        assert_eq!(count(&lib, "SELECT count(*) FROM game_user"), 0);
    }

    #[test]
    fn import_does_not_take_over_other_collections() {
        let mut lib = Library::open_in_memory().unwrap();
        lib.conn
            .execute(
                "INSERT INTO collections (name, kind) VALUES ('Auto', 'auto')",
                [],
            )
            .unwrap();
        let batch = ImportBatch {
            systems: vec![system("snes", vec![game("A.zip", "A")])],
            collections: vec![ImportCollection {
                name: "Auto".into(),
                games: vec![("snes".into(), "A.zip".into())],
            }],
        };
        lib.apply_import(&batch, 1).unwrap();
        assert_eq!(count(&lib, "SELECT count(*) FROM collection_games"), 0);
        assert_eq!(
            count(
                &lib,
                "SELECT count(*) FROM collections WHERE kind = 'auto' AND name = 'Auto'"
            ),
            1
        );
    }
}
