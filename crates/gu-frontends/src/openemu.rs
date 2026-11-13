//! OpenEmu reader: its Core Data SQLite store `Library.storedata`
//! (`~/Library/Application Support/OpenEmu/Game Library`).
//!
//! The store is read-only here: OpenEmu owns it and GameUnite never writes to it. ROM
//! locations are relative URLs against the `romsFolderURL` kept in the store metadata
//! (OpenEmu's `OEDBRom.url`), so both are read together. The schema comes from OpenEmu's
//! `OEDatabase 1.3.xcdatamodel` (OpenEmu/OpenEmu on GitHub); the fixture built by the tests is
//! synthetic, not captured from a Mac.

use crate::{ExtGame, Installed, Kind, Snapshot};
use gu_core::MediaKind;
use rusqlite::{Connection, OpenFlags};
use std::path::{Path, PathBuf};

/// File name of the Core Data store inside the OpenEmu library folder.
pub const DB_NAME: &str = "Library.storedata";

/// Core Data stores dates as seconds since 2001-01-01; Unix seconds start 30 years earlier.
const CORE_DATA_EPOCH: f64 = 978_307_200.0;

/// OpenEmu's library folder for this home.
pub fn default_library_dir(home: &Path) -> PathBuf {
    home.join("Library")
        .join("Application Support")
        .join("OpenEmu")
        .join("Game Library")
}

/// The OpenEmu library when this home has one.
pub fn detect(home: &Path) -> Option<Installed> {
    let dir = default_library_dir(home);
    dir.join(DB_NAME).is_file().then_some(Installed {
        kind: Kind::OpenEmu,
        dir,
    })
}

/// Reads the library rooted at `dir` (the folder holding `Library.storedata`).
pub fn read(dir: &Path) -> Snapshot {
    let mut snap = Snapshot::default();
    let db = dir.join(DB_NAME);
    let conn = match Connection::open_with_flags(&db, OpenFlags::SQLITE_OPEN_READ_ONLY) {
        Ok(c) => c,
        Err(e) => {
            warn(
                &mut snap.warnings,
                format!("OpenEmu: cannot open {}: {e}", db.display()),
            );
            return snap;
        }
    };
    match read_rows(&conn, dir) {
        Ok(s) => snap = s,
        Err(e) => warn(&mut snap.warnings, format!("OpenEmu: {e}")),
    }
    snap
}

