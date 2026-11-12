//! GOG: installs from the registry, owned games from GOG Galaxy's local database.

use crate::{PcGame, Store};
use std::path::{Path, PathBuf};

/// One `HKLM\SOFTWARE\WOW6432Node\GOG.com\Games\<id>` key.
#[derive(Debug, Clone)]
pub struct GogInstall {
    pub id: String,
    pub name: String,
    pub dir: PathBuf,
    pub exe: PathBuf,
}

fn galaxy_view(id: &str) -> String {
    format!("goggalaxy://openGameView/{id}")
}

/// Installed games launch through their own executable: GOG games need no client.
pub fn gog_installed(installs: &[GogInstall]) -> Vec<PcGame> {
    installs
        .iter()
        .filter(|i| i.dir.is_dir() && i.exe.is_file())
        .map(|i| PcGame {
            store: Store::Gog,
            id: i.id.clone(),
            name: i.name.clone(),
            install_dir: Some(i.dir.clone()),
            launch_uri: i.exe.to_string_lossy().into_owned(),
            install_uri: Some(galaxy_view(&i.id)),
            installed: true,
            playtime_s: None,
            last_played: None,
            images: Vec::new(),
            meta: None,
        })
        .collect()
}

/// Owned GOG games known to GOG Galaxy. The database is copied first: Galaxy keeps it open.
pub fn gog_owned(db: &Path) -> Vec<PcGame> {
    if !db.is_file() {
        return Vec::new();
    }
    let Ok(tmp) = tempfile_copy(db) else {
        return Vec::new();
    };
    let Ok(conn) =
        rusqlite::Connection::open_with_flags(&tmp, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
    else {
        return Vec::new();
    };
    let sql = "SELECT DISTINCT p.gameReleaseKey, gp.value FROM ProductPurchaseDates p \
               JOIN GamePieces gp ON gp.releaseKey = p.gameReleaseKey \
               JOIN GamePieceTypes t ON t.id = gp.gamePieceTypeId \
               WHERE t.type = 'title' AND p.gameReleaseKey LIKE 'gog\\_%' ESCAPE '\\'";
    let rows: Vec<(String, String)> = conn
        .prepare(sql)
        .and_then(|mut st| {
            st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<rusqlite::Result<_>>()
        })
        .unwrap_or_default();
    let _ = std::fs::remove_file(&tmp);
    rows.into_iter()
        .filter_map(|(key, value)| {
            let id = key.strip_prefix("gog_")?.to_string();
            let title: serde_json::Value = serde_json::from_str(&value).ok()?;
            let name = title.get("title")?.as_str()?.to_string();
            Some(PcGame {
                store: Store::Gog,
                launch_uri: galaxy_view(&id),
                install_uri: Some(galaxy_view(&id)),
                installed: false,
                install_dir: None,
                playtime_s: None,
                last_played: None,
                images: Vec::new(),
                meta: None,
                name,
                id,
            })
        })
        .collect()
}

fn tempfile_copy(db: &Path) -> std::io::Result<PathBuf> {
    let tmp = std::env::temp_dir().join(format!("gameunite-galaxy-{}.db", std::process::id()));
    std::fs::copy(db, &tmp)?;
    Ok(tmp)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn installed_games_from_registry_values() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("Witcher 3");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("witcher3.exe"), "").unwrap();
        let games = gog_installed(&[
            GogInstall {
                id: "1207664663".into(),
                name: "The Witcher 3".into(),
                dir: dir.clone(),
                exe: dir.join("witcher3.exe"),
            },
            GogInstall {
                id: "1".into(),
                name: "Gone".into(),
                dir: tmp.path().join("gone"),
                exe: tmp.path().join("gone/x.exe"),
            },
        ]);
        assert_eq!(games.len(), 1);
        assert_eq!(games[0].key(), "gog:1207664663");
        assert!(games[0].installed);
        assert_eq!(
            games[0].launch_uri,
            dir.join("witcher3.exe").to_string_lossy()
        );
        assert_eq!(
            games[0].install_uri.as_deref(),
            Some("goggalaxy://openGameView/1207664663")
        );
    }

    #[test]
    fn owned_games_from_the_galaxy_database() {
        let tmp = tempfile::tempdir().unwrap();
        let db = tmp.path().join("galaxy-2.0.db");
        let conn = rusqlite::Connection::open(&db).unwrap();
        conn.execute_batch(
            "CREATE TABLE ProductPurchaseDates (gameReleaseKey TEXT, purchaseDate TEXT);
             CREATE TABLE GamePieceTypes (id INTEGER, type TEXT);
             CREATE TABLE GamePieces (releaseKey TEXT, gamePieceTypeId INTEGER, value TEXT);
             INSERT INTO GamePieceTypes VALUES (1, 'title'), (2, 'meta');
             INSERT INTO ProductPurchaseDates VALUES ('gog_1207664663', 'x'), ('steam_42', 'x');
             INSERT INTO GamePieces VALUES ('gog_1207664663', 1, '{\"title\":\"The Witcher 3\"}'),
                                           ('gog_1207664663', 2, '{}'),
                                           ('steam_42', 1, '{\"title\":\"From Steam\"}');",
        )
        .unwrap();
        drop(conn);
        let games = gog_owned(&db);
        assert_eq!(
            games.len(),
            1,
            "games linked from other stores are left to those stores"
        );
        assert_eq!(games[0].name, "The Witcher 3");
        assert!(!games[0].installed);
        assert!(gog_owned(&tmp.path().join("missing.db")).is_empty());
    }
}
