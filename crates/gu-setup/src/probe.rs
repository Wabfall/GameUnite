//! Where are the ROMs? A time-boxed breadth-first probe of the usual folders.
//!
//! The probe only looks at folder names and file extensions (S1's recogniser), never inside a
//! game file: it is fast enough to run while the setup screen opens.

use gu_core::platform::Platform;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use ts_rs::TS;

/// Where a candidate folder came from; the setup puts the frontends' folders first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum CandidateSource {
    Esde,
    EmuDeck,
    RetroBat,
    Scan,
}

/// A folder that may contain games.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Candidate {
    #[ts(type = "string")]
    pub path: PathBuf,
    /// One folder per console (`roms/snes`, `roms/gba`).
    pub multi_system: bool,
    /// The only console, for a single-system folder.
    pub system: Option<String>,
    /// System id → games found in it.
    #[ts(type = "Record<string, number>")]
    pub counts: BTreeMap<String, usize>,
    pub source: CandidateSource,
}

impl Candidate {
    pub fn total(&self) -> usize {
        self.counts.values().sum()
    }
}

/// Folders never walked: program and system folders, stores and developer trees.
const SKIPPED: [&str; 15] = [
    "windows",
    "program files",
    "program files (x86)",
    "programdata",
    "appdata",
    "$recycle.bin",
    "system volume information",
    "$windows.~bt",
    "node_modules",
    ".git",
    "steamapps",
    "cache",
    "savedata",
    "temp",
    "tmp",
];

fn skipped(path: &Path) -> bool {
    path.file_name()
        .map(|n| n.to_string_lossy().to_lowercase())
        .is_some_and(|n| n.starts_with('.') || SKIPPED.contains(&n.as_str()))
        || is_project(path)
}

/// A developer's project: a Git clone (`.git` folder) or worktree (`.git` file). Its scripts and
/// test files are no games.
fn is_project(path: &Path) -> bool {
    path.join(".git").exists()
}

/// Candidate folders under `starts`, newest first by number of games.
pub fn probe(
    starts: &[PathBuf],
    catalog: &gu_systems::Catalog,
    budget: Duration,
) -> Vec<Candidate> {
    let starts: Vec<(PathBuf, CandidateSource)> = starts
        .iter()
        .map(|p| (p.clone(), CandidateSource::Scan))
        .collect();
    probe_from(&starts, catalog, budget)
}

/// Same with the source of each start (`esde`, `emuDeck`, `retroBat`).
pub fn probe_from(
    starts: &[(PathBuf, CandidateSource)],
    catalog: &gu_systems::Catalog,
    budget: Duration,
) -> Vec<Candidate> {
    let recogniser = gu_systems::recognise::Recogniser::new(catalog);
    let started = Instant::now();
    let mut queue: VecDeque<(PathBuf, CandidateSource, u8)> = VecDeque::new();
    for (path, source) in starts {
        if path.is_dir() {
            queue.push_back((path.clone(), *source, 0));
        }
    }
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    while let Some((dir, source, depth)) = queue.pop_front() {
        if started.elapsed() > budget {
            break;
        }
        if !seen.insert(dir.clone()) || (depth > 0 && skipped(&dir)) {
            continue;
        }
        let deadline = started + budget;
        if let Some(candidate) = candidate_for(&dir, &recogniser, catalog, source, deadline) {
            out.push(candidate);
            // A candidate's sub-folders are its systems: no need to walk them.
            continue;
        }
        if depth >= 4 {
            continue;
        }
        let Ok(read) = std::fs::read_dir(&dir) else {
            continue;
        };
        let mut children: Vec<(PathBuf, CandidateSource, u8)> = read
            .flatten()
            .take_while(|_| Instant::now() < started + budget)
            .filter(|e| e.path().is_dir())
            .map(|e| (e.path(), source, depth + 1))
            .collect();
        children.sort_by(|a, b| a.0.cmp(&b.0));
        queue.extend(children);
    }
    out.sort_by(|a, b| b.total().cmp(&a.total()).then_with(|| a.path.cmp(&b.path)));
    out
}

