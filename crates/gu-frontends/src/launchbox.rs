//! LaunchBox reader: `Data/Platforms/*.xml`, `Data/Playlists/*.xml` and the images under
//! `Images/<platform>/<image type>/`.

use crate::{ExtCollection, ExtGame, Snapshot};
use gu_core::MediaKind;
use gu_esde::gamelist::parse_players;
use gu_esde::xml::{parse_document, Element};
use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};

const IMAGE_EXTENSIONS: [&str; 4] = ["png", "jpg", "jpeg", "webp"];

/// LaunchBox image folders and the GameUnite media kind they become.
const IMAGE_TYPES: [(MediaKind, &str); 4] = [
    (MediaKind::Cover, "Box - Front"),
    (MediaKind::Screenshot, "Screenshot - Gameplay"),
    (MediaKind::Marquee, "Clear Logo"),
    (MediaKind::Fanart, "Fanart - Background"),
];

/// Reads a LaunchBox install rooted at `dir` (the folder holding `Data/` and `Images/`).
pub fn read(dir: &Path) -> Snapshot {
    let mut snap = Snapshot::default();
    let mut paths_by_id: HashMap<String, PathBuf> = HashMap::new();
    read_platforms(dir, &mut snap.games, &mut paths_by_id, &mut snap.warnings);
    snap.collections = read_playlists(dir, &paths_by_id, &mut snap.warnings);
    snap
}

fn read_platforms(
    dir: &Path,
    out: &mut Vec<ExtGame>,
    paths_by_id: &mut HashMap<String, PathBuf>,
    warnings: &mut Vec<String>,
) {
    let platforms_dir = dir.join("Data/Platforms");
    let Ok(entries) = std::fs::read_dir(&platforms_dir) else {
        warn(
            warnings,
            format!(
                "LaunchBox: platform folder not found: {}",
                platforms_dir.display()
            ),
        );
        return;
    };
    let mut files: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("xml"))
        })
        .collect();
    files.sort();
    for file in files {
        read_platform(dir, &file, out, paths_by_id, warnings);
    }
}

fn read_platform(
    dir: &Path,
    file: &Path,
    out: &mut Vec<ExtGame>,
    paths_by_id: &mut HashMap<String, PathBuf>,
    warnings: &mut Vec<String>,
) {
    let text = match gu_esde::read_to_string(file) {
        Ok(text) => text,
        Err(e) => {
            warn(warnings, format!("LaunchBox: {e}"));
            return;
        }
    };
    let roots = match parse_document(&text) {
        Ok(roots) => roots,
        Err(e) => {
            warn(
                warnings,
                format!("LaunchBox: could not parse {}: {e}", file.display()),
            );
            return;
        }
    };
    let Some(root) = roots.iter().find(|element| element.name == "LaunchBox") else {
        warn(
            warnings,
            format!("LaunchBox: {} has no <LaunchBox> root", file.display()),
        );
        return;
    };

    let platform_file = file
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let platform_stem = file
        .file_stem()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();

    for element in root.children_named("Game") {
        let title = element.child_text("Title");
        let Some(application) = element.child_text("ApplicationPath") else {
            let label = title.as_deref().unwrap_or("an unnamed game");
            warn(
                warnings,
                format!("LaunchBox: skipped {label} in {platform_file}: no ApplicationPath"),
            );
            continue;
        };
        let game_file = resolve_application_path(dir, &application);
        let platform = element.child_text("Platform");
        if let Some(id) = element.child_text("ID") {
            paths_by_id.entry(id).or_insert_with(|| game_file.clone());
        }
        let platform_folder = platform.as_deref().unwrap_or(platform_stem.as_str());
        let media = match title.as_deref() {
            Some(title) => media_for(dir, platform_folder, title, warnings),
            None => Vec::new(),
        };
        out.push(ExtGame {
            file: game_file,
            platform,
            name: title,
            description: element.child_text("Notes"),
            release_date: element.child_text("ReleaseDate").and_then(|d| iso_date(&d)),
            developer: element.child_text("Developer"),
            publisher: element.child_text("Publisher"),
            genre: element.child_text("Genre"),
            players: element
                .child_text("MaxPlayers")
                .and_then(|players| parse_players(&players)),
            rating: element
                .child_text("CommunityStarRating")
                .and_then(|rating| star_rating(&rating)),
            favorite: flag(element, "Favorite"),
            hidden: flag(element, "Hide"),
            play_count: number(element, "PlayCount").unwrap_or(0) as u32,
            playtime_s: number(element, "PlayTime").unwrap_or(0),
            last_played: element
                .child_text("LastPlayedDate")
                .and_then(|date| iso_datetime(&date)),
            media,
        });
    }
}

