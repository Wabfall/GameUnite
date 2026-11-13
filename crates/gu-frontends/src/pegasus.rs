//! Pegasus reader: `metadata.pegasus.txt` (or `*.metadata.txt`) next to the ROMs, its
//! `media/` assets, and the `collection:`/`game:` blocks of the Debian-control-like format.

use crate::{ExtCollection, ExtGame, Snapshot};
use gu_core::MediaKind;
use gu_esde::gamelist::parse_players;
use std::path::{Component, Path, PathBuf};

const METADATA_NAME: &str = "metadata.pegasus.txt";
const METADATA_SUFFIX: &str = ".metadata.txt";
const IMAGE_EXTENSIONS: [&str; 4] = ["png", "jpg", "jpeg", "webp"];

/// Pegasus media folder names (under `media/<game title>/`) and their GameUnite kind.
const MEDIA_TYPES: [(MediaKind, &str); 4] = [
    (MediaKind::Cover, "boxFront"),
    (MediaKind::Screenshot, "screenshot"),
    (MediaKind::Marquee, "logo"),
    (MediaKind::Fanart, "background"),
];

struct Entry {
    /// Lower-case key.
    key: String,
    /// The value on the `key: value` line and its indented continuation lines.
    values: Vec<String>,
}

/// Reads one Pegasus metadata file. Favorites and play statistics live in Pegasus' config
/// folder (`favorites.txt`, `stats.db`), not next to the metadata file, so they are not read
/// here yet.
pub fn read(metadata_file: &Path) -> Snapshot {
    let mut snap = Snapshot::default();
    let text = match gu_esde::read_to_string(metadata_file) {
        Ok(text) => text,
        Err(e) => {
            snap.warnings.push(format!("Pegasus: {e}"));
            return snap;
        }
    };
    let metadata_dir = metadata_file.parent().unwrap_or_else(|| Path::new(""));
    let entries = parse_entries(&text, &mut snap.warnings);

    let mut current_collection: Option<usize> = None;
    let mut current_game: Option<(ExtGame, Option<usize>)> = None;

    for entry in &entries {
        match entry.key.as_str() {
            "collection" => {
                flush(
                    current_game.take(),
                    metadata_dir,
                    &mut snap.games,
                    &mut snap.collections,
                    &mut snap.warnings,
                );
                let Some(name) = first_value(entry) else {
                    warn(
                        &mut snap.warnings,
                        "Pegasus: ignored a collection without a name".into(),
                    );
                    current_collection = None;
                    continue;
                };
                snap.collections.push(ExtCollection {
                    name: name.clone(),
                    files: Vec::new(),
                });
                current_collection = Some(snap.collections.len() - 1);
            }
            "game" => {
                flush(
                    current_game.take(),
                    metadata_dir,
                    &mut snap.games,
                    &mut snap.collections,
                    &mut snap.warnings,
                );
                let Some(title) = first_value(entry) else {
                    warn(
                        &mut snap.warnings,
                        "Pegasus: ignored a game without a title".into(),
                    );
                    current_game = None;
                    continue;
                };
                let platform = current_collection.map(|index| snap.collections[index].name.clone());
                current_game = Some((
                    ExtGame {
                        name: Some(title),
                        platform,
                        ..ExtGame::default()
                    },
                    current_collection,
                ));
            }
            _ => {
                if let Some((game, _)) = current_game.as_mut() {
                    apply_game_key(game, entry, metadata_dir);
                }
            }
        }
    }
    flush(
        current_game.take(),
        metadata_dir,
        &mut snap.games,
        &mut snap.collections,
        &mut snap.warnings,
    );

    snap
}

/// Every `metadata.pegasus.txt` / `*.metadata.txt` directly in a root or in a direct subfolder
/// (the usual system folder), deduplicated and sorted.
pub fn detect_in_roots(roots: &[PathBuf]) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for root in roots {
        collect_metadata_files(root, &mut found);
        let Ok(entries) = std::fs::read_dir(root) else {
            continue;
        };
        let mut subfolders: Vec<PathBuf> = entries
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.is_dir())
            .collect();
        subfolders.sort();
        for subfolder in subfolders {
            collect_metadata_files(&subfolder, &mut found);
        }
    }
    found.sort();
    found.dedup();
    found
}

fn collect_metadata_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let lower = name.to_ascii_lowercase();
        if (name.eq_ignore_ascii_case(METADATA_NAME) || lower.ends_with(METADATA_SUFFIX))
            && entry.path().is_file()
        {
            out.push(entry.path());
        }
    }
}

fn parse_entries(text: &str, warnings: &mut Vec<String>) -> Vec<Entry> {
    let mut entries: Vec<Entry> = Vec::new();
    for (index, raw) in text.lines().enumerate() {
        let line = raw.strip_suffix('\r').unwrap_or(raw);
        if line.starts_with('#') || line.trim().is_empty() {
            continue;
        }
        let line_number = index + 1;

        if line.chars().next().is_some_and(char::is_whitespace) {
            let value = line.trim();
            match entries.last_mut() {
                Some(entry) => entry.values.push(value.to_string()),
                None => warn(
                    warnings,
                    format!("Pegasus: ignored a continuation line at line {line_number}"),
                ),
            }
            continue;
        }

        if line.trim() == "." {
            if let Some(entry) = entries.last_mut() {
                entry.values.push(".".to_string());
            }
            continue;
        }

        let Some((key, value)) = line.split_once(':') else {
            warn(
                warnings,
                format!("Pegasus: ignored a line without a key at line {line_number}"),
            );
            continue;
        };
        let key = key.trim();
        if key.is_empty() {
            warn(
                warnings,
                format!("Pegasus: ignored a line with an empty key at line {line_number}"),
            );
            continue;
        }
        let value = value.trim();
        let values = if value.is_empty() {
            Vec::new()
        } else {
            vec![value.to_string()]
        };
        entries.push(Entry {
            key: key.to_ascii_lowercase(),
            values,
        });
    }
    entries
}

