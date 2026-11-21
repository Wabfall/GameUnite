//! Library roots, the "Not recognised" list and the folder picker (standalone S1).

use crate::state::AppState;
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager};
use ts_rs::TS;

fn err(e: anyhow::Error) -> String {
    tracing::warn!("{e:#}");
    format!("{e:#}")
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RootRow {
    pub id: String,
    pub path: String,
    /// `None`: a multi-system root.
    pub system: Option<String>,
    pub watch: bool,
    pub network: bool,
    /// Minutes between rescans of a network root (0: only on demand).
    pub rescan_minutes: u32,
    /// System id → games found in this root.
    #[ts(type = "Record<string, number>")]
    pub counts: BTreeMap<String, i64>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct UnrecognisedRow {
    pub root_id: String,
    pub path: String,
    pub is_dir: bool,
    pub guess: Option<String>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DirRow {
    pub name: String,
    pub path: String,
}

#[tauri::command(async)]
pub fn roots_list(app: AppHandle) -> Vec<RootRow> {
    let state = app.state::<AppState>();
    let roots = state.library_roots();
    let counts = state.root_counts().unwrap_or_default();
    let rescan_minutes = state.settings().library.rescan_minutes;
    roots
        .into_iter()
        .map(|r| RootRow {
            network: gu_app::watch::is_network(&r.path),
            rescan_minutes,
            counts: counts
                .iter()
                .filter(|(root, _, _)| *root == r.id)
                .map(|(_, system, n)| (system.clone(), *n))
                .collect(),
            id: r.id,
            path: r.path.to_string_lossy().into_owned(),
            system: r.system,
            watch: r.watch,
        })
        .collect()
}

#[tauri::command(async)]
pub fn root_add(app: AppHandle, path: String, system: Option<String>) -> Result<String, String> {
    let mut id = String::new();
    {
        let state = app.state::<AppState>();
        state
            .change_settings(|s| {
                id = gu_app::roots::add_root(&mut s.library, PathBuf::from(&path), system);
            })
            .map_err(err)?;
    }
    crate::rom_watch::restart(&app);
    crate::commands::start_import(app);
    Ok(id)
}

#[tauri::command(async)]
pub fn root_remove(app: AppHandle, id: String) -> Result<(), String> {
    app.state::<AppState>()
        .change_settings(|s| s.library.roots.retain(|r| r.id != id))
        .map_err(err)?;
    crate::rom_watch::restart(&app);
    crate::commands::start_import(app);
    Ok(())
}

#[tauri::command(async)]
pub fn root_set_watch(app: AppHandle, id: String, on: bool) -> Result<(), String> {
    app.state::<AppState>()
        .change_settings(|s| {
            if let Some(r) = s.library.roots.iter_mut().find(|r| r.id == id) {
                r.watch = on;
            }
        })
        .map_err(err)?;
    crate::rom_watch::restart(&app);
    Ok(())
}

#[tauri::command(async)]
pub fn unrecognised_list(app: AppHandle) -> Vec<UnrecognisedRow> {
    app.state::<AppState>()
        .unrecognised()
        .unwrap_or_default()
        .into_iter()
        .map(|(root_id, path, is_dir, guess)| UnrecognisedRow {
            root_id,
            path,
            is_dir,
            guess,
        })
        .collect()
}

/// `scope` is `folder` (the folder's name means this system from now on) or `root`
/// (the whole root contains only this system).
#[tauri::command(async)]
pub fn unrecognised_fix(
    app: AppHandle,
    path: String,
    system: String,
    scope: String,
) -> Result<(), String> {
    let target = PathBuf::from(&path);
    app.state::<AppState>()
        .change_settings(|s| {
            if scope == "root" {
                if let Some(root) = s
                    .library
                    .roots
                    .iter_mut()
                    .find(|r| target.starts_with(&r.path))
                {
                    root.system = Some(system.clone());
                }
            } else if let Some(name) = target.file_name() {
                s.library.folder_systems.insert(
                    gu_systems::recognise::folder_key(&name.to_string_lossy()),
                    system.clone(),
                );
            }
            s.library.ignored.retain(|p| p != &path);
        })
        .map_err(err)?;
    crate::rom_watch::restart(&app);
    crate::commands::start_import(app);
    Ok(())
}

#[tauri::command(async)]
pub fn unrecognised_ignore(app: AppHandle, path: String) -> Result<(), String> {
    app.state::<AppState>()
        .change_settings(|s| {
            if !s.library.ignored.contains(&path) {
                s.library.ignored.push(path.clone());
            }
        })
        .map_err(err)?;
    crate::commands::start_import(app);
    Ok(())
}

/// Drives when `path` is empty, else the sub-folders of `path` (the controller folder picker).
#[tauri::command(async)]
pub fn list_dirs(path: Option<String>) -> Vec<DirRow> {
    let Some(text) = path.filter(|p| !p.is_empty()) else {
        return drives();
    };
    let dir = Path::new(&text);
    let Ok(read) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut rows: Vec<DirRow> = read
        .flatten()
        .filter(|e| e.path().is_dir())
        .map(|e| DirRow {
            name: e.file_name().to_string_lossy().into_owned(),
            path: e.path().to_string_lossy().into_owned(),
        })
        .collect();
    rows.sort_by_key(|a| a.name.to_lowercase());
    rows
}

/// Files of a folder that can start a game: programs, shortcuts, scripts, and macOS `.app`
/// bundles (folders that are programs). For "Add a game" › Browse.
#[tauri::command(async)]
pub fn list_files(path: String) -> Vec<DirRow> {
    const KINDS: &[&str] = &[
        "exe", "bat", "cmd", "lnk", "url", "app", "sh", "desktop", "appimage", "x86_64", "jar",
    ];
    let Ok(read) = std::fs::read_dir(Path::new(&path)) else {
        return Vec::new();
    };
    let mut rows: Vec<DirRow> = read
        .flatten()
        .filter(|e| {
            let p = e.path();
            let ext = p
                .extension()
                .and_then(|x| x.to_str())
                .map(str::to_ascii_lowercase);
            let known = ext.as_deref().is_some_and(|x| KINDS.contains(&x));
            // A Unix program without an extension: a file with an execute bit.
            #[cfg(unix)]
            let exec = {
                use std::os::unix::fs::PermissionsExt;
                ext.is_none()
                    && p.is_file()
                    && e.metadata()
                        .is_ok_and(|m| m.permissions().mode() & 0o111 != 0)
            };
            #[cfg(not(unix))]
            let exec = false;
            (known && (p.is_file() || ext.as_deref() == Some("app"))) || exec
        })
        .map(|e| DirRow {
            name: e.file_name().to_string_lossy().into_owned(),
            path: e.path().to_string_lossy().into_owned(),
        })
        .collect();
    rows.sort_by_key(|a| a.name.to_lowercase());
    rows
}

#[cfg(windows)]
fn drives() -> Vec<DirRow> {
    ('A'..='Z')
        .filter_map(|letter| {
            let path = format!("{letter}:\\");
            Path::new(&path).is_dir().then(|| DirRow {
                name: format!("{letter}:"),
                path,
            })
        })
        .collect()
}

#[cfg(not(windows))]
fn drives() -> Vec<DirRow> {
    vec![DirRow {
        name: "/".into(),
        path: "/".into(),
    }]
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MoveRow {
    pub from: String,
    pub to: String,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OrganisePlanView {
    pub moves: Vec<MoveRow>,
    pub conflicts: Vec<String>,
    pub unknown: Vec<String>,
}

fn undo_file(root: &Path) -> PathBuf {
    root.join(".gameunite-organise.json")
}

fn root_of(app: &AppHandle, root_id: &str) -> Result<PathBuf, String> {
    app.state::<AppState>()
        .root_path(root_id)
        .ok_or_else(|| format!("unknown root {root_id}"))
}

#[tauri::command(async)]
pub fn organise_plan(app: AppHandle, root_id: String) -> Result<OrganisePlanView, String> {
    let root = root_of(&app, &root_id)?;
    let p = gu_app::organise::plan(&root, gu_systems::catalog());
    Ok(OrganisePlanView {
        moves: p
            .moves
            .into_iter()
            .map(|(from, to)| MoveRow {
                from: from.to_string_lossy().into_owned(),
                to: to.to_string_lossy().into_owned(),
            })
            .collect(),
        conflicts: p
            .conflicts
            .into_iter()
            .map(|p| p.to_string_lossy().into_owned())
            .collect(),
        unknown: p
            .unknown
            .into_iter()
            .map(|p| p.to_string_lossy().into_owned())
            .collect(),
    })
}

#[tauri::command(async)]
pub fn organise_apply(app: AppHandle, root_id: String) -> Result<(), String> {
    let root = root_of(&app, &root_id)?;
    let p = gu_app::organise::plan(&root, gu_systems::catalog());
    gu_app::organise::apply(&p, &undo_file(&root)).map_err(|e| e.to_string())?;
    crate::commands::start_import(app);
    Ok(())
}

#[tauri::command(async)]
pub fn organise_undo(app: AppHandle, root_id: String) -> Result<bool, String> {
    let root = root_of(&app, &root_id)?;
    let file = undo_file(&root);
    if !file.is_file() {
        return Ok(false);
    }
    gu_app::organise::undo_from(&file).map_err(|e| e.to_string())?;
    crate::commands::start_import(app);
    Ok(true)
}
