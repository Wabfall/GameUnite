//! Editing collections (spec §8). Changes to custom collections are queued for their
//! `custom-<name>.cfg` (written by the ES-DE writer).

use crate::query::{GameFilter, SortBy};
use crate::{Library, LibraryError, Result};
use gu_core::GameId;
use rusqlite::{params, OptionalExtension};

/// Queue entry meaning "only the order of `CollectionSystemsCustom` changed".
pub const ORDER_ONLY: &str = "";

/// A name ES-DE can use: a file name (`custom-<name>.cfg`) and an item of a comma-separated list.
pub fn valid_collection_name(name: &str) -> bool {
    !name.is_empty()
        && name.trim() == name
        && name.chars().count() <= 60
        && !name
            .chars()
            .any(|c| c.is_control() || "\\/:*?\"<>|,".contains(c))
}

/// A `custom-<name>.cfg` to write (`games`) or remove (`None`).
#[derive(Debug, Clone, PartialEq)]
pub struct DirtyCollection {
    pub name: String,
    /// `(system, path)` in order; store games are left out (ES-DE cannot list them).
    pub games: Option<Vec<(String, String)>>,
    /// Not in ES-DE yet (made or renamed in GameUnite): to add to `CollectionSystemsCustom`.
    pub new_to_esde: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct DirtyCollections {
    pub items: Vec<DirtyCollection>,
    /// The order alone changed.
    pub order_changed: bool,
    /// Every custom collection, in GameUnite's order.
    pub order: Vec<String>,
}

impl Library {
    /// `(kind, name)` of a collection.
    fn collection_kind(&self, id: i64) -> Result<(String, String)> {
        self.conn
            .query_row(
                "SELECT kind, name FROM collections WHERE id = ?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?
            .ok_or(LibraryError::Invalid("not_found"))
    }

    /// Valid and not used by another collection (case-insensitive, like Windows file names).
    fn check_name(&self, name: &str, except: Option<i64>) -> Result<()> {
        if !valid_collection_name(name) {
            return Err(LibraryError::Invalid("name_invalid"));
        }
        let taken: bool = self.conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM collections WHERE lower(name) = lower(?1) AND id IS NOT ?2)",
            params![name, except],
            |r| r.get(0),
        )?;
        if taken {
            return Err(LibraryError::Invalid("name_taken"));
        }
        Ok(())
    }

    fn next_order(&self) -> Result<i64> {
        Ok(self.conn.query_row(
            "SELECT COALESCE(MAX(sort_order), -1) + 1 FROM collections WHERE name NOT LIKE 'smart:%'",
            [],
            |r| r.get(0),
        )?)
    }

    fn queue_collection(&self, name: &str) -> Result<()> {
        self.conn.execute(
            "INSERT OR IGNORE INTO esde_dirty_collections (name) VALUES (?1)",
            [name],
        )?;
        Ok(())
    }

    /// A new, empty custom collection, last in the order.
    pub fn create_collection(&mut self, name: &str) -> Result<i64> {
        self.check_name(name, None)?;
        let order = self.next_order()?;
        let id = self.conn.query_row(
            "INSERT INTO collections (name, kind, sort_order, source, follows_name) \
             VALUES (?1, 'custom', ?2, 'gameunite', 0) RETURNING id",
            params![name, order],
            |r| r.get(0),
        )?;
        self.queue_collection(name)?;
        Ok(id)
    }

    /// A `filter` collection (never written to ES-DE).
    pub fn save_filter(&mut self, name: &str, filter: &GameFilter, sort: SortBy) -> Result<i64> {
        self.check_name(name, None)?;
        let order = self.next_order()?;
        let rules = serde_json::json!({ "filter": filter, "sort": sort }).to_string();
        Ok(self.conn.query_row(
            "INSERT INTO collections (name, kind, rules_json, sort_order, source) \
             VALUES (?1, 'filter', ?2, ?3, 'gameunite') RETURNING id",
            params![name, rules, order],
            |r| r.get(0),
        )?)
    }

    pub fn rename_collection(&mut self, id: i64, name: &str) -> Result<()> {
        let (kind, old) = self.collection_kind(id)?;
        if kind == "auto" {
            return Err(LibraryError::Invalid("not_editable"));
        }
        if old == name {
            return Ok(());
        }
        self.check_name(name, Some(id))?;
        if kind == "custom" {
            self.conn.execute(
                "UPDATE collections SET name = ?2, source = 'gameunite' WHERE id = ?1",
                params![id, name],
            )?;
            self.queue_collection(&old)?;
            self.queue_collection(name)?;
        } else {
            self.conn.execute(
                "UPDATE collections SET name = ?2 WHERE id = ?1",
                params![id, name],
            )?;
        }
        Ok(())
    }

