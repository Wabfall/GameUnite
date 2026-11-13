//! Importing another frontend's library (standalone S5): detection and the merge command.

use crate::events::LibraryChanged;
use crate::state::{frontend_snapshot, AppState};
use gu_app::frontends::FrontendReport;
use gu_app::setup::probe;
use gu_events::Event;
use gu_frontends::Kind;
use serde::Serialize;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Emitter, Manager};
use ts_rs::TS;

/// One frontend found on this PC, for the import screen and the setup.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FrontendRow {
    pub kind: Kind,
    /// The install folder, the Pegasus metadata file, Playnite's or OpenEmu's library folder.
    pub dir: String,
    pub games: usize,
    /// Most recent modification of the frontend's data files, in Unix seconds (0: unknown).
    #[ts(type = "number")]
    pub modified: i64,
}

fn err(e: anyhow::Error) -> String {
    tracing::warn!("{e:#}");
    format!("{e:#}")
}

/// Every frontend installed on this PC: the usual install folders, the library roots for
/// Pegasus metadata files, and the user's Playnite library.
pub(crate) fn detect_frontends(state: &AppState) -> Vec<FrontendRow> {
    let mut rows: Vec<FrontendRow> = Vec::new();
    let mut push = |kind: Kind, dir: PathBuf| {
        if rows
            .iter()
            .any(|r| r.kind == kind && r.dir == dir.to_string_lossy())
        {
            return;
        }
        let snapshot = frontend_snapshot(kind, &dir);
        rows.push(FrontendRow {
            kind,
            dir: dir.to_string_lossy().into_owned(),
            games: snapshot.games.len(),
            modified: modified(kind, &dir),
        });
    };

    for installed in gu_frontends::detect(&starts()) {
        push(installed.kind, installed.dir);
    }

    let mut roots: Vec<PathBuf> = state.library_roots().into_iter().map(|r| r.path).collect();
    roots.push(state.rom_root());
    roots.retain(|p| p.is_dir());
    roots.sort();
    roots.dedup();
    for metadata in gu_frontends::pegasus::detect_in_roots(&roots) {
        push(Kind::Pegasus, metadata);
    }

    if let Some(installed) = gu_frontends::playnite::detect(state.home()) {
        push(installed.kind, installed.dir);
    }
    if let Some(installed) = gu_frontends::openemu::detect(state.home()) {
        push(installed.kind, installed.dir);
    }
    rows
}

/// The usual probe starts, plus Program Files where LaunchBox and RetroBat often install.
fn starts() -> Vec<PathBuf> {
    let home = std::env::var_os("GAMEUNITE_HOME")
        .filter(|d| !d.is_empty())
        .map(PathBuf::from)
        .or_else(dirs::home_dir)
        .unwrap_or_else(|| PathBuf::from("."));
    let platform = gu_core::platform::current();
    let mut starts: Vec<PathBuf> =
        probe::default_starts_for(platform, &home, &probe::volumes(platform))
            .into_iter()
            .map(|(p, _)| p)
            .collect();
    for variable in ["ProgramFiles", "ProgramFiles(x86)"] {
        if let Some(path) = std::env::var_os(variable) {
            starts.push(PathBuf::from(path));
        }
    }
    starts.sort();
    starts.dedup();
    starts
}

/// Runs the merge; a real import wakes the ES-DE writer and tells the interface.
pub(crate) fn import(
    app: &AppHandle,
    kind: Kind,
    dir: &str,
    dry_run: bool,
) -> anyhow::Result<FrontendReport> {
    let state = app.state::<AppState>();
    let report = state.frontend_import(kind, Path::new(dir), dry_run)?;
    if !dry_run {
        let scripts = state.run_event(Event::LibraryUpdated);
        for toast in scripts.toasts() {
            let _ = app.emit("toast", toast);
        }
        let _ = app.emit("library_changed", LibraryChanged::refreshed());
    }
    Ok(report)
}

#[tauri::command(async)]
pub fn frontends_detect(app: AppHandle) -> Vec<FrontendRow> {
    detect_frontends(&app.state::<AppState>())
}

#[tauri::command(async)]
pub fn frontend_import(
    app: AppHandle,
    kind: Kind,
    dir: String,
    dry_run: bool,
) -> Result<FrontendReport, String> {
    import(&app, kind, &dir, dry_run).map_err(err)
}

fn modified(kind: Kind, dir: &Path) -> i64 {
    let paths: Vec<PathBuf> = match kind {
        Kind::RetroBat => {
            let mut paths: Vec<PathBuf> = std::fs::read_dir(dir.join("roms"))
                .into_iter()
                .flatten()
                .flatten()
                .map(|entry| entry.path().join("gamelist.xml"))
                .filter(|path| path.is_file())
                .collect();
            paths.extend(
                std::fs::read_dir(dir.join("emulationstation/.emulationstation/collections"))
                    .into_iter()
                    .flatten()
                    .flatten()
                    .map(|entry| entry.path())
                    .filter(|path| path.extension().is_some_and(|ext| ext == "cfg")),
            );
            paths.push(dir.join("emulationstation/.emulationstation/es_settings.cfg"));
            paths.push(dir.join("emulationstation/es_settings.cfg"));
            paths
        }
        Kind::LaunchBox => {
            let mut paths = xml_files(&dir.join("Data/Platforms"));
            paths.extend(xml_files(&dir.join("Data/Playlists")));
            paths.push(dir.join("Data/Platforms.xml"));
            paths
        }
        Kind::Pegasus => vec![dir.to_path_buf()],
        Kind::Playnite => vec![dir.join("games.db")],
        Kind::OpenEmu => vec![dir.join(gu_frontends::openemu::DB_NAME)],
    };
    paths
        .into_iter()
        .filter_map(|path| {
            std::fs::metadata(path)
                .and_then(|meta| meta.modified())
                .ok()
                .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|age| age.as_secs() as i64)
        })
        .max()
        .unwrap_or(0)
}

/// XML files directly in `dir`.
fn xml_files(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.is_file()
                && path
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("xml"))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modification_times_only_look_at_the_frontend_data_files() {
        let tmp = tempfile::tempdir().unwrap();
        let launchbox = tmp.path().join("LaunchBox");
        std::fs::create_dir_all(launchbox.join("Data/Platforms")).unwrap();
        std::fs::create_dir_all(launchbox.join("Images")).unwrap();
        std::fs::write(launchbox.join("Data/Platforms/SNES.xml"), "<LaunchBox/>").unwrap();
        std::fs::write(launchbox.join("Images/ignored.png"), "").unwrap();
        assert!(modified(Kind::LaunchBox, &launchbox) > 0);
        assert_eq!(modified(Kind::LaunchBox, &tmp.path().join("absent")), 0);
    }
}
