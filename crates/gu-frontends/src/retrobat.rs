//! RetroBat reader: EmulationStation gamelists under `roms/<system>/`, the media they point
//! at, and custom collections from the EmulationStation config folder.

use crate::{ExtCollection, ExtGame, Snapshot};
use gu_core::MediaKind;
use gu_esde::gamelist::{normalize_rel_path, parse_gamelist};
use gu_esde::xml::{parse_document, Element, Node};
use std::path::{Path, PathBuf};

/// RetroBat's `es_settings.cfg` names for the ROMs folder.
const ROM_SETTINGS: [&str; 2] = ["ROMDirectory", "RomsFolder"];

/// Reads a RetroBat install rooted at `dir` (the folder holding `roms/` and
/// `emulationstation/`).
pub fn read(dir: &Path) -> Snapshot {
    let mut snap = Snapshot::default();
    let rom_root = rom_root(dir, &mut snap.warnings);
    snap.games = read_games(&rom_root, &mut snap.warnings);
    snap.collections = read_custom_collections(dir, &rom_root, &mut snap.warnings);
    snap
}

/// `<dir>/roms`, unless `es_settings.cfg` points somewhere else.
fn rom_root(dir: &Path, warnings: &mut Vec<String>) -> PathBuf {
    let default = dir.join("roms");
    for settings in [
        dir.join("emulationstation/.emulationstation/es_settings.cfg"),
        dir.join("emulationstation/es_settings.cfg"),
    ] {
        if !settings.is_file() {
            continue;
        }
        let text = match gu_esde::read_to_string(&settings) {
            Ok(text) => text,
            Err(e) => {
                warnings.push(format!(
                    "RetroBat: could not read {}: {e}",
                    settings.display()
                ));
                continue;
            }
        };
        let roots = match parse_document(&text) {
            Ok(roots) => roots,
            Err(e) => {
                warnings.push(format!(
                    "RetroBat: could not parse {}: {e}",
                    settings.display()
                ));
                continue;
            }
        };
        for element in roots {
            let (Some(name), Some(value)) = (element.attr("name"), element.attr("value")) else {
                continue;
            };
            if !ROM_SETTINGS.contains(&name) {
                continue;
            }
            let value = value.trim();
            if value.is_empty() {
                continue;
            }
            let moved = PathBuf::from(value);
            return if moved.is_absolute() {
                moved
            } else {
                dir.join(moved)
            };
        }
    }
    default
}

fn read_games(rom_root: &Path, warnings: &mut Vec<String>) -> Vec<ExtGame> {
    let mut games = Vec::new();
    let Ok(entries) = std::fs::read_dir(rom_root) else {
        warnings.push(format!(
            "RetroBat: ROM folder not found: {}",
            rom_root.display()
        ));
        return games;
    };
    let mut systems: Vec<_> = entries.flatten().filter(|e| e.path().is_dir()).collect();
    systems.sort_by_key(|entry| entry.file_name());
    for system in systems {
        let system_dir = system.path();
        if system_dir.join("gamelist.xml").is_file() {
            read_system(&system_dir, rom_root, &mut games, warnings);
        }
    }
    games
}

fn read_system(
    system_dir: &Path,
    rom_root: &Path,
    out: &mut Vec<ExtGame>,
    warnings: &mut Vec<String>,
) {
    let system = system_dir
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let gamelist = system_dir.join("gamelist.xml");
    let text = match gu_esde::read_to_string(&gamelist) {
        Ok(text) => text,
        Err(e) => {
            warnings.push(format!("RetroBat: {e}"));
            return;
        }
    };
    let parsed = match parse_gamelist(&text) {
        Ok(parsed) => parsed,
        Err(e) => {
            warnings.push(format!("RetroBat: {}: {e}", gamelist.display()));
            return;
        }
    };
    let elements = game_elements(&text);
    for entry in parsed.entries {
        // A virtual folder is not a game; a `<folder>` with a `<folderlink>` is one.
        if entry.is_folder && entry.folderlink.is_none() {
            continue;
        }
        let element = element_for(&elements, &entry.path);
        // EmulationStation writes play time as `<gametime>` in seconds, which
        // `parse_gamelist` does not read (it reads ES-DE's `<playtime>`).
        let gametime = element
            .and_then(|e| e.child_text("gametime"))
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(0);
        let mut game = ExtGame {
            file: system_dir.join(&entry.path),
            platform: Some(system.clone()),
            name: entry.name,
            description: entry.description,
            release_date: entry.release_date,
            developer: entry.developer,
            publisher: entry.publisher,
            genre: entry.genre,
            players: entry.players,
            rating: entry.rating,
            favorite: entry.favorite,
            hidden: entry.hidden,
            play_count: entry.playcount,
            playtime_s: entry.playtime_s.max(gametime),
            last_played: entry.lastplayed,
            media: Vec::new(),
        };
        if let Some(element) = element {
            game.media = media_of(element, system_dir, rom_root, &game, warnings);
        }
        out.push(game);
    }
}