    pub fn delete_collection(&mut self, id: i64) -> Result<()> {
        let (kind, name) = self.collection_kind(id)?;
        if kind == "auto" {
            return Err(LibraryError::Invalid("not_editable"));
        }
        self.conn
            .execute("DELETE FROM collections WHERE id = ?1", [id])?;
        if kind == "custom" {
            self.queue_collection(&name)?;
        }
        Ok(())
    }

    /// Adds (last) or removes a game of a custom collection.
    pub fn set_in_collection(&mut self, id: i64, game: GameId, on: bool) -> Result<()> {
        let (kind, name) = self.collection_kind(id)?;
        if kind != "custom" {
            return Err(LibraryError::Invalid("not_editable"));
        }
        if on {
            self.conn.execute(
                "DELETE FROM collection_removed WHERE collection_id = ?1 AND game_id = ?2",
                params![id, game],
            )?;
            self.conn.execute(
                "INSERT OR IGNORE INTO collection_games (collection_id, game_id, position) VALUES (?1, ?2, \
                 (SELECT COALESCE(MAX(position), -1) + 1 FROM collection_games WHERE collection_id = ?1))",
                params![id, game],
            )?;
        } else {
            // The game leaves the collection, whichever of its copies was in it.
            for copy in self.copy_ids(game)? {
                self.conn.execute(
                    "DELETE FROM collection_games WHERE collection_id = ?1 AND game_id = ?2",
                    params![id, copy],
                )?;
                self.conn.execute(
                    "INSERT OR IGNORE INTO collection_removed (collection_id, game_id) VALUES (?1, ?2)",
                    params![id, copy],
                )?;
            }
        }
        self.queue_collection(&name)
    }

    /// One place up (`delta < 0`) or down among custom and filter collections
    /// (automatic ones stay first).
    pub fn move_collection(&mut self, id: i64, delta: i32) -> Result<()> {
        let mut list: Vec<(i64, String)> = self
            .conn
            .prepare(
                "SELECT id, kind FROM collections WHERE kind <> 'auto' ORDER BY sort_order, name",
            )?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        let Some(i) = list.iter().position(|(c, _)| *c == id) else {
            return Err(LibraryError::Invalid("not_editable"));
        };
        let j = i as i64 + i64::from(delta.signum());
        if j < 0 || j >= list.len() as i64 || delta == 0 {
            return Ok(());
        }
        let j = j as usize;
        let esde_moved = list[i].1 == "custom" && list[j].1 == "custom";
        list.swap(i, j);
        let tx = self
            .conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        for (n, (cid, _)) in list.iter().enumerate() {
            tx.execute(
                "UPDATE collections SET sort_order = ?2 WHERE id = ?1",
                params![cid, n as i64],
            )?;
        }
        tx.commit()?;
        if esde_moved {
            self.queue_collection(ORDER_ONLY)?;
        }
        Ok(())
    }

    /// `None` or a blank name: no group.
    pub fn set_collection_group(&mut self, id: i64, group: Option<&str>) -> Result<()> {
        self.collection_kind(id)?;
        let group = group.map(str::trim).filter(|g| !g.is_empty());
        self.conn.execute(
            "UPDATE collections SET group_name = ?2 WHERE id = ?1",
            params![id, group],
        )?;
        Ok(())
    }

    pub fn set_collection_hidden(&mut self, id: i64, hidden: bool) -> Result<()> {
        self.collection_kind(id)?;
        self.conn.execute(
            "UPDATE collections SET hidden = ?2 WHERE id = ?1",
            params![id, hidden],
        )?;
        Ok(())
    }

    /// Group names in use, sorted.
    pub fn collection_groups(&self) -> Result<Vec<String>> {
        Ok(self
            .conn
            .prepare(
                "SELECT DISTINCT group_name FROM collections WHERE group_name IS NOT NULL \
                 AND group_name NOT LIKE 'smart:%' ORDER BY 1",
            )?
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?)
    }