fn read_playlists(
    dir: &Path,
    paths_by_id: &HashMap<String, PathBuf>,
    warnings: &mut Vec<String>,
) -> Vec<ExtCollection> {
    let playlists_dir = dir.join("Data/Playlists");
    let Ok(entries) = std::fs::read_dir(&playlists_dir) else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("xml"))
        })
        .collect();
    files.sort();

    let mut collections = Vec::new();
    for file in files {
        let text = match gu_esde::read_to_string(&file) {
            Ok(text) => text,
            Err(e) => {
                warn(warnings, format!("LaunchBox: {e}"));
                continue;
            }
        };
        let roots = match parse_document(&text) {
            Ok(roots) => roots,
            Err(e) => {
                warn(
                    warnings,
                    format!("LaunchBox: could not parse {}: {e}", file.display()),
                );
                continue;
            }
        };
        let Some(root) = roots.iter().find(|element| element.name == "LaunchBox") else {
            warn(
                warnings,
                format!("LaunchBox: {} has no <LaunchBox> root", file.display()),
            );
            continue;
        };
        for playlist in root.children_named("Playlist") {
            let name = playlist.child_text("Name").or_else(|| {
                file.file_stem()
                    .map(|stem| stem.to_string_lossy().into_owned())
            });
            let Some(name) = name else {
                continue;
            };
            let mut game_files = Vec::new();
            for id in descendant_texts(playlist, "GameId") {
                if let Some(path) = paths_by_id.get(&id) {
                    if !game_files.contains(path) {
                        game_files.push(path.clone());
                    }
                }
            }
            if game_files.is_empty() {
                warn(
                    warnings,
                    format!("LaunchBox: playlist {name} has no known games, skipped"),
                );
                continue;
            }
            collections.push(ExtCollection {
                name,
                files: game_files,
            });
        }
    }
    collections
}

fn descendant_texts(element: &Element, name: &str) -> Vec<String> {
    let mut out = Vec::new();
    collect_texts(element, name, &mut out);
    out
}

fn collect_texts(element: &Element, name: &str, out: &mut Vec<String>) {
    for child in element.elements() {
        if child.name == name {
            let text = child.text();
            let text = text.trim();
            if !text.is_empty() {
                out.push(text.to_string());
            }
        }
        collect_texts(child, name, out);
    }
}

/// An `ApplicationPath` is relative to the LaunchBox folder; absolute paths are kept.
fn resolve_application_path(base: &Path, value: &str) -> PathBuf {
    let value = value.trim().replace('\\', "/");
    let path = PathBuf::from(value);
    let joined = if path.is_absolute() {
        path
    } else {
        base.join(path)
    };
    normalize(&joined)
}

/// Resolves `.` and `..` without touching the file system.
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

fn media_for(
    dir: &Path,
    platform: &str,
    title: &str,
    warnings: &mut Vec<String>,
) -> Vec<(MediaKind, PathBuf)> {
    let safe_title = sanitize_title(title);
    let mut media = Vec::new();
    for (kind, folder) in IMAGE_TYPES {
        let type_dir = dir.join("Images").join(platform).join(folder);
        match find_image(&type_dir, &safe_title) {
            Some(path) => media.push((kind, path)),
            None if type_dir.is_dir() => warn(
                warnings,
                format!(
                    "LaunchBox: no {folder} image for {title}: expected {safe_title}-01.<png|jpg|jpeg|webp> in {}",
                    type_dir.display()
                ),
            ),
            None => {}
        }
    }
    media
}

