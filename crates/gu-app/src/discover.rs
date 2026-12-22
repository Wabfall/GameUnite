//! Emulators already on the machine: background run, cache, user choice, find rules.

use crate::settings::Settings;
use gu_core::AppPaths;
#[cfg(target_os = "linux")]
use gu_emu::discover::linux::LinuxDiscoverEnv;
use gu_emu::discover::pick::{conflicts, pick};
#[cfg(any(windows, target_os = "macos"))]
use gu_emu::discover::real::RealDiscoverEnv;
use gu_emu::discover::{discover, Candidate, DiscoverEnv, Source};
use gu_esde::find_rules::{FindRules, Rule, RuleKind};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// Candidates cached in `emulators/found.json`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Found {
    pub at: i64,
    pub candidates: Vec<Candidate>,
}

pub fn load(dir: &Path) -> Option<Found> {
    let text = std::fs::read_to_string(dir.join("found.json")).ok()?;
    serde_json::from_str(&text).ok()
}

pub fn save(dir: &Path, found: &Found) -> anyhow::Result<()> {
    std::fs::create_dir_all(dir)?;
    let tmp = dir.join("found.json.tmp");
    std::fs::write(&tmp, serde_json::to_string_pretty(found)?)?;
    std::fs::rename(&tmp, dir.join("found.json"))?;
    Ok(())
}

/// The candidate to use per emulator: user choice first, then the recommendation.
pub fn chosen(paths: &AppPaths, settings: &Settings) -> Vec<Candidate> {
    let Some(found) = load(&paths.emulators_config_dir()) else {
        return Vec::new();
    };
    let ids: BTreeSet<String> = found.candidates.iter().map(|c| c.id.clone()).collect();
    let mut out = Vec::new();
    for id in ids {
        let list: Vec<Candidate> = found
            .candidates
            .iter()
            .filter(|c| c.id == id)
            .cloned()
            .collect();
        let chosen_path = settings.emulators.paths.get(&id).map(PathBuf::as_path);
        if let Some(c) = pick(&list, chosen_path, &user_saves) {
            out.push(c.clone());
        }
    }
    out
}

/// Emulator ids found more than once in the cache.
pub fn conflicts_in(paths: &AppPaths) -> Vec<String> {
    load(&paths.emulators_config_dir())
        .map(|f| {
            conflicts(&f.candidates)
                .into_iter()
                .map(String::from)
                .collect()
        })
        .unwrap_or_default()
}

/// Puts the chosen executables in front of every ES-DE name of their emulator.
pub fn add_found(rules: &mut FindRules, chosen: &[Candidate]) {
    for c in chosen {
        let Some(def) = gu_emu::by_id(&c.id) else {
            continue;
        };
        for name in def.esde_rules {
            rules.emulators.entry(name.to_string()).or_default().insert(
                0,
                Rule {
                    kind: RuleKind::StaticPath,
                    entries: vec![c.exe.to_string_lossy().into_owned()],
                },
            );
        }
    }
}

/// Number of files in an install's save folders: the one the user already plays with wins.
pub fn user_saves(root: &Path) -> usize {
    const SAVE_DIRS: [&str; 5] = ["saves", "memcards", "MemoryCards", "sstates", "savedata"];
    SAVE_DIRS
        .iter()
        .map(|d| count_files(&root.join(d), 3))
        .sum()
}

fn count_files(dir: &Path, depth: u8) -> usize {
    if depth == 0 {
        return 0;
    }
    let Ok(rd) = std::fs::read_dir(dir) else {
        return 0;
    };
    let mut n = 0;
    for entry in rd.flatten() {
        let path = entry.path();
        if path.is_dir() {
            n += count_files(&path, depth - 1);
        } else {
            n += 1;
        }
    }
    n
}

/// Runs discovery with the real machine and saves the result.
#[cfg(any(windows, target_os = "macos"))]
pub fn run(
    paths: &AppPaths,
    settings: &Settings,
    rules: &FindRules,
    espath: Option<&Path>,
) -> Found {
    let env = RealDiscoverEnv::new(settings.emulators.extra_dirs.clone());
    run_with(paths, settings, rules, espath, &env)
}

#[cfg(target_os = "linux")]
pub fn run(
    paths: &AppPaths,
    settings: &Settings,
    rules: &FindRules,
    espath: Option<&Path>,
) -> Found {
    let env = LinuxDiscoverEnv::new(settings.emulators.extra_dirs.clone());
    run_with(paths, settings, rules, espath, &env)
}

#[cfg(all(not(windows), not(target_os = "linux"), not(target_os = "macos")))]
pub fn run(
    paths: &AppPaths,
    settings: &Settings,
    rules: &FindRules,
    espath: Option<&Path>,
) -> Found {
    let _ = (rules, espath);
    Found {
        at: chrono::Utc::now().timestamp(),
        candidates: installed_candidates(paths, settings, &NeverEnv, rules, espath),
    }
}

