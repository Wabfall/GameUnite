//! Steam: `libraryfolders.vdf` and `appmanifest_<appid>.acf`.

use crate::vdf::{self, Vdf};
use crate::{PcGame, Store};
use gu_core::MediaKind;
use std::path::{Path, PathBuf};

/// Runtimes, redistributables and tools that are not games.
const EXCLUDED_APPIDS: &[&str] = &[
    "228980", "1070560", "1391110", "1628350", "1493710", "2180100", "2348590", "250820", "1826330",
];
const EXCLUDED_PREFIXES: &[&str] = &["Proton", "Steam Linux Runtime", "Steamworks"];
const STATE_FULLY_INSTALLED: u32 = 4;

pub fn library_dirs(steam_dir: &Path) -> Vec<PathBuf> {
    let mut dirs = vec![steam_dir.to_path_buf()];
    let file = steam_dir.join("steamapps").join("libraryfolders.vdf");
    if let Some(root) = std::fs::read_to_string(file)
        .ok()
        .and_then(|s| vdf::parse(&s).ok())
    {
        if let Some(lf) = root.get("libraryfolders") {
            for (_, lib) in lf.entries() {
                if let Some(p) = lib.get("path").and_then(Vdf::str) {
                    let p = PathBuf::from(p);
                    if !dirs.iter().any(|d| same_dir(d, &p)) {
                        dirs.push(p);
                    }
                }
            }
        }
    }
    dirs
}

/// Images Steam keeps for its library view: `appcache/librarycache/<appid>/<file>`,
/// sometimes one folder deeper (`<appid>/<hash>/<file>`).
pub fn library_images(steam_dir: &Path, appid: &str) -> Vec<(MediaKind, PathBuf)> {
    const FILES: [(&str, MediaKind); 3] = [
        ("library_600x900.jpg", MediaKind::Cover),
        ("library_hero.jpg", MediaKind::Fanart),
        ("logo.png", MediaKind::Marquee),
    ];
    let dir = steam_dir.join("appcache/librarycache").join(appid);
    if !dir.is_dir() {
        return Vec::new();
    }
    let mut subdirs: Vec<PathBuf> = std::fs::read_dir(&dir)
        .map(|rd| {
            rd.flatten()
                .map(|e| e.path())
                .filter(|p| p.is_dir())
                .collect()
        })
        .unwrap_or_default();
    subdirs.sort();
    FILES
        .iter()
        .filter_map(|(file, kind)| {
            std::iter::once(dir.clone())
                .chain(subdirs.iter().cloned())
                .map(|d| d.join(file))
                .find(|p| p.is_file())
                .map(|p| (*kind, p))
        })
        .collect()
}

fn same_dir(a: &Path, b: &Path) -> bool {
    let norm = |p: &Path| {
        p.to_string_lossy()
            .replace('/', "\\")
            .trim_end_matches('\\')
            .to_lowercase()
    };
    norm(a) == norm(b)
}

pub fn steam_games(steam_dir: &Path) -> Vec<PcGame> {
    let mut out: Vec<PcGame> = Vec::new();
    for lib in library_dirs(steam_dir) {
        let apps = lib.join("steamapps");
        let Ok(rd) = std::fs::read_dir(&apps) else {
            continue;
        };
        for entry in rd.flatten() {
            let file = entry.file_name().to_string_lossy().into_owned();
            if !(file.starts_with("appmanifest_") && file.ends_with(".acf")) {
                continue;
            }
            let Some(game) = read_manifest(&entry.path(), &apps) else {
                continue;
            };
            if !out.iter().any(|g| g.id == game.id) {
                let mut game = game;
                game.images = library_images(steam_dir, &game.id);
                out.push(game);
            }
        }
    }
    out
}

