//! A paired host's games in this library: remote rows, or a local row that points at the host.

use crate::import::{follow_names, rebuild_fts, replace_media};
use crate::{sort_name, Library, Result};
use gu_core::MediaKind;
use rusqlite::{params, OptionalExtension, Transaction};
use std::collections::HashSet;
use std::path::PathBuf;

/// One game a host shares, ready to enter this library.
#[derive(Debug, Clone, PartialEq)]
pub struct RemoteGame {
    pub host_id: String,
    /// The host's library row id.
    pub game_id: String,
    pub system: String,
    pub system_name: String,
    pub name: String,
    /// Store key of a PC game, used to find the local copy.
    pub key: Option<String>,
    /// False for an owned PC game the host has not installed.
    pub installed: bool,
    pub playtime_s: u64,
    pub last_played: Option<i64>,
    pub players_max: Option<u8>,
    pub genre: Option<String>,
    pub year: Option<i32>,
    pub description: Option<String>,
    /// Images already downloaded into this client's media folder.
    pub media: Vec<(MediaKind, PathBuf)>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RemoteReport {
    pub added: usize,
    /// Local games that got a remote alternative instead of a duplicate.
    pub merged: usize,
    pub updated: usize,
    /// Remote games of this host that disappeared from its list.
    pub missing: usize,
}

/// Remote games live under this path prefix: `remote/<host>/<game>`.
pub fn remote_path(host: &str, game: &str) -> String {
    format!("remote/{host}/{game}")
}

impl Library {
    /// Adds or updates what `host_id` shares; a local copy is kept and gets the host as an
    /// alternative. Play time and last played are the host's, written on every sync.
    pub fn sync_remote(
        &mut self,
        host_id: &str,
        games: &[RemoteGame],
        now: i64,
    ) -> Result<RemoteReport> {
        let tx = self
            .conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let mut report = RemoteReport::default();
        let mut seen: HashSet<i64> = HashSet::new();
        let mut merged: HashSet<i64> = HashSet::new();
        for g in games {
            ensure_system(&tx, g)?;
            let path = remote_path(host_id, &g.game_id);
            let existing: Option<i64> = tx
                .query_row(
                    "SELECT id FROM games WHERE system_id = ?1 AND path = ?2",
                    params![g.system, path],
                    |r| r.get(0),
                )
                .optional()?;
            if let Some(id) = existing {
                update_remote(&tx, id, host_id, g)?;
                tx.execute(
                    "INSERT INTO game_user (game_id, playtime_s, last_played) VALUES (?1, ?2, ?3) \
                     ON CONFLICT(game_id) DO UPDATE SET playtime_s = excluded.playtime_s, \
                     last_played = excluded.last_played",
                    params![id, g.playtime_s as i64, g.last_played],
                )?;
                replace_media(&tx, id, &g.media)?;
                seen.insert(id);
                report.updated += 1;
                continue;
            }
            if let Some(id) = local_copy(&tx, g)? {
                tx.execute(
                    "UPDATE games SET remote_alt_host = ?2, remote_alt_game = ?3 WHERE id = ?1",
                    params![id, host_id, g.game_id],
                )?;
                merged.insert(id);
                seen.insert(id);
                report.merged += 1;
                continue;
            }
            let id = insert_remote(&tx, host_id, g, &path, now)?;
            tx.execute(
                "INSERT INTO game_user (game_id, playtime_s, last_played) VALUES (?1, ?2, ?3) \
                 ON CONFLICT(game_id) DO UPDATE SET playtime_s = excluded.playtime_s, \
                 last_played = excluded.last_played",
                params![id, g.playtime_s as i64, g.last_played],
            )?;
            replace_media(&tx, id, &g.media)?;
            seen.insert(id);
            report.added += 1;
        }
        report.missing = mark_missing(&tx, host_id, &seen, now)?;
        clear_gone_alts(&tx, host_id, &merged)?;
        follow_names(&tx)?;
        rebuild_fts(&tx)?;
        crate::copies::group(&tx)?;
        tx.commit()?;
        Ok(report)
    }

