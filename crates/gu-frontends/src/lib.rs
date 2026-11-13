//! Other frontends' libraries, read into one shape (standalone spec section 9).

pub mod launchbox;
pub mod litedb_v4;
pub mod openemu;
pub mod pegasus;
pub mod playnite;
pub mod retrobat;

use gu_core::MediaKind;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Kind {
    RetroBat,
    LaunchBox,
    Pegasus,
    Playnite,
    OpenEmu,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Installed {
    pub kind: Kind,
    pub dir: PathBuf,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ExtGame {
    /// Absolute path of the game file or folder.
    pub file: PathBuf,
    /// The frontend's platform or system name, as a hint when the path is not under a root.
    pub platform: Option<String>,
    pub name: Option<String>,
    pub description: Option<String>,
    pub release_date: Option<String>,
    pub developer: Option<String>,
    pub publisher: Option<String>,
    pub genre: Option<String>,
    pub players: Option<(u8, u8)>,
    /// 0 to 1.
    pub rating: Option<f32>,
    pub favorite: bool,
    pub hidden: bool,
    pub play_count: u32,
    pub playtime_s: u64,
    /// Unix seconds.
    pub last_played: Option<i64>,
    pub media: Vec<(MediaKind, PathBuf)>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ExtCollection {
    pub name: String,
    pub files: Vec<PathBuf>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Snapshot {
    pub games: Vec<ExtGame>,
    pub collections: Vec<ExtCollection>,
    pub warnings: Vec<String>,
}

/// Frontends installed under the given folders (drive roots, user folders, Program Files).
pub fn detect(starts: &[PathBuf]) -> Vec<Installed> {
    let mut out = Vec::new();
    for s in starts {
        for (kind, rel, marker) in [
            (Kind::RetroBat, "RetroBat", "emulationstation"),
            (Kind::LaunchBox, "LaunchBox", "Data/Platforms"),
        ] {
            let dir = s.join(rel);
            if dir.join(marker).is_dir() && !out.iter().any(|i: &Installed| i.dir == dir) {
                out.push(Installed { kind, dir });
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detection_lists_only_installed_frontends() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(tmp.path().join("RetroBat/emulationstation")).unwrap();
        std::fs::create_dir_all(tmp.path().join("LaunchBox/Data/Platforms")).unwrap();
        let found = detect(&[tmp.path().to_path_buf()]);
        let kinds: Vec<_> = found.iter().map(|f| f.kind).collect();
        assert_eq!(kinds, vec![Kind::RetroBat, Kind::LaunchBox]);
    }

    #[test]
    fn detect_does_not_duplicate_a_frontend_found_in_two_starts() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(tmp.path().join("RetroBat/emulationstation")).unwrap();
        let start = tmp.path().to_path_buf();
        let found = detect(&[start.clone(), start]);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].kind, Kind::RetroBat);
    }

    #[test]
    fn detect_finds_nothing_without_starts() {
        assert!(detect(&[]).is_empty());
    }
}