fn media_of(
    element: &Element,
    system_dir: &Path,
    rom_root: &Path,
    game: &ExtGame,
    warnings: &mut Vec<String>,
) -> Vec<(MediaKind, PathBuf)> {
    let mut tags: Vec<(MediaKind, String)> = Vec::new();
    let image = element.child_text("image");
    let thumbnail = element.child_text("thumbnail");
    if let Some(thumbnail) = &thumbnail {
        tags.push((MediaKind::Cover, thumbnail.clone()));
        if let Some(image) = &image {
            tags.push((MediaKind::Screenshot, image.clone()));
        }
    } else if let Some(image) = &image {
        tags.push((MediaKind::Cover, image.clone()));
    }
    for (tag, kind) in [
        ("fanart", MediaKind::Fanart),
        ("marquee", MediaKind::Marquee),
        ("video", MediaKind::Video),
        ("manual", MediaKind::Manual),
    ] {
        if let Some(value) = element.child_text(tag) {
            tags.push((kind, value));
        }
    }

    let label = game
        .name
        .clone()
        .unwrap_or_else(|| game.file.display().to_string());
    let mut media = Vec::new();
    for (kind, tag) in tags {
        let path = resolve_media(&tag, system_dir, rom_root);
        if path.is_file() {
            media.push((kind, path));
        } else {
            warnings.push(format!(
                "RetroBat: media file for {label} not found: {}",
                path.display()
            ));
        }
    }
    media
}

/// A gamelist media path is relative to the system folder; `%ROMPATH%` is the ROMs folder.
fn resolve_media(value: &str, system_dir: &Path, rom_root: &Path) -> PathBuf {
    let value = value.trim().replace('\\', "/");
    match value.strip_prefix("%ROMPATH%") {
        Some(rest) => rom_root.join(rest.trim_start_matches('/')),
        None => {
            let path = PathBuf::from(value);
            if path.is_absolute() {
                path
            } else {
                system_dir.join(path)
            }
        }
    }
}

fn game_elements(text: &str) -> Vec<Element> {
    parse_document(text)
        .ok()
        .and_then(|roots| roots.into_iter().find(|e| e.name == "gameList"))
        .map(|root| {
            root.children
                .into_iter()
                .filter_map(|node| match node {
                    Node::Elem(e) if e.name == "game" || e.name == "folder" => Some(e),
                    _ => None,
                })
                .collect()
        })
        .unwrap_or_default()
}

fn element_for<'a>(elements: &'a [Element], path: &str) -> Option<&'a Element> {
    elements.iter().find(|e| {
        e.child_text("path")
            .is_some_and(|p| normalize_rel_path(&p) == path)
    })
}

fn read_custom_collections(
    dir: &Path,
    rom_root: &Path,
    warnings: &mut Vec<String>,
) -> Vec<ExtCollection> {
    let collections_dir = dir.join("emulationstation/.emulationstation/collections");
    if !collections_dir.is_dir() {
        return Vec::new();
    }
    warn_unrecognised_lines(&collections_dir, warnings);
    let (cols, io_warnings) = gu_esde::collections::read_collections(&collections_dir);
    for warning in io_warnings {
        warnings.push(format!(
            "RetroBat: could not read a custom collection: {warning}"
        ));
    }
    cols.into_iter()
        .map(|c| ExtCollection {
            name: c.name,
            files: c
                .games
                .into_iter()
                .map(|(system, rel)| rom_root.join(system).join(rel))
                .collect(),
        })
        .collect()
}

/// `read_collections` silently drops malformed lines; tell the user about them.
fn warn_unrecognised_lines(dir: &Path, warnings: &mut Vec<String>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let file = entry.file_name().to_string_lossy().into_owned();
        if !file.starts_with("custom-") || !file.ends_with(".cfg") {
            continue;
        }
        let Ok(text) = gu_esde::read_to_string(&entry.path()) else {
            continue;
        };
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || recognised_collection_line(line) {
                continue;
            }
            warnings.push(format!(
                "RetroBat: ignored unrecognised line in {file}: {line}"
            ));
        }
    }
}

fn recognised_collection_line(line: &str) -> bool {
    let line = line.replace('\\', "/");
    let Some(rest) = line.strip_prefix("%ROMPATH%") else {
        return false;
    };
    let rest = rest.trim_start_matches('/');
    matches!(rest.split_once('/'), Some((system, path)) if !system.is_empty() && !path.is_empty())
}
