//! Where are the ROMs? A time-boxed breadth-first probe of the usual folders.
//!
//! The probe only looks at folder names and file extensions (S1's recogniser), never inside a
//! game file: it is fast enough to run while the setup screen opens.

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
const SKIPPED: [&str; 14] = [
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
    "temp",
    "tmp",
];

fn skipped(path: &Path) -> bool {
    path.file_name()
        .map(|n| n.to_string_lossy().to_lowercase())
        .is_some_and(|n| n.starts_with('.') || SKIPPED.contains(&n.as_str()))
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
        if let Some(candidate) = candidate_for(&dir, &recogniser, catalog, source) {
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
            .filter(|e| e.path().is_dir())
            .map(|e| (e.path(), source, depth + 1))
            .collect();
        children.sort_by(|a, b| a.0.cmp(&b.0));
        queue.extend(children);
    }
    out.sort_by(|a, b| b.total().cmp(&a.total()).then_with(|| a.path.cmp(&b.path)));
    out
}

fn candidate_for(
    dir: &Path,
    recogniser: &gu_systems::recognise::Recogniser<'_>,
    catalog: &gu_systems::Catalog,
    source: CandidateSource,
) -> Option<Candidate> {
    let read = std::fs::read_dir(dir).ok()?;
    let mut dirs = Vec::new();
    let mut files = Vec::new();
    for entry in read.flatten() {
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

fn count_games(
    dir: &Path,
    system: &str,
    catalog: &gu_systems::Catalog,
) -> usize {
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

/// The usual places, frontends first: every drive root, the home folders, and an ES-DE,
/// EmuDeck or RetroBat collection when one is detected.
pub fn default_starts() -> Vec<PathBuf> {
    let home = std::env::var_os("GAMEUNITE_HOME")
        .filter(|d| !d.is_empty())
        .map(PathBuf::from)
        .or_else(dirs::home_dir)
        .unwrap_or_else(|| PathBuf::from("."));
    let mut out = Vec::new();
    let mut push = |p: PathBuf| {
        if p.is_dir() && !out.contains(&p) {
            out.push(p);
        }
    };

    // A collection a frontend already manages.
    let settings = crate::settings::Settings::default();
    let src = crate::pipeline::load_sources(&settings, &home, &home.join(".gameunite-systems"));
    if src.location.is_some() {
        push(src.rom_root.clone());
    }
    for p in [
        home.join("Emulation").join("roms"),
        home.join("EmuDeck").join("roms"),
        home.join("RetroBat").join("roms"),
    ] {
        push(p);
    }
    if let Some(appdata) = std::env::var_os("APPDATA") {
        push(PathBuf::from(appdata).join("retrobat").join("roms"));
    }

    push(home.clone());
    push(home.join("Documents"));
    push(home.join("Games"));

    // A test home (end-to-end tests) stays inside that folder: never scan the real drives.
    if std::env::var_os("GAMEUNITE_HOME").is_none() {
        #[cfg(windows)]
        for letter in 'A'..='Z' {
            push(PathBuf::from(format!("{letter}:\\")));
        }
        #[cfg(not(windows))]
        push(PathBuf::from("/"));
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
}