fn read_manifest(path: &Path, apps: &Path) -> Option<PcGame> {
    let root = vdf::parse(&std::fs::read_to_string(path).ok()?).ok()?;
    let app = root.get("AppState")?;
    let appid = app.get("appid")?.str()?.to_string();
    let name = app.get("name")?.str()?.to_string();
    let flags: u32 = app
        .get("StateFlags")
        .and_then(Vdf::str)
        .and_then(|f| f.parse().ok())
        .unwrap_or(0);
    if flags & STATE_FULLY_INSTALLED == 0
        || EXCLUDED_APPIDS.contains(&appid.as_str())
        || EXCLUDED_PREFIXES.iter().any(|p| name.starts_with(p))
    {
        return None;
    }
    // Orphan manifests outlive deleted game folders.
    let install_dir = apps
        .join("common")
        .join(app.get("installdir").and_then(Vdf::str)?);
    if !install_dir.is_dir() {
        return None;
    }
    let install_uri = Some(format!("steam://install/{appid}"));
    Some(PcGame {
        store: Store::Steam,
        launch_uri: format!("steam://rungameid/{appid}"),
        install_uri,
        id: appid,
        name,
        install_dir: Some(install_dir),
        installed: true,
        playtime_s: None,
        last_played: None,
        images: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn manifest(dir: &Path, appid: &str, name: &str, flags: u32) {
        fs::write(
            dir.join(format!("appmanifest_{appid}.acf")),
            format!(
                "\"AppState\"\n{{\n\t\"appid\"\t\t\"{appid}\"\n\t\"name\"\t\t\"{name}\"\n\t\"StateFlags\"\t\t\"{flags}\"\n\t\"installdir\"\t\t\"{name}\"\n}}\n"
            ),
        )
        .unwrap();
    }

    #[test]
    fn finds_library_images_also_in_subfolders() {
        let tmp = tempfile::tempdir().unwrap();
        let cache = tmp.path().join("appcache/librarycache/42");
        fs::create_dir_all(cache.join("4b6cf07")).unwrap();
        fs::write(cache.join("library_600x900.jpg"), b"x").unwrap();
        fs::write(cache.join("4b6cf07/logo.png"), b"x").unwrap();
        fs::write(cache.join("header.jpg"), b"x").unwrap();
        let imgs = library_images(tmp.path(), "42");
        assert_eq!(
            imgs,
            vec![
                (MediaKind::Cover, cache.join("library_600x900.jpg")),
                (MediaKind::Marquee, cache.join("4b6cf07/logo.png")),
            ]
        );
        assert!(library_images(tmp.path(), "43").is_empty());
    }

    #[test]
    fn lists_installed_games_of_every_library() {
        let tmp = tempfile::tempdir().unwrap();
        let steam = tmp.path().join("Steam");
        let lib2 = tmp.path().join("SteamLibrary");
        fs::create_dir_all(steam.join("steamapps")).unwrap();
        fs::create_dir_all(lib2.join("steamapps")).unwrap();
        let lib2_vdf = lib2.to_string_lossy().replace('\\', "\\\\");
        fs::write(
            steam.join("steamapps/libraryfolders.vdf"),
            format!("\"libraryfolders\" {{ \"0\" {{ \"path\" \"{}\" }} \"1\" {{ \"path\" \"{lib2_vdf}\" }} }}",
                steam.to_string_lossy().replace('\\', "\\\\")),
        )
        .unwrap();
        for (lib, name) in [
            (&steam, "Hades"),
            (&lib2, "Borderlands 3"),
            (&lib2, "Not finished"),
            (&steam, "Steamworks Common Redistributables"),
            (&steam, "Proton Experimental"),
        ] {
            fs::create_dir_all(lib.join("steamapps/common").join(name)).unwrap();
        }
        manifest(&lib2.join("steamapps"), "555", "No folder", 4);
        manifest(&steam.join("steamapps"), "1145360", "Hades", 4);
        manifest(&lib2.join("steamapps"), "397540", "Borderlands 3", 1030);
        manifest(&lib2.join("steamapps"), "999", "Not finished", 1026 & !4);
        manifest(
            &steam.join("steamapps"),
            "228980",
            "Steamworks Common Redistributables",
            4,
        );
        manifest(
            &steam.join("steamapps"),
            "1493710",
            "Proton Experimental",
            4,
        );

        let mut games = steam_games(&steam);
        games.sort_by(|a, b| a.name.cmp(&b.name));
        let names: Vec<_> = games.iter().map(|g| g.name.as_str()).collect();
        assert_eq!(names, vec!["Borderlands 3", "Hades"]);
        assert_eq!(games[1].launch_uri, "steam://rungameid/1145360");
        assert_eq!(
            games[1].install_dir,
            Some(steam.join("steamapps/common/Hades"))
        );
        assert_eq!(games[1].key(), "steam:1145360");
    }
}