fn read_rows(conn: &Connection, dir: &Path) -> Result<Snapshot, String> {
    let roms = roms_folder(conn, dir);
    let mut snap = Snapshot::default();
    let mut stmt = conn
        .prepare(
            "SELECT g.Z_PK, g.ZNAME, g.ZGAMETITLE, g.ZGAMEDESCRIPTION, g.ZRATING,
                    s.ZSHORTNAME, s.ZNAME,
                    (SELECT ZLOCATION FROM ZROM WHERE ZGAME = g.Z_PK ORDER BY Z_PK LIMIT 1),
                    (SELECT MAX(ZFAVORITE) FROM ZROM WHERE ZGAME = g.Z_PK),
                    (SELECT SUM(ZPLAYCOUNT) FROM ZROM WHERE ZGAME = g.Z_PK),
                    (SELECT SUM(ZPLAYTIME) FROM ZROM WHERE ZGAME = g.Z_PK),
                    (SELECT MAX(ZLASTPLAYED) FROM ZROM WHERE ZGAME = g.Z_PK),
                    (SELECT ZFILENAME FROM ZROM WHERE ZGAME = g.Z_PK ORDER BY Z_PK LIMIT 1),
                    i.ZRELATIVEPATH
             FROM ZGAME g
             LEFT JOIN ZSYSTEM s ON s.Z_PK = g.ZSYSTEM
             LEFT JOIN ZIMAGE i ON i.Z_PK = g.ZBOXIMAGE
             ORDER BY g.Z_PK",
        )
        .map_err(|e| e.to_string())?;

    let mut rows = stmt.query([]).map_err(|e| e.to_string())?;
    let mut skipped = 0usize;
    while let Some(row) = rows.next().map_err(|e| e.to_string())? {
        let name: Option<String> = row.get(1).map_err(|e| e.to_string())?;
        let title: Option<String> = row.get(2).map_err(|e| e.to_string())?;
        let description: Option<String> = row.get(3).map_err(|e| e.to_string())?;
        let rating: Option<i64> = row.get(4).map_err(|e| e.to_string())?;
        let shortname: Option<String> = row.get(5).map_err(|e| e.to_string())?;
        let system_name: Option<String> = row.get(6).map_err(|e| e.to_string())?;
        let location: Option<String> = row.get(7).map_err(|e| e.to_string())?;
        let favorite: Option<i64> = row.get(8).map_err(|e| e.to_string())?;
        let play_count: Option<i64> = row.get(9).map_err(|e| e.to_string())?;
        let play_time: Option<f64> = row.get(10).map_err(|e| e.to_string())?;
        let last_played: Option<f64> = row.get(11).map_err(|e| e.to_string())?;
        let file_name: Option<String> = row.get(12).map_err(|e| e.to_string())?;
        let cover: Option<String> = row.get(13).map_err(|e| e.to_string())?;

        let Some(location) = location.filter(|l| !l.trim().is_empty()) else {
            skipped += 1;
            continue;
        };
        let file = rom_path(&location, &roms);
        let name = display_name(name, title, file_name.as_deref(), &file);
        let mut media = Vec::new();
        if let Some(relative) = cover.filter(|c| !c.trim().is_empty()) {
            let path = dir.join("Artwork").join(percent_decode(&relative));
            if path.is_file() {
                media.push((MediaKind::Cover, path));
            }
        }
        snap.games.push(ExtGame {
            file,
            platform: shortname.or(system_name),
            name: Some(name),
            description: description.filter(|d| !d.trim().is_empty()),
            release_date: None,
            developer: None,
            publisher: None,
            genre: None,
            players: None,
            rating: rating
                .filter(|r| (0..=5).contains(r))
                .map(|r| (r as f32 / 5.0).clamp(0.0, 1.0)),
            favorite: favorite.is_some_and(|f| f != 0),
            hidden: false,
            play_count: play_count.unwrap_or(0).max(0) as u32,
            playtime_s: play_time.filter(|s| *s > 0.0).unwrap_or(0.0) as u64,
            last_played: last_played
                .filter(|d| *d > 0.0)
                .map(|d| (d + CORE_DATA_EPOCH).round() as i64),
            media,
        });
    }
    if skipped > 0 {
        warn(
            &mut snap.warnings,
            format!("OpenEmu: {skipped} game(s) without a ROM file were skipped"),
        );
    }
    Ok(snap)
}

/// The folder ROM locations are relative to, from the store metadata (`romsFolderURL`);
/// OpenEmu's default is `<library>/roms`.
fn roms_folder(conn: &Connection, dir: &Path) -> PathBuf {
    let value = conn
        .query_row("SELECT Z_PLIST FROM Z_METADATA LIMIT 1", [], |row| {
            row.get::<_, Vec<u8>>(0)
        })
        .ok()
        .and_then(|bytes| plist::from_bytes::<plist::Value>(&bytes).ok())
        .and_then(|value| {
            value
                .as_dictionary()
                .and_then(|d| d.get("romsFolderURL"))
                .and_then(|v| v.as_string())
                .map(str::to_owned)
        });
    resolve_folder(value.as_deref(), dir)
}

fn resolve_folder(value: Option<&str>, library_dir: &Path) -> PathBuf {
    match value {
        Some(v) if v.starts_with("file://") => {
            PathBuf::from(percent_decode(v.trim_start_matches("file://")))
        }
        Some(v) if v.starts_with('/') => PathBuf::from(percent_decode(v)),
        Some(v) => library_dir.join(percent_decode(v.trim_start_matches("./"))),
        None => library_dir.join("roms"),
    }
}

fn rom_path(location: &str, roms_folder: &Path) -> PathBuf {
    if let Some(absolute) = location.strip_prefix("file://") {
        PathBuf::from(percent_decode(absolute))
    } else if location.starts_with('/') {
        PathBuf::from(percent_decode(location))
    } else {
        roms_folder.join(percent_decode(location))
    }
}

