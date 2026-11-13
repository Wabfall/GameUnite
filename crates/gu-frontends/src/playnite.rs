//! Playnite reader: reads the LiteDB 4 library Playnite 9/10 keeps in
//! `%APPDATA%\Playnite\library`. Emulated games (those with `Roms`) are imported;
//! PC store games are left to the store importers.

use crate::litedb_v4::{self, Database, Document, Value};
use crate::{ExtGame, Installed, Kind, Snapshot};
use gu_core::MediaKind;
use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};

const INSTALL_DIR: &str = "{InstallDir}";

/// Playnite's library folder under a user profile. Windows is the real case; the
/// same shape is returned on other systems so callers and tests stay simple.
pub fn default_library_dir(home: &Path) -> PathBuf {
    home.join("AppData")
        .join("Roaming")
        .join("Playnite")
        .join("library")
}

/// Playnite is installed when its library holds a readable LiteDB v4 `games.db`.
pub fn detect(home: &Path) -> Option<Installed> {
    let dir = default_library_dir(home);
    let db = dir.join("games.db");
    if !db.is_file() {
        return None;
    }
    let mut header = [0u8; litedb_v4::PAGE_SIZE];
    let read = std::fs::File::open(&db).and_then(|mut file| file.read_exact(&mut header));
    if let Err(e) = read {
        eprintln!("Playnite: could not read {}: {e}", db.display());
        return None;
    }
    match litedb_v4::probe(&header) {
        Ok(()) => Some(Installed {
            kind: Kind::Playnite,
            dir,
        }),
        Err(e) => {
            eprintln!("Playnite: {}: {e}", db.display());
            None
        }
    }
}

/// Reads a Playnite library folder (the one holding `games.db`).
pub fn read(library_dir: &Path) -> Snapshot {
    let mut snap = Snapshot::default();
    let db_path = library_dir.join("games.db");
    let db = match Database::open(&db_path) {
        Ok(db) => db,
        Err(e) => {
            snap.warnings
                .push(format!("Playnite: {}: {e}", db_path.display()));
            return snap;
        }
    };
    for warning in db.warnings {
        snap.warnings.push(format!("Playnite: {warning}"));
    }

    let mut names = NameMaps::default();
    names.load(library_dir, &mut snap.warnings);

    let games: Vec<&Document> = db.documents.iter().filter(|d| is_game(d)).collect();
    if let Some(collection) = db.collections.iter().find(|c| c.name == "Game") {
        if collection.document_count != games.len() as u64 {
            snap.warnings.push(format!(
                "Playnite: the Game collection says {} documents, a full scan found {}",
                collection.document_count,
                games.len()
            ));
        }
    }

    for doc in games {
        if let Some(game) = game_from_doc(doc, library_dir, &names, &mut snap.warnings) {
            snap.games.push(game);
        }
    }
    snap
}

/// A Game document carries `Name` and `GameId`; other Playnite collections do not.
fn is_game(doc: &Document) -> bool {
    doc.str("Name").is_some() && doc.has("GameId")
}

#[derive(Default)]
struct NameMaps {
    platforms: HashMap<Vec<u8>, String>,
    companies: HashMap<Vec<u8>, String>,
    genres: HashMap<Vec<u8>, String>,
}

impl NameMaps {
    fn load(&mut self, dir: &Path, warnings: &mut Vec<String>) {
        self.platforms = load_names(dir, "platforms.db", warnings);
        self.companies = load_names(dir, "companies.db", warnings);
        self.genres = load_names(dir, "genres.db", warnings);
    }
}

/// Companion databases map a GUID (binary `_id`) to a `Name`.
fn load_names(dir: &Path, file: &str, warnings: &mut Vec<String>) -> HashMap<Vec<u8>, String> {
    let path = dir.join(file);
    if !path.is_file() {
        return HashMap::new();
    }
    let db = match Database::open(&path) {
        Ok(db) => db,
        Err(e) => {
            warn(
                warnings,
                format!("Playnite: could not read {}: {e}", path.display()),
            );
            return HashMap::new();
        }
    };
    let mut map = HashMap::new();
    for doc in &db.documents {
        let (Some(id), Some(name)) = (doc.get("_id").and_then(Value::as_bin), doc.str("Name"))
        else {
            continue;
        };
        map.insert(id.to_vec(), name.to_string());
    }
    map
}