    /// Takes out of the library what comes from a host that is not in `hosts` any more: its
    /// games go missing (a new pairing brings them back) and local copies lose it as an
    /// alternative. A game that stays under another pairing of the same host takes over what the
    /// player did with the one that leaves. Returns how many games left.
    pub fn keep_remote_hosts(&mut self, hosts: &[String], now: i64) -> Result<usize> {
        let tx = self
            .conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let others = if hosts.is_empty() {
            String::new()
        } else {
            format!(" NOT IN ({})", vec!["?"; hosts.len()].join(", "))
        };
        let gone = |column: &str| {
            if others.is_empty() {
                format!("{column} IS NOT NULL")
            } else {
                format!("{column}{others}")
            }
        };
        let ids = || rusqlite::params_from_iter(hosts.iter());
        hand_over(&tx, &gone("g.remote_host"), hosts)?;
        let left = tx.execute(
            &format!(
                "UPDATE games SET missing_since = {now} WHERE missing_since IS NULL AND {}",
                gone("remote_host")
            ),
            ids(),
        )?;
        let alts = tx.execute(
            &format!(
                "UPDATE games SET remote_alt_host = NULL, remote_alt_game = NULL WHERE {}",
                gone("remote_alt_host")
            ),
            ids(),
        )?;
        if left + alts > 0 {
            rebuild_fts(&tx)?;
            crate::copies::group(&tx)?;
        }
        tx.commit()?;
        Ok(left)
    }
}

/// Favourites, play time, sessions, collections and the hidden mark of the games that match
/// `leaving` go to the same game of the same host under one of `hosts`.
fn hand_over(tx: &Transaction, leaving: &str, hosts: &[String]) -> Result<()> {
    if hosts.is_empty() {
        return Ok(());
    }
    let marks = vec!["?"; hosts.len()].join(", ");
    let pairs: Vec<(i64, i64)> = tx
        .prepare(&format!(
            "SELECT g.id, k.id FROM games g JOIN games k ON k.system_id = g.system_id \
             AND k.remote_game = g.remote_game AND k.sort_name = g.sort_name \
             WHERE g.missing_since IS NULL AND {leaving} \
             AND k.missing_since IS NULL AND k.remote_host IN ({marks})"
        ))?
        .query_map(
            rusqlite::params_from_iter(hosts.iter().chain(hosts.iter())),
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?
        .collect::<rusqlite::Result<_>>()?;
    for (from, to) in pairs {
        tx.execute(
            "INSERT INTO game_user (game_id, favorite, play_count, playtime_s, last_played, \
             emulator_override, disc_choice, play_from) \
             SELECT ?2, favorite, play_count, playtime_s, last_played, emulator_override, disc_choice, play_from \
             FROM game_user WHERE game_id = ?1 \
             ON CONFLICT(game_id) DO UPDATE SET favorite = MAX(favorite, excluded.favorite), \
             play_count = play_count + excluded.play_count, \
             playtime_s = MAX(playtime_s, excluded.playtime_s), \
             last_played = NULLIF(MAX(COALESCE(last_played, 0), COALESCE(excluded.last_played, 0)), 0), \
             emulator_override = COALESCE(emulator_override, excluded.emulator_override), \
             disc_choice = COALESCE(disc_choice, excluded.disc_choice), \
             play_from = COALESCE(play_from, excluded.play_from)",
            params![from, to],
        )?;
        tx.execute(
            "UPDATE play_sessions SET game_id = ?2 WHERE game_id = ?1",
            params![from, to],
        )?;
        tx.execute(
            "INSERT OR IGNORE INTO collection_games (collection_id, game_id, position) \
             SELECT collection_id, ?2, position FROM collection_games WHERE game_id = ?1",
            params![from, to],
        )?;
        tx.execute(
            "UPDATE games SET hidden = 1 WHERE id = ?2 \
             AND (SELECT hidden FROM games WHERE id = ?1) = 1",
            params![from, to],
        )?;
        // Counted once: the game that leaves may come back.
        tx.execute("DELETE FROM game_user WHERE game_id = ?1", params![from])?;
    }
    Ok(())
}

fn ensure_system(tx: &Transaction, g: &RemoteGame) -> Result<()> {
    tx.execute(
        "INSERT INTO systems (id, name, full_name, rom_dir, extensions, platform_ids, sort_order, hidden) \
         VALUES (?1, ?2, ?2, '', '', '', 999, 0) ON CONFLICT(id) DO NOTHING",
        params![g.system, g.system_name],
    )?;
    Ok(())
}

fn update_remote(tx: &Transaction, id: i64, host_id: &str, g: &RemoteGame) -> Result<()> {
    tx.execute(
        "UPDATE games SET name = ?2, sort_name = ?3, description = COALESCE(?4, description), \
         genre = COALESCE(?5, genre), players_max = COALESCE(?6, players_max), \
         release_date = COALESCE(?7, release_date), installed = ?8, source = 'remote', remote_host = ?9, remote_game = ?10, \
         store_key = ?11, missing_since = NULL WHERE id = ?1",
        params![
            id,
            g.name,
            sort_name(&g.name),
            g.description,
            g.genre,
            g.players_max,
            g.year.map(|y| y.to_string()),
            g.installed,
            host_id,
            g.game_id,
            g.key
        ],
    )?;
    Ok(())
}

fn insert_remote(
    tx: &Transaction,
    host_id: &str,
    g: &RemoteGame,
    path: &str,
    now: i64,
) -> Result<i64> {
    tx.execute(
        "INSERT INTO games (system_id, path, name, sort_name, description, genre, players_max, \
         release_date, installed, source, root_id, remote_host, remote_game, added_at, updated_at, store_key) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 'remote', 'remote', ?10, ?11, ?12, ?12, ?13)",
        params![
            g.system,
            path,
            g.name,
            sort_name(&g.name),
            g.description,
            g.genre,
            g.players_max,
            g.year.map(|y| y.to_string()),
            g.installed,
            host_id,
            g.game_id,
            now,
            g.key
        ],
    )?;
    Ok(tx.last_insert_rowid())
}

/// A local game that is the same one: the store key for PC games, the folded name otherwise.
fn local_copy(tx: &Transaction, g: &RemoteGame) -> Result<Option<i64>> {
    let id = if g.system == "pcgames" {
        match &g.key {
            Some(key) => tx
                .query_row(
                    "SELECT id FROM games WHERE system_id = ?1 AND path = ?2 AND remote_host IS NULL",
                    params![g.system, key],
                    |r| r.get(0),
                )
                .optional()?,
            None => None,
        }
    } else {
        tx.query_row(
            "SELECT id FROM games WHERE system_id = ?1 AND sort_name = ?2 AND remote_host IS NULL \
             ORDER BY id LIMIT 1",
            params![g.system, sort_name(&g.name)],
            |r| r.get(0),
        )
        .optional()?
    };
    Ok(id)
}

fn mark_missing(tx: &Transaction, host_id: &str, seen: &HashSet<i64>, now: i64) -> Result<usize> {
    let mut sql = String::from(
        "UPDATE games SET missing_since = ?2 WHERE remote_host = ?1 AND missing_since IS NULL",
    );
    let mut args: Vec<i64> = Vec::new();
    if !seen.is_empty() {
        sql.push_str(&format!(
            " AND id NOT IN ({})",
            vec!["?"; seen.len()].join(", ")
        ));
        args.extend(seen.iter().copied());
    }
    let mut values: Vec<Box<dyn rusqlite::ToSql>> = Vec::with_capacity(args.len() + 2);
    values.push(Box::new(host_id.to_string()));
    values.push(Box::new(now));
    values.extend(
        args.into_iter()
            .map(|id| Box::new(id) as Box<dyn rusqlite::ToSql>),
    );
    let refs: Vec<&dyn rusqlite::ToSql> = values.iter().map(|v| v.as_ref()).collect();
    Ok(tx.execute(&sql, refs.as_slice())?)
}

fn clear_gone_alts(tx: &Transaction, host_id: &str, merged: &HashSet<i64>) -> Result<()> {
    let mut sql = String::from("UPDATE games SET remote_alt_host = NULL, remote_alt_game = NULL WHERE remote_alt_host = ?1");
    let mut args: Vec<i64> = Vec::new();
    if !merged.is_empty() {
        sql.push_str(&format!(
            " AND id NOT IN ({})",
            vec!["?"; merged.len()].join(", ")
        ));
        args.extend(merged.iter().copied());
    }
    let mut values: Vec<Box<dyn rusqlite::ToSql>> = Vec::with_capacity(args.len() + 1);
    values.push(Box::new(host_id.to_string()));
    values.extend(
        args.into_iter()
            .map(|id| Box::new(id) as Box<dyn rusqlite::ToSql>),
    );
    let refs: Vec<&dyn rusqlite::ToSql> = values.iter().map(|v| v.as_ref()).collect();
    tx.execute(&sql, refs.as_slice())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{GameQuery, ImportBatch, ImportGame, ImportSystem};
    use gu_core::SystemInfo;

    fn info(id: &str) -> SystemInfo {
        SystemInfo {
            id: id.into(),
            name: id.to_uppercase(),
            full_name: id.into(),
            manufacturer: None,
            year: None,
            rom_dir: PathBuf::new(),
            extensions: vec![],
            platform_ids: vec![],
            sort_order: 0,
            hidden: false,
        }
    }

    fn lib_with(games: &[(&str, &str, &str)]) -> Library {
        let mut lib = Library::open_in_memory().unwrap();
        let mut systems: Vec<ImportSystem> = Vec::new();
        for (system, path, name) in games {
            let game = ImportGame::new(*path, *name, "esde");
            match systems.iter_mut().find(|s| s.info.id == *system) {
                Some(s) => s.games.push(game),
                None => systems.push(ImportSystem {
                    info: info(system),
                    alt_emulator: None,
                    games: vec![game],
                }),
            }
        }
        lib.apply_import(
            &ImportBatch {
                systems,
                collections: Vec::new(),
            },
            1,
        )
        .unwrap();
        lib
    }

    fn remote(host: &str, game: &str, system: &str, name: &str) -> RemoteGame {
        RemoteGame {
            host_id: host.into(),
            game_id: game.into(),
            system: system.into(),
            system_name: system.to_uppercase(),
            name: name.into(),
            key: None,
            installed: true,
            playtime_s: 0,
            last_played: None,
            players_max: None,
            genre: None,
            year: None,
            description: None,
            media: Vec::new(),
        }
    }

    #[test]
    fn a_host_game_becomes_a_remote_row_with_its_images() {
        let mut lib = Library::open_in_memory().unwrap();
        let mut game = remote("host-a", "7", "ps3", "Demon's Souls");
        game.playtime_s = 120;
        game.last_played = Some(1000);
        game.media = vec![(MediaKind::Cover, PathBuf::from("media/remote/7.png"))];
        let report = lib.sync_remote("host-a", &[game.clone()], 2000).unwrap();
        assert_eq!(report.added, 1);
        let summary = lib
            .list_games(&GameQuery {
                system: Some("ps3".into()),
                ..GameQuery::default()
            })
            .unwrap()
            .remove(0);
        assert_eq!(summary.key, remote_path("host-a", "7"));
        assert_eq!(summary.remote_host.as_deref(), Some("host-a"));
        assert_eq!(summary.remote_game.as_deref(), Some("7"));
        assert_eq!(summary.playtime_s, 120);
        assert_eq!(summary.last_played, Some(1000));
        let detail = lib.game(summary.id).unwrap().unwrap();
        assert_eq!(detail.remote.unwrap().game, "7");
        assert!(lib
            .media_path(summary.id, MediaKind::Cover)
            .unwrap()
            .is_some());
    }

    #[test]
    fn games_of_a_forgotten_host_leave_and_come_back_with_it() {
        let mut lib = lib_with(&[("ps3", "Local.zip", "Local"), ("ps3", "Both.zip", "Both")]);
        let shared = |host: &str| {
            [
                remote(host, "1", "ps3", "Remote"),
                remote(host, "2", "ps3", "Both"),
            ]
        };
        let names = |lib: &Library| {
            let games = lib.list_games(&GameQuery::default()).unwrap();
            let mut names: Vec<String> = games.iter().map(|g| g.name.clone()).collect();
            names.sort();
            names
        };
        lib.sync_remote("old", &shared("old"), 1).unwrap();
        lib.sync_remote("new", &shared("new"), 2).unwrap();
        // The same game on two PCs is one entry (D50), with both on its page.
        assert_eq!(names(&lib), ["Both", "Local", "Remote"]);
        let every = GameQuery {
            every_copy: true,
            ..GameQuery::default()
        };
        assert_eq!(lib.count_games(&every).unwrap(), 4);

        assert_eq!(lib.keep_remote_hosts(&["new".into()], 3).unwrap(), 1);
        assert_eq!(names(&lib), ["Both", "Local", "Remote"]);
        assert_eq!(lib.keep_remote_hosts(&["new".into()], 4).unwrap(), 0);
        let alt = |lib: &Library| {
            let games = lib.list_games(&GameQuery::default()).unwrap();
            let both = games.iter().find(|g| g.name == "Both").unwrap();
            both.remote_alt_host.clone()
        };
        assert_eq!(alt(&lib).as_deref(), Some("new"));

        assert_eq!(lib.keep_remote_hosts(&[], 5).unwrap(), 1);
        assert_eq!(names(&lib), ["Both", "Local"], "local games stay");
        assert_eq!(alt(&lib), None);

        lib.sync_remote("new", &shared("new"), 6).unwrap();
        assert_eq!(names(&lib), ["Both", "Local", "Remote"]);
    }

    #[test]
    fn what_the_player_did_with_a_game_listed_twice_goes_to_the_one_that_stays() {
        let mut lib = Library::open_in_memory().unwrap();
        let shared = |host: &str| {
            let mut played = remote(host, "1", "ps3", "Played");
            played.playtime_s = 120;
            played.last_played = Some(50);
            [
                played,
                remote(host, "2", "ps3", "Other"),
                // Same number as another PC's game, but not the same game.
                remote(host, "3", "ps3", if host == "pc-b" { "B" } else { "A" }),
            ]
        };
        lib.sync_remote("stays", &shared("stays"), 1).unwrap();
        lib.sync_remote("leaves", &shared("leaves"), 1).unwrap();
        lib.sync_remote("pc-b", &shared("pc-b")[2..], 1).unwrap();
        let id = |lib: &Library, host: &str, game: &str| -> i64 {
            lib.conn
                .query_row(
                    "SELECT id FROM games WHERE remote_host = ?1 AND remote_game = ?2",
                    params![host, game],
                    |r| r.get(0),
                )
                .unwrap()
        };
        let (stays, leaves) = (id(&lib, "stays", "1"), id(&lib, "leaves", "1"));
        let only_a = id(&lib, "leaves", "3");
        lib.conn
            .execute_batch(&format!(
                "UPDATE game_user SET favorite = 1, play_count = 2, playtime_s = 300, \
                 last_played = 90 WHERE game_id = {leaves}; \
                 UPDATE game_user SET play_count = 1 WHERE game_id = {stays}; \
                 UPDATE game_user SET favorite = 1 WHERE game_id = {only_a}; \
                 INSERT INTO play_sessions (game_id, started_at) VALUES ({leaves}, 80); \
                 INSERT INTO collections (id, name, kind) VALUES (900, 'Mine', 'custom'); \
                 INSERT INTO collection_games (collection_id, game_id, position) \
                 VALUES (900, {leaves}, 4);"
            ))
            .unwrap();

        let hosts = ["stays".to_string(), "pc-b".to_string()];
        assert_eq!(lib.keep_remote_hosts(&hosts, 100).unwrap(), 3);
        let user = |lib: &Library, id: i64| -> (i64, i64, i64, Option<i64>) {
            lib.conn
                .query_row(
                    "SELECT favorite, play_count, playtime_s, last_played FROM game_user \
                     WHERE game_id = ?1",
                    [id],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
                )
                .unwrap()
        };
        assert_eq!(user(&lib, stays), (1, 3, 300, Some(90)));
        let count = |lib: &Library, table: &str| -> i64 {
            lib.conn
                .query_row(
                    &format!("SELECT COUNT(*) FROM {table} WHERE game_id = {stays}"),
                    [],
                    |r| r.get(0),
                )
                .unwrap()
        };
        assert_eq!(count(&lib, "play_sessions"), 1);
        assert_eq!(count(&lib, "collection_games"), 1);
        assert_eq!(user(&lib, id(&lib, "stays", "3")).0, 1);
        let b = id(&lib, "pc-b", "3");
        assert_eq!(user(&lib, b).0, 0, "another PC's game");

        // Every sync cleans up: nothing is counted twice.
        assert_eq!(lib.keep_remote_hosts(&hosts, 101).unwrap(), 0);
        assert_eq!(user(&lib, stays), (1, 3, 300, Some(90)));
    }

    #[test]
    fn a_local_pc_game_with_the_same_store_key_is_not_duplicated() {
        let mut lib = lib_with(&[("pcgames", "steam:7", "Portal")]);
        let mut game = remote("host-a", "77", "pcgames", "Portal");
        game.key = Some("steam:7".into());
        game.installed = false;
        let report = lib.sync_remote("host-a", &[game], 2).unwrap();
        assert_eq!(report.added, 0);
        assert_eq!(report.merged, 1);
        let games = lib
            .list_games(&GameQuery {
                system: Some("pcgames".into()),
                ..GameQuery::default()
            })
            .unwrap();
        assert_eq!(games.len(), 1);
        assert_eq!(games[0].remote_alt_host.as_deref(), Some("host-a"));
        assert!(
            games[0].installed,
            "the local copy keeps its own installed state"
        );
        assert!(lib.game(games[0].id).unwrap().unwrap().remote.unwrap().alt);
    }

    #[test]
    fn a_remote_pc_game_keeps_its_not_installed_state_and_a_sync_updates_it() {
        let mut lib = Library::open_in_memory().unwrap();
        let mut game = remote("host-a", "7", "pcgames", "Owned");
        game.key = Some("steam:7".into());
        game.installed = false;
        lib.sync_remote("host-a", std::slice::from_ref(&game), 2)
            .unwrap();
        let summary = lib
            .list_games(&GameQuery {
                system: Some("pcgames".into()),
                ..GameQuery::default()
            })
            .unwrap()
            .remove(0);
        assert!(!summary.installed);
        assert_eq!(summary.remote_game.as_deref(), Some("7"));
        game.installed = true;
        lib.sync_remote("host-a", &[game], 3).unwrap();
        let summary = lib
            .list_games(&GameQuery {
                system: Some("pcgames".into()),
                ..GameQuery::default()
            })
            .unwrap()
            .remove(0);
        assert!(summary.installed);
    }

    #[test]
    fn a_console_game_with_the_same_folded_name_is_merged() {
        let mut lib = lib_with(&[("ps3", "Demon's Souls.zip", "Demon's Souls")]);
        let report = lib
            .sync_remote(
                "host-a",
                &[remote("host-a", "9", "ps3", "Demon's Souls")],
                2,
            )
            .unwrap();
        assert_eq!(report.merged, 1);
        assert_eq!(
            lib.list_games(&GameQuery::default()).unwrap()[0]
                .remote_alt_host
                .as_deref(),
            Some("host-a")
        );
    }

    #[test]
    fn a_game_removed_from_the_host_becomes_missing_and_play_time_is_replaced() {
        let mut lib = Library::open_in_memory().unwrap();
        let game = remote("host-a", "7", "ps3", "A");
        lib.sync_remote("host-a", std::slice::from_ref(&game), 2)
            .unwrap();
        let id = lib.list_games(&GameQuery::default()).unwrap()[0].id;
        let mut played = game.clone();
        played.playtime_s = 300;
        lib.sync_remote("host-a", &[played.clone()], 3).unwrap();
        assert_eq!(lib.summary(id).unwrap().unwrap().playtime_s, 300);
        played.playtime_s = 500;
        lib.sync_remote("host-a", &[played], 4).unwrap();
        assert_eq!(
            lib.summary(id).unwrap().unwrap().playtime_s,
            500,
            "replaced, not summed"
        );
        let report = lib.sync_remote("host-a", &[], 5).unwrap();
        assert_eq!(report.missing, 1);
        assert!(lib.list_games(&GameQuery::default()).unwrap().is_empty());
        assert!(
            lib.summary(id).unwrap().is_some(),
            "the row stays, hidden as missing"
        );
    }

    #[test]
    fn the_store_key_is_stored_on_insert_and_update() {
        let mut lib = Library::open_in_memory().unwrap();
        let mut game = remote("host-a", "9", "pcgames", "Portal");
        game.key = Some("steam:400".into());
        lib.sync_remote("host-a", &[game.clone()], 1).unwrap();
        let id = lib
            .game_id("pcgames", &remote_path("host-a", "9"))
            .unwrap()
            .unwrap();
        let key = |lib: &Library| lib.game(id).unwrap().unwrap().store_key;
        assert_eq!(key(&lib).as_deref(), Some("steam:400"));
        assert_eq!(
            lib.launch_prefs(id).unwrap().unwrap().store_key.as_deref(),
            Some("steam:400")
        );
        game.key = Some("steam:401".into());
        lib.sync_remote("host-a", &[game], 2).unwrap();
        assert_eq!(key(&lib).as_deref(), Some("steam:401"));
    }

    #[test]
    fn an_import_leaves_the_games_and_systems_of_a_host_alone() {
        let mut lib = lib_with(&[("snes", "a.zip", "A")]);
        let games = [
            remote("host-a", "1", "snes", "On the host"),
            remote("host-a", "2", "ps3", "Demon's Souls"),
        ];
        lib.sync_remote("host-a", &games, 2).unwrap();
        // As left by an import that hid the systems without local games.
        lib.conn
            .execute("UPDATE systems SET hidden = 1 WHERE id = 'ps3'", [])
            .unwrap();
        // The host is asleep: the import runs and no sync follows.
        let batch = ImportBatch {
            systems: vec![ImportSystem {
                info: info("snes"),
                alt_emulator: None,
                games: vec![ImportGame::new("a.zip", "A", "esde")],
            }],
            collections: Vec::new(),
        };
        let report = lib.apply_import(&batch, 3).unwrap();
        assert_eq!(report.removed, 0);
        let mut shown: Vec<(String, i64, bool)> = lib
            .all_systems()
            .unwrap()
            .into_iter()
            .map(|s| (s.id, s.game_count, s.hidden))
            .collect();
        shown.sort();
        assert_eq!(
            shown,
            [
                ("ps3".to_string(), 1, false),
                ("snes".to_string(), 2, false)
            ]
        );
        // A console hidden in the settings stays so after a sync.
        lib.apply_system_prefs(&["ps3".into()], &[]).unwrap();
        lib.sync_remote("host-a", &games, 4).unwrap();
        assert!(lib
            .all_systems()
            .unwrap()
            .iter()
            .any(|s| s.id == "ps3" && s.hidden));
    }

    #[test]
    fn a_local_pc_row_uses_its_path_as_store_key() {
        let lib = lib_with(&[("pcgames", "steam:7", "Portal"), ("ps3", "a.iso", "A")]);
        let id = lib.game_id("pcgames", "steam:7").unwrap().unwrap();
        let p = lib.launch_prefs(id).unwrap().unwrap();
        assert_eq!(p.store_key.as_deref(), Some("steam:7"));
        let id = lib.game_id("ps3", "a.iso").unwrap().unwrap();
        assert_eq!(lib.launch_prefs(id).unwrap().unwrap().store_key, None);
    }
}