fn apply_game_key(game: &mut ExtGame, entry: &Entry, base: &Path) {
    if entry.key == "description" {
        game.description = description(entry);
        return;
    }
    let Some(value) = first_value(entry) else {
        return;
    };
    match entry.key.as_str() {
        "file" if game.file.as_os_str().is_empty() => {
            game.file = resolve_path(base, &value);
        }
        "developer" => game.developer = Some(value),
        "publisher" => game.publisher = Some(value),
        "genre" => game.genre = Some(value),
        "players" => game.players = parse_players(&value),
        "release" => game.release_date = game_release(&value),
        "rating" => game.rating = game_rating(&value),
        _ => {}
    }
}

fn flush(
    current: Option<(ExtGame, Option<usize>)>,
    metadata_dir: &Path,
    games: &mut Vec<ExtGame>,
    collections: &mut [ExtCollection],
    warnings: &mut Vec<String>,
) {
    let Some((mut game, collection)) = current else {
        return;
    };
    let title = game.name.clone().unwrap_or_default();
    if game.file.as_os_str().is_empty() {
        warn(
            warnings,
            format!("Pegasus: skipped game {title} without a file"),
        );
        return;
    }
    game.media = media_for(metadata_dir, &title);
    let file = game.file.clone();
    games.push(game);
    if let Some(index) = collection {
        collections[index].files.push(file);
    }
}

fn first_value(entry: &Entry) -> Option<String> {
    entry
        .values
        .first()
        .map(|value| value.trim())
        .filter(|value| !value.is_empty())
        .map(|value| value.to_string())
}

fn description(entry: &Entry) -> Option<String> {
    if entry.values.is_empty() {
        return None;
    }
    let text = entry
        .values
        .iter()
        .map(|value| {
            if value.trim() == "." {
                ""
            } else {
                value.trim()
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    let text = text.trim_matches('\n');
    (!text.trim().is_empty()).then(|| text.to_string())
}

/// A `file:` is relative to the metadata file; absolute paths are kept.
fn resolve_path(base: &Path, value: &str) -> PathBuf {
    let value = value.trim().replace('\\', "/");
    let path = PathBuf::from(value);
    let joined = if path.is_absolute() {
        path
    } else {
        base.join(path)
    };
    normalize(&joined)
}

fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() && !out.has_root() {
                    out.push("..");
                }
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// `YYYY-MM-DD` is kept; a bare `YYYY` is kept too.
fn game_release(value: &str) -> Option<String> {
    let value = value.trim();
    if let Some(prefix) = value.get(..10) {
        let bytes = prefix.as_bytes();
        let looks_like_date = bytes.len() == 10
            && bytes[4] == b'-'
            && bytes[7] == b'-'
            && bytes
                .iter()
                .enumerate()
                .all(|(index, byte)| index == 4 || index == 7 || byte.is_ascii_digit());
        if looks_like_date {
            return Some(prefix.to_string());
        }
    }
    (value.len() == 4 && value.bytes().all(|byte| byte.is_ascii_digit())).then(|| value.to_string())
}

/// `80%` → 0.8; a 0 to 1 number is kept; a larger bare number is treated as a percentage.
fn game_rating(value: &str) -> Option<f32> {
    let value = value.trim();
    let (number, percent) = match value.strip_suffix('%') {
        Some(number) => (number.trim(), true),
        None => (value, false),
    };
    let parsed: f32 = number.parse().ok()?;
    let rating = if percent || parsed > 1.0 {
        parsed / 100.0
    } else {
        parsed
    };
    (rating > 0.0).then(|| rating.clamp(0.0, 1.0))
}

fn media_for(base: &Path, title: &str) -> Vec<(MediaKind, PathBuf)> {
    let Some(title_dir) = find_dir(&base.join("media"), title) else {
        return Vec::new();
    };
    let mut media = Vec::new();
    for (kind, name) in MEDIA_TYPES {
        if let Some(path) = find_asset(&title_dir, name) {
            media.push((kind, path));
        }
    }
    media
}

fn find_dir(parent: &Path, name: &str) -> Option<PathBuf> {
    let entries = std::fs::read_dir(parent).ok()?;
    entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .find(|path| {
            path.file_name()
                .is_some_and(|file_name| file_name.to_string_lossy().eq_ignore_ascii_case(name))
        })
}

fn find_asset(dir: &Path, name: &str) -> Option<PathBuf> {
    let entries = std::fs::read_dir(dir).ok()?;
    let mut files: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_file())
        .collect();
    files.sort();
    files.into_iter().find(|path| {
        let stem = path
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned());
        let extension = path
            .extension()
            .map(|ext| ext.to_string_lossy().to_ascii_lowercase());
        stem.is_some_and(|stem| stem.eq_ignore_ascii_case(name))
            && extension
                .as_deref()
                .is_some_and(|ext| IMAGE_EXTENSIONS.contains(&ext))
    })
}

fn warn(warnings: &mut Vec<String>, message: String) {
    if !warnings.iter().any(|warning| warning == &message) {
        warnings.push(message);
    }
}
