//! Lutris (Linux): installed games in `pga.db` (table `games`: `id`, `name`, `installed`,
//! `directory`), started with `lutris lutris:rungameid/<id>`, the command of Lutris's own
//! desktop shortcuts.

use crate::{exec_uri, PcGame, Store};
use std::path::{Path, PathBuf};

pub fn lutris_games(db: &Path, program: &Path, prefix_args: &[String]) -> Vec<PcGame> {
    if !db.is_file() {
        return Vec::new();
    }
    let Ok(conn) =
        rusqlite::Connection::open_with_flags(db, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
    else {
        return Vec::new();
    };
    let Ok(mut stmt) =
        conn.prepare("SELECT id, name, directory FROM games WHERE installed = 1 ORDER BY name")
    else {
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
    rows.flatten()
        .map(|(id, name, dir)| {
            let mut args = prefix_args.to_vec();
            args.push(format!("lutris:rungameid/{id}"));
            PcGame {
                store: Store::Lutris,
                id: id.to_string(),
                name: name.unwrap_or_else(|| id.to_string()),
                install_dir: dir.map(PathBuf::from).filter(|d| d.is_dir()),
                launch_uri: exec_uri(program, &args),
                install_uri: None,
                installed: true,
                playtime_s: None,
                last_played: None,
                images: Vec::new(),
                meta: None,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse_exec_uri;

    #[test]
    fn installed_games_start_through_lutris() {
        let tmp = tempfile::tempdir().unwrap();
        let db = tmp.path().join("pga.db");
        let c = rusqlite::Connection::open(&db).unwrap();
        c.execute_batch(
            "CREATE TABLE games (id INTEGER, name TEXT, slug TEXT, runner TEXT, installed INTEGER, directory TEXT);
             INSERT INTO games VALUES (12, 'Diablo II', 'diablo-ii', 'wine', 1, NULL);
             INSERT INTO games VALUES (13, 'Removed', 'removed', 'wine', 0, NULL);",
        )
        .unwrap();
        drop(c);
        let games = lutris_games(&db, Path::new("lutris"), &[]);
        assert_eq!(games.len(), 1);
        assert_eq!(games[0].key(), "lutris:12");
        let e = parse_exec_uri(&games[0].launch_uri).unwrap();
        assert_eq!(e.program, PathBuf::from("lutris"));
        assert_eq!(e.args, ["lutris:rungameid/12"]);
    }
}