fn game_from_doc(
    doc: &Document,
    library_dir: &Path,
    names: &NameMaps,
    warnings: &mut Vec<String>,
) -> Option<ExtGame> {
    let name = doc.str("Name")?.to_string();

    let install = doc.str("InstallDirectory").unwrap_or("");
    let mut roms = Vec::new();
    for rom in doc.array("Roms") {
        let Some(path) = rom.get("Path").and_then(Value::as_str) else {
            continue;
        };
        if !path.trim().is_empty() {
            roms.push(resolve_rom(path, install));
        }
    }
    if roms.is_empty() {
        // A PC store game (GOG, Steam, …) has no ROM; the store importer owns it.
        return None;
    }

    let chosen = choose_rom(&roms);
    let file = roms[chosen].clone();
    if !file.is_absolute() {
        warn(
            warnings,
            format!(
                "Playnite: \"{name}\": ROM path is not absolute: {}",
                file.display()
            ),
        );
    }
    if roms.len() > 1 {
        let skipped: Vec<String> = roms
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != chosen)
            .map(|(_, path)| path.display().to_string())
            .collect();
        if !skipped.is_empty() {
            warn(
                warnings,
                format!(
                    "Playnite: \"{name}\": kept {}, skipped {} other ROM file(s): {}",
                    file.display(),
                    skipped.len(),
                    skipped.join(", ")
                ),
            );
        }
    }

    let platform_names = resolve_ids(doc.get("PlatformIds"), &names.platforms);
    let platform = if platform_names.is_empty() {
        None
    } else {
        Some(platform_names.join(", "))
    };

    let media = media_of(doc, library_dir, warnings);

    let description = doc
        .str("Description")
        .map(html_to_text)
        .filter(|text| !text.is_empty());

    Some(ExtGame {
        file,
        platform,
        name: Some(name),
        description,
        release_date: doc
            .str("ReleaseDate")
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty()),
        developer: join_ids(doc.get("DeveloperIds"), &names.companies),
        publisher: join_ids(doc.get("PublisherIds"), &names.companies),
        genre: join_ids(doc.get("GenreIds"), &names.genres),
        players: None,
        rating: None,
        favorite: doc.bool("Favorite"),
        hidden: doc.bool("Hidden"),
        play_count: clamp_u32(doc.i64("PlayCount")),
        playtime_s: doc.i64("Playtime").unwrap_or(0).max(0) as u64,
        last_played: match doc.get("LastActivity") {
            // Playnite stores a DateTime; only LastActivity counts, not RecentActivity.
            Some(Value::Date(ms)) => Some(ms.div_euclid(1000)),
            _ => None,
        },
        media,
    })
}

fn media_of(
    doc: &Document,
    library_dir: &Path,
    warnings: &mut Vec<String>,
) -> Vec<(MediaKind, PathBuf)> {
    let mut media = Vec::new();
    for (field, kind) in [
        ("CoverImage", MediaKind::Cover),
        ("BackgroundImage", MediaKind::Fanart),
    ] {
        let Some(value) = doc.str(field) else {
            continue;
        };
        if value.trim().is_empty() {
            continue;
        }
        let path = media_path(library_dir, value);
        if path.is_file() {
            media.push((kind, path));
        } else {
            warn(
                warnings,
                format!("Playnite: media file not found: {}", path.display()),
            );
        }
    }
    media
}

/// A ROM path may start with `{InstallDir}`; the rest is kept and joined to the
/// game's install folder (or used alone when that folder is empty).
fn resolve_rom(raw: &str, install: &str) -> PathBuf {
    let raw = raw.trim();
    let Some(rest) = raw.strip_prefix(INSTALL_DIR) else {
        return PathBuf::from(raw);
    };
    let rest = rest.trim_start_matches(['\\', '/']);
    if install.trim().is_empty() {
        PathBuf::from(rest)
    } else {
        PathBuf::from(install).join(rest)
    }
}

