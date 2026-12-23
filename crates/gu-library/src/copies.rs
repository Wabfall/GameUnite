//! One entry per game (D50): the copies of a game (its regions, its stores, a PC of the house)
//! stay rows of their own, and the lists show one of them, which stands for all.

use crate::query::RemoteRef;
use crate::{Library, Result};
use gu_core::title::{copy_key, stem, tags};
use gu_core::GameId;
use rusqlite::{params, Transaction};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use ts_rs::TS;

/// A copy of a game, among those that share its entry.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct GameCopy {
    #[ts(type = "number")]
    pub id: GameId,
    /// What tells it apart (`USA`, `Rev 1`, `ISO`); empty for a store's game, which has its store.
    pub label: String,
    pub installed: bool,
    pub remote: Option<RemoteRef>,
    pub store_key: Option<String>,
    /// Where the player starts it (`local`, `remote`), when they chose.
    #[ts(type = "\"local\" | \"remote\" | null")]
    pub play_from: Option<String>,
    /// App that can run it on this device (`GameNative`); filled by the app, Android only.
    pub local_runner: Option<String>,
}

/// `Prey (2006)` → `2006`.
fn year_tag(name: &str) -> Option<&str> {
    tags(name).into_iter().find(|t| {
        t.len() == 4
            && t.bytes().all(|b| b.is_ascii_digit())
            && (t.starts_with("19") || t.starts_with("20"))
    })
}

/// What its copies share: the console and the title, without the region or version. A year is part
/// of the title: `Prey (2006)` and `Prey (2017)` are two games.
fn group_key(system: &str, name: &str) -> String {
    let system = if system == "windows" {
        "pcgames"
    } else {
        system
    };
    let year = year_tag(name).unwrap_or("");
    format!("{system}\n{}\n{year}", copy_key(name))
}

/// `Zelda (USA)` → `Zelda`: the name of a game that has several copies.
pub(crate) fn shared_name(name: &str) -> &str {
    match name.rfind(" (") {
        Some(i) if i > 0 && name.ends_with(')') && year_tag(name).is_none() => name[..i].trim_end(),
        _ => name,
    }
}

struct Row {
    id: i64,
    key: String,
    present: bool,
    /// What makes it the one shown, the greatest first.
    rank: (i64, bool, bool, bool, i64, i64, std::cmp::Reverse<i64>),
    copy_of: Option<i64>,
}