/// What `dir` looks like. A huge folder (a whole disk, a NAS share) is read entry by entry and
/// given up at `deadline`, so the probe keeps to its time budget.
fn candidate_for(
    dir: &Path,
    recogniser: &gu_systems::recognise::Recogniser<'_>,
    catalog: &gu_systems::Catalog,
    source: CandidateSource,
    deadline: Instant,
) -> Option<Candidate> {
    let read = std::fs::read_dir(dir).ok()?;
    let mut dirs = Vec::new();
    let mut files = Vec::new();
    for entry in read.flatten() {
        if Instant::now() > deadline {
            return None;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        if entry.path().is_dir() {
            dirs.push((name, entry.path()));
        } else if !gu_systems::debris::is_debris(&name) {
            files.push(name);
        }
    }

    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut multi_system = false;
    for (name, path) in dirs {
        if Instant::now() > deadline {
            return None;
        }
        let Some(system) = recogniser.folder(&name) else {
            continue;
        };
        multi_system = true;
        let n = count_games(&path, system, catalog);
        if n > 0 {
            *counts.entry(system.to_string()).or_default() += n;
        }
    }
    if multi_system {
        return Some(Candidate {
            path: dir.to_path_buf(),
            multi_system: true,
            system: None,
            counts,
            source,
        });
    }

    let mut per_system: BTreeMap<String, usize> = BTreeMap::new();
    for name in &files {
        if let Some(system) = recogniser.extension(name) {
            *per_system.entry(system.to_string()).or_default() += 1;
        }
    }
    let total = files.len();
    let (system, n) = per_system
        .into_iter()
        .max_by_key(|(_, n)| *n)
        .unwrap_or_default();
    // "Mostly one system": at least half of the files, and at least one.
    if total > 0 && n > 0 && n * 2 >= total {
        counts.insert(system.clone(), n);
        return Some(Candidate {
            path: dir.to_path_buf(),
            multi_system: false,
            system: Some(system),
            counts,
            source,
        });
    }
    None
}

fn count_games(dir: &Path, system: &str, catalog: &gu_systems::Catalog) -> usize {
    let extensions: Vec<String> = catalog
        .get(system)
        .map(|def| def.extensions.clone())
        .unwrap_or_default();
    let matches = |name: &str| {
        let lower = name.to_lowercase();
        let Some(ext) = lower.rfind('.').map(|i| &lower[i..]) else {
            return false;
        };
        extensions.iter().any(|e| e.eq_ignore_ascii_case(ext))
    };
    let Ok(read) = std::fs::read_dir(dir) else {
        return 0;
    };
    read.flatten()
        .filter(|e| e.path().is_file())
        .filter(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            !name.starts_with('.') && !gu_systems::debris::is_debris(&name) && matches(&name)
        })
        .take(10_000)
        .count()
}

/// The drives and mounted volumes to probe, for a platform.
///
/// Windows: every drive letter that exists. macOS: every entry of `/Volumes` except the
/// system volume. Linux: the SD cards and USB disks under `/run/media`.
pub fn volumes(platform: Platform) -> Vec<PathBuf> {
    match platform {
        Platform::Windows => ('A'..='Z')
            .map(|letter| PathBuf::from(format!("{letter}:\\")))
            .filter(|root| root.is_dir())
            .collect(),
        Platform::MacOs => volumes_under(Path::new("/Volumes"), Path::new("/")),
        Platform::Linux => linux_mounts(),
        Platform::Android => Vec::new(),
    }
}

fn volumes_under(root: &Path, system_root: &Path) -> Vec<PathBuf> {
    let Ok(read) = std::fs::read_dir(root) else {
        return Vec::new();
    };
    let system = std::fs::canonicalize(system_root).ok();
    let mut out: Vec<PathBuf> = read
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .filter(|path| {
            system
                .as_ref()
                .is_none_or(|system| std::fs::canonicalize(path).ok().as_ref() != Some(system))
        })
        .collect();
    out.sort();
    out
}

/// `/run/media/<label>` or `/run/media/<user>/<label>`.
pub fn linux_mounts() -> Vec<PathBuf> {
    let mut out = Vec::new();
    let Ok(users) = std::fs::read_dir("/run/media") else {
        return out;
    };
    for entry in users.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if let Ok(inner) = std::fs::read_dir(&path) {
                let labels: Vec<PathBuf> = inner
                    .flatten()
                    .map(|e| e.path())
                    .filter(|p| p.is_dir())
                    .collect();
                if labels.is_empty() {
                    out.push(path);
                } else {
                    out.extend(labels);
                }
            }
        }
    }
    out.sort();
    out
}

