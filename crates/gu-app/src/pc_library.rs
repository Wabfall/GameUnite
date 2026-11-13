//! Library folders of Epic and GOG installs made by GameUnite (D2), and the size / folder
//! questions answered by Legendary and gogdl before an install.

use gu_pcgames::Store;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use ts_rs::TS;

/// `settings.pc_games.libraryDirs`: chosen folders, `None` until the first install proposes
/// one on the drive with the most free space.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct PcGameDirs {
    pub epic: Option<PathBuf>,
    pub gog: Option<PathBuf>,
}

impl PcGameDirs {
    pub fn get(&self, store: Store) -> Option<&PathBuf> {
        match store {
            Store::Epic => self.epic.as_ref(),
            Store::Gog => self.gog.as_ref(),
            _ => None,
        }
    }

    pub fn set(&mut self, store: Store, dir: PathBuf) {
        match store {
            Store::Epic => self.epic = Some(dir),
            Store::Gog => self.gog = Some(dir),
            _ => {}
        }
    }
}

/// The drive with the most free space, with `Games/Epic` or `Games/GOG` under it.
pub fn default_dir(store: Store) -> PathBuf {
    let root = sysinfo::Disks::new_with_refreshed_list()
        .ok()
        .and_then(|disks| {
            disks
                .iter()
                .max_by_key(|d| d.available_space())
                .map(|d| d.mount_point().to_path_buf())
        })
        .unwrap_or_else(|| PathBuf::from(r"C:\"));
    let name = match store {
        Store::Epic => "Epic",
        _ => "GOG",
    };
    root.join("Games").join(name)
}

/// The folder an install goes to: the user's choice, else the proposed one.
pub fn dir_for(dirs: &PcGameDirs, store: Store) -> PathBuf {
    dirs.get(store)
        .cloned()
        .unwrap_or_else(|| default_dir(store))
}

pub fn ensure_dir(dir: &Path) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    Ok(dir.to_path_buf())
}

fn run_json(
    program: &Path,
    args: &[&str],
    env: &[(&str, &Path)],
) -> anyhow::Result<serde_json::Value> {
    let mut c = std::process::Command::new(program);
    c.args(args);
    for (k, v) in env {
        c.env(k, v);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let out = c
        .output()
        .map_err(|e| anyhow::anyhow!("running {}: {e}", program.display()))?;
    if !out.status.success() {
        anyhow::bail!("{} {} failed", program.display(), args.join(" "));
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let start = text
        .find('{')
        .ok_or_else(|| anyhow::anyhow!("no JSON answer"))?;
    let end = text
        .rfind('}')
        .ok_or_else(|| anyhow::anyhow!("no JSON answer"))?;
    serde_json::from_str(&text[start..=end]).map_err(|e| anyhow::anyhow!("{e}"))
}

/// Bytes needed on disk for an Epic game (`legendary info <app> --json`).
pub fn epic_size(exe: &Path, config: &Path, app: &str) -> anyhow::Result<Option<u64>> {
    let v = run_json(
        exe,
        &["info", app, "--json"],
        &[("LEGENDARY_CONFIG_PATH", config)],
    )?;
    Ok(v.get("manifest")
        .and_then(|m| m.as_array())
        .and_then(|items| {
            items.iter().find_map(|i| {
                (i.get("json_name")?.as_str()? == "disk_size")
                    .then(|| i.get("json_value")?.as_u64())
                    .flatten()
            })
        }))
}

/// What gogdl knows before an install: its folder name and the bytes on disk.
#[derive(Debug, Clone, PartialEq)]
pub struct GogInfo {
    pub size: Option<u64>,
    pub folder: Option<String>,
}

pub fn gog_info(exe: &Path, auth: &Path, id: &str) -> anyhow::Result<GogInfo> {
    let auth_text = auth.to_string_lossy().into_owned();
    let v = run_json(
        exe,
        &[
            "--auth-config-path",
            &auth_text,
            "info",
            id,
            "--platform",
            "windows",
        ],
        &[],
    )?;
    let size = v
        .get("size")
        .and_then(|s| s.get("*"))
        .and_then(|s| s.get("disk_size"))
        .and_then(|s| s.as_u64());
    let folder = v
        .get("folder_name")
        .and_then(|f| f.as_str())
        .map(String::from);
    Ok(GogInfo { size, folder })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_folder_is_the_users_choice_else_a_proposed_one() {
        let dirs = PcGameDirs {
            epic: Some(PathBuf::from(r"D:\Games\Epic")),
            gog: None,
        };
        assert_eq!(dir_for(&dirs, Store::Epic), PathBuf::from(r"D:\Games\Epic"));
        let proposed = dir_for(&dirs, Store::Gog);
        assert!(proposed.ends_with(Path::new("Games").join("GOG")));
    }

    #[test]
    fn dirs_are_set_per_store() {
        let mut d = PcGameDirs::default();
        d.set(Store::Gog, PathBuf::from(r"E:\GOG"));
        assert_eq!(d.get(Store::Gog), Some(&PathBuf::from(r"E:\GOG")));
        assert_eq!(d.get(Store::Epic), None);
        assert_eq!(d.get(Store::Steam), None);
    }

    #[test]
    fn the_folders_are_created() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("Games/GOG");
        assert_eq!(ensure_dir(&dir).unwrap(), dir);
        assert!(dir.is_dir());
    }
}