/// Works out again which copy stands for each game. Cheap (one read, and only what changed is
/// written), so it follows every change of name, presence or choice.
pub(crate) fn group(tx: &Transaction) -> Result<()> {
    let rows: Vec<Row> = tx
        .prepare_cached(
            "SELECT g.id, g.system_id, g.name, g.hidden, g.missing_since IS NULL, \
             COALESCE(u.chosen_at, 0), g.kid_friendly, g.installed, g.remote_host IS NULL, \
             COALESCE(u.last_played, 0), COALESCE(u.play_count, 0), g.copy_of \
             FROM games g LEFT JOIN game_user u ON u.game_id = g.id",
        )?
        .query_map([], |r| {
            let (id, system, name): (i64, String, String) = (r.get(0)?, r.get(1)?, r.get(2)?);
            let hidden: bool = r.get(3)?;
            Ok(Row {
                id,
                // Hidden games keep to themselves: the lists that show them have one entry too.
                key: format!("{}\n{hidden}", group_key(&system, &name)),
                present: r.get(4)?,
                rank: (
                    r.get(5)?,
                    r.get(6)?,
                    r.get(7)?,
                    r.get(8)?,
                    r.get(9)?,
                    r.get(10)?,
                    std::cmp::Reverse(id),
                ),
                copy_of: r.get(11)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    let mut shown: HashMap<&str, &Row> = HashMap::new();
    for r in rows.iter().filter(|r| r.present) {
        let best = shown.entry(&r.key).or_insert(r);
        if r.rank > best.rank {
            *best = r;
        }
    }
    let mut set = tx.prepare_cached("UPDATE games SET copy_of = ?2 WHERE id = ?1")?;
    for r in &rows {
        // A copy that is gone still counts for its game until it is purged.
        let lead = shown
            .get(r.key.as_str())
            .map(|s| s.id)
            .filter(|&id| id != r.id);
        if lead != r.copy_of {
            set.execute(params![r.id, lead])?;
        }
    }
    Ok(())
}

/// What tells each of these files apart: the first tag the others do not have too, else the file type.
fn labels(paths: &[&str]) -> Vec<String> {
    let all: Vec<Vec<&str>> = paths
        .iter()
        .map(|p| {
            tags(stem(p))
                .into_iter()
                .filter(|t| !t.is_empty())
                .collect()
        })
        .collect();
    let mut used: HashSet<String> = HashSet::new();
    paths
        .iter()
        .zip(&all)
        .map(|(path, own)| {
            let ext = path.rsplit('.').next().unwrap_or("").to_uppercase();
            let shared = |t: &&&str| all.iter().all(|o| o.iter().any(|x| x == *t));
            let label = own
                .iter()
                .filter(|t| !shared(t))
                .chain(own.iter().filter(shared))
                .map(|t| t.to_string())
                .chain([ext])
                .find(|t| !used.contains(t))
                .unwrap_or_default();
            used.insert(label.clone());
            label
        })
        .collect()
}

impl Library {
    pub fn group_copies(&mut self) -> Result<()> {
        let tx = self
            .conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        group(&tx)?;
        tx.commit()?;
        Ok(())
    }

    /// The entry that stands for a game in the lists: itself, or the copy shown.
    pub fn shown_copy(&self, id: GameId) -> Result<GameId> {
        use rusqlite::OptionalExtension;
        Ok(self
            .conn
            .query_row(
                "SELECT COALESCE(copy_of, id) FROM games WHERE id = ?1",
                [id],
                |r| r.get(0),
            )
            .optional()?
            .unwrap_or(id))
    }

    /// This copy is the one its game shows and starts.
    pub fn choose_copy(&mut self, id: GameId, now: i64) -> Result<()> {
        let tx = self
            .conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        tx.execute(
            "INSERT INTO game_user (game_id, chosen_at) VALUES (?1, ?2) \
             ON CONFLICT(game_id) DO UPDATE SET chosen_at = MAX(excluded.chosen_at, \
             1 + (SELECT COALESCE(MAX(chosen_at), 0) FROM game_user))",
            params![id, now],
        )?;
        group(&tx)?;
        tx.commit()?;
        Ok(())
    }

    /// The copies of a game, itself included; empty when it is the only one.
    pub fn copies(&self, id: GameId) -> Result<Vec<GameCopy>> {
        let lead = self.shown_copy(id)?;
        let mut rows: Vec<(String, GameCopy)> = self
            .conn
            .prepare_cached(
                "SELECT g.id, g.path, g.installed, g.remote_host, g.remote_game, g.remote_alt_host, \
                 g.remote_alt_game, CASE WHEN g.system_id = 'pcgames' AND g.remote_host IS NULL \
                 THEN g.path ELSE g.store_key END, u.play_from, g.name \
                 FROM games g LEFT JOIN game_user u ON u.game_id = g.id \
                 WHERE (g.id = ?1 OR g.copy_of = ?1) AND g.missing_since IS NULL \
                 ORDER BY g.remote_host IS NOT NULL, g.installed DESC, g.sort_name, g.id",
            )?
            .query_map([lead], |r| {
                let path: String = r.get(1)?;
                let remote: Option<String> = r.get(3)?;
                // A PC's game has no file name here: its name says its region.
                let file = if remote.is_some() { r.get(9)? } else { path };
                Ok((
                    file,
                    GameCopy {
                        id: r.get(0)?,
                        label: String::new(),
                        installed: r.get(2)?,
                        remote: crate::query::remote_ref(remote, r.get(4)?, r.get(5)?, r.get(6)?),
                        store_key: r.get(7)?,
                        play_from: r.get(8)?,
                        local_runner: None,
                    },
                ))
            })?
            .collect::<rusqlite::Result<_>>()?;
        if rows.len() < 2 {
            return Ok(Vec::new());
        }
        // Told apart from the others in the same place: the same region can be here and there.
        for there in [false, true] {
            let is = |c: &GameCopy| c.remote.as_ref().is_some_and(|r| !r.alt) == there;
            let (at, paths): (Vec<usize>, Vec<String>) = rows
                .iter()
                .enumerate()
                .filter(|(_, (_, c))| is(c) && c.store_key.is_none())
                .map(|(i, (p, _))| (i, p.clone()))
                .unzip();
            let paths: Vec<&str> = paths.iter().map(String::as_str).collect();
            for (i, label) in at.into_iter().zip(labels(&paths)) {
                rows[i].1.label = label;
            }
        }
        Ok(rows.into_iter().map(|(_, c)| c).collect())
    }

    /// Every copy of a game, itself first when alone.
    pub(crate) fn copy_ids(&self, id: GameId) -> Result<Vec<GameId>> {
        let lead = self.shown_copy(id)?;
        Ok(self
            .conn
            .prepare_cached("SELECT id FROM games WHERE id = ?1 OR copy_of = ?1")?
            .query_map([lead], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::remote::RemoteGame;
    use crate::{GameQuery, ImportBatch, ImportGame, ImportSystem, Restriction};
    use gu_core::SystemInfo;
    use std::path::PathBuf;

    fn system(id: &str, games: Vec<ImportGame>) -> ImportSystem {
        ImportSystem {
            info: SystemInfo {
                id: id.into(),
                name: id.into(),
                full_name: id.into(),
                manufacturer: None,
                year: None,
                rom_dir: PathBuf::from("D:/roms").join(id),
                extensions: vec![],
                platform_ids: vec![],
                sort_order: 0,
                hidden: false,
            },
            alt_emulator: None,
            games,
        }
    }

    fn library(systems: Vec<ImportSystem>) -> Library {
        let mut lib = Library::open_in_memory().unwrap();
        import(&mut lib, systems, 1);
        lib
    }

    fn import(lib: &mut Library, systems: Vec<ImportSystem>, now: i64) {
        let batch = ImportBatch {
            systems,
            collections: vec![],
        };
        lib.apply_import(&batch, now).unwrap();
    }

    fn zelda() -> Vec<ImportGame> {
        vec![
            ImportGame::new("Zelda (Europe).sfc", "Zelda (Europe)", "gameunite"),
            ImportGame::new("Zelda (USA).sfc", "Zelda (USA)", "gameunite"),
            ImportGame::new("Tetris.sfc", "Tetris", "gameunite"),
        ]
    }

    fn names(lib: &Library, q: GameQuery) -> Vec<String> {
        let mut n: Vec<String> = lib
            .list_games(&q)
            .unwrap()
            .into_iter()
            .map(|g| g.name)
            .collect();
        n.sort();
        n
    }

    fn id(lib: &Library, path: &str) -> GameId {
        lib.game_id("snes", path).unwrap().unwrap()
    }

    #[test]
    fn the_copies_of_a_game_are_one_entry() {
        let lib = library(vec![system("snes", zelda())]);
        assert_eq!(names(&lib, GameQuery::default()), ["Tetris", "Zelda"]);
        assert_eq!(lib.count_games(&GameQuery::default()).unwrap(), 2);
        assert_eq!(lib.systems().unwrap()[0].game_count, 2);
        assert_eq!(lib.search("zelda", 0, 10).unwrap().len(), 1);
        let every = GameQuery {
            every_copy: true,
            ..GameQuery::default()
        };
        assert_eq!(lib.count_games(&every).unwrap(), 3);
        let labels: Vec<String> = lib
            .copies(id(&lib, "Zelda (USA).sfc"))
            .unwrap()
            .into_iter()
            .map(|c| c.label)
            .collect();
        assert_eq!(labels, ["Europe", "USA"]);
        assert!(lib.copies(id(&lib, "Tetris.sfc")).unwrap().is_empty());
    }

    #[test]
    fn two_games_with_a_year_or_another_console_stay_two() {
        let pc = |key: &str, name: &str| ImportGame::new(key, name, "steam");
        let lib = library(vec![
            system("snes", zelda()),
            system(
                "gb",
                vec![ImportGame::new("Tetris.gb", "Tetris", "gameunite")],
            ),
            system(
                "pcgames",
                vec![
                    pc("steam:3970", "Prey (2006)"),
                    pc("steam:480490", "Prey (2017)"),
                    pc("epic:prey", "Prey (2017)"),
                ],
            ),
        ]);
        assert_eq!(
            names(&lib, GameQuery::default()),
            ["Prey (2006)", "Prey (2017)", "Tetris", "Tetris", "Zelda"]
        );
    }

    #[test]
    fn the_copy_chosen_is_the_one_shown_and_what_was_done_is_shared() {
        let mut lib = library(vec![system("snes", zelda())]);
        let (eu, us) = (id(&lib, "Zelda (Europe).sfc"), id(&lib, "Zelda (USA).sfc"));
        assert_eq!(lib.shown_copy(us).unwrap(), eu);
        let s = lib.session_start(eu, None, 100).unwrap();
        lib.session_end(s, 160, Some(0), true).unwrap();
        lib.toggle_favorite(eu).unwrap();
        let couch = lib.create_collection("Couch").unwrap();
        lib.set_in_collection(couch, eu, true).unwrap();

        lib.choose_copy(us, 200).unwrap();
        assert_eq!(lib.shown_copy(eu).unwrap(), us);
        let s = lib.session_start(us, None, 300).unwrap();
        lib.session_end(s, 330, Some(0), true).unwrap();
        let g = lib.summary(us).unwrap().unwrap();
        assert_eq!(
            (g.name.as_str(), g.favorite, g.playtime_s, g.play_count),
            ("Zelda", true, 90, 2)
        );
        // Asked for by its own id, the copy left aside says the same.
        let g = lib.summary(eu).unwrap().unwrap();
        assert_eq!((g.favorite, g.playtime_s, g.play_count), (true, 90, 2));
        let in_couch = GameQuery {
            collection: Some(couch),
            ..GameQuery::default()
        };
        assert_eq!(lib.list_games(&in_couch).unwrap()[0].id, us);
        assert_eq!(lib.game(us).unwrap().unwrap().collections.len(), 1);

        // Undone from the entry shown, it is undone for all.
        assert!(!lib.toggle_favorite(us).unwrap());
        assert!(!lib.summary(us).unwrap().unwrap().favorite);
        lib.set_in_collection(couch, us, false).unwrap();
        assert_eq!(lib.count_games(&in_couch).unwrap(), 0);
        // The last choice wins, whatever the clock says.
        lib.choose_copy(eu, 10).unwrap();
        assert_eq!(lib.shown_copy(us).unwrap(), eu);
    }

    #[test]
    fn a_copy_that_goes_leaves_its_place_to_the_other() {
        let mut lib = library(vec![system("snes", zelda())]);
        let (eu, us) = (id(&lib, "Zelda (Europe).sfc"), id(&lib, "Zelda (USA).sfc"));
        let s = lib.session_start(eu, None, 100).unwrap();
        lib.session_end(s, 160, Some(0), true).unwrap();
        import(&mut lib, vec![system("snes", zelda()[1..].to_vec())], 2);
        let g = lib.summary(us).unwrap().unwrap();
        // Alone again, it says its region; what was played is still there.
        assert_eq!((g.name.as_str(), g.playtime_s), ("Zelda (USA)", 60));
        assert!(lib.copies(us).unwrap().is_empty());
        assert_eq!(names(&lib, GameQuery::default()), ["Tetris", "Zelda (USA)"]);
    }

    #[test]
    fn hiding_a_game_hides_all_its_copies() {
        let mut lib = library(vec![system("snes", zelda())]);
        let eu = id(&lib, "Zelda (Europe).sfc");
        lib.set_hidden(eu, true).unwrap();
        assert_eq!(names(&lib, GameQuery::default()), ["Tetris"]);
        lib.set_restriction(Restriction {
            show_hidden_games: true,
            ..Restriction::default()
        });
        assert_eq!(names(&lib, GameQuery::default()), ["Tetris", "Zelda"]);
        lib.set_hidden(eu, false).unwrap();
        lib.set_restriction(Restriction::default());
        assert_eq!(names(&lib, GameQuery::default()), ["Tetris", "Zelda"]);
    }

    #[test]
    fn a_rom_of_a_pc_joins_the_one_here() {
        let mut lib = library(vec![system("snes", zelda())]);
        let there = RemoteGame {
            host_id: "pc".into(),
            game_id: "7".into(),
            system: "snes".into(),
            system_name: "snes".into(),
            name: "Zelda (Japan)".into(),
            key: None,
            installed: true,
            playtime_s: 0,
            last_played: None,
            players_max: None,
            genre: None,
            year: None,
            description: None,
            media: vec![],
        };
        lib.sync_remote("pc", &[there], 5).unwrap();
        assert_eq!(names(&lib, GameQuery::default()), ["Tetris", "Zelda"]);
        let copies = lib.copies(id(&lib, "Zelda (USA).sfc")).unwrap();
        assert_eq!(copies.len(), 3);
        // This device first.
        assert_eq!(copies[2].remote.as_ref().unwrap().host, "pc");
        assert_eq!(copies[2].label, "Japan");
    }

    #[test]
    fn files_are_told_apart_by_what_differs() {
        assert_eq!(
            labels(&["Z (USA).sfc", "Z (USA) (Rev 1).sfc", "Z (USA).zip"]),
            ["USA", "Rev 1", "ZIP"]
        );
        assert_eq!(labels(&["Z.iso", "Z.chd"]), ["ISO", "CHD"]);
    }
}
