use chrono::{Local, NaiveDate};
use gu_core::MediaKind;
use gu_frontends::launchbox::read;
use std::path::PathBuf;

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/launchbox")
}

#[test]
fn reads_games_media_playlist_and_play_data() {
    let dir = fixture();
    let snap = read(&dir);

    assert_eq!(
        snap.games.len(),
        3,
        "the game without ApplicationPath is skipped"
    );

    let sonic = snap
        .games
        .iter()
        .find(|g| g.file.ends_with("NES/Sonic - The Hedgehog.nes"))
        .expect("Sonic");
    assert_eq!(
        sonic.file,
        dir.join("Games/NES/Sonic - The Hedgehog.nes"),
        "a relative ApplicationPath is resolved against the LaunchBox folder"
    );
    assert_eq!(sonic.name.as_deref(), Some("Sonic: The Hedgehog"));
    assert_eq!(
        sonic.platform.as_deref(),
        Some("Nintendo Entertainment System")
    );
    assert!(sonic.favorite);
    assert!(!sonic.hidden);
    assert_eq!(sonic.play_count, 3);
    assert_eq!(sonic.playtime_s, 3725);
    let last_played = NaiveDate::from_ymd_opt(2024, 5, 1)
        .unwrap()
        .and_hms_opt(20, 30, 0)
        .unwrap()
        .and_local_timezone(Local)
        .earliest()
        .unwrap()
        .timestamp();
    assert_eq!(sonic.last_played, Some(last_played));
    assert_eq!(sonic.description.as_deref(), Some("A fast platform game."));
    assert_eq!(sonic.developer.as_deref(), Some("Sonic Team"));
    assert_eq!(sonic.publisher.as_deref(), Some("Sega"));
    assert_eq!(sonic.release_date.as_deref(), Some("1991-06-23"));
    assert_eq!(sonic.genre.as_deref(), Some("Platform"));
    assert_eq!(sonic.players, Some((1, 1)));
    assert_eq!(sonic.rating, Some(0.9));
    assert!(
        sonic.media.iter().any(|(kind, path)| {
            *kind == MediaKind::Cover && path.ends_with("Box - Front/Sonic_ The Hedgehog-01.png")
        }),
        "the colon in the title becomes an underscore: {:?}",
        sonic.media
    );
    assert!(sonic.media.iter().any(|(kind, path)| {
        *kind == MediaKind::Screenshot
            && path.ends_with("Screenshot - Gameplay/Sonic_ The Hedgehog-01.jpg")
    }));

    let streets = snap
        .games
        .iter()
        .find(|g| g.file.ends_with("Sega/Streets of Rage 2.md"))
        .expect("Streets of Rage 2");
    assert_eq!(
        streets.file,
        dir.join("Games/Sega/Streets of Rage 2.md"),
        "`..` components are normalised"
    );
    assert_eq!(streets.platform.as_deref(), Some("Sega Genesis"));
    assert_eq!(streets.players, Some((1, 4)));
    assert_eq!(streets.release_date.as_deref(), Some("1992-12-15"));
    assert_eq!(streets.rating, None, "a zero rating means unrated");

    let hidden = snap
        .games
        .iter()
        .find(|g| g.file.ends_with("Sega/Sonic the Hedgehog 2.md"))
        .expect("Sonic 2");
    assert!(hidden.hidden);

    assert!(
        snap.warnings
            .iter()
            .any(|w| w.contains("no ApplicationPath")),
        "a game without ApplicationPath is reported: {:?}",
        snap.warnings
    );

    assert_eq!(snap.collections.len(), 1);
    assert_eq!(snap.collections[0].name, "Best of");
    assert_eq!(
        snap.collections[0].files,
        vec![
            dir.join("Games/NES/Sonic - The Hedgehog.nes"),
            dir.join("Games/Sega/Streets of Rage 2.md"),
        ],
        "the playlist keeps its two known games and ignores unknown ids"
    );
}

#[test]
fn absolute_application_paths_are_kept() {
    let tmp = tempfile::tempdir().unwrap();
    let platforms = tmp.path().join("Data/Platforms");
    std::fs::create_dir_all(&platforms).unwrap();
    let game = tmp.path().join("Games/Elsewhere/Game.nes");
    std::fs::write(
        platforms.join("Test.xml"),
        format!(
            "<?xml version=\"1.0\"?><LaunchBox><Game><ID>1</ID><Title>Absolute</Title><ApplicationPath>{}</ApplicationPath><Platform>Test</Platform></Game></LaunchBox>",
            game.display()
        ),
    )
    .unwrap();

    let snap = read(tmp.path());
    assert_eq!(snap.games.len(), 1);
    assert_eq!(snap.games[0].file, game);
}

#[test]
fn a_malformed_platform_file_only_adds_a_warning() {
    let tmp = tempfile::tempdir().unwrap();
    let platforms = tmp.path().join("Data/Platforms");
    std::fs::create_dir_all(&platforms).unwrap();
    std::fs::write(platforms.join("Broken.xml"), "<LaunchBox><Game>").unwrap();

    let snap = read(tmp.path());
    assert!(snap.games.is_empty());
    assert!(
        snap.warnings.iter().any(|w| w.contains("Broken.xml")),
        "{:?}",
        snap.warnings
    );
}
