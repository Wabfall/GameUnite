//! Where GameUnite writes media (cover choice, scraper) and how: ES-DE's layout, older files
//! of the same game and kind kept aside as `.bak-gameunite`.

use crate::pipeline::{Sources, PC_SYSTEM};
use anyhow::{anyhow, bail, Context};
use gu_core::{GameId, MediaKind};
use gu_library::Library;
use std::path::{Path, PathBuf};

const MEDIA_EXTS: [&str; 10] = [
    "png", "jpg", "jpeg", "webp", "gif", "mp4", "mkv", "webm", "avi", "pdf",
];

/// Media name of a game, like ES-DE: the relative path without its last extension; folder
/// games keep it; `:` of store keys becomes `_`.
pub fn media_name(rel_path: &str, is_dir: bool) -> String {
    let rel = rel_path.replace(':', "_");
    let name_start = rel.rfind('/').map_or(0, |i| i + 1);
    match rel.rfind('.') {
        Some(i) if !is_dir && i > name_start => rel[..i].to_string(),
        _ => rel,
    }
}

/// ES-DE's `downloaded_media` when it takes GameUnite's media, else GameUnite's own folder.
pub fn media_root(src: &Sources, write_back: bool, gu_root: &Path, system: &str) -> PathBuf {
    if write_back && src.location.is_some() && system != PC_SYSTEM {
        src.media_root.clone()
    } else {
        gu_root.to_path_buf()
    }
}

pub fn media_target(
    root: &Path,
    system: &str,
    rel_path: &str,
    is_dir: bool,
    kind: MediaKind,
    ext: &str,
) -> PathBuf {
    root.join(system).join(kind.esde_dir()).join(format!(
        "{}.{}",
        media_name(rel_path, is_dir),
        safe_ext(kind, ext)
    ))
}

/// The extension comes from a source's answer: only a known media extension is kept,
/// anything else (`../x`, `php`, empty) becomes the usual one for the kind.
fn safe_ext(kind: MediaKind, ext: &str) -> String {
    let ext = ext.trim().trim_start_matches('.').to_lowercase();
    if MEDIA_EXTS.contains(&ext.as_str()) {
        return ext;
    }
    match kind {
        MediaKind::Video => "mp4",
        MediaKind::Manual => "pdf",
        _ => "png",
    }
    .into()
}

fn same_stem(a: &Path, b: &Path) -> bool {
    match (a.file_stem(), b.file_stem()) {
        (Some(x), Some(y)) => {
            x.to_string_lossy().to_lowercase() == y.to_string_lossy().to_lowercase()
        }
        _ => false,
    }
}

fn is_media(p: &Path) -> bool {
    p.extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .is_some_and(|e| MEDIA_EXTS.contains(&e.as_str()))
}

fn set_aside(p: &Path) -> std::io::Result<()> {
    let mut bak = p.as_os_str().to_owned();
    bak.push(".bak-gameunite");
    let bak = PathBuf::from(bak);
    if bak.exists() {
        std::fs::remove_file(&bak)?;
    }
    std::fs::rename(p, bak)
}

/// Writes `bytes` at `target`: a file already there, and the same game's files of this kind
/// with another extension, are kept aside (`<file>.bak-gameunite`) so only the new one shows.
pub fn store_media(target: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let dir = target
        .parent()
        .ok_or_else(|| std::io::Error::other("no folder"))?;
    std::fs::create_dir_all(dir)?;
    for e in std::fs::read_dir(dir)?.flatten() {
        let p = e.path();
        if p.is_file() && is_media(&p) && same_stem(&p, target) {
            set_aside(&p)?;
        }
    }
    let tmp = target.with_extension("part-gameunite");
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, target)
}