/// LaunchBox replaces characters that are invalid in Windows file names with `_`.
fn sanitize_title(title: &str) -> String {
    title
        .chars()
        .map(|c| match c {
            ':' | '/' | '\\' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            c => c,
        })
        .collect()
}

/// Finds `<title>-01.<png|jpg|jpeg|webp>` case-insensitively in an image type folder.
fn find_image(dir: &Path, safe_title: &str) -> Option<PathBuf> {
    let wanted = format!("{safe_title}-01").to_lowercase();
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
            .map(|stem| stem.to_string_lossy().to_lowercase());
        let extension = path
            .extension()
            .map(|ext| ext.to_string_lossy().to_ascii_lowercase());
        stem.as_deref() == Some(wanted.as_str())
            && extension
                .as_deref()
                .is_some_and(|ext| IMAGE_EXTENSIONS.contains(&ext))
    })
}

fn flag(element: &Element, name: &str) -> bool {
    element
        .child_text(name)
        .is_some_and(|value| value.eq_ignore_ascii_case("true"))
}

fn number(element: &Element, name: &str) -> Option<u64> {
    element
        .child_text(name)
        .and_then(|value| value.parse().ok())
}

/// LaunchBox stores 0 to 5 stars; GameUnite stores 0 to 1.
fn star_rating(value: &str) -> Option<f32> {
    let stars: f32 = value.trim().parse().ok()?;
    (stars > 0.0).then(|| (stars / 5.0).clamp(0.0, 1.0))
}

/// `1991-06-23T00:00:00.0000000` → `1991-06-23`; a bare `1991` is kept.
fn iso_date(value: &str) -> Option<String> {
    let date = value.trim().split(['T', ' ']).next()?.trim();
    if let Some(prefix) = date.get(..10) {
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
    (date.len() == 4 && date.bytes().all(|byte| byte.is_ascii_digit())).then(|| date.to_string())
}

/// ISO 8601 (with or without fractional seconds or an offset) → Unix seconds, local time when
/// the value carries no offset.
fn iso_datetime(value: &str) -> Option<i64> {
    let value = value.trim();
    if let Ok(datetime) = chrono::DateTime::parse_from_rfc3339(value) {
        return Some(datetime.timestamp());
    }

    // Drop LaunchBox's seven-digit fraction (`.0000000`) so the remaining formats stay simple.
    let cleaned = match value.split_once('.') {
        Some((before, after)) => {
            let digits = after.chars().take_while(char::is_ascii_digit).count();
            if digits > 0 {
                format!("{before}{}", &after[digits..])
            } else {
                value.to_string()
            }
        }
        None => value.to_string(),
    };

    for format in ["%Y-%m-%dT%H:%M:%S%:z", "%Y-%m-%dT%H:%M:%S%z"] {
        if let Ok(datetime) = chrono::DateTime::parse_from_str(&cleaned, format) {
            return Some(datetime.timestamp());
        }
    }
    if let Ok(datetime) = chrono::NaiveDateTime::parse_from_str(&cleaned, "%Y-%m-%dT%H:%M:%S") {
        return datetime
            .and_local_timezone(chrono::Local)
            .earliest()
            .map(|datetime| datetime.timestamp());
    }
    chrono::NaiveDate::parse_from_str(value, "%Y-%m-%d")
        .ok()
        .and_then(|date| date.and_hms_opt(0, 0, 0))
        .and_then(|datetime| datetime.and_local_timezone(chrono::Local).earliest())
        .map(|datetime| datetime.timestamp())
}

fn warn(warnings: &mut Vec<String>, message: String) {
    if !warnings.iter().any(|warning| warning == &message) {
        warnings.push(message);
    }
}
