//! GameUnite's own data: sessions, play time, emulator and disc choices, ES-DE write-back queue.

use crate::{Library, Result};
use gu_core::GameId;
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// What launching a game needs from the library.
#[derive(Debug, Clone, PartialEq)]
pub struct LaunchPrefs {
    pub system_id: String,
    pub path: String,
    /// The library root the file was found in (`main` when there is only one).
    pub root_id: String,
    /// The system whose folder holds the file, when it is not `system_id`.
    pub kept_in: Option<String>,
    pub name: String,
    pub is_dir: bool,
    pub folderlink: Option<String>,
    pub launch_uri: Option<String>,
    pub install_dir: Option<String>,
    /// False for an owned PC game that is not installed.
    pub installed: bool,
    /// Opens the store client on an owned game that is not installed.
    pub install_uri: Option<String>,
    /// GameUnite's choice for this game.
    pub game_override: Option<String>,
    /// ES-DE's `<altemulator>`.
    pub game_alt: Option<String>,
    /// GameUnite's choice for the system.
    pub system_override: Option<String>,
    /// ES-DE's `<alternativeEmulator>`.
    pub system_alt: Option<String>,
    /// Disc of a `.m3u` game to start instead of the playlist.
    pub disc_choice: Option<String>,
    /// Store key (`steam:620`): the row's own path for a local `pcgames` row, else the
    /// `store_key` column (remote rows).
    pub store_key: Option<String>,
}

impl LaunchPrefs {
    /// Emulator labels in priority order, for `gu_launcher::choose_command`.
    pub fn emulator_prefs(&self) -> [Option<&str>; 4] {
        [
            self.game_override.as_deref(),
            self.game_alt.as_deref(),
            self.system_override.as_deref(),
            self.system_alt.as_deref(),
        ]
    }
}

/// Quality preferences of one game.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct GameQuality {
    /// -1 smoother, 0 automatic, +1 prettier.
    pub bias: i8,
    /// `None`: automatic (on where a patch exists).
    pub widescreen: Option<bool>,
    pub fps60: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SessionEnd {
    pub game_id: GameId,
    pub duration_s: i64,
    /// Total play time of the game after this session.
    pub playtime_s: i64,
}

/// A game whose ES-DE fields must be written back.
#[derive(Debug, Clone, PartialEq)]
pub struct DirtyGame {
    pub id: GameId,
    pub system_id: String,
    pub path: String,
    pub name: String,
    /// A `<folder>` entry in the gamelist (folder game with a `<folderlink>`).
    pub folder: bool,
    pub favorite: bool,
    pub play_count: i64,
    pub playtime_s: i64,
    pub last_played: Option<i64>,
    /// GameUnite's choice, else ES-DE's.
    pub altemulator: Option<String>,
    pub description: Option<String>,
    /// `YYYY-MM-DD`
    pub release_date: Option<String>,
    pub developer: Option<String>,
    pub publisher: Option<String>,
    pub genre: Option<String>,
    pub players: Option<(u8, u8)>,
    pub rating: Option<f64>,
    pub kid_friendly: bool,
    pub hidden: bool,
    /// Queued groups, sorted: `emulator`, `favorite`, `meta:<element>`…, `play`.
    pub fields: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct EsdeDirty {
    pub games: Vec<DirtyGame>,
    /// `(system, <alternativeEmulator>)`
    pub systems: Vec<(String, Option<String>)>,
}

impl Library {
    pub fn launch_prefs(&self, id: GameId) -> Result<Option<LaunchPrefs>> {
        Ok(self
            .conn
            .query_row(
                "SELECT g.system_id, g.path, g.name, g.is_dir, g.folderlink, g.launch_uri, g.install_dir, \
                 u.emulator_override, g.alt_emulator, s.emulator_override, s.alt_emulator, u.disc_choice, \
                 g.installed, g.install_uri, g.root_id, g.kept_in, \
                 CASE WHEN g.system_id = 'pcgames' AND g.remote_host IS NULL THEN g.path ELSE g.store_key END \
                 FROM games g JOIN systems s ON s.id = g.system_id \
                 LEFT JOIN game_user u ON u.game_id = g.id WHERE g.id = ?1",
                [id],
                |r| {
                    Ok(LaunchPrefs {
                        system_id: r.get(0)?,
                        path: r.get(1)?,
                        name: r.get(2)?,
                        is_dir: r.get(3)?,
                        folderlink: r.get(4)?,
                        launch_uri: r.get(5)?,
                        install_dir: r.get(6)?,
                        game_override: r.get(7)?,
                        game_alt: r.get(8)?,
                        system_override: r.get(9)?,
                        system_alt: r.get(10)?,
                        disc_choice: r.get(11)?,
                        installed: r.get(12)?,
                        install_uri: r.get(13)?,
                        root_id: r.get(14)?,
                        kept_in: r.get(15)?,
                        store_key: r.get(16)?,
                    })
                },
            )
            .optional()?)
    }

