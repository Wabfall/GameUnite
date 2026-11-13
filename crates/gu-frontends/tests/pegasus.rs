use gu_core::MediaKind;
use gu_frontends::pegasus::{detect_in_roots, read};
use std::path::PathBuf;

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/pegasus")
}

#[test]
fn reads_games_descriptions_rating_media_and_collections() {
    let dir = fixture();
    let snap = read(&dir.join("metadata.pegasus.txt"));

    assert_eq!(snap.games.len(), 2);

    let a = snap
        .games
        .iter()
        .find(|g| g.file.ends_with("Game A.nes"))
        .expect("Game A");
    assert_eq!(a.file, dir.join("Game A.nes"), "relative file");
    assert_eq!(a.name.as_deref(), Some("Game A"));
    assert_eq!(
        a.description.as_deref(),
        Some(
            "First line of the description.\nSecond line of the description.\n\nFourth line after a paragraph break."
        )
    );
    assert_eq!(a.developer.as_deref(), Some("Studio A"));
    assert_eq!(a.publisher.as_deref(), Some("Publisher A"));
    assert_eq!(a.genre.as_deref(), Some("Platformer"));
    assert_eq!(a.players, Some((1, 2)));
    assert_eq!(a.release_date.as_deref(), Some("1990-12-16"));
    assert_eq!(a.rating, Some(0.8), "`80%` is read as 0.8");
    assert_eq!(a.platform.as_deref(), Some("Nintendo Entertainment System"));
    assert!(
        a.media.iter().any(|(kind, path)| {
            *kind == MediaKind::Cover && path.ends_with("media/Game A/boxFront.png")
        }),
        "{:?}",
        a.media
    );

    let b = snap
        .games
        .iter()
        .find(|g| g.file.ends_with("Game B.nes"))
        .expect("Game B");
    assert_eq!(b.players, Some((1, 2)), "`2+` is read as (1, 2)");
    assert_eq!(b.release_date.as_deref(), Some("1991"));
    assert_eq!(b.rating, Some(0.5));
    assert_eq!(b.description.as_deref(), Some("Single line."));
    assert!(b.media.is_empty());

    assert_eq!(snap.collections.len(), 1);
    assert_eq!(snap.collections[0].name, "Nintendo Entertainment System");
    assert_eq!(
        snap.collections[0].files,
        vec![dir.join("Game A.nes"), dir.join("Game B.nes")]
    );
}

#[test]
fn detect_in_roots_finds_metadata_files_at_roots_and_in_system_folders() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("roms");
    for dir in [
        root.clone(),
        root.join("snes"),
        root.join("genesis"),
        root.join("genesis/deep"),
    ] {
        std::fs::create_dir_all(&dir).unwrap();
    }
    std::fs::write(root.join("metadata.pegasus.txt"), "").unwrap();
    std::fs::write(root.join("snes/metadata.pegasus.txt"), "").unwrap();
    std::fs::write(root.join("genesis/My.metadata.txt"), "").unwrap();
    std::fs::write(root.join("genesis/deep/metadata.pegasus.txt"), "").unwrap();

    let found = detect_in_roots(&[root.clone(), root.clone()]);

    let mut expected = vec![
        root.join("metadata.pegasus.txt"),
        root.join("snes/metadata.pegasus.txt"),
        root.join("genesis/My.metadata.txt"),
    ];
    expected.sort();
    assert_eq!(found, expected, "deduplicated, sorted, no deeper folders");
}
