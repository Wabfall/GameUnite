#![allow(clippy::unwrap_used)] // The helpers of the tests, as the tests.

use gu_core::MediaKind;
use gu_frontends::litedb_v4::{Database, Value};
use gu_frontends::playnite::{default_library_dir, detect, read};
use gu_frontends::Kind;
use std::fs;
use std::path::{Path, PathBuf};

// ---------------------------------------------------------------------------
// Synthetic LiteDB v4 fixture builder (no real Playnite data is committed).
// ---------------------------------------------------------------------------

const PAGE: usize = 4096;
const MAGIC: &[u8] = b"** This is a LiteDB file **";
const NO_PAGE: u32 = u32::MAX;

#[derive(Clone)]
enum B {
    Null,
    Bool(bool),
    I32(i32),
    I64(i64),
    F64(f64),
    Str(String),
    Bin(Vec<u8>),
    Date(i64),
    Id(Vec<u8>),
    Doc(Vec<(&'static str, B)>),
    Arr(Vec<B>),
}

fn put_u16(buf: &mut [u8], off: usize, v: u16) {
    buf[off..off + 2].copy_from_slice(&v.to_le_bytes());
}

fn put_u32(buf: &mut [u8], off: usize, v: u32) {
    buf[off..off + 4].copy_from_slice(&v.to_le_bytes());
}

fn put_i32(buf: &mut [u8], off: usize, v: i32) {
    buf[off..off + 4].copy_from_slice(&v.to_le_bytes());
}

fn put_i64(buf: &mut [u8], off: usize, v: i64) {
    buf[off..off + 8].copy_from_slice(&v.to_le_bytes());
}

fn encode_element(out: &mut Vec<u8>, name: &str, value: &B) {
    let type_byte = match value {
        B::Null => 0x0A,
        B::Bool(_) => 0x08,
        B::I32(_) => 0x10,
        B::I64(_) => 0x12,
        B::F64(_) => 0x01,
        B::Str(_) => 0x02,
        B::Bin(_) => 0x05,
        B::Date(_) => 0x09,
        B::Id(_) => 0x07,
        B::Doc(_) => 0x03,
        B::Arr(_) => 0x04,
    };
    out.push(type_byte);
    out.extend_from_slice(name.as_bytes());
    out.push(0);
    match value {
        B::Null => {}
        B::Bool(v) => out.push(u8::from(*v)),
        B::I32(v) => out.extend_from_slice(&v.to_le_bytes()),
        B::I64(v) => out.extend_from_slice(&v.to_le_bytes()),
        B::F64(v) => out.extend_from_slice(&v.to_le_bytes()),
        B::Date(v) => out.extend_from_slice(&v.to_le_bytes()),
        B::Id(v) => out.extend_from_slice(v),
        B::Str(v) => {
            out.extend_from_slice(&((v.len() as i32) + 1).to_le_bytes());
            out.extend_from_slice(v.as_bytes());
            out.push(0);
        }
        B::Bin(v) => {
            out.extend_from_slice(&(v.len() as i32).to_le_bytes());
            out.push(0x04);
            out.extend_from_slice(v);
        }
        B::Doc(fields) => out.extend_from_slice(&encode_doc(fields)),
        B::Arr(items) => {
            let mut body = Vec::new();
            for (i, item) in items.iter().enumerate() {
                encode_element(&mut body, &i.to_string(), item);
            }
            out.extend_from_slice(&((body.len() as i32) + 5).to_le_bytes());
            out.extend_from_slice(&body);
            out.push(0);
        }
    }
}

fn encode_doc(fields: &[(&str, B)]) -> Vec<u8> {
    let mut body = Vec::new();
    for (name, value) in fields {
        encode_element(&mut body, name, value);
    }
    let mut out = Vec::with_capacity(body.len() + 5);
    out.extend_from_slice(&((body.len() as i32) + 5).to_le_bytes());
    out.extend_from_slice(&body);
    out.push(0);
    out
}

fn new_page(id: u32, page_type: u8) -> Vec<u8> {
    let mut page = vec![0u8; PAGE];
    put_u32(&mut page, 0, id);
    page[4] = page_type;
    put_u32(&mut page, 5, NO_PAGE);
    put_u32(&mut page, 9, NO_PAGE);
    page
}

fn empty_page(id: u32) -> Vec<u8> {
    new_page(id, 0)
}

fn header_page(last_page_id: u32, collection: &str, collection_page: u32) -> Vec<u8> {
    let mut page = new_page(0, 1);
    page[25..25 + MAGIC.len()].copy_from_slice(MAGIC);
    page[52] = 7;
    put_u32(&mut page, 59, last_page_id);
    page[65..85].fill(0);
    page[101] = 1;
    let mut off = 102;
    put_i32(&mut page, off, collection.len() as i32);
    off += 4;
    page[off..off + collection.len()].copy_from_slice(collection.as_bytes());
    off += collection.len();
    put_u32(&mut page, off, collection_page);
    page
}

fn collection_page(id: u32, name: &str, document_count: i64) -> Vec<u8> {
    let mut page = new_page(id, 2);
    put_i32(&mut page, 25, name.len() as i32);
    page[29..29 + name.len()].copy_from_slice(name.as_bytes());
    put_i64(&mut page, 29 + name.len(), document_count);
    page
}

fn data_page(id: u32, blocks: &[(u16, Option<u32>, Vec<u8>)]) -> Vec<u8> {
    let mut page = new_page(id, 4);
    put_u16(&mut page, 13, blocks.len() as u16);
    let mut off = 25;
    for (index, extend, data) in blocks {
        put_u16(&mut page, off, *index);
        put_u32(&mut page, off + 2, extend.unwrap_or(NO_PAGE));
        put_u16(&mut page, off + 6, data.len() as u16);
        page[off + 8..off + 8 + data.len()].copy_from_slice(data);
        off += 8 + data.len();
    }
    assert!(off <= PAGE, "data page overflow");
    page
}

fn extend_page(id: u32, data: &[u8]) -> Vec<u8> {
    let mut page = new_page(id, 5);
    put_u16(&mut page, 13, data.len() as u16);
    page[25..25 + data.len()].copy_from_slice(data);
    page
}

/// Writes a minimal LiteDB v4 database with one collection and no indexes.
/// Documents larger than a small threshold use an Extend page chain.
fn write_litedb(path: &Path, collection: &str, docs: &[Vec<(&'static str, B)>]) {
    let mut pages: Vec<Vec<u8>> = vec![
        vec![0u8; PAGE],
        empty_page(1),
        collection_page(2, collection, docs.len() as i64),
        vec![0u8; PAGE],
    ];
    let mut blocks = Vec::new();
    for (i, doc) in docs.iter().enumerate() {
        let bson = encode_doc(doc);
        if bson.len() > 120 {
            let first = bson[..64].to_vec();
            let rest = bson[64..].to_vec();
            assert!(
                rest.len() <= PAGE - 25,
                "test document too large for one Extend page"
            );
            let extend_id = pages.len() as u32;
            pages.push(extend_page(extend_id, &rest));
            blocks.push((i as u16, Some(extend_id), first));
        } else {
            blocks.push((i as u16, None, bson));
        }
    }
    pages[3] = data_page(3, &blocks);
    let last_page_id = pages.len() as u32 - 1;
    pages[0] = header_page(last_page_id, collection, 2);

    let mut file = Vec::with_capacity(pages.len() * PAGE);
    for page in &pages {
        assert_eq!(page.len(), PAGE);
        file.extend_from_slice(page);
    }
    fs::write(path, file).unwrap();
}

// ---------------------------------------------------------------------------
// Fixture
// ---------------------------------------------------------------------------

fn guid(n: u8) -> Vec<u8> {
    vec![n; 16]
}

struct Fixture {
    _tmp: tempfile::TempDir,
    home: PathBuf,
    library: PathBuf,
    roms: PathBuf,
}

fn build_fixture() -> Fixture {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().to_path_buf();
    let library = default_library_dir(&home);
    fs::create_dir_all(library.join("files/cover_guid")).unwrap();
    fs::create_dir_all(library.join("files/fanart_guid")).unwrap();
    fs::write(library.join("files/cover_guid/cover.jpg"), b"cover").unwrap();
    fs::write(library.join("files/fanart_guid/fanart.png"), b"fanart").unwrap();

    let roms = home.join("roms");
    fs::create_dir_all(roms.join("snes")).unwrap();
    for rom in ["Game A.sfc", "Game B.sfc", "Game B (disc 2).sfc"] {
        fs::write(roms.join("snes").join(rom), b"rom").unwrap();
    }
    fs::write(roms.join("snes/playlist.m3u"), b"Game B.sfc\n").unwrap();

    let rom_root = roms.to_string_lossy().into_owned();
    let rom = |name: &str| {
        B::Doc(vec![
            ("Name", B::Str(name.to_string())),
            ("Path", B::Str(format!("{{InstallDir}}/snes/{name}"))),
        ])
    };

    let multi = vec![
        ("_id", B::Bin(guid(100))),
        ("GameId", B::Bin(guid(101))),
        ("Name", B::Str("Multi Disc Game".to_string())),
        ("InstallDirectory", B::Str(rom_root.clone())),
        (
            "Roms",
            B::Arr(vec![
                rom("Game B.sfc"),
                rom("Game B (disc 2).sfc"),
                rom("playlist.m3u"),
            ]),
        ),
        ("PlatformIds", B::Arr(vec![B::Bin(guid(1))])),
        ("Favorite", B::Bool(true)),
        ("Hidden", B::Bool(false)),
        ("Playtime", B::I64(3600)),
        ("PlayCount", B::I64(5)),
        ("LastActivity", B::Date(1_700_000_000_500)),
        ("RecentActivity", B::Date(1_900_000_000_000)),
        ("CoverImage", B::Str("cover_guid/missing.jpg".to_string())),
    ];

    let rich = vec![
        ("_id", B::Bin(guid(102))),
        ("GameId", B::Bin(guid(103))),
        ("Name", B::Str("Rich Game".to_string())),
        ("InstallDirectory", B::Str(rom_root.clone())),
        (
            "Roms",
            B::Arr(vec![B::Doc(vec![
                ("Name", B::Str("Cartridge".to_string())),
                ("Path", B::Str("{InstallDir}/snes/Game A.sfc".to_string())),
            ])]),
        ),
        (
            "PlatformIds",
            B::Arr(vec![B::Bin(guid(1)), B::Bin(guid(2))]),
        ),
        ("DeveloperIds", B::Arr(vec![B::Bin(guid(10))])),
        ("PublisherIds", B::Arr(vec![B::Bin(guid(11))])),
        ("GenreIds", B::Arr(vec![B::Bin(guid(20))])),
        ("ReleaseDate", B::Str("1994-08-27".to_string())),
        (
            "Description",
            B::Str(
                "<p>Hello &amp; welcome.</p><p>Second &lt;line&gt; &#39;quoted&#39; &nbsp; end.</p>"
                    .to_string(),
            ),
        ),
        ("CoverImage", B::Str("cover_guid/cover.jpg".to_string())),
        ("BackgroundImage", B::Str("fanart_guid/fanart.png".to_string())),
        ("Favorite", B::Bool(false)),
        ("Hidden", B::Bool(true)),
        ("Playtime", B::I64(90)),
        ("PlayCount", B::I64(2)),
        ("LastActivity", B::Date(1_600_000_000_000)),
        ("RecentActivity", B::Date(0)),
    ];

    let pc = vec![
        ("_id", B::Bin(guid(104))),
        ("GameId", B::Bin(guid(105))),
        ("Name", B::Str("PC Store Game".to_string())),
    ];
    let empty_roms = vec![
        ("_id", B::Bin(guid(106))),
        ("GameId", B::Bin(guid(107))),
        ("Name", B::Str("Empty Roms Game".to_string())),
        ("Roms", B::Arr(Vec::new())),
    ];

    write_litedb(
        &library.join("games.db"),
        "Game",
        &[multi, rich, pc, empty_roms],
    );

    let platform = |id: u8, name: &str| {
        vec![
            ("_id", B::Bin(guid(id))),
            ("Name", B::Str(name.to_string())),
        ]
    };
    write_litedb(
        &library.join("platforms.db"),
        "Platform",
        &[
            platform(1, "Super Nintendo"),
            platform(2, "Sony PlayStation"),
        ],
    );
    write_litedb(
        &library.join("companies.db"),
        "Company",
        &[platform(10, "Acme Studios"), platform(11, "Big Publisher")],
    );
    write_litedb(
        &library.join("genres.db"),
        "Genre",
        &[platform(20, "Action"), platform(21, "Adventure")],
    );
    write_litedb(
        &library.join("sources.db"),
        "GameSource",
        &[platform(30, "Steam")],
    );

    Fixture {
        _tmp: tmp,
        home,
        library,
        roms,
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[test]
fn reads_an_emulated_library_with_play_data_and_media() {
    let fx = build_fixture();
    let snap = read(&fx.library);

    assert_eq!(snap.games.len(), 2, "PC games without Roms are skipped");

    let multi = snap
        .games
        .iter()
        .find(|g| g.file.ends_with("snes/playlist.m3u"))
        .expect("the existing .m3u wins over the ROMs");
    assert!(multi.file.is_absolute());
    assert_eq!(multi.file, fx.roms.join("snes/playlist.m3u"));
    assert_eq!(multi.name.as_deref(), Some("Multi Disc Game"));
    assert_eq!(multi.platform.as_deref(), Some("Super Nintendo"));
    assert!(multi.favorite);
    assert!(!multi.hidden);
    assert_eq!(multi.playtime_s, 3600);
    assert_eq!(multi.play_count, 5);
    assert_eq!(
        multi.last_played,
        Some(1_700_000_000),
        "LastActivity is used, not RecentActivity"
    );
    assert!(
        multi.media.is_empty(),
        "a referenced cover that does not exist is not imported"
    );

    let rich = snap
        .games
        .iter()
        .find(|g| g.file.ends_with("snes/Game A.sfc"))
        .expect("single ROM game");
    assert!(rich.file.is_absolute());
    assert_eq!(rich.file, fx.roms.join("snes/Game A.sfc"));
    assert_eq!(rich.name.as_deref(), Some("Rich Game"));
    assert_eq!(
        rich.platform.as_deref(),
        Some("Super Nintendo, Sony PlayStation")
    );
    assert_eq!(rich.developer.as_deref(), Some("Acme Studios"));
    assert_eq!(rich.publisher.as_deref(), Some("Big Publisher"));
    assert_eq!(rich.genre.as_deref(), Some("Action"));
    assert_eq!(rich.release_date.as_deref(), Some("1994-08-27"));
    assert!(rich.hidden);
    assert_eq!(rich.playtime_s, 90);
    assert_eq!(rich.play_count, 2);
    assert_eq!(rich.last_played, Some(1_600_000_000));
    assert_eq!(
        rich.description.as_deref(),
        Some("Hello & welcome.\nSecond <line> 'quoted' end."),
        "HTML is converted to plain text, entities decoded, paragraphs kept"
    );
    assert!(rich
        .media
        .iter()
        .any(|(k, p)| *k == MediaKind::Cover && p.ends_with("files/cover_guid/cover.jpg")));
    assert!(rich
        .media
        .iter()
        .any(|(k, p)| *k == MediaKind::Fanart && p.ends_with("files/fanart_guid/fanart.png")));

    assert!(
        snap.warnings
            .iter()
            .any(|w| w.contains("missing.jpg") && w.to_lowercase().contains("not found")),
        "missing referenced media is reported: {:?}",
        snap.warnings
    );
    assert!(
        snap.warnings
            .iter()
            .any(|w| w.contains("skipped") && w.contains("Game B.sfc") && w.contains("disc 2")),
        "extra ROMs are listed in a warning: {:?}",
        snap.warnings
    );
}

#[test]
fn detects_a_playnite_library_from_the_user_profile() {
    let fx = build_fixture();
    assert_eq!(
        default_library_dir(&fx.home),
        fx.home.join("AppData/Roaming/Playnite/library")
    );

    let found = detect(&fx.home).expect("Playnite is installed");
    assert_eq!(found.kind, Kind::Playnite);
    assert_eq!(found.dir, fx.library);
}

#[test]
fn detect_ignores_a_missing_or_unsupported_library() {
    let tmp = tempfile::tempdir().unwrap();
    assert!(detect(tmp.path()).is_none());

    let library = default_library_dir(tmp.path());
    fs::create_dir_all(&library).unwrap();
    let games = library.join("games.db");
    fs::write(&games, vec![0u8; PAGE]).unwrap();
    assert!(detect(tmp.path()).is_none(), "bad magic is not detected");

    let fx = build_fixture();
    let mut bytes = fs::read(fx.library.join("games.db")).unwrap();
    bytes[52] = 8;
    fs::write(&games, bytes).unwrap();
    assert!(
        detect(tmp.path()).is_none(),
        "an unsupported version is not detected"
    );
}

#[test]
fn a_bad_magic_or_unsupported_version_returns_an_empty_snapshot() {
    let tmp = tempfile::tempdir().unwrap();
    let library = default_library_dir(tmp.path());
    fs::create_dir_all(&library).unwrap();
    let games = library.join("games.db");

    fs::write(&games, vec![0u8; PAGE]).unwrap();
    let snap = read(&library);
    assert!(snap.games.is_empty());
    assert!(!snap.warnings.is_empty(), "bad magic is reported");
    assert!(snap.warnings.iter().any(|w| w.contains("LiteDB")));

    let fx = build_fixture();
    let mut bytes = fs::read(fx.library.join("games.db")).unwrap();
    bytes[52] = 9;
    fs::write(&games, bytes).unwrap();
    let snap = read(&library);
    assert!(snap.games.is_empty());
    assert!(
        snap.warnings
            .iter()
            .any(|w| w.contains('9') || w.contains("version")),
        "the unsupported version is reported: {:?}",
        snap.warnings
    );
}

#[test]
fn refuses_a_file_that_is_not_a_multiple_of_the_page_size() {
    let fx = build_fixture();
    let mut bytes = fs::read(fx.library.join("games.db")).unwrap();
    bytes.extend_from_slice(&[0u8; 10]);
    fs::write(fx.library.join("games.db"), bytes).unwrap();
    let snap = read(&fx.library);
    assert!(snap.games.is_empty());
    assert!(
        snap.warnings
            .iter()
            .any(|w| w.contains("4096") || w.contains("multiple")),
        "warnings: {:?}",
        snap.warnings
    );
}

#[test]
fn reads_every_bson_type_playnite_uses() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("types.db");
    let doc = vec![
        ("null", B::Null),
        ("bool", B::Bool(true)),
        ("i32", B::I32(-7)),
        ("i64", B::I64(9_000_000_000)),
        ("f64", B::F64(1.5)),
        ("str", B::Str("héllo".to_string())),
        ("bin", B::Bin(vec![1, 2, 3])),
        ("date", B::Date(1234)),
        ("id", B::Id(vec![7; 12])),
        ("doc", B::Doc(vec![("inner", B::I32(1))])),
        ("arr", B::Arr(vec![B::I32(2), B::Str("x".to_string())])),
    ];
    write_litedb(&path, "Thing", &[doc]);

    let db = Database::open(&path).unwrap();
    assert_eq!(db.collections[0].name, "Thing");
    assert_eq!(db.collections[0].document_count, 1);
    let read = &db.documents[0];
    assert_eq!(read.get("null"), Some(&Value::Null));
    assert_eq!(read.get("bool"), Some(&Value::Bool(true)));
    assert_eq!(read.get("i32"), Some(&Value::I32(-7)));
    assert_eq!(read.get("i64"), Some(&Value::I64(9_000_000_000)));
    assert_eq!(read.get("f64"), Some(&Value::F64(1.5)));
    assert_eq!(read.get("str").and_then(Value::as_str), Some("héllo"));
    assert_eq!(
        read.get("bin").and_then(Value::as_bin),
        Some(&[1u8, 2, 3][..])
    );
    assert_eq!(read.get("date"), Some(&Value::Date(1234)));
    assert_eq!(read.get("id"), Some(&Value::Id(vec![7; 12])));
    assert_eq!(
        read.get("doc").and_then(|v| v.get("inner")),
        Some(&Value::I32(1))
    );
    assert_eq!(
        read.get("arr").and_then(Value::as_arr),
        Some(&[Value::I32(2), Value::Str("x".to_string())][..])
    );
}
