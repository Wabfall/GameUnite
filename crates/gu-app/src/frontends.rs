//! Matching another frontend's snapshot to the library and merging it (standalone S5).

use crate::media_files::{media_target, store_media};
use crate::roots::SystemDir;
use anyhow::Context;
use gu_core::{GameId, MediaKind};
use gu_frontends::{ExtGame, Snapshot};
use gu_library::{FrontendCollection, FrontendGame, Library, ScrapedFields};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FrontendReport {
    pub matched: usize,
    pub updated_fields: usize,
    pub descriptions: usize,
    pub covers: usize,
    pub favorites: usize,
    pub media_copied: usize,
    pub collections: usize,
    pub not_found: usize,
    pub suggested_roots: Vec<String>,
    pub warnings: Vec<String>,
}

fn normalise(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "/")
}

fn display_path(p: &Path) -> String {
    let s = p.to_string_lossy();
    if cfg!(windows) {
        s.replace('/', "\\")
    } else {
        s.into_owned()
    }
}

fn strip_prefix(prefix: &str, path: &str) -> Option<String> {
    let prefix = prefix.trim_end_matches('/');
    if prefix.is_empty() {
        return None;
    }
    let head = path.get(..prefix.len())?;
    let same = if cfg!(windows) {
        head.eq_ignore_ascii_case(prefix)
    } else {
        head == prefix
    };
    if !same {
        return None;
    }
    let tail = &path[prefix.len()..];
    if !tail.is_empty() && !tail.starts_with('/') {
        return None;
    }
    Some(tail.trim_start_matches('/').to_string())
}

/// Match one absolute file to `(system, relative path)` using the longest `SystemDir`
/// prefix, case-insensitive on Windows, with `/` separators.
pub fn match_file(dirs: &[SystemDir], file: &Path) -> Option<(String, String)> {
    let path = normalise(file);
    let mut best: Option<(usize, &SystemDir, String)> = None;
    for dir in dirs {
        let Some(dir_path) = dir.dir.as_path() else {
            continue;
        };
        let prefix = normalise(dir_path);
        let Some(rel) = strip_prefix(&prefix, &path) else {
            continue;
        };
        let len = prefix.trim_end_matches('/').len();
        if best.as_ref().is_none_or(|(n, _, _)| len > *n) {
            best = Some((len, dir, rel));
        }
    }
    best.map(|(_, dir, rel)| (dir.system.clone(), rel))
}

fn library_id(lib: &Library, system: &str, rel: &str) -> anyhow::Result<Option<GameId>> {
    if let Some(id) = lib.game_id(system, rel)? {
        return Ok(Some(id));
    }
    // A frontend may point inside a folder game whose library path is the folder.
    let mut current = rel.trim_end_matches('/');
    while let Some((parent, _)) = current.rsplit_once('/') {
        if parent.is_empty() {
            break;
        }
        if let Some(id) = lib.game_id(system, parent)? {
            return Ok(Some(id));
        }
        current = parent;
    }
    Ok(None)
}

fn match_game(lib: &Library, dirs: &[SystemDir], file: &Path) -> anyhow::Result<Option<GameId>> {
    match match_file(dirs, file) {
        Some((system, rel)) => library_id(lib, &system, &rel),
        None => Ok(None),
    }
}

fn suggested_root(g: &ExtGame, catalog: &gu_systems::Catalog) -> Option<PathBuf> {
    let parent = g.file.parent()?;
    let by_folder = parent
        .file_name()
        .is_some_and(|n| catalog.by_alias(&n.to_string_lossy()).is_some());
    let by_platform = g
        .platform
        .as_deref()
        .is_some_and(|p| catalog.by_alias(p).is_some());
    if by_folder || by_platform {
        Some(parent.parent().unwrap_or(parent).to_path_buf())
    } else {
        Some(parent.to_path_buf())
    }
}

fn warn(out: &mut Vec<String>, line: String) {
    if !out.contains(&line) {
        out.push(line);
    }
}

