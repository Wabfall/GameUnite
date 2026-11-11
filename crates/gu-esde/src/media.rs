//! Index of `downloaded_media/<system>/<kind>/…` built once per system.

use gu_core::MediaKind;
use std::collections::hash_map::Entry;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Default)]
pub struct MediaIndex {
    map: HashMap<(MediaKind, String), PathBuf>,
}

impl MediaIndex {
    pub fn build(media_root: &Path, system: &str) -> Self {
        let mut map = HashMap::new();
        for kind in MediaKind::ALL {
            let base = media_root.join(system).join(kind.esde_dir());
            index_dir(&base, "", kind, &mut map);
        }
        Self { map }
    }

    pub fn lookup(&self, rel_path: &str, is_dir: bool) -> Vec<(MediaKind, PathBuf)> {
        let key = media_key(rel_path, is_dir);
        MediaKind::ALL
            .into_iter()
            .filter_map(|k| self.map.get(&(k, key.clone())).map(|p| (k, p.clone())))
            .collect()
    }
}

fn index_dir(
    dir: &Path,
    prefix: &str,
    kind: MediaKind,
    map: &mut HashMap<(MediaKind, String), PathBuf>,
) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in rd.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let rel = if prefix.is_empty() {
            name
        } else {
            format!("{prefix}/{name}")
        };
        let path = entry.path();
        if path.is_dir() {
            index_dir(&path, &rel, kind, map);
        } else {
            match map.entry((kind, media_key(&rel, false))) {
                Entry::Vacant(v) => {
                    v.insert(path);
                }
                Entry::Occupied(mut o) => {
                    if ext_rank(&path) < ext_rank(o.get()) {
                        o.insert(path);
                    }
                }
            }
        }
    }
}

/// Lower is better: png, then jpg/jpeg, then webp, then anything else (like ES-DE).
fn ext_rank(p: &Path) -> u8 {
    match p
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .as_deref()
    {
        Some("png") => 0,
        Some("jpg" | "jpeg") => 1,
        Some("webp") => 2,
        _ => 3,
    }
}

/// Media name of a game: its relative path without the last extension, lower-case.
/// Folder games keep their extension (`Demon's Souls.ps3.jpg`).
pub fn media_key(rel_path: &str, is_dir: bool) -> String {
    let name_start = rel_path.rfind('/').map_or(0, |i| i + 1);
    let key = match rel_path.rfind('.') {
        Some(i) if !is_dir && i > name_start => &rel_path[..i],
        _ => rel_path,
    };
    key.to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn finds_media_by_relative_stem() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        for f in [
            "snes/covers/ActRaiser (France).png",
            "snes/videos/ActRaiser (France).mp4",
            "snes/screenshots/sub/A.jpg",
            "ps3/covers/Demon's Souls.ps3.jpg",
        ] {
            let p = root.join(f);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, "").unwrap();
        }
        let snes = MediaIndex::build(root, "snes");
        let m = snes.lookup("ActRaiser (France).zip", false);
        assert_eq!(
            m.iter().map(|(k, _)| *k).collect::<Vec<_>>(),
            vec![MediaKind::Cover, MediaKind::Video]
        );
        assert_eq!(snes.lookup("sub/a.zip", false).len(), 1, "case-insensitive");
        let ps3 = MediaIndex::build(root, "ps3");
        assert_eq!(
            ps3.lookup("Demon's Souls.ps3", true).len(),
            1,
            "folder games keep their extension"
        );
        assert!(ps3.lookup("Demon's Souls.ps3", false).is_empty());
    }

    #[test]
    fn prefers_png_over_jpg() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("snes/covers");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("X.jpg"), "").unwrap();
        fs::write(dir.join("X.png"), "").unwrap();
        let m = MediaIndex::build(tmp.path(), "snes").lookup("X.zip", false);
        assert_eq!(m.len(), 1);
        assert_eq!(m[0].1.extension().unwrap(), "png");
    }
}
