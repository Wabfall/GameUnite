//! Watching local game folders and rescanning network ones on a timer (spec 5.3).

use crate::roots::{LibraryRoot, SystemDir};
use notify_debouncer_full::notify::event::{AccessKind, AccessMode};
use notify_debouncer_full::notify::{EventKind, RecursiveMode};
use notify_debouncer_full::{new_debouncer, DebounceEventResult, Debouncer, RecommendedCache};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

/// What changed, for the next import.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Affected {
    pub systems: Vec<String>,
    /// A new folder at the top of a root: it may be a new system.
    pub roots_changed: bool,
}

/// A UNC share, or a mapped drive whose root is a remote one.
pub fn is_network(path: &Path) -> bool {
    if path.as_os_str().to_string_lossy().starts_with(r"\\") {
        return true;
    }
    #[cfg(windows)]
    {
        let text = path.to_string_lossy();
        if text.len() < 2 || text.as_bytes()[1] != b':' {
            return false;
        }
        let root = format!("{}\\", &text[..2]);
        let wide: Vec<u16> = root.encode_utf16().chain(std::iter::once(0)).collect();
        // DRIVE_REMOTE, from `windows-sys` where the constant is generated.
        unsafe {
            windows::Win32::Storage::FileSystem::GetDriveTypeW(windows::core::PCWSTR(wide.as_ptr()))
                == 4
        }
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// Whether an event changes the folder: everything but reads (a file closed after writing,
/// Linux's `IN_CLOSE_WRITE`, is a change).
fn is_change(kind: &EventKind) -> bool {
    match kind {
        EventKind::Access(AccessKind::Close(AccessMode::Write)) => true,
        EventKind::Access(_) => false,
        _ => true,
    }
}

/// The folders as the system may report changes in them: as configured, and with links
/// resolved (macOS reports `/private/var/…` for `/var/…`, and a ROM folder may be a symbolic
/// link). Both are kept: Windows reports the configured path, and `std::fs::canonicalize` gives
/// it as `\\?\C:\…` there, which no reported path starts with (`dunce` avoids that prefix
/// when the path allows it).
fn resolved(dirs: &[SystemDir]) -> Vec<SystemDir> {
    let real = |loc: &gu_core::Loc| match loc {
        gu_core::Loc::Path(p) => {
            gu_core::Loc::Path(dunce::canonicalize(p).unwrap_or_else(|_| p.clone()))
        }
        other => other.clone(),
    };
    let mut out = dirs.to_vec();
    for d in dirs {
        let r = SystemDir {
            root: real(&d.root),
            dir: real(&d.dir),
            ..d.clone()
        };
        if r.root != d.root || r.dir != d.dir {
            out.push(r);
        }
    }
    out
}

/// The systems touched by a set of changed paths.
pub fn affected(dirs: &[SystemDir], paths: &[PathBuf]) -> Affected {
    let mut out = Affected::default();
    for path in paths {
        let mut inside = false;
        for d in dirs {
            let Some(dir) = d.dir.as_path() else {
                continue;
            };
            if path.starts_with(dir) && path != dir {
                inside = true;
                if !out.systems.contains(&d.system) {
                    out.systems.push(d.system.clone());
                }
            }
        }
        if !inside
            && dirs
                .iter()
                .any(|d| d.root.as_path().is_some_and(|r| path.parent() == Some(r)))
        {
            out.roots_changed = true;
        }
    }
    out
}

/// The watchers must be kept alive for events to arrive; dropping this stops them.
pub struct Watcher {
    _debouncers:
        Vec<Debouncer<notify_debouncer_full::notify::RecommendedWatcher, RecommendedCache>>,
    stop: Arc<AtomicBool>,
}

impl Drop for Watcher {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}

/// Watches local roots recursively (2 s debounce); network roots are rescanned every
/// `rescan_minutes` (0: never).
pub fn start(
    roots: &[LibraryRoot],
    dirs: Vec<SystemDir>,
    rescan_minutes: u32,
    on_change: impl Fn(Affected) + Send + Sync + 'static,
) -> Watcher {
    let on_change = Arc::new(on_change);
    let stop = Arc::new(AtomicBool::new(false));
    let mut debouncers = Vec::new();
    for root in roots.iter().filter(|r| r.watch && !is_network(&r.path)) {
        let watched = resolved(&dirs);
        let callback = on_change.clone();
        let mut debouncer = match new_debouncer(
            Duration::from_secs(2),
            None,
            move |result: DebounceEventResult| {
                let Ok(events) = result else {
                    return;
                };
                // Reads are not changes: Linux reports files opened and closed without writing,
                // and the import itself reads the games, so it would start itself again forever.
                let paths: Vec<PathBuf> = events
                    .iter()
                    .filter(|e| is_change(&e.event.kind))
                    .flat_map(|e| e.event.paths.iter().cloned())
                    .collect();
                let hit = affected(&watched, &paths);
                if hit.roots_changed || !hit.systems.is_empty() {
                    callback(hit);
                }
            },
        ) {
            Ok(d) => d,
            Err(e) => {
                tracing::warn!("game folder watch {}: {e}", root.path.display());
                continue;
            }
        };
        if debouncer
            .watch(&root.path, RecursiveMode::Recursive)
            .is_err()
        {
            continue;
        }
        debouncers.push(debouncer);
    }

    let network: Vec<SystemDir> = dirs
        .iter()
        .filter(|d| {
            roots
                .iter()
                .any(|r| r.id == d.root_id && r.watch && is_network(&r.path))
        })
        .cloned()
        .collect();
    if rescan_minutes > 0 && !network.is_empty() {
        let stop = stop.clone();
        let callback = on_change.clone();
        std::thread::spawn(move || {
            let every = Duration::from_secs(u64::from(rescan_minutes) * 60);
            while !stop.load(Ordering::SeqCst) {
                let mut waited = Duration::ZERO;
                while waited < every && !stop.load(Ordering::SeqCst) {
                    std::thread::sleep(Duration::from_secs(1));
                    waited += Duration::from_secs(1);
                }
                if stop.load(Ordering::SeqCst) {
                    break;
                }
                let mut hit = Affected {
                    systems: Vec::new(),
                    roots_changed: true,
                };
                for d in &network {
                    if !hit.systems.contains(&d.system) {
                        hit.systems.push(d.system.clone());
                    }
                }
                callback(hit);
            }
        });
    }
    Watcher {
        _debouncers: debouncers,
        stop,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn network_paths_are_not_watched() {
        assert!(is_network(Path::new(r"\\nas\roms")));
        assert!(!is_network(Path::new(r"C:\Games\roms")));
    }

    #[test]
    fn events_are_mapped_to_system_folders() {
        let dirs = vec![
            SystemDir {
                root_id: "main".into(),
                root: gu_core::Loc::Path("C:/r".into()),
                system: "snes".into(),
                dir: gu_core::Loc::Path("C:/r/snes".into()),
                only: None,
            },
            SystemDir {
                root_id: "main".into(),
                root: gu_core::Loc::Path("C:/r".into()),
                system: "gba".into(),
                dir: gu_core::Loc::Path("C:/r/gba".into()),
                only: None,
            },
        ];
        let hit = affected(
            &dirs,
            &[
                PathBuf::from("C:/r/snes/sub/a.sfc"),
                PathBuf::from("C:/r/new-folder"),
            ],
        );
        assert_eq!(hit.systems, vec!["snes".to_string()]);
        assert!(
            hit.roots_changed,
            "a new top-level folder may be a new system"
        );
    }

    /// Linux's inotify also reports files opened for reading: the import reads the games
    /// (headers, sizes), so a read must not start another import, or it never stops.
    #[test]
    fn the_configured_folders_stay_beside_the_resolved_ones() {
        let tmp = tempfile::tempdir().unwrap();
        let snes = tmp.path().join("snes");
        std::fs::create_dir_all(&snes).unwrap();
        let dirs = vec![SystemDir {
            root_id: "main".into(),
            root: gu_core::Loc::Path(tmp.path().to_path_buf()),
            system: "snes".into(),
            dir: gu_core::Loc::Path(snes.clone()),
            only: None,
        }];
        let watched = resolved(&dirs);
        assert_eq!(
            watched[0].dir, dirs[0].dir,
            "the path as configured comes first"
        );
        for d in &watched {
            let p = d.dir.as_path().unwrap().to_string_lossy().into_owned();
            assert!(!p.starts_with(r"\\?\"), "no verbatim prefix: {p}");
        }
        // A change reported under the configured path is found, whatever the resolution.
        let hit = affected(&watched, &[snes.join("b.sfc")]);
        assert_eq!(hit.systems, vec!["snes".to_string()]);
    }

    #[test]
    fn reading_a_game_starts_no_import_writing_one_does() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("roms");
        let snes = root.join("snes");
        std::fs::create_dir_all(&snes).unwrap();
        std::fs::write(snes.join("a.sfc"), b"rom").unwrap();
        let dirs = vec![SystemDir {
            root_id: "main".into(),
            root: gu_core::Loc::Path(root.clone()),
            system: "snes".into(),
            dir: gu_core::Loc::Path(snes.clone()),
            only: None,
        }];
        let roots = vec![LibraryRoot {
            id: "main".into(),
            path: root.clone(),
            tree: None,
            system: None,
            watch: true,
        }];
        let (tx, rx) = std::sync::mpsc::channel();
        let _w = start(&roots, dirs, 0, move |a| {
            let _ = tx.send(a);
        });
        // macOS may still deliver the creation above, made just before the watch started.
        while rx.recv_timeout(Duration::from_millis(3500)).is_ok() {}
        for _ in 0..3 {
            let _ = std::fs::read(snes.join("a.sfc")).unwrap();
            let _ = std::fs::read_dir(&snes).unwrap().count();
        }
        assert!(
            rx.recv_timeout(Duration::from_millis(3500)).is_err(),
            "a read started an import"
        );
        std::fs::write(snes.join("b.sfc"), b"rom").unwrap();
        let hit = rx
            .recv_timeout(Duration::from_secs(8))
            .expect("a new game starts an import");
        assert_eq!(hit.systems, vec!["snes".to_string()]);
    }
}