pub fn merge(
    lib: &mut Library,
    dirs: &[SystemDir],
    snap: &Snapshot,
    media_dir: &Path,
    dry_run: bool,
) -> anyhow::Result<FrontendReport> {
    let catalog = gu_systems::catalog();
    let mut report = FrontendReport::default();
    let mut warnings = Vec::new();

    let mut matched: Vec<(usize, GameId, String, String)> = Vec::new();
    let mut unmatched: Vec<&ExtGame> = Vec::new();
    for (i, g) in snap.games.iter().enumerate() {
        if g.hidden {
            warn(
                &mut warnings,
                format!(
                    "hidden in the other frontend, kept visible: {}",
                    display_path(&g.file)
                ),
            );
        }
        match match_file(dirs, &g.file) {
            Some((system, rel)) => match library_id(lib, &system, &rel)? {
                Some(id) => matched.push((i, id, system, rel)),
                None => unmatched.push(g),
            },
            None => unmatched.push(g),
        }
    }
    report.not_found = unmatched.len();
    for g in &unmatched {
        if let Some(root) = suggested_root(g, catalog) {
            let root = display_path(&root);
            if !report.suggested_roots.contains(&root) {
                report.suggested_roots.push(root);
            }
        }
    }

    let mut games = Vec::new();
    let mut planned: HashSet<(GameId, MediaKind)> = HashSet::new();
    for (i, id, system, rel) in &matched {
        let g = &snap.games[*i];
        let detail = lib.game(*id)?.context("the matched game vanished")?;
        let mut media = Vec::new();
        for (kind, src) in &g.media {
            let key = (*id, *kind);
            if detail.summary.media.contains(kind) || planned.contains(&key) {
                continue;
            }
            let ext = src
                .extension()
                .map(|e| e.to_string_lossy().into_owned())
                .unwrap_or_default();
            let target = media_target(media_dir, system, rel, detail.is_dir, *kind, &ext);
            if !copy_media(src, &target, dry_run, &mut warnings)? {
                continue;
            }
            planned.insert(key);
            media.push((*kind, target));
        }
        report.covers += media
            .iter()
            .filter(|(kind, _)| *kind == MediaKind::Cover)
            .count();
        games.push(frontend_game(*id, g, media));
    }

    let collections = collections_of(lib, dirs, snap, &mut warnings)?;
    let merged = lib.merge_frontend(&games, &collections, dry_run)?;
    report.matched = merged.matched;
    report.updated_fields = merged.updated_fields;
    report.descriptions = merged.descriptions;
    report.favorites = merged.favorites;
    report.media_copied = merged.media_added;
    report.collections = merged.collections;
    for w in &snap.warnings {
        warn(&mut warnings, w.clone());
    }
    report.warnings = warnings;
    Ok(report)
}

/// Copies a picture or a video of the other frontend; `false`, with a warning, without its file.
fn copy_media(
    src: &Path,
    target: &Path,
    dry_run: bool,
    warnings: &mut Vec<String>,
) -> anyhow::Result<bool> {
    if !src.is_file() {
        let line = format!("media file not found: {}", src.display());
        warn(warnings, line);
        return Ok(false);
    }
    if dry_run {
        return Ok(true);
    }
    match std::fs::read(src) {
        Ok(bytes) => {
            store_media(target, &bytes).with_context(|| format!("copying {}", src.display()))?;
            Ok(true)
        }
        Err(e) => {
            let line = format!("cannot read media {}: {e}", src.display());
            warn(warnings, line);
            Ok(false)
        }
    }
}

fn frontend_game(id: GameId, g: &ExtGame, media: Vec<(MediaKind, PathBuf)>) -> FrontendGame {
    FrontendGame {
        id,
        fields: ScrapedFields {
            name: g.name.clone(),
            description: g.description.clone(),
            release_date: g.release_date.clone(),
            developer: g.developer.clone(),
            publisher: g.publisher.clone(),
            genre: g.genre.clone(),
            players: g.players,
            rating: g.rating,
            age_rating: None,
        },
        favorite: g.favorite,
        play_count: g.play_count,
        playtime_s: g.playtime_s,
        last_played: g.last_played,
        media,
    }
}

/// The other frontend's collections, with the games found here; an empty one is left out.
fn collections_of(
    lib: &Library,
    dirs: &[SystemDir],
    snap: &Snapshot,
    warnings: &mut Vec<String>,
) -> anyhow::Result<Vec<FrontendCollection>> {
    let mut collections = Vec::new();
    for c in &snap.collections {
        let mut ids = Vec::new();
        for file in &c.files {
            if let Some(id) = match_game(lib, dirs, file)? {
                if !ids.contains(&id) {
                    ids.push(id);
                }
            }
        }
        if ids.is_empty() {
            let line = format!(
                "collection '{}' has no game in the library; not created",
                c.name
            );
            warn(warnings, line);
            continue;
        }
        collections.push(FrontendCollection {
            name: c.name.clone(),
            games: ids,
        });
    }
    Ok(collections)
}
