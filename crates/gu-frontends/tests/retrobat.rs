use gu_core::MediaKind;
use gu_frontends::retrobat::read;
use std::path::PathBuf;

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/retrobat")
}

#[test]
fn reads_gamelists_media_and_collections() {
    let dir = fixture();
    let snap = read(&dir);

    assert_eq!(snap.games.len(), 3);
    let a = snap
        .games
        .iter()
        .find(|g| g.file.ends_with("snes/Game A.sfc"))
        .expect("Game A");
    assert_eq!(a.name.as_deref(), Some("Game A"));
    assert_eq!(a.platform.as_deref(), Some("snes"));
    assert!(a.favorite);
    assert!(!a.hidden);
    assert_eq!(a.play_count, 3);
    assert_eq!(a.playtime_s, 3725, "<gametime> is in seconds");
    assert!(a.last_played.is_some());
    assert!(a
        .media
        .iter()
        .any(|(k, p)| *k == MediaKind::Cover && p.ends_with("images/Game A-image.png")));
    assert!(a
        .media
        .iter()
        .any(|(k, p)| *k == MediaKind::Screenshot && p.ends_with("images/Game A-screen.png")));
    for kind in [
        MediaKind::Fanart,
        MediaKind::Marquee,
        MediaKind::Video,
        MediaKind::Manual,
    ] {
        assert!(a.media.iter().any(|(k, _)| *k == kind), "missing {kind:?}");
    }

    let b = snap
        .games
        .iter()
        .find(|g| g.file.ends_with("snes/Game B.sfc"))
        .expect("Game B");
    assert!(b.hidden);
    assert_eq!(b.playtime_s, 0);
    assert!(
        b.media
            .iter()
            .any(|(k, p)| *k == MediaKind::Cover && p.ends_with("images/Game B.png")),
        "an <image> without a <thumbnail> is the cover"
    );

    let c = snap
        .games
        .iter()
        .find(|g| g.file.ends_with("snes/sub/Game C.sfc"))
        .expect("Game C");
    assert_eq!(
        c.file,
        dir.join("roms/snes/sub/Game C.sfc"),
        "`\\` and `./` resolved"
    );
    assert_eq!(c.playtime_s, 60);
    assert!(snap
        .warnings
        .iter()
        .any(|w| w.contains("Game C missing.png")));

    assert_eq!(snap.collections.len(), 1);
    assert_eq!(snap.collections[0].name, "RPG");
    assert_eq!(snap.collections[0].files.len(), 2);
}

#[test]
fn collection_files_use_the_resolved_rom_root() {
    let dir = fixture();
    let snap = read(&dir);

    let rpg = &snap.collections[0];
    assert_eq!(
        rpg.files,
        vec![
            dir.join("roms/snes/Game A.sfc"),
            dir.join("roms/snes/sub/Game C.sfc"),
        ]
    );
    assert!(
        snap.warnings
            .iter()
            .any(|w| w.contains("not a valid rom path")),
        "unrecognised collection lines are reported: {:?}",
        snap.warnings
    );
}

#[test]
fn a_moved_roms_folder_from_es_settings_is_used() {
    let tmp = tempfile::tempdir().unwrap();
    let roms = tmp.path().join("elsewhere");
    let snes = roms.join("snes");
    std::fs::create_dir_all(snes.join("images")).unwrap();
    std::fs::write(
        snes.join("gamelist.xml"),
        r#"<?xml version="1.0"?>
<gameList>
	<game>
		<path>./Moved.sfc</path>
		<name>Moved</name>
		<gametime>42</gametime>
		<image>./images/Moved.png</image>
	</game>
</gameList>
"#,
    )
    .unwrap();
    std::fs::write(snes.join("Moved.sfc"), "fixture rom").unwrap();
    std::fs::write(snes.join("images/Moved.png"), "fixture image").unwrap();

    let settings = tmp.path().join("emulationstation/.emulationstation");
    std::fs::create_dir_all(&settings).unwrap();
    std::fs::write(
        settings.join("es_settings.cfg"),
        format!(
            "<?xml version=\"1.0\"?>\n<string name=\"ROMDirectory\" value=\"{}\" />\n",
            xml_attr(&roms.display().to_string())
        ),
    )
    .unwrap();

    let snap = read(tmp.path());
    let game = snap
        .games
        .iter()
        .find(|g| g.file.ends_with("snes/Moved.sfc"))
        .expect("the game under the moved ROMs folder");
    assert_eq!(game.file, snes.join("Moved.sfc"));
    assert_eq!(game.playtime_s, 42);
    assert!(game.media.iter().any(|(k, _)| *k == MediaKind::Cover));
}

fn xml_attr(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