fn display_name(
    name: Option<String>,
    title: Option<String>,
    file_name: Option<&str>,
    file: &Path,
) -> String {
    name.filter(|n| !n.trim().is_empty())
        .or(title.filter(|t| !t.trim().is_empty()))
        .or_else(|| {
            file_name
                .filter(|f| !f.trim().is_empty())
                .map(str::to_owned)
        })
        .or_else(|| {
            file.file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .filter(|s| !s.is_empty())
        })
        .unwrap_or_else(|| file.to_string_lossy().into_owned())
}

/// URL paths are percent-encoded (`Super%20Mario%20World.sfc`).
fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(high), Some(low)) = (hex(bytes[i + 1]), hex(bytes[i + 2])) {
                out.push(high * 16 + low);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn warn(warnings: &mut Vec<String>, message: String) {
    // One line per distinct problem: the setup shows these as a short list.
    if !warnings.contains(&message) {
        warnings.push(message);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::params;

    fn touch(path: &Path) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, b"").unwrap();
    }

    /// The tables the reader touches, as Core Data names them for `OEDatabase 1.3`.
    fn store(dir: &Path, metadata: Option<&str>) {
        std::fs::create_dir_all(dir).unwrap();
        let conn = Connection::open(dir.join(DB_NAME)).unwrap();
        conn.execute_batch(
            "CREATE TABLE ZSYSTEM (Z_PK INTEGER PRIMARY KEY, ZSHORTNAME TEXT, ZNAME TEXT);
             CREATE TABLE ZGAME (Z_PK INTEGER PRIMARY KEY, ZNAME TEXT, ZGAMETITLE TEXT,
                 ZGAMEDESCRIPTION TEXT, ZRATING INTEGER, ZSYSTEM INTEGER, ZBOXIMAGE INTEGER);
             CREATE TABLE ZROM (Z_PK INTEGER PRIMARY KEY, ZGAME INTEGER, ZLOCATION TEXT,
                 ZFAVORITE INTEGER, ZPLAYCOUNT INTEGER, ZPLAYTIME REAL, ZLASTPLAYED REAL,
                 ZFILENAME TEXT);
             CREATE TABLE ZIMAGE (Z_PK INTEGER PRIMARY KEY, ZRELATIVEPATH TEXT);
             CREATE TABLE Z_METADATA (Z_VERSION INTEGER, Z_UUID TEXT, Z_PLIST BLOB);",
        )
        .unwrap();
        if let Some(folder) = metadata {
            let mut dict = plist::Dictionary::new();
            dict.insert(
                "romsFolderURL".into(),
                plist::Value::String(folder.to_owned()),
            );
            let mut bytes = Vec::new();
            plist::to_writer_xml(&mut bytes, &plist::Value::Dictionary(dict)).unwrap();
            conn.execute(
                "INSERT INTO Z_METADATA (Z_VERSION, Z_UUID, Z_PLIST) VALUES (1, 'u', ?1)",
                params![bytes],
            )
            .unwrap();
        }
    }

    #[test]
    fn reads_titles_paths_play_counts_and_covers() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("Game Library");
        store(&dir, Some("./roms"));
        let conn = Connection::open(dir.join(DB_NAME)).unwrap();
        conn.execute_batch(
            "INSERT INTO ZSYSTEM (Z_PK, ZSHORTNAME, ZNAME) VALUES (1, 'snes', 'Super Nintendo');
             INSERT INTO ZSYSTEM (Z_PK, ZSHORTNAME, ZNAME) VALUES (2, 'psx', 'PlayStation');
             INSERT INTO ZGAME (Z_PK, ZNAME, ZGAMETITLE, ZGAMEDESCRIPTION, ZRATING, ZSYSTEM, ZBOXIMAGE)
                 VALUES (1, 'Super Mario World', 'Super Mario World (USA)', 'A classic.', 4, 1, 1);
             INSERT INTO ZGAME (Z_PK, ZNAME, ZGAMETITLE, ZGAMEDESCRIPTION, ZRATING, ZSYSTEM)
                 VALUES (2, 'Final Fantasy VII', NULL, NULL, 5, 2);
             INSERT INTO ZGAME (Z_PK, ZNAME, ZGAMETITLE, ZGAMEDESCRIPTION, ZRATING, ZSYSTEM)
                 VALUES (3, 'Nothing To Play', NULL, NULL, 0, 1);
             INSERT INTO ZIMAGE (Z_PK, ZRELATIVEPATH) VALUES (1, 'Super%20Mario%20World.png');
             INSERT INTO ZROM (Z_PK, ZGAME, ZLOCATION, ZFAVORITE, ZPLAYCOUNT, ZPLAYTIME, ZLASTPLAYED, ZFILENAME)
                 VALUES (1, 1, 'snes/Super%20Mario%20World.sfc', 1, 7, 3600.5, 1700000000.0 - 978307200.0, 'Super Mario World.sfc');
             INSERT INTO ZROM (Z_PK, ZGAME, ZLOCATION, ZFAVORITE, ZPLAYCOUNT, ZPLAYTIME, ZLASTPLAYED, ZFILENAME)
                 VALUES (2, 1, 'snes/Super%20Mario%20World%20(Rev%201).sfc', 0, 3, 60.0, 0, NULL);
             INSERT INTO ZROM (Z_PK, ZGAME, ZLOCATION, ZFAVORITE, ZPLAYCOUNT, ZPLAYTIME, ZLASTPLAYED, ZFILENAME)
                 VALUES (3, 2, 'file:///Volumes/NAS/psx/Final%20Fantasy%20VII.cue', 0, 1, 10.0, NULL, NULL);",
        )
        .unwrap();
        touch(&dir.join("Artwork/Super Mario World.png"));

        let snap = read(&dir);

        assert_eq!(snap.warnings.len(), 1, "{:?}", snap.warnings);
        assert!(snap.warnings[0].contains("without a ROM file"));
        assert_eq!(snap.games.len(), 2, "the game without a ROM is skipped");
        let mario = &snap.games[0];
        assert_eq!(mario.name.as_deref(), Some("Super Mario World"));
        assert_eq!(mario.platform.as_deref(), Some("snes"));
        assert_eq!(mario.file, dir.join("roms/snes/Super Mario World.sfc"));
        assert_eq!(mario.description.as_deref(), Some("A classic."));
        assert_eq!(mario.rating, Some(0.8));
        assert!(mario.favorite);
        assert_eq!(mario.play_count, 10, "play counts are summed over the ROMs");
        assert_eq!(mario.playtime_s, 3660);
        assert_eq!(mario.last_played, Some(1_700_000_000));
        assert_eq!(
            mario.media,
            vec![(MediaKind::Cover, dir.join("Artwork/Super Mario World.png"))]
        );

        let ff7 = &snap.games[1];
        assert_eq!(
            ff7.file,
            PathBuf::from("/Volumes/NAS/psx/Final Fantasy VII.cue")
        );
        assert_eq!(ff7.play_count, 1);
        assert_eq!(ff7.last_played, None);
    }

    #[test]
    fn without_metadata_the_default_roms_folder_is_used() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("Game Library");
        store(&dir, None);
        let conn = Connection::open(dir.join(DB_NAME)).unwrap();
        conn.execute_batch(
            "INSERT INTO ZSYSTEM (Z_PK, ZSHORTNAME, ZNAME) VALUES (1, 'gba', 'Game Boy Advance');
             INSERT INTO ZGAME (Z_PK, ZNAME, ZRATING, ZSYSTEM) VALUES (1, 'Metroid Fusion', 3, 1);
             INSERT INTO ZROM (Z_PK, ZGAME, ZLOCATION, ZFAVORITE, ZPLAYCOUNT) VALUES (1, 1, 'gba/Metroid%20Fusion.gba', 0, 0);",
        )
        .unwrap();

        let snap = read(&dir);

        assert_eq!(snap.games[0].file, dir.join("roms/gba/Metroid Fusion.gba"));
        assert_eq!(snap.games[0].rating, Some(0.6));
    }

    #[test]
    fn a_missing_store_is_reported_not_panicking() {
        let tmp = tempfile::tempdir().unwrap();
        let snap = read(tmp.path());
        assert!(snap.games.is_empty());
        assert!(snap.warnings[0].contains("OpenEmu: cannot open"));
    }

    #[test]
    fn detection_needs_the_store_in_the_openemu_library() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path();
        assert!(detect(home).is_none());
        touch(&default_library_dir(home).join(DB_NAME));
        let found = detect(home).unwrap();
        assert_eq!(found.kind, Kind::OpenEmu);
        assert_eq!(found.dir, default_library_dir(home));
    }
}
