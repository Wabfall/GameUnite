//! Amazon Games (Prime Gaming): `%LOCALAPPDATA%\Amazon Games\Data\Games\Sql\GameInstallInfo.sqlite`,
//! table `DbSet` (`Id`, `ProductTitle`, `InstallDirectory`, `Installed`), started with
//! `amazon-games://play/<Id>`. Same reading as the game-scanner crate and Playnite.

use crate::{PcGame, Store};
use std::path::{Path, PathBuf};

pub fn amazon_games(db: &Path) -> Vec<PcGame> {
    if !db.is_file() {
        return Vec::new();
    }
    let Ok(conn) =
        rusqlite::Connection::open_with_flags(db, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
    else {
        return Vec::new();
    };
    let Ok(mut stmt) = conn.prepare(
        "SELECT Id, ProductTitle, InstallDirectory FROM DbSet WHERE Installed = 1 ORDER BY ProductTitle",
    ) else {
        return Vec::new();
    };
    let rows = stmt.query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, Option<String>>(1)?,
            r.get::<_, Option<String>>(2)?,
        ))
    });
    let Ok(rows) = rows else {
        return Vec::new();
    };
    rows.flatten()
        .map(|(id, title, dir)| PcGame {
            store: Store::Amazon,
            name: title.unwrap_or_else(|| id.clone()),
            install_dir: dir.map(PathBuf::from).filter(|d| d.is_dir()),
            launch_uri: format!("amazon-games://play/{id}"),
            id,
            install_uri: None,
            installed: true,
            playtime_s: None,
            last_played: None,
            images: Vec::new(),
            meta: None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_the_installed_rows() {
        let tmp = tempfile::tempdir().unwrap();
        let db = tmp.path().join("GameInstallInfo.sqlite");
        let c = rusqlite::Connection::open(&db).unwrap();
        c.execute_batch(
            "CREATE TABLE DbSet (Id TEXT, ProductTitle TEXT, InstallDirectory TEXT, Installed INTEGER);
             INSERT INTO DbSet VALUES ('amzn1.adg.product.1', 'Fallout 76', 'C:\\Amazon Games\\Fallout 76', 1);
             INSERT INTO DbSet VALUES ('amzn1.adg.product.2', 'Old Game', NULL, 0);",
        )
        .unwrap();
        drop(c);
        let games = amazon_games(&db);
        assert_eq!(games.len(), 1);
        assert_eq!(games[0].name, "Fallout 76");
        assert_eq!(games[0].key(), "amazon:amzn1.adg.product.1");
        assert_eq!(
            games[0].launch_uri,
            "amazon-games://play/amzn1.adg.product.1"
        );
        assert!(amazon_games(&tmp.path().join("missing.sqlite")).is_empty());
    }
}