/// The usual places, with where each comes from (EmuDeck's layout first on Linux).
pub fn default_starts_from() -> Vec<(PathBuf, CandidateSource)> {
    let home = std::env::var_os("GAMEUNITE_HOME")
        .filter(|d| !d.is_empty())
        .map(PathBuf::from)
        .or_else(dirs::home_dir)
        .unwrap_or_else(|| PathBuf::from("."));
    let test_home = std::env::var_os("GAMEUNITE_HOME").is_some();
    let platform = gu_core::platform::current();
    let volumes = if test_home {
        Vec::new()
    } else {
        volumes(platform)
    };
    default_starts_for(platform, &home, &volumes)
}

/// The same paths without their source.
pub fn default_starts(platform: Platform, home: &Path, volumes: &[PathBuf]) -> Vec<PathBuf> {
    default_starts_for(platform, home, volumes)
        .into_iter()
        .map(|(p, _)| p)
        .collect()
}

/// The usual places for a platform, frontends first on Windows and Linux.
///
/// Windows: a detected ES-DE, EmuDeck or RetroBat collection, the home folders, then every
/// existing drive root. macOS: `~/ROMs`, `~/Documents`, `~/Games`, then each mounted volume.
/// Linux: EmuDeck's `<mount>/Emulation/roms` first, then `~/ROMs`, `~/Emulation/roms`, the
/// user's folders and the SD cards.
pub fn default_starts_for(
    platform: Platform,
    home: &Path,
    volumes: &[PathBuf],
) -> Vec<(PathBuf, CandidateSource)> {
    let mut out: Vec<(PathBuf, CandidateSource)> = Vec::new();
    let mut push = |p: PathBuf, source: CandidateSource| {
        if p.is_dir() && !out.iter().any(|(q, _)| *q == p) {
            out.push((p, source));
        }
    };

    match platform {
        Platform::MacOs => {
            push(home.join("ROMs"), CandidateSource::Scan);
            push(home.join("Documents"), CandidateSource::Scan);
            push(home.join("Games"), CandidateSource::Scan);
        }
        _ => {
            // A collection a frontend already manages.
            let settings = gu_app::settings::Settings::default();
            let src =
                gu_app::pipeline::load_sources(&settings, home, &home.join(".gameunite-systems"));
            if src.location.is_some() {
                push(src.rom_root.clone(), CandidateSource::Esde);
            }
            if platform == Platform::Linux {
                for volume in volumes {
                    push(
                        volume.join("Emulation").join("roms"),
                        CandidateSource::EmuDeck,
                    );
                }
                push(home.join("ROMs"), CandidateSource::Scan);
            }
            for p in [
                home.join("Emulation").join("roms"),
                home.join("EmuDeck").join("roms"),
                home.join("RetroBat").join("roms"),
            ] {
                push(p, CandidateSource::Scan);
            }
            if let Some(appdata) = std::env::var_os("APPDATA") {
                push(
                    PathBuf::from(appdata).join("retrobat").join("roms"),
                    CandidateSource::RetroBat,
                );
            }

            push(home.to_path_buf(), CandidateSource::Scan);
            push(home.join("Documents"), CandidateSource::Scan);
            push(home.join("Games"), CandidateSource::Scan);
        }
    }

    // A test home (end-to-end tests) stays inside that folder: never scan the real drives.
    if std::env::var_os("GAMEUNITE_HOME").is_none() {
        for volume in volumes {
            push(volume.clone(), CandidateSource::Scan);
        }
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn touch(p: &std::path::Path) {
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, b"").unwrap();
    }

    #[test]
    fn finds_roms_folders_and_counts_games_per_system() {
        let tmp = tempfile::tempdir().unwrap();
        touch(&tmp.path().join("Games/roms/snes/a.sfc"));
        touch(&tmp.path().join("Games/roms/snes/b.sfc"));
        touch(&tmp.path().join("Games/roms/gba/c.gba"));
        touch(&tmp.path().join("Downloads/setup.exe"));
        touch(&tmp.path().join("Stuff/PS2/x.iso"));
        let found = probe(
            &[tmp.path().to_path_buf()],
            gu_systems::catalog(),
            Duration::from_secs(5),
        );
        let roms = found
            .iter()
            .find(|c| c.path == tmp.path().join("Games/roms"))
            .unwrap();
        assert!(roms.multi_system);
        assert_eq!(roms.counts.get("snes"), Some(&2));
        assert_eq!(roms.counts.get("gba"), Some(&1));
        assert!(found.iter().all(|c| !c.path.ends_with("Downloads")));
    }

    #[test]
    fn code_and_saves_are_not_taken_for_games() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path();
        // A clone and a worktree, with what would pass for games in them.
        touch(&home.join("Documents/clone/.git/HEAD"));
        touch(&home.join("Documents/clone/tests/roms/snes/a.sfc"));
        touch(&home.join("Documents/worktree/.git"));
        touch(&home.join("Documents/worktree/fixtures/b.gba"));
        // Scripts outside any project, and an emulator's saves.
        touch(&home.join("Documents/scripts/backup.sh"));
        touch(&home.join("Games/rpcs3/savedata/BLUS30464/SKATER.P"));
        touch(&home.join("Games/saves/SKATER.P"));
        touch(&home.join("Games/roms/zxspectrum/Manic Miner.z80"));
        let found = probe(
            &[home.to_path_buf()],
            gu_systems::catalog(),
            Duration::from_secs(5),
        );
        let paths: Vec<_> = found.iter().map(|c| c.path.clone()).collect();
        assert_eq!(paths, [home.join("Games/roms")]);
    }

    #[test]
    fn linux_starts_put_the_sd_card_and_emulation_first() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().join("home");
        let mount = tmp.path().join("run-media/deck/SDCARD");
        std::fs::create_dir_all(home.join("ROMs")).unwrap();
        std::fs::create_dir_all(home.join("Emulation/roms")).unwrap();
        std::fs::create_dir_all(mount.join("Emulation/roms")).unwrap();
        let starts = default_starts_for(
            gu_core::platform::Platform::Linux,
            &home,
            std::slice::from_ref(&mount),
        );
        let paths: Vec<_> = starts.iter().map(|(p, s)| (p.clone(), *s)).collect();
        assert_eq!(
            paths[0],
            (mount.join("Emulation/roms"), CandidateSource::EmuDeck),
            "EmuDeck comes first"
        );
        assert!(paths.contains(&(home.join("ROMs"), CandidateSource::Scan)));
        assert!(paths.contains(&(home.join("Emulation/roms"), CandidateSource::Scan)));
    }

    #[test]
    fn stops_at_the_time_budget() {
        let tmp = tempfile::tempdir().unwrap();
        for i in 0..2000 {
            touch(&tmp.path().join(format!("d{i}/x.txt")));
        }
        let catalog = gu_systems::catalog();
        let start = std::time::Instant::now();
        let _ = probe(
            &[tmp.path().to_path_buf()],
            catalog,
            Duration::from_millis(50),
        );
        assert!(start.elapsed() < Duration::from_millis(500));
    }

    #[test]
    fn macos_starts_are_home_roms_then_each_volume() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().join("home");
        for dir in ["ROMs", "Documents", "Games"] {
            std::fs::create_dir_all(home.join(dir)).unwrap();
        }
        let nas = tmp.path().join("volumes/NAS");
        let usb = tmp.path().join("volumes/USB");
        std::fs::create_dir_all(&nas).unwrap();
        std::fs::create_dir_all(&usb).unwrap();

        let found = default_starts(Platform::MacOs, &home, &[nas.clone(), usb.clone()]);

        assert_eq!(
            found,
            vec![
                home.join("ROMs"),
                home.join("Documents"),
                home.join("Games"),
                nas,
                usb,
            ]
        );
    }

    #[test]
    fn windows_starts_keep_the_old_order() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().join("home");
        for dir in ["Emulation/roms", "Documents", "Games"] {
            std::fs::create_dir_all(home.join(dir)).unwrap();
        }
        let drive = tmp.path().join("drive");
        std::fs::create_dir_all(&drive).unwrap();

        let found = default_starts(Platform::Windows, &home, std::slice::from_ref(&drive));

        let at = |p: &Path| found.iter().position(|f| f == p).unwrap();
        assert!(at(&home.join("Emulation").join("roms")) < at(&home));
        assert!(at(&home) < at(&home.join("Documents")));
        assert!(at(&home.join("Documents")) < at(&home.join("Games")));
        assert!(at(&home.join("Games")) < at(&drive));
        assert_eq!(found.last(), Some(&drive));
    }

    #[test]
    fn macos_volumes_skip_the_system_volume() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("Volumes");
        std::fs::create_dir_all(root.join("System")).unwrap();
        std::fs::create_dir_all(root.join("NAS")).unwrap();

        let found = volumes_under(&root, &root.join("System"));

        assert_eq!(found, vec![root.join("NAS")]);
    }
}
