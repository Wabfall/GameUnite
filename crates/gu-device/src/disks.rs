//! Free space of the drive a folder is on, and the choice of a drive among candidates.

use std::path::{Path, PathBuf};

fn absolute(path: &Path) -> PathBuf {
    std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf())
}

/// `D:\` for `D:\SteamLibrary`: the mount point with the longest common prefix, compared
/// whatever the case and the separator.
pub fn drive_of(path: &Path, drives: &[(String, u64)]) -> Option<(String, u64)> {
    let norm = |p: &str| {
        let s = p.replace('\\', "/").to_lowercase();
        if s.ends_with('/') {
            s
        } else {
            format!("{s}/")
        }
    };
    let target = norm(&path.to_string_lossy());
    drives
        .iter()
        .filter(|(mount, _)| target.starts_with(&norm(mount)))
        .max_by_key(|(mount, _)| norm(mount).len())
        .cloned()
}

/// Bytes available on the drive holding `path`.
pub fn free_space(path: &Path) -> Option<u64> {
    let target = absolute(path);
    let disks = sysinfo::Disks::new_with_refreshed_list().ok()?;
    let mut best: Option<&sysinfo::Disk> = None;
    for d in &disks {
        if target.starts_with(d.mount_point())
            && best.is_none_or(|b| {
                d.mount_point().as_os_str().len() > b.mount_point().as_os_str().len()
            })
        {
            best = Some(d);
        }
    }
    best.map(|d| d.available_space())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_drive_is_the_longest_mount_prefix() {
        let drives = [("C:\\".to_string(), 10), ("D:\\".to_string(), 412)];
        assert_eq!(
            drive_of(Path::new(r"D:\SteamLibrary"), &drives),
            Some(("D:\\".to_string(), 412))
        );
        assert_eq!(
            drive_of(Path::new("c:/Games/Epic"), &drives),
            Some(("C:\\".to_string(), 10))
        );
        assert_eq!(drive_of(Path::new(r"E:\Games"), &drives), None);
    }

    #[test]
    fn a_deeper_mount_point_wins() {
        let drives = [("/".to_string(), 10), ("/home".to_string(), 20)];
        assert_eq!(
            drive_of(Path::new("/home/me/games"), &drives),
            Some(("/home".to_string(), 20))
        );
    }

    #[test]
    fn the_temp_folder_has_free_space() {
        let tmp = tempfile::tempdir().unwrap();
        assert!(free_space(tmp.path()).is_some());
    }
}