/// `run` with the environment given (tests, other platforms).
pub fn run_with(
    paths: &AppPaths,
    settings: &Settings,
    rules: &FindRules,
    espath: Option<&Path>,
    env: &dyn DiscoverEnv,
) -> Found {
    let already = installed_candidates(paths, settings, env, rules, espath);
    Found {
        at: chrono::Utc::now().timestamp(),
        candidates: discover(env, &already),
    }
}

fn installed_candidates(
    paths: &AppPaths,
    _settings: &Settings,
    env: &dyn DiscoverEnv,
    rules: &FindRules,
    espath: Option<&Path>,
) -> Vec<Candidate> {
    let mut out = Vec::new();
    let ins = crate::emulators::installed(paths);
    for (id, inst) in &ins.emulators {
        let exe = paths.emulators_dir().join(id).join(&inst.exe);
        if let Some(c) = candidate(id, exe, Some(inst.version.clone()), Source::GameUnite, env) {
            out.push(c);
        }
    }
    for def in gu_emu::KNOWN {
        let found = def.esde_rules.iter().find_map(|name| {
            gu_launcher::find::find_emulator(rules, name, espath, &gu_launcher::RealEnv).ok()
        });
        if let Some(found) = found {
            if let Some(c) = candidate(def.id, found.path, None, Source::EsdeRules, env) {
                out.push(c);
            }
        }
    }
    out
}

fn candidate(
    id: &str,
    exe: PathBuf,
    version: Option<String>,
    source: Source,
    env: &dyn DiscoverEnv,
) -> Option<Candidate> {
    if !env.exists(&exe) {
        return None;
    }
    let arch = env.arch(&exe);
    if arch.is_some_and(|a| !a.runs_here()) {
        return None;
    }
    let d = gu_emu::detect(&exe, env as &dyn gu_emu::DirEnv)?;
    Some(Candidate {
        native: arch.is_none_or(|a| a == gu_core::arch::Arch::host()),
        id: id.to_string(),
        version: version.or_else(|| env.file_version(&exe)),
        exe,
        portable: d.layout == gu_emu::Layout::Portable,
        data_root: d.root,
        source,
    })
}

#[cfg(all(not(windows), not(target_os = "linux"), not(target_os = "macos")))]
struct NeverEnv;

#[cfg(all(not(windows), not(target_os = "linux"), not(target_os = "macos")))]
impl gu_emu::DirEnv for NeverEnv {
    fn exists(&self, _p: &Path) -> bool {
        false
    }
    fn is_dir(&self, _p: &Path) -> bool {
        false
    }
    fn known(&self, _name: &str) -> Option<PathBuf> {
        None
    }
    fn home(&self) -> Option<PathBuf> {
        None
    }
}

#[cfg(all(not(windows), not(target_os = "linux"), not(target_os = "macos")))]
impl DiscoverEnv for NeverEnv {
    fn list_dir(&self, _dir: &Path) -> Vec<PathBuf> {
        Vec::new()
    }
    fn file_version(&self, _exe: &Path) -> Option<String> {
        None
    }
    fn uninstall_entries(&self) -> Vec<(String, Option<PathBuf>, Option<PathBuf>)> {
        Vec::new()
    }
    fn scoop_root(&self) -> Option<PathBuf> {
        None
    }
    fn path_dirs(&self) -> Vec<PathBuf> {
        Vec::new()
    }
    fn shortcut_targets(&self) -> Vec<PathBuf> {
        Vec::new()
    }
    fn steam_libraries(&self) -> Vec<PathBuf> {
        Vec::new()
    }
    fn common_dirs(&self) -> Vec<PathBuf> {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gu_emu::discover::{Candidate, Source};

    #[test]
    fn chosen_executables_go_in_front_of_the_rules() {
        let mut rules = FindRules::default();
        let chosen = vec![Candidate {
            id: "pcsx2".into(),
            exe: r"D:\Emulation\PCSX2\pcsx2-qt.exe".into(),
            version: None,
            portable: true,
            data_root: r"D:\Emulation\PCSX2".into(),
            source: Source::Folder,
            native: true,
        }];
        add_found(&mut rules, &chosen);
        let first = &rules.emulators["PCSX2"][0];
        assert_eq!(
            first.entries,
            vec![r"D:\Emulation\PCSX2\pcsx2-qt.exe".to_string()]
        );
    }

    #[test]
    fn the_cache_round_trips() {
        let tmp = tempfile::tempdir().unwrap();
        let f = Found {
            at: 5,
            candidates: vec![],
        };
        save(tmp.path(), &f).unwrap();
        assert_eq!(load(tmp.path()), Some(f));
    }
}