    /// Custom collections waiting to be written to ES-DE.
    pub fn esde_dirty_collections(&self) -> Result<DirtyCollections> {
        let names: Vec<String> = self
            .conn
            .prepare("SELECT name FROM esde_dirty_collections ORDER BY name")?
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        let mut out = DirtyCollections::default();
        if names.is_empty() {
            return Ok(out);
        }
        for name in names {
            if name == ORDER_ONLY {
                out.order_changed = true;
                continue;
            }
            let row: Option<(i64, String)> = self
                .conn
                .query_row(
                    "SELECT id, source FROM collections WHERE name = ?1 AND kind = 'custom'",
                    [&name],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?;
            let (games, new_to_esde) = match row {
                None => (None, false),
                Some((id, source)) => {
                    let games: Vec<(String, String)> = self
                        .conn
                        .prepare(
                            "SELECT COALESCE(g.kept_in, g.system_id), g.path FROM collection_games cg JOIN games g ON g.id = cg.game_id \
                             WHERE cg.collection_id = ?1 AND g.source = 'esde' ORDER BY cg.position, g.sort_name",
                        )?
                        .query_map([id], |r| Ok((r.get(0)?, r.get(1)?)))?
                        .collect::<rusqlite::Result<_>>()?;
                    (Some(games), source == "gameunite")
                }
            };
            out.items.push(DirtyCollection {
                name,
                games,
                new_to_esde,
            });
        }
        out.order = self
            .conn
            .prepare(
                "SELECT name FROM collections WHERE kind = 'custom' ORDER BY sort_order, name",
            )?
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(out)
    }

    /// Written to ES-DE: out of the queue, and the collections now live in ES-DE.
    pub fn clear_esde_dirty_collections(&mut self, names: &[String]) -> Result<()> {
        let tx = self
            .conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        for n in names {
            tx.execute("DELETE FROM esde_dirty_collections WHERE name = ?1", [n])?;
            tx.execute(
                "UPDATE collections SET source = 'esde' WHERE name = ?1 AND kind = 'custom'",
                [n],
            )?;
        }
        tx.commit()?;
        Ok(())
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
        let mut steam = ImportGame::new("steam:400", "Portal", "steam");
        steam.launch_uri = Some("steam://rungameid/400".into());
        let sys = |id: &str, games| ImportSystem {
            info: SystemInfo {
                id: id.into(),
                name: id.into(),
                full_name: id.into(),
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
        };
        lib.apply_import(
            &ImportBatch {
                systems: vec![
                    sys(
                        "snes",
                        vec![
                            ImportGame::new("A.zip", "A", "esde"),
                            ImportGame::new("B.zip", "B", "esde"),
                        ],
                    ),
                    sys("pcgames", vec![steam]),
                ],
                collections: vec![ImportCollection {
                    name: "RPG".into(),
                    games: vec![("snes".into(), "A.zip".into())],
                }],
            },
            1,
        )
        .unwrap();
        lib.conn
            .execute("DELETE FROM esde_dirty_collections", [])
            .unwrap();
        lib
    }

    fn game(lib: &Library, path: &str) -> i64 {
        lib.conn
            .query_row("SELECT id FROM games WHERE path = ?1", [path], |r| r.get(0))
            .unwrap()
    }

    fn col(lib: &Library, name: &str) -> i64 {
        lib.conn
            .query_row("SELECT id FROM collections WHERE name = ?1", [name], |r| {
                r.get(0)
            })
            .unwrap()
    }

    fn queue(lib: &Library) -> Vec<String> {
        lib.conn
            .prepare("SELECT name FROM esde_dirty_collections ORDER BY name")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap()
    }

    fn code(r: crate::Result<impl std::fmt::Debug>) -> &'static str {
        match r {
            Err(crate::LibraryError::Invalid(c)) => c,
            other => panic!("expected a refusal, got {other:?}"),
        }
    }

    #[test]
    fn names_are_checked() {
        assert!(valid_collection_name("Jeux du dimanche"));
        assert!(valid_collection_name("Canapé & co"));
        let long = "x".repeat(61);
        for bad in ["", " RPG", "RPG ", "a/b", "a,b", "a:b", "a?", long.as_str()] {
            assert!(!valid_collection_name(bad), "{bad:?}");
        }
        let mut lib = lib();
        assert_eq!(code(lib.create_collection("rpg")), "name_taken");
        assert_eq!(code(lib.create_collection("a|b")), "name_invalid");
    }

    #[test]
    fn create_fill_rename_delete_and_queue() {
        let mut lib = lib();
        let (a, b, portal) = (
            game(&lib, "A.zip"),
            game(&lib, "B.zip"),
            game(&lib, "steam:400"),
        );
        let new = lib.create_collection("Canapé").unwrap();
        lib.set_in_collection(new, b, true).unwrap();
        lib.set_in_collection(new, a, true).unwrap();
        lib.set_in_collection(new, portal, true).unwrap();
        lib.set_in_collection(new, a, true).unwrap();
        assert_eq!(queue(&lib), vec!["Canapé"]);
        let d = lib.esde_dirty_collections().unwrap();
        assert_eq!(
            d.items,
            vec![DirtyCollection {
                name: "Canapé".into(),
                games: Some(vec![
                    ("snes".to_string(), "B.zip".to_string()),
                    ("snes".to_string(), "A.zip".to_string()),
                ]),
                new_to_esde: true,
            }],
            "store games are not written, order kept, no duplicate"
        );
        lib.clear_esde_dirty_collections(&["Canapé".into()])
            .unwrap();
        assert!(queue(&lib).is_empty());
        let source: String = lib
            .conn
            .query_row("SELECT source FROM collections WHERE id = ?1", [new], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(source, "esde", "written: it lives in ES-DE now");

        lib.set_in_collection(new, a, false).unwrap();
        lib.rename_collection(new, "Salon").unwrap();
        assert_eq!(queue(&lib), vec!["Canapé", "Salon"]);
        let d = lib.esde_dirty_collections().unwrap();
        assert_eq!(d.items[0].games, None, "old file to remove");
        assert!(d.items[1].new_to_esde, "a new name is new to ES-DE");

        lib.rename_collection(new, "SALON").unwrap();
        assert_eq!(code(lib.rename_collection(new, "RPG")), "name_taken");
        lib.delete_collection(new).unwrap();
        assert!(queue(&lib).contains(&"SALON".to_string()));
        assert_eq!(code(lib.set_in_collection(new, a, true)), "not_found");
    }

    #[test]
    fn automatic_and_filter_collections() {
        let mut lib = lib();
        let all = col(&lib, "auto:all");
        let a = game(&lib, "A.zip");
        assert_eq!(code(lib.rename_collection(all, "Tout")), "not_editable");
        assert_eq!(code(lib.delete_collection(all)), "not_editable");
        assert_eq!(code(lib.set_in_collection(all, a, true)), "not_editable");
        lib.set_collection_hidden(all, true).unwrap();
        assert!(lib.collections(false).unwrap().iter().all(|c| c.id != all));

        let f = crate::GameFilter {
            systems: vec!["snes".into()],
            ..crate::GameFilter::default()
        };
        let id = lib
            .save_filter("Super NES", &f, crate::SortBy::RatingDesc)
            .unwrap();
        let row = lib
            .collections(false)
            .unwrap()
            .into_iter()
            .find(|c| c.id == id)
            .unwrap();
        assert_eq!((row.kind.as_str(), row.game_count), ("filter", 2));
        lib.rename_collection(id, "SNES").unwrap();
        assert!(queue(&lib).is_empty(), "filters never go to ES-DE");
        assert_eq!(code(lib.set_in_collection(id, a, true)), "not_editable");
    }

    #[test]
    fn order_groups_and_queue() {
        let mut lib = lib();
        let rpg = col(&lib, "RPG");
        let x = lib.create_collection("X").unwrap();
        let y = lib
            .save_filter("Y", &crate::GameFilter::default(), crate::SortBy::Name)
            .unwrap();
        lib.conn
            .execute("DELETE FROM esde_dirty_collections", [])
            .unwrap();
        let order = |lib: &Library| -> Vec<String> {
            lib.collections(true)
                .unwrap()
                .into_iter()
                .filter(|c| c.kind != "auto")
                .map(|c| c.name)
                .collect()
        };
        assert_eq!(order(&lib), vec!["RPG", "X", "Y"]);
        lib.move_collection(y, -1).unwrap();
        assert_eq!(order(&lib), vec!["RPG", "Y", "X"]);
        assert!(
            queue(&lib).is_empty(),
            "a filter moved: the order of custom collections is the same"
        );
        lib.move_collection(y, 1).unwrap();
        lib.move_collection(x, -1).unwrap();
        assert_eq!(order(&lib), vec!["X", "RPG", "Y"]);
        assert_eq!(queue(&lib), vec![""], "two custom collections swapped");
        lib.move_collection(x, -1).unwrap();
        assert_eq!(order(&lib)[0], "X", "already first");
        let auto = col(&lib, "auto:all");
        assert_eq!(code(lib.move_collection(auto, 1)), "not_editable");
        let d = lib.esde_dirty_collections().unwrap();
        assert!(d.items.is_empty() && d.order_changed);
        assert_eq!(d.order, vec!["X", "RPG"], "custom collections only");
        let _ = rpg;

        lib.set_collection_group(x, Some("  Soirées ")).unwrap();
        lib.set_collection_group(rpg, Some("Soirées")).unwrap();
        assert_eq!(lib.collection_groups().unwrap(), vec!["Soirées"]);
        lib.set_collection_group(x, Some("")).unwrap();
        let row = lib
            .collections(true)
            .unwrap()
            .into_iter()
            .find(|c| c.id == x)
            .unwrap();
        assert_eq!(row.group_name, None);
    }
}