    /// `(GameUnite's choice, ES-DE's <alternativeEmulator>)` of a system.
    pub fn system_emulator(&self, system: &str) -> Result<(Option<String>, Option<String>)> {
        Ok(self
            .conn
            .query_row(
                "SELECT emulator_override, alt_emulator FROM systems WHERE id = ?1",
                [system],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?
            .unwrap_or((None, None)))
    }

    /// Queues a group of ES-DE fields (`favorite`, `play`, `emulator`) of a game.
    pub(crate) fn mark_dirty(&self, id: GameId, field: &str) -> Result<()> {
        self.conn.execute(
            "INSERT OR IGNORE INTO esde_dirty (game_id, field) VALUES (?1, ?2)",
            params![id, field],
        )?;
        Ok(())
    }

    /// `Some(label)`: that emulator for this game. `None`: back to the system's choice;
    /// ES-DE's `<altemulator>` is cleared too, or "default" would never be.
    pub fn set_game_emulator(&mut self, id: GameId, label: Option<&str>) -> Result<()> {
        self.conn.execute(
            "INSERT INTO game_user (game_id, emulator_override) VALUES (?1, ?2) \
             ON CONFLICT(game_id) DO UPDATE SET emulator_override = excluded.emulator_override",
            params![id, label],
        )?;
        if label.is_none() {
            self.conn
                .execute("UPDATE games SET alt_emulator = NULL WHERE id = ?1", [id])?;
        }
        self.mark_dirty(id, "emulator")
    }

    /// Same for a whole system (`<alternativeEmulator>` of its gamelist).
    pub fn set_system_emulator(&mut self, system: &str, label: Option<&str>) -> Result<()> {
        self.conn.execute(
            "UPDATE systems SET emulator_override = ?2 WHERE id = ?1",
            params![system, label],
        )?;
        if label.is_none() {
            self.conn.execute(
                "UPDATE systems SET alt_emulator = NULL WHERE id = ?1",
                [system],
            )?;
        }
        self.conn.execute(
            "INSERT OR IGNORE INTO esde_dirty_systems (system_id) VALUES (?1)",
            [system],
        )?;
        Ok(())
    }

    /// Disc (path relative to the system folder) to start instead of the `.m3u`, or `None`.
    pub fn set_disc_choice(&mut self, id: GameId, disc: Option<&str>) -> Result<()> {
        self.conn.execute(
            "INSERT INTO game_user (game_id, disc_choice) VALUES (?1, ?2) \
             ON CONFLICT(game_id) DO UPDATE SET disc_choice = excluded.disc_choice",
            params![id, disc],
        )?;
        Ok(())
    }

    /// Where the player starts this game (`local`, `remote`), or `None` for the setting's choice.
    pub fn set_play_from(&mut self, id: GameId, place: Option<&str>) -> Result<()> {
        self.conn.execute(
            "INSERT INTO game_user (game_id, play_from) VALUES (?1, ?2) \
             ON CONFLICT(game_id) DO UPDATE SET play_from = excluded.play_from",
            params![id, place],
        )?;
        Ok(())
    }

    /// Counts a launch (ES-DE counts at launch too) and opens a session. Returns its id.
    pub fn session_start(&mut self, id: GameId, emulator: Option<&str>, now: i64) -> Result<i64> {
        let tx = self
            .conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        tx.execute(
            "INSERT INTO game_user (game_id, play_count, last_played) VALUES (?1, 1, ?2) \
             ON CONFLICT(game_id) DO UPDATE SET play_count = play_count + 1, last_played = ?2",
            params![id, now],
        )?;
        tx.execute(
            "INSERT INTO play_sessions (game_id, started_at, emulator) VALUES (?1, ?2, ?3)",
            params![id, now, emulator],
        )?;
        let session = tx.last_insert_rowid();
        tx.execute(
            "INSERT OR IGNORE INTO esde_dirty (game_id, field) VALUES (?1, 'play')",
            [id],
        )?;
        tx.commit()?;
        Ok(session)
    }

    /// Closes a session; its duration is added to the play time when `count_playtime`.
    pub fn session_end(
        &mut self,
        session: i64,
        now: i64,
        exit_code: Option<i32>,
        count_playtime: bool,
    ) -> Result<SessionEnd> {
        self.session_end_with_duration(session, now, exit_code, None, count_playtime)
    }

    /// `session_end` with an explicit played duration (Android's usage stats).
    pub fn session_end_with_duration(
        &mut self,
        session: i64,
        now: i64,
        exit_code: Option<i32>,
        played_s: Option<i64>,
        count_playtime: bool,
    ) -> Result<SessionEnd> {
        let tx = self
            .conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let (game_id, started, ended_at): (i64, i64, Option<i64>) = tx.query_row(
            "SELECT game_id, started_at, ended_at FROM play_sessions WHERE id = ?1",
            [session],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )?;
        // Quitting GameUnite during a game closes the session too; the game thread may close
        // the same session again after its process ends: count nothing twice.
        if let Some(ended) = ended_at {
            let playtime: i64 = tx.query_row(
                "SELECT playtime_s FROM game_user WHERE game_id = ?1",
                [game_id],
                |r| r.get(0),
            )?;
            return Ok(SessionEnd {
                game_id,
                duration_s: (ended - started).max(0),
                playtime_s: playtime,
            });
        }
        let duration = played_s.unwrap_or(now - started).max(0);
        tx.execute(
            "UPDATE play_sessions SET ended_at = ?2, exit_code = ?3 WHERE id = ?1",
            params![session, now, exit_code],
        )?;
        let added = if count_playtime { duration } else { 0 };
        tx.execute(
            "UPDATE game_user SET playtime_s = playtime_s + ?2, last_played = ?3 WHERE game_id = ?1",
            params![game_id, added, now],
        )?;
        tx.execute(
            "INSERT OR IGNORE INTO esde_dirty (game_id, field) VALUES (?1, 'play')",
            [game_id],
        )?;
        let playtime: i64 = tx.query_row(
            "SELECT playtime_s FROM game_user WHERE game_id = ?1",
            [game_id],
            |r| r.get(0),
        )?;
        tx.commit()?;
        Ok(SessionEnd {
            game_id,
            duration_s: duration,
            playtime_s: playtime,
        })
    }

    pub fn game_quality(&self, id: GameId) -> Result<GameQuality> {
        Ok(self.conn.query_row(
            "SELECT quality_bias, widescreen, fps_patch FROM games WHERE id = ?1",
            [id],
            |r| {
                Ok(GameQuality {
                    bias: r.get::<_, i64>(0)? as i8,
                    widescreen: r.get::<_, Option<i64>>(1)?.map(|v| v != 0),
                    fps60: r.get::<_, i64>(2)? != 0,
                })
            },
        )?)
    }

    pub fn set_game_quality(&self, id: GameId, q: &GameQuality) -> Result<()> {
        self.conn.execute(
            "UPDATE games SET quality_bias = ?2, widescreen = ?3, fps_patch = ?4 WHERE id = ?1",
            params![
                id,
                q.bias.clamp(-1, 1) as i64,
                q.widescreen.map(i64::from),
                q.fps60 as i64
            ],
        )?;
        Ok(())
    }

    /// The visible game played last (`--continue`).
    pub fn last_played(&self) -> Result<Option<GameId>> {
        Ok(self
            .conn
            .query_row(
                "SELECT g.id FROM games g JOIN shared_user u ON u.game_id = g.id \
                 WHERE u.last_played IS NOT NULL AND g.hidden = 0 AND g.missing_since IS NULL \
                 AND g.system_id IN (SELECT id FROM systems WHERE hidden = 0) \
                 ORDER BY u.last_played DESC LIMIT 1",
                [],
                |r| r.get(0),
            )
            .optional()?)
    }

    /// Changes waiting to be written back to ES-DE.
    pub fn esde_dirty(&self) -> Result<EsdeDirty> {
        let mut stmt = self.conn.prepare(
            "SELECT g.id, COALESCE(g.kept_in, g.system_id), g.path, g.name, g.folderlink IS NOT NULL, \
             COALESCE(u.favorite, 0), COALESCE(u.play_count, 0), COALESCE(u.playtime_s, 0), \
             u.last_played, COALESCE(u.emulator_override, g.alt_emulator), \
             (SELECT group_concat(d.field, ',') FROM esde_dirty d WHERE d.game_id = g.id), \
             g.description, g.release_date, g.developer, g.publisher, g.genre, \
             g.players_min, g.players_max, g.rating, g.kid_friendly, g.hidden \
             FROM games g LEFT JOIN game_user u ON u.game_id = g.id \
             WHERE g.id IN (SELECT game_id FROM esde_dirty) ORDER BY 2, g.path",
        )?;
        let games = stmt
            .query_map([], |r| {
                Ok(DirtyGame {
                    id: r.get(0)?,
                    system_id: r.get(1)?,
                    path: r.get(2)?,
                    name: r.get(3)?,
                    folder: r.get(4)?,
                    favorite: r.get(5)?,
                    play_count: r.get(6)?,
                    playtime_s: r.get(7)?,
                    last_played: r.get(8)?,
                    altemulator: r.get(9)?,
                    description: r.get(11)?,
                    release_date: r.get(12)?,
                    developer: r.get(13)?,
                    publisher: r.get(14)?,
                    genre: r.get(15)?,
                    players: match (r.get::<_, Option<i64>>(16)?, r.get::<_, Option<i64>>(17)?) {
                        (min, Some(max)) => Some((min.unwrap_or(1) as u8, max as u8)),
                        _ => None,
                    },
                    rating: r.get(18)?,
                    kid_friendly: r.get(19)?,
                    hidden: r.get(20)?,
                    fields: {
                        let s: String = r.get(10)?;
                        let mut f: Vec<String> = s.split(',').map(String::from).collect();
                        f.sort();
                        f
                    },
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        let mut stmt = self.conn.prepare(
            "SELECT s.id, COALESCE(s.emulator_override, s.alt_emulator) \
             FROM esde_dirty_systems d JOIN systems s ON s.id = d.system_id ORDER BY s.id",
        )?;
        let systems = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(EsdeDirty { games, systems })
    }

    pub fn clear_esde_dirty(&mut self, games: &[GameId], systems: &[String]) -> Result<()> {
        let tx = self
            .conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        for g in games {
            tx.execute("DELETE FROM esde_dirty WHERE game_id = ?1", [g])?;
        }
        for s in systems {
            tx.execute("DELETE FROM esde_dirty_systems WHERE system_id = ?1", [s])?;
        }
        tx.commit()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ImportBatch, ImportGame, ImportSystem, Library};
    use gu_core::SystemInfo;
    use std::path::PathBuf;

    fn lib() -> (Library, GameId, GameId) {
        let mut lib = Library::open_in_memory().unwrap();
        let mut b = ImportGame::new("B.zip", "Bravo", "esde");
        b.alt_emulator = Some("Snes9x 2010".into());
        let batch = ImportBatch {
            systems: vec![ImportSystem {
                info: SystemInfo {
                    id: "snes".into(),
                    name: "SNES".into(),
                    full_name: "Super Nintendo".into(),
                    manufacturer: None,
                    year: None,
                    rom_dir: PathBuf::from("D:/roms/snes"),
                    extensions: vec![".zip".into()],
                    platform_ids: vec![],
                    sort_order: 0,
                    hidden: false,
                },
                alt_emulator: Some("bsnes".into()),
                games: vec![ImportGame::new("A.zip", "Alpha", "esde"), b],
            }],
            collections: vec![],
        };
        lib.apply_import(&batch, 1).unwrap();
        let a = lib.game_id("snes", "A.zip").unwrap().unwrap();
        let b = lib.game_id("snes", "B.zip").unwrap().unwrap();
        (lib, a, b)
    }

    #[test]
    fn sessions_count_launches_and_play_time() {
        let (mut lib, a, _) = lib();
        let s = lib.session_start(a, Some("Snes9x"), 1_000).unwrap();
        let d = lib.game(a).unwrap().unwrap();
        assert_eq!(d.summary.play_count, 1);
        assert_eq!(d.summary.last_played, Some(1_000));
        let end = lib.session_end(s, 1_090, Some(0), true).unwrap();
        assert_eq!(
            end,
            SessionEnd {
                game_id: a,
                duration_s: 90,
                playtime_s: 90
            }
        );
        let s = lib.session_start(a, None, 2_000).unwrap();
        let end = lib.session_end(s, 2_010, None, false).unwrap();
        assert_eq!(end.playtime_s, 90, "play time not counted");
        let d = lib.game(a).unwrap().unwrap();
        assert_eq!(
            (d.summary.play_count, d.summary.last_played),
            (2, Some(2_010))
        );
        assert_eq!(lib.last_played().unwrap(), Some(a));
    }

    #[test]
    fn emulator_choices_and_reset() {
        let (mut lib, a, b) = lib();
        let p = lib.launch_prefs(b).unwrap().unwrap();
        assert_eq!(
            p.emulator_prefs(),
            [None, Some("Snes9x 2010"), None, Some("bsnes")]
        );
        lib.set_game_emulator(b, Some("Snes9x")).unwrap();
        lib.set_system_emulator("snes", Some("Mesen-S")).unwrap();
        let p = lib.launch_prefs(b).unwrap().unwrap();
        assert_eq!(
            p.emulator_prefs(),
            [
                Some("Snes9x"),
                Some("Snes9x 2010"),
                Some("Mesen-S"),
                Some("bsnes")
            ]
        );
        assert_eq!(
            lib.game(b).unwrap().unwrap().emulator_override.as_deref(),
            Some("Snes9x")
        );
        // "Default" also clears ES-DE's choices.
        lib.set_game_emulator(b, None).unwrap();
        lib.set_system_emulator("snes", None).unwrap();
        let p = lib.launch_prefs(b).unwrap().unwrap();
        assert_eq!(p.emulator_prefs(), [None, None, None, None]);
        assert_eq!(lib.system_emulator("snes").unwrap(), (None, None));

        lib.set_disc_choice(a, Some("discs/A (Disc 2).cue"))
            .unwrap();
        assert_eq!(
            lib.launch_prefs(a).unwrap().unwrap().disc_choice.as_deref(),
            Some("discs/A (Disc 2).cue")
        );
        assert_eq!(
            lib.game(a).unwrap().unwrap().disc_choice.as_deref(),
            Some("discs/A (Disc 2).cue")
        );

        // Where to play it is kept beside, and forgotten on demand.
        assert_eq!(lib.game(a).unwrap().unwrap().play_from, None);
        lib.set_play_from(a, Some("remote")).unwrap();
        let g = lib.game(a).unwrap().unwrap();
        assert_eq!(g.play_from.as_deref(), Some("remote"));
        assert!(g.disc_choice.is_some());
        lib.set_play_from(a, None).unwrap();
        assert_eq!(lib.game(a).unwrap().unwrap().play_from, None);
    }

    #[test]
    fn esde_queue_lists_and_clears_changes() {
        let (mut lib, a, b) = lib();
        assert_eq!(lib.esde_dirty().unwrap(), EsdeDirty::default());
        lib.toggle_favorite(a).unwrap();
        let s = lib.session_start(b, None, 5_000).unwrap();
        lib.session_end(s, 5_060, Some(0), true).unwrap();
        lib.set_system_emulator("snes", Some("Mesen-S")).unwrap();
        let d = lib.esde_dirty().unwrap();
        assert_eq!(d.games.len(), 2);
        let ga = d.games.iter().find(|g| g.id == a).unwrap();
        assert!(ga.favorite && ga.play_count == 0);
        assert_eq!(ga.fields, vec!["favorite"]);
        let gb = d.games.iter().find(|g| g.id == b).unwrap();
        assert_eq!(gb.fields, vec!["play"]);
        assert_eq!(
            (gb.play_count, gb.playtime_s, gb.last_played),
            (1, 60, Some(5_060))
        );
        assert_eq!(
            gb.altemulator.as_deref(),
            Some("Snes9x 2010"),
            "ES-DE value kept"
        );
        assert_eq!(
            d.systems,
            vec![("snes".to_string(), Some("Mesen-S".to_string()))]
        );
        lib.clear_esde_dirty(&[a, b], &["snes".to_string()])
            .unwrap();
        assert_eq!(lib.esde_dirty().unwrap(), EsdeDirty::default());
    }

    #[test]
    fn quality_prefs_round_trip() {
        let (lib, id, _) = lib();
        assert_eq!(
            lib.game_quality(id).unwrap(),
            GameQuality {
                bias: 0,
                widescreen: None,
                fps60: false
            }
        );
        lib.set_game_quality(
            id,
            &GameQuality {
                bias: 1,
                widescreen: Some(false),
                fps60: true,
            },
        )
        .unwrap();
        assert_eq!(
            lib.game_quality(id).unwrap(),
            GameQuality {
                bias: 1,
                widescreen: Some(false),
                fps60: true
            }
        );
        lib.set_game_quality(
            id,
            &GameQuality {
                bias: 9,
                widescreen: Some(true),
                fps60: false,
            },
        )
        .unwrap();
        assert_eq!(lib.game_quality(id).unwrap().bias, 1, "bias is clamped");
    }

    #[test]
    fn missing_games_are_not_continued() {
        let (mut lib, a, _) = lib();
        let s = lib.session_start(a, None, 10).unwrap();
        lib.session_end(s, 20, None, true).unwrap();
        lib.conn
            .execute("UPDATE games SET missing_since = 30 WHERE id = ?1", [a])
            .unwrap();
        assert_eq!(lib.last_played().unwrap(), None);
    }
}

#[cfg(test)]
mod close_tests {
    use super::*;
    use crate::Library;
    use crate::{ImportBatch, ImportGame, ImportSystem};
    use gu_core::SystemInfo;
    use std::path::PathBuf;

    fn one_library() -> (Library, GameId) {
        let mut lib = Library::open_in_memory().unwrap();
        let batch = ImportBatch {
            systems: vec![ImportSystem {
                info: SystemInfo {
                    id: "snes".into(),
                    name: "SNES".into(),
                    full_name: "Super Nintendo".into(),
                    manufacturer: None,
                    year: None,
                    rom_dir: PathBuf::from("D:/roms/snes"),
                    extensions: vec![".zip".into()],
                    platform_ids: vec![],
                    sort_order: 0,
                    hidden: false,
                },
                alt_emulator: None,
                games: vec![ImportGame::new("A.zip", "Alpha", "esde")],
            }],
            collections: vec![],
        };
        lib.apply_import(&batch, 1).unwrap();
        let id = lib.game_id("snes", "A.zip").unwrap().unwrap();
        (lib, id)
    }

    #[test]
    fn closing_a_session_twice_counts_its_time_once() {
        let (mut lib, id) = one_library();
        let s = lib.session_start(id, None, 1_000).unwrap();
        let first = lib.session_end(s, 1_090, Some(0), true).unwrap();
        assert_eq!((first.duration_s, first.playtime_s), (90, 90));
        let again = lib.session_end(s, 1_500, None, true).unwrap();
        assert_eq!(
            (again.duration_s, again.playtime_s),
            (90, 90),
            "the second close must not add play time"
        );
    }

    #[test]
    fn a_session_can_count_an_explicit_duration() {
        let (mut lib, id) = one_library();
        let s = lib.session_start(id, None, 1_000).unwrap();
        let end = lib
            .session_end_with_duration(s, 1_500, None, Some(90), true)
            .unwrap();
        assert_eq!((end.duration_s, end.playtime_s), (90, 90));
        assert_eq!(
            lib.game(id).unwrap().unwrap().summary.last_played,
            Some(1_500),
            "the real end time is kept"
        );
    }
}
