//! The home rows of a large library (D50 made each count read the whole play history again for
//! every game: 0.2 s per collection with 3,000 games, before anything showed).

#![allow(clippy::unwrap_used)] // The helpers of the tests, as the tests.

use gu_app::home::default_home;
use gu_core::{MediaKind, SystemInfo};
use gu_library::{ImportBatch, ImportGame, ImportSystem, Library, SeedUser};
use std::path::PathBuf;
use std::time::{Duration, Instant};

const SYSTEMS: usize = 30;

/// `games` games over 30 systems, every one played once: enough genres, decades, studios and
/// series for the smart collections to be there.
fn batch(games: usize) -> ImportBatch {
    let genres = ["Action", "RPG", "Puzzle", "Course", "Sport", "Aventure"];
    let series = ["Mario", "Zelda", "Sonic", "Final Fantasy", "Mega Man"];
    let systems = (0..SYSTEMS)
        .map(|s| ImportSystem {
            info: SystemInfo {
                id: format!("sys{s}"),
                name: format!("System {s}"),
                full_name: format!("System {s}"),
                manufacturer: None,
                year: None,
                rom_dir: PathBuf::from(format!("D:/roms/sys{s}")),
                extensions: vec![".zip".into()],
                platform_ids: vec![],
                sort_order: s as i64,
                hidden: false,
            },
            alt_emulator: None,
            games: (0..games / SYSTEMS)
                .map(|i| {
                    let n = s * 1000 + i;
                    let name = format!("{} {n}", series[n % series.len()]);
                    let mut g = ImportGame::new(format!("{name}.zip"), &name, "esde");
                    g.meta.genre = Some(genres[n % genres.len()].into());
                    g.meta.developer = Some(format!("Studio {}", n % 8));
                    g.meta.release_date = Some(format!("{}0101", 1980 + n % 40));
                    g.meta.rating = Some((n % 100) as f32 / 100.0);
                    g.meta.description = Some("A game of the generated library. ".repeat(8));
                    g.media = [MediaKind::Cover, MediaKind::Screenshot]
                        .map(|k| (k, PathBuf::from(format!("D:/media/{n}/{}.png", k.as_str()))))
                        .to_vec();
                    g.seed_user = Some(SeedUser {
                        play_count: 1,
                        playtime_s: 60,
                        last_played: Some(n as i64),
                        ..SeedUser::default()
                    });
                    g
                })
                .collect(),
        })
        .collect();
    ImportBatch {
        systems,
        collections: vec![],
    }
}

/// The best of three: a busy machine slows a run down, never up.
fn best(mut run: impl FnMut()) -> Duration {
    (0..3)
        .map(|_| {
            let t = Instant::now();
            run();
            t.elapsed()
        })
        .min()
        .unwrap()
}

#[test]
fn the_home_of_3000_games_does_not_wait() {
    let tmp = tempfile::tempdir().unwrap();
    let mut lib = Library::open(&tmp.path().join("gameunite.db")).unwrap();
    let batch = batch(3000);
    let first = Instant::now();
    lib.apply_import(&batch, 1).unwrap();
    let first = first.elapsed();
    let again = best(|| {
        lib.apply_import(&batch, 2).unwrap();
    });
    lib.refresh_smart_collections().unwrap();
    let spec = default_home();
    let rows = lib.home_rows(&spec, 3).unwrap();
    assert!(rows.iter().any(|r| r.collections.len() > 20), "{rows:?}");
    let home = best(|| {
        lib.home_rows(&spec, 3).unwrap();
    });
    println!("first import {first:?}, again {again:?}, home rows {home:?}");
    // `-- --nocapture` shows them. Wide on purpose: a slow runner passes, a query that grows with the square does not.
    assert!(home < Duration::from_millis(1500), "home rows: {home:?}");
}
