//! The GameUnite library: SQLite database, import and queries.

pub mod cheevos;
pub mod collections;
pub mod copies;
pub mod edit;
pub mod frontends;
pub mod genre;
pub mod home;
pub mod import;
mod loose;
pub mod query;
pub mod remote;
pub mod scrape;
pub mod search;
mod series;
pub mod smart;
pub mod systems;
pub mod user;

pub use collections::{valid_collection_name, DirtyCollection, DirtyCollections, ORDER_ONLY};
pub use edit::{EditField, EditValue, GameFields, PlayerRange};
pub use frontends::{FrontendCollection, FrontendGame, FrontendMergeReport};
pub use home::{HomeRow, HomeSpec, RowFilter, RowSpec, Shape, MAX_ROWS, ROW_TYPES};
pub use import::{
    ImportBatch, ImportCollection, ImportGame, ImportReport, ImportSystem, SeedUser,
    UnrecognisedEntry, UnrecognisedRow,
};
pub use query::{
    CollectionRef, CollectionRow, GameDetail, GameFilter, GameQuery, GameSummary, GenreCount,
    RemoteRef, Restriction, SortBy, SystemRow,
};
pub use remote::{RemoteGame, RemoteReport};
pub use scrape::{
    QuotaRow, ScrapeField, ScrapeJob, ScrapeScope, ScrapeTarget, ScrapedFields, SourceState,
};
pub use systems::{SystemEntry, SystemSource};
pub use user::{DirtyGame, EsdeDirty, GameQuality, LaunchPrefs, SessionEnd};

