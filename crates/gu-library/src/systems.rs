//! Consoles shown and their order (Settings › Library). The import puts ES-DE's order back and
//! shows every console with games; these preferences are applied right after it.

use crate::{Library, Result};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Which layer last touched a system: the catalog, a user override, or an ES-DE custom system.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase", export)]
pub enum SystemSource {
    #[default]
    BuiltIn,
    Override,
    Esde,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SystemEntry {
    pub id: String,
    pub full_name: String,
    pub manufacturer: Option<String>,
    #[ts(type = "number")]
    pub game_count: i64,
    pub hidden: bool,
    pub source: SystemSource,
}

impl Library {
    /// `hidden`: consoles not shown, their games neither; `order`: these first, in this order.
    pub fn apply_system_prefs(&mut self, hidden: &[String], order: &[String]) -> Result<()> {
        let tx = self
            .conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        for id in hidden {
            tx.execute("UPDATE systems SET hidden = 1 WHERE id = ?1", [id])?;
        }
        let n = order.len() as i64;
        for (i, id) in order.iter().enumerate() {
            tx.execute(
                "UPDATE systems SET sort_order = ?1 WHERE id = ?2",
                rusqlite::params![i as i64 - n, id],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Consoles with games on disk, hidden ones included, in display order.
    pub fn all_systems(&self) -> Result<Vec<SystemEntry>> {
        let mut stmt = self.conn.prepare(
            "SELECT s.id, s.full_name, s.manufacturer, \
             (SELECT COUNT(*) FROM games g WHERE g.system_id = s.id AND g.missing_since IS NULL), \
             s.hidden FROM systems s \
             WHERE EXISTS (SELECT 1 FROM games g WHERE g.system_id = s.id AND g.missing_since IS NULL) \
             ORDER BY s.hidden, s.sort_order, s.id",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(SystemEntry {
                id: r.get(0)?,
                full_name: r.get(1)?,
                manufacturer: r.get(2)?,
                game_count: r.get(3)?,
                hidden: r.get(4)?,
                source: SystemSource::BuiltIn,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}

#[cfg(test)]
mod tests {
    use crate::{GameQuery, ImportBatch, ImportGame, ImportSystem, Library};
    use gu_core::SystemInfo;
    use std::path::PathBuf;

    fn sys(id: &str, order: i64, games: &[&str]) -> ImportSystem {
        ImportSystem {
            info: SystemInfo {
                id: id.into(),
                name: id.to_uppercase(),
                full_name: format!("Console {id}"),
                manufacturer: Some("Maker".into()),
                year: None,
                rom_dir: PathBuf::new(),
                extensions: vec![],
                platform_ids: vec![],
                sort_order: order,
                hidden: false,
            },
            alt_emulator: None,
            games: games
                .iter()
                .map(|p| ImportGame::new(*p, *p, "esde"))
                .collect(),
        }
    }

    fn import(lib: &mut Library) {
        lib.apply_import(
            &ImportBatch {
                systems: vec![
                    sys("nes", 0, &["Mario.nes"]),
                    sys("snes", 1, &["Zelda.sfc", "Mana.sfc"]),
                    sys("md", 2, &["Sonic.md"]),
                ],
                collections: vec![],
            },
            1000,
        )
        .unwrap();
    }

    fn shown(lib: &Library) -> Vec<String> {
        lib.systems().unwrap().into_iter().map(|s| s.id).collect()
    }

    #[test]
    fn hidden_consoles_and_order_survive_each_import() {
        let mut lib = Library::open_in_memory().unwrap();
        import(&mut lib);
        assert_eq!(shown(&lib), vec!["nes", "snes", "md"]);
        let hidden = vec!["nes".to_string()];
        let order = vec!["md".to_string(), "snes".to_string()];
        lib.apply_system_prefs(&hidden, &order).unwrap();
        assert_eq!(shown(&lib), vec!["md", "snes"]);
        assert_eq!(
            lib.count_games(&GameQuery::default()).unwrap(),
            3,
            "the hidden console's game is hidden too"
        );
        import(&mut lib);
        assert_eq!(
            shown(&lib),
            vec!["nes", "snes", "md"],
            "the import puts ES-DE back"
        );
        lib.apply_system_prefs(&hidden, &order).unwrap();
        assert_eq!(shown(&lib), vec!["md", "snes"]);
        let all = lib.all_systems().unwrap();
        let ids: Vec<(&str, bool, i64)> = all
            .iter()
            .map(|s| (s.id.as_str(), s.hidden, s.game_count))
            .collect();
        assert_eq!(
            ids,
            vec![("md", false, 1), ("snes", false, 2), ("nes", true, 1)]
        );
        assert_eq!(all[0].full_name, "Console md");
    }
}