/// An existing `.m3u` (case-insensitive) wins, then the first ROM that exists,
/// then the first ROM whatever its state.
fn choose_rom(roms: &[PathBuf]) -> usize {
    if let Some(index) = roms.iter().position(|p| is_m3u(p) && p.is_file()) {
        return index;
    }
    if let Some(index) = roms.iter().position(|p| p.is_file()) {
        return index;
    }
    0
}

fn is_m3u(path: &Path) -> bool {
    path.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("m3u"))
}

/// `CoverImage` / `BackgroundImage` are `<guid>/<file>` under `<library>/files`.
fn media_path(library_dir: &Path, value: &str) -> PathBuf {
    let relative = value.trim().replace('\\', "/");
    library_dir
        .join("files")
        .join(relative.trim_start_matches('/'))
}

fn resolve_ids(value: Option<&Value>, map: &HashMap<Vec<u8>, String>) -> Vec<String> {
    value
        .and_then(Value::as_arr)
        .unwrap_or(&[])
        .iter()
        .filter_map(Value::as_bin)
        .filter_map(|id| map.get(id).cloned())
        .collect()
}

fn join_ids(value: Option<&Value>, map: &HashMap<Vec<u8>, String>) -> Option<String> {
    let names = resolve_ids(value, map);
    if names.is_empty() {
        None
    } else {
        Some(names.join(", "))
    }
}

fn clamp_u32(value: Option<i64>) -> u32 {
    value.unwrap_or(0).clamp(0, i64::from(u32::MAX)) as u32
}

fn warn(out: &mut Vec<String>, line: String) {
    if !out.contains(&line) {
        out.push(line);
    }
}

/// Playnite descriptions are HTML. Strip tags, decode the common entities,
/// collapse whitespace and keep paragraph breaks as newlines.
fn html_to_text(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let bytes = html.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'<' => match html[i + 1..].find('>') {
                Some(len) => {
                    let tag = &html[i + 1..i + 1 + len];
                    let name = tag
                        .trim()
                        .trim_start_matches('/')
                        .split(|c: char| c.is_whitespace() || c == '/')
                        .next()
                        .unwrap_or("")
                        .to_ascii_lowercase();
                    if matches!(
                        name.as_str(),
                        "br" | "p"
                            | "div"
                            | "li"
                            | "tr"
                            | "h1"
                            | "h2"
                            | "h3"
                            | "h4"
                            | "h5"
                            | "h6"
                            | "ul"
                            | "ol"
                            | "table"
                            | "blockquote"
                    ) {
                        out.push('\n');
                    }
                    i += len + 2;
                }
                None => break,
            },
            b'&' => match decode_entity(&html[i..]) {
                Some((decoded, consumed)) => {
                    out.push_str(&decoded);
                    i += consumed;
                }
                None => {
                    out.push('&');
                    i += 1;
                }
            },
            _ => {
                let ch = html[i..]
                    .chars()
                    .next()
                    .unwrap_or(char::REPLACEMENT_CHARACTER);
                out.push(ch);
                i += ch.len_utf8();
            }
        }
    }
    out.split('\n')
        .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

/// Decodes an HTML entity at the start of `text`; returns the text and the
/// number of bytes consumed (including the semicolon).
fn decode_entity(text: &str) -> Option<(String, usize)> {
    let semicolon = text.find(';')?;
    if semicolon > 12 {
        return None;
    }
    let body = &text[1..semicolon];
    let decoded = match body {
        "amp" => "&".to_string(),
        "lt" => "<".to_string(),
        "gt" => ">".to_string(),
        "quot" => "\"".to_string(),
        "apos" => "'".to_string(),
        "nbsp" => " ".to_string(),
        _ => {
            let rest = body.strip_prefix('#')?;
            let (digits, radix) = match rest.strip_prefix('x').or_else(|| rest.strip_prefix('X')) {
                Some(hex) => (hex, 16),
                None => (rest, 10),
            };
            let code = u32::from_str_radix(digits, radix).ok()?;
            char::from_u32(code)?.to_string()
        }
    };
    Some((decoded, semicolon + 1))
}