use rusqlite::Connection;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// How long a statement waits for another connection's write (the import runs on its own
/// connection while the interface, the game thread and the scraper write on theirs).
const BUSY_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Debug, thiserror::Error)]
pub enum LibraryError {
    #[error(transparent)]
    Sqlite(#[from] rusqlite::Error),
    #[error("the database was made by a newer GameUnite (schema {0})")]
    TooNew(i64),
    /// A refused edit; the text is a code the interface translates (`error.<code>`).
    #[error("{0}")]
    Invalid(&'static str),
}

pub type Result<T> = std::result::Result<T, LibraryError>;

const MIGRATIONS: &[&str] = &[
    include_str!("../migrations/0001_init.sql"),
    include_str!("../migrations/0002_install_dir.sql"),
    include_str!("../migrations/0003_launch.sql"),
    include_str!("../migrations/0004_collections.sql"),
    include_str!("../migrations/0005_manage.sql"),
    include_str!("../migrations/0006_quality.sql"),
    include_str!("../migrations/0007_cheevos.sql"),
    include_str!("../migrations/0008_owned.sql"),
    include_str!("../migrations/0009_roots.sql"),
    include_str!("../migrations/0010_updates.sql"),
    include_str!("../migrations/0011_remote.sql"),
    include_str!("../migrations/0012_store_key.sql"),
    include_str!("../migrations/0013_collection_follow.sql"),
    include_str!("../migrations/0014_kept_info.sql"),
    include_str!("../migrations/0015_scrape_attempts.sql"),
    include_str!("../migrations/0016_play_from.sql"),
    include_str!("../migrations/0017_one_entry.sql"),
    include_str!("../migrations/0018_shared_user_index.sql"),
];

pub struct Library {
    pub(crate) conn: Connection,
    pub(crate) restriction: query::Restriction,
}

impl Library {
    pub fn open(path: &Path) -> Result<Self> {
        let existed = path.exists();
        let conn = Connection::open(path)?;
        Self::init(conn, existed.then(|| path.to_path_buf()))
    }

    /// Second connection for readers that must not wait for writers (the media protocol).
    /// Never migrates: open the read-write library first.
    pub fn open_read_only(path: &Path) -> Result<Self> {
        use rusqlite::OpenFlags;
        let conn = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_ONLY
                | OpenFlags::SQLITE_OPEN_NO_MUTEX
                | OpenFlags::SQLITE_OPEN_URI,
        )?;
        conn.busy_timeout(BUSY_TIMEOUT)?;
        let lib = Self {
            conn,
            restriction: query::Restriction::default(),
        };
        let v = lib.schema_version()?;
        if v > MIGRATIONS.len() as i64 {
            return Err(LibraryError::TooNew(v));
        }
        Ok(lib)
    }

    pub fn open_in_memory() -> Result<Self> {
        Self::init(Connection::open_in_memory()?, None)
    }

    fn init(conn: Connection, backup_base: Option<PathBuf>) -> Result<Self> {
        conn.busy_timeout(BUSY_TIMEOUT)?;
        conn.pragma_update_and_check(None, "journal_mode", "WAL", |r| r.get::<_, String>(0))?;
        conn.pragma_update(None, "foreign_keys", true)?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        let mut lib = Self {
            conn,
            restriction: query::Restriction::default(),
        };
        lib.migrate(backup_base.as_deref())?;
        Ok(lib)
    }

    fn migrate(&mut self, backup_base: Option<&Path>) -> Result<()> {
        let current = self.schema_version()?;
        let target = MIGRATIONS.len() as i64;
        if current > target {
            return Err(LibraryError::TooNew(current));
        }
        if current == target {
            return Ok(());
        }
        if let (Some(base), true) = (backup_base, current > 0) {
            let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
            let bak = base.with_extension(format!("db.bak-{stamp}"));
            self.conn
                .execute("VACUUM INTO ?1", [bak.to_string_lossy().into_owned()])?;
        }
        for (i, sql) in MIGRATIONS.iter().enumerate().skip(current as usize) {
            let tx = self
                .conn
                .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
            tx.execute_batch(sql)?;
            tx.pragma_update(None, "user_version", (i + 1) as i64)?;
            tx.commit()?;
        }
        // A library from before D50 has its copies side by side until this.
        self.group_copies()
    }

    pub fn schema_version(&self) -> Result<i64> {
        Ok(self
            .conn
            .pragma_query_value(None, "user_version", |r| r.get(0))?)
    }

    /// What every query lets through (Kid mode).
    pub fn set_restriction(&mut self, r: query::Restriction) {
        self.restriction = r;
    }

    pub fn restriction(&self) -> query::Restriction {
        self.restriction
    }
}

/// Whitespace collapsed, cut at a word before `max` characters, with `…`.
pub fn excerpt(text: &str, max: usize) -> String {
    let t = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if t.chars().count() <= max {
        return t;
    }
    let cut: String = t.chars().take(max).collect();
    let cut = match cut.rfind(' ') {
        Some(i) if i > cut.len() / 2 => &cut[..i],
        _ => cut.as_str(),
    };
    format!("{}…", cut.trim_end_matches([',', ';', ':', '.', ' ']))
}

/// Lower-case name without accents, used for sorting and letter jumps.
pub fn sort_name(name: &str) -> String {
    name.trim()
        .to_lowercase()
        .chars()
        .map(gu_core::title::fold)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::OptionalExtension;

    #[test]
    fn excerpt_cuts_at_a_word() {
        assert_eq!(excerpt("Court.", 280), "Court.");
        assert_eq!(excerpt("  deux\n\nlignes  ", 280), "deux lignes");
        let long = "mot ".repeat(100);
        let e = excerpt(&long, 30);
        assert!(e.ends_with('…'), "{e}");
        assert!(e.chars().count() <= 31, "{e}");
        assert!(!e.contains("  "));
    }

    #[test]
    fn sort_names_ignore_case_and_accents() {
        assert_eq!(sort_name("  Écho Night "), "echo night");
        assert_eq!(sort_name("Pokémon Émeraude"), "pokemon emeraude");
        assert_eq!(sort_name("Œil"), "oil");
        let mut v = vec![sort_name("Zelda"), sort_name("Écho"), sort_name("Donkey")];
        v.sort();
        assert_eq!(v, vec!["donkey", "echo", "zelda"]);
    }

    #[test]
    fn read_only_connection_reads_but_cannot_write() {
        let tmp = tempfile::tempdir().unwrap();
        let db = tmp.path().join("gameunite.db");
        let _rw = Library::open(&db).unwrap();
        let ro = Library::open_read_only(&db).unwrap();
        assert_eq!(ro.schema_version().unwrap(), MIGRATIONS.len() as i64);
        assert!(ro
            .conn
            .execute(
                "INSERT INTO collections (name, kind) VALUES ('x', 'custom')",
                []
            )
            .is_err());
    }

    #[test]
    fn a_writer_waits_for_another_connection_instead_of_failing() {
        let tmp = tempfile::tempdir().unwrap();
        let db = tmp.path().join("gameunite.db");
        let mut a = Library::open(&db).unwrap();
        let mut b = Library::open(&db).unwrap();
        let tx = a
            .conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .unwrap();
        tx.execute("CREATE TABLE t (x INTEGER)", []).unwrap();
        let writer = std::thread::spawn(move || {
            // The import's long transaction on the other connection: b must wait for it.
            let t = b
                .conn
                .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
                .map(|t| t.commit());
            (t.is_ok(), b)
        });
        std::thread::sleep(std::time::Duration::from_millis(300));
        tx.commit().unwrap();
        let (ok, _) = writer.join().unwrap();
        assert!(ok, "the second writer got SQLITE_BUSY instead of waiting");
    }

    #[test]
    fn migrating_an_old_database_makes_a_backup() {
        let tmp = tempfile::tempdir().unwrap();
        let db = tmp.path().join("gameunite.db");
        {
            let conn = rusqlite::Connection::open(&db).unwrap();
            conn.execute_batch(MIGRATIONS[0]).unwrap();
            conn.pragma_update(None, "user_version", 1).unwrap();
        }
        let lib = Library::open(&db).unwrap();
        assert_eq!(lib.schema_version().unwrap(), MIGRATIONS.len() as i64);
        let backups = std::fs::read_dir(tmp.path())
            .unwrap()
            .filter(|e| {
                e.as_ref()
                    .unwrap()
                    .file_name()
                    .to_string_lossy()
                    .contains(".bak-")
            })
            .count();
        assert_eq!(backups, 1);
    }

    #[test]
    fn creates_schema_and_reopens() {
        let tmp = tempfile::tempdir().unwrap();
        let db = tmp.path().join("gameunite.db");
        {
            let lib = Library::open(&db).unwrap();
            assert_eq!(lib.schema_version().unwrap(), MIGRATIONS.len() as i64);
        }
        let lib = Library::open(&db).unwrap();
        assert_eq!(lib.schema_version().unwrap(), MIGRATIONS.len() as i64);
        let backups = std::fs::read_dir(tmp.path())
            .unwrap()
            .filter(|e| {
                e.as_ref()
                    .unwrap()
                    .file_name()
                    .to_string_lossy()
                    .contains(".bak-")
            })
            .count();
        assert_eq!(backups, 0, "no backup when nothing migrates");
    }

    #[test]
    fn refuses_newer_database() {
        let tmp = tempfile::tempdir().unwrap();
        let db = tmp.path().join("gameunite.db");
        drop(Library::open(&db).unwrap());
        let conn = rusqlite::Connection::open(&db).unwrap();
        conn.pragma_update(None, "user_version", 99).unwrap();
        drop(conn);
        assert!(matches!(Library::open(&db), Err(LibraryError::TooNew(99))));
    }

    #[test]
    fn fts5_is_available() {
        let lib = Library::open_in_memory().unwrap();
        lib.conn
            .execute(
                "INSERT INTO games_fts(rowid, name) VALUES (1, 'Pokémon Émeraude')",
                [],
            )
            .unwrap();
        let n: i64 = lib
            .conn
            .query_row(
                "SELECT count(*) FROM games_fts WHERE games_fts MATCH 'emer*'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(n, 1, "diacritics are folded");
    }

    #[test]
    fn migration_5_tables() {
        let lib = Library::open_in_memory().unwrap();
        lib.conn
            .execute_batch(
                "INSERT INTO systems (id, name, full_name, rom_dir, extensions, platform_ids) VALUES ('snes', 's', 's', '', '', '');
                 INSERT INTO games (id, system_id, path, name, sort_name, source, added_at, updated_at)
                   VALUES (1, 'snes', 'A.zip', 'A', 'a', 'esde', 0, 0);
                 INSERT INTO game_locks (game_id, field, original) VALUES (1, 'name', '\"A\"');
                 INSERT INTO esde_dirty (game_id, field) VALUES (1, 'meta:name'), (1, 'favorite');
                 INSERT INTO scrape_jobs (game_id, queued_at, seq) VALUES (1, 0, 1);
                 INSERT INTO scrape_quota (source, used, max) VALUES ('screenscraper', 1, 10000);",
            )
            .unwrap();
        assert!(
            lib.conn
                .execute(
                    "INSERT INTO esde_dirty (game_id, field) VALUES (1, 'bogus')",
                    []
                )
                .is_err(),
            "unknown groups are still refused"
        );
        let detail: Option<String> = lib
            .conn
            .query_row("SELECT detail FROM scrape_state LIMIT 1", [], |r| r.get(0))
            .optional()
            .unwrap()
            .flatten();
        assert_eq!(detail, None);
    }

    #[test]
    fn migration_14_asks_again_for_what_imports_erased() {
        let conn = Connection::open_in_memory().unwrap();
        for sql in &MIGRATIONS[..13] {
            conn.execute_batch(sql).unwrap();
        }
        conn.pragma_update(None, "user_version", 13).unwrap();
        conn.execute_batch(
            "INSERT INTO systems (id, name, full_name, rom_dir, extensions, platform_ids)
               VALUES ('pcgames', 's', 's', '', '', ''), ('snes', 's', 's', '', '', '');
             INSERT INTO games (id, system_id, path, name, sort_name, source, added_at, updated_at, description)
               VALUES (1, 'pcgames', 'epic:a', 'Erased', 'a', 'epic', 0, 0, NULL),
                      (2, 'pcgames', 'epic:b', 'Unknown', 'b', 'epic', 0, 0, NULL),
                      (3, 'pcgames', 'steam:1', 'Kept', 'c', 'steam', 0, 0, 'text'),
                      (4, 'snes', 'D.zip', 'Unknown rom', 'd', 'esde', 0, 0, NULL),
                      (5, 'snes', 'E.zip', 'Images only', 'e', 'esde', 0, 0, NULL);
             INSERT INTO scrape_state (game_id, source, status, detail)
               VALUES (1, 'launchbox', 'found', 'fields, cover'), (2, 'launchbox', 'not_found', NULL),
                      (3, 'launchbox', 'found', 'fields'), (4, 'launchbox', 'not_found', NULL),
                      (5, 'libretro', 'found', 'cover');",
        )
        .unwrap();
        conn.execute_batch(MIGRATIONS[13]).unwrap();
        let ids = |sql: &str| -> Vec<i64> {
            let mut stmt = conn.prepare(sql).unwrap();
            let rows = stmt.query_map([], |r| r.get(0)).unwrap();
            rows.collect::<rusqlite::Result<_>>().unwrap()
        };
        assert_eq!(ids("SELECT game_id FROM scrape_jobs ORDER BY seq"), [1, 2]);
        assert_eq!(
            ids("SELECT game_id FROM scrape_state ORDER BY game_id"),
            [3, 4, 5]
        );
        // The next one asks again for the games found without a cover.
        conn.execute_batch("INSERT INTO media (game_id, kind, path) VALUES (3, 'cover', 'c.png');")
            .unwrap();
        conn.execute_batch(MIGRATIONS[14]).unwrap();
        assert_eq!(
            ids("SELECT game_id FROM scrape_jobs ORDER BY seq"),
            [1, 2, 5]
        );
    }
}
