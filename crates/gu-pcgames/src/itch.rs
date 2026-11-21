//! itch.io app: installed games ("caves") in butler's database `<itch data>/db/butler.db`.
//! Started with `itch://install?game_id=<id>&launch` (itch.io docs, "Protocol URLs"): the app
//! starts an installed game, asking the user to confirm.

use crate::{PcGame, Store};
use std::path::{Path, PathBuf};

pub fn itch_games(db: &Path) -> Vec<PcGame> {
    if !db.is_file() {
        return Vec::new();
    }
    let Ok(conn) =
        rusqlite::Connection::open_with_flags(db, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
    else {
        return Vec::new();
    };
    // `custom_install_folder` replaces the location when set (butler's `Cave` model).
    let Ok(mut stmt) = conn.prepare(
        "SELECT c.game_id, g.title, COALESCE(NULLIF(c.custom_install_folder, ''),
                l.path || '/' || c.install_folder_name)
         FROM caves c
         JOIN games g ON g.id = c.game_id
         LEFT JOIN install_locations l ON l.id = c.install_location_id
         ORDER BY g.title",
    ) else {
        return Vec::new();
    };
    let rows = stmt.query_map([], |r| {
        Ok((
            r.get::<_, i64>(0)?,
            r.get::<_, Option<String>>(1)?,
            r.get::<_, Option<String>>(2)?,
        ))
    });
    let Ok(rows) = rows else {
        return Vec::new();
    };
    let mut out: Vec<PcGame> = Vec::new();
    for (game_id, title, dir) in rows.flatten() {
        let id = game_id.to_string();
        // One game can have several caves (versions, places): one entry.
        if out.iter().any(|g| g.id == id) {
            continue;
        }
        out.push(PcGame {
            store: Store::Itch,
            name: title.unwrap_or_else(|| id.clone()),
            install_dir: dir.map(PathBuf::from).filter(|d| d.is_dir()),
            launch_uri: format!("itch://install?game_id={game_id}&launch"),
            id,
            install_uri: None,
            installed: true,
            playtime_s: None,
            last_played: None,
            images: Vec::new(),
            meta: None,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_entry_per_installed_game() {
        let tmp = tempfile::tempdir().unwrap();
        let lib = tmp.path().join("apps");
        std::fs::create_dir_all(lib.join("celeste")).unwrap();
        let db = tmp.path().join("butler.db");
        let c = rusqlite::Connection::open(&db).unwrap();
        c.execute_batch(&format!(
            "CREATE TABLE games (id INTEGER, title TEXT);
             CREATE TABLE install_locations (id TEXT, path TEXT);
             CREATE TABLE caves (id TEXT, game_id INTEGER, install_location_id TEXT,
                                 install_folder_name TEXT, custom_install_folder TEXT);
             INSERT INTO games VALUES (1, 'Celeste'), (2, 'Baba Is You');
             INSERT INTO install_locations VALUES ('loc', '{}');
             INSERT INTO caves VALUES ('c1', 1, 'loc', 'celeste', ''), ('c2', 1, 'loc', 'celeste-old', ''),
                                      ('c3', 2, '', '', '/elsewhere/baba');",
            lib.display()
        ))
        .unwrap();
        drop(c);
        let games = itch_games(&db);
        let names: Vec<_> = games.iter().map(|g| g.name.as_str()).collect();
        assert_eq!(names, ["Baba Is You", "Celeste"]);
        assert_eq!(games[1].key(), "itch:1");
        assert_eq!(games[1].launch_uri, "itch://install?game_id=1&launch");
        assert_eq!(games[1].install_dir, Some(lib.join("celeste")));
        assert!(games[0].install_dir.is_none(), "a folder that is not there");
    }
}