/// Another image of the game becomes its cover (editor, "Change the cover").
pub fn copy_as_cover(
    lib: &mut Library,
    root: &Path,
    id: GameId,
    from: MediaKind,
) -> anyhow::Result<PathBuf> {
    if matches!(
        from,
        MediaKind::Cover | MediaKind::Video | MediaKind::Manual
    ) {
        bail!("not an image for a cover");
    }
    let src = lib
        .media_path(id, from)?
        .ok_or_else(|| anyhow!("no {} image", from.as_str()))?;
    let game = lib.game(id)?.context("unknown game")?;
    let ext = src
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_else(|| "png".into());
    let bytes = std::fs::read(&src).with_context(|| src.display().to_string())?;
    let target = media_target(
        root,
        &game.summary.system_id,
        &game.path,
        game.is_dir,
        MediaKind::Cover,
        &ext,
    );
    store_media(&target, &bytes)?;
    lib.set_media(id, MediaKind::Cover, &target)?;
    Ok(target)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn a_media_extension_from_a_source_stays_in_its_folder() {
        let root = Path::new("M");
        let p = |ext| media_target(root, "snes", "Game.zip", false, MediaKind::Cover, ext);
        assert_eq!(p("JPG"), Path::new("M/snes/covers/Game.jpg"));
        assert_eq!(p("../../x"), Path::new("M/snes/covers/Game.png"));
        assert_eq!(p("exe"), Path::new("M/snes/covers/Game.png"));
        assert_eq!(
            media_target(root, "snes", "Game.zip", false, MediaKind::Video, "x/y"),
            Path::new("M/snes/videos/Game.mp4")
        );
    }

    #[test]
    fn names_follow_es_de() {
        assert_eq!(
            media_name("sub/ActRaiser (France).zip", false),
            "sub/ActRaiser (France)"
        );
        assert_eq!(media_name("Demon's Souls.ps3", true), "Demon's Souls.ps3");
        assert_eq!(media_name("steam:42", true), "steam_42");
        assert_eq!(media_name("Super Mario Bros. 3", false), "Super Mario Bros");
        assert_eq!(
            media_target(
                Path::new("M"),
                "snes",
                "a/B.zip",
                false,
                MediaKind::Cover,
                "png"
            ),
            Path::new("M").join("snes").join("covers").join("a/B.png")
        );
    }

    #[test]
    fn storing_keeps_older_files_aside() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("snes/covers");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("Game.png"), "old png").unwrap();
        fs::write(dir.join("Other.png"), "other").unwrap();
        let target = dir.join("Game.jpg");
        store_media(&target, b"new jpg").unwrap();
        assert_eq!(fs::read(&target).unwrap(), b"new jpg");
        assert!(!dir.join("Game.png").exists());
        assert_eq!(
            fs::read(dir.join("Game.png.bak-gameunite")).unwrap(),
            b"old png"
        );
        assert!(dir.join("Other.png").exists());
        store_media(&target, b"newer").unwrap();
        assert_eq!(
            fs::read(dir.join("Game.jpg.bak-gameunite")).unwrap(),
            b"new jpg"
        );
    }

    #[test]
    fn a_screenshot_becomes_the_cover() {
        use gu_library::{ImportBatch, ImportGame, ImportSystem, Library};
        let tmp = tempfile::tempdir().unwrap();
        let shot = tmp.path().join("shot.jpg");
        fs::write(&shot, "jpeg").unwrap();
        let mut g = ImportGame::new("A.zip", "Alpha", "esde");
        g.media = vec![(MediaKind::Screenshot, shot)];
        let mut lib = Library::open_in_memory().unwrap();
        lib.apply_import(
            &ImportBatch {
                systems: vec![ImportSystem {
                    info: gu_core::SystemInfo {
                        id: "snes".into(),
                        name: "snes".into(),
                        full_name: "snes".into(),
                        manufacturer: None,
                        year: None,
                        rom_dir: tmp.path().into(),
                        extensions: vec![],
                        platform_ids: vec![],
                        sort_order: 0,
                        hidden: false,
                    },
                    alt_emulator: None,
                    games: vec![g],
                }],
                collections: vec![],
            },
            1,
        )
        .unwrap();
        let id = lib.game_id("snes", "A.zip").unwrap().unwrap();
        let root = tmp.path().join("media");
        let out = copy_as_cover(&mut lib, &root, id, MediaKind::Screenshot).unwrap();
        assert_eq!(out, root.join("snes/covers/A.jpg"));
        assert_eq!(fs::read(&out).unwrap(), b"jpeg");
        assert_eq!(lib.media_path(id, MediaKind::Cover).unwrap().unwrap(), out);
        assert!(copy_as_cover(&mut lib, &root, id, MediaKind::Video).is_err());
    }
}
