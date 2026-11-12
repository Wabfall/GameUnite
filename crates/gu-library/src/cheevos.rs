//! RetroAchievements hashes kept with the game (spec emulation E4): a file unchanged since
//! its hash was computed is not hashed again.

use crate::{Library, Result};
use gu_core::GameId;

impl Library {
    /// `Some((hash, ra game))` when stored for this size and modification time.
    pub fn ra_hash(
        &self,
        id: GameId,
        size: i64,
        mtime: i64,
    ) -> Result<Option<(Option<String>, Option<u32>)>> {
        let mut st = self.conn.prepare(
            "SELECT hash, ra_game_id FROM ra_hash WHERE game_id = ?1 AND size = ?2 AND mtime = ?3",
        )?;
        let mut rows = st.query(rusqlite::params![id, size, mtime])?;
        Ok(match rows.next()? {
            Some(r) => Some((r.get(0)?, r.get::<_, Option<i64>>(1)?.map(|v| v as u32))),
            None => None,
        })
    }

    pub fn set_ra_hash(
        &self,
        id: GameId,
        size: i64,
        mtime: i64,
        hash: Option<&str>,
        ra: Option<u32>,
    ) -> Result<()> {
        self.conn.execute(
            "INSERT INTO ra_hash (game_id, size, mtime, hash, ra_game_id) VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(game_id) DO UPDATE SET size = ?2, mtime = ?3, hash = ?4, ra_game_id = ?5",
            rusqlite::params![id, size, mtime, hash, ra.map(i64::from)],
        )?;
        Ok(())
    }

    /// Library games with a known RetroAchievements game.
    pub fn ra_games(&self) -> Result<Vec<(GameId, u32)>> {
        let mut st = self
            .conn
            .prepare("SELECT game_id, ra_game_id FROM ra_hash WHERE ra_game_id IS NOT NULL")?;
        let rows = st.query_map([], |r| Ok((r.get(0)?, r.get::<_, i64>(1)? as u32)))?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ImportBatch, ImportGame, ImportSystem};
    use gu_core::SystemInfo;
    use std::path::PathBuf;

    fn lib_with_one_game() -> (Library, GameId) {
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
                    platform_ids: vec!["snes".into()],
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
    fn stored_hashes_are_reused_until_the_file_changes() {
        let (lib, id) = lib_with_one_game();
        assert_eq!(lib.ra_hash(id, 10, 100).unwrap(), None);
        lib.set_ra_hash(id, 10, 100, Some("abc"), Some(228))
            .unwrap();
        assert_eq!(
            lib.ra_hash(id, 10, 100).unwrap(),
            Some((Some("abc".into()), Some(228)))
        );
        assert_eq!(lib.ra_hash(id, 11, 100).unwrap(), None, "size changed");
    }

    #[test]
    fn ra_games_lists_rows_with_a_game_and_deleting_the_game_cascades() {
        let (mut lib, id) = lib_with_one_game();
        let other = {
            let g = ImportGame::new("B.zip", "Beta", "esde");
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
                        platform_ids: vec!["snes".into()],
                        sort_order: 0,
                        hidden: false,
                    },
                    alt_emulator: None,
                    games: vec![g],
                }],
                collections: vec![],
            };
            lib.apply_import(&batch, 2).unwrap();
            lib.game_id("snes", "B.zip").unwrap().unwrap()
        };
        lib.set_ra_hash(id, 10, 100, Some("abc"), Some(228))
            .unwrap();
        lib.set_ra_hash(other, 10, 100, Some("def"), None).unwrap();
        assert_eq!(lib.ra_games().unwrap(), vec![(id, 228)]);
        lib.conn
            .execute("DELETE FROM games WHERE id = ?1", [id])
            .unwrap();
        let n: i64 = lib
            .conn
            .query_row("SELECT count(*) FROM ra_hash", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 1, "the deleted game's hash went with it");
    }
}
