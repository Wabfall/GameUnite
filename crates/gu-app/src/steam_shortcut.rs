//! "Add GameUnite to Steam" on Linux (L3.1): a non-Steam shortcut for every account that
//! has a `userdata/<id>/config` folder, with GameUnite's artwork in `config/grid`.
//!
//! Steam rewrites `shortcuts.vdf` while it runs, so the install refuses to write then and
//! keeps a `shortcuts.vdf.bak-<date>` copy before changing the file.

use gu_pcgames::vdf_binary::{self, Value};
use std::path::{Path, PathBuf};

#[derive(Debug)]
pub enum SteamError {
    SteamRunning,
    NoUsers(PathBuf),
    Io(String),
}

impl std::fmt::Display for SteamError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SteamError::SteamRunning => write!(
                f,
                "close Steam (Steam menu › Exit) or switch to Desktop Mode, then try again"
            ),
            SteamError::NoUsers(dir) => {
                write!(f, "no Steam account folder under {}", dir.display())
            }
            SteamError::Io(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for SteamError {}

fn io<E: std::fmt::Display>(e: E) -> SteamError {
    SteamError::Io(e.to_string())
}

/// Images copied next to `shortcuts.vdf` (`<appid>p.png`, `<appid>_hero.png`,
/// `<appid>_logo.png`). Missing files are skipped.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Artwork {
    pub cover: Option<PathBuf>,
    pub hero: Option<PathBuf>,
    pub logo: Option<PathBuf>,
}

impl Artwork {
    pub fn from_dir(dir: &Path) -> Self {
        let file = |name: &str| {
            let p = dir.join(name);
            p.is_file().then_some(p)
        };
        Self {
            cover: file("cover.png"),
            hero: file("hero.png"),
            logo: file("logo.png"),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Report {
    /// Steam accounts changed.
    pub users: usize,
    /// Accounts where the shortcut was new.
    pub added: usize,
    pub backups: Vec<PathBuf>,
}

/// A running Steam client (the main process is `steam` on Linux, `steam.exe` on Windows).
pub fn is_steam_running(names: &[(u32, String)]) -> bool {
    names
        .iter()
        .any(|(_, n)| n.eq_ignore_ascii_case("steam") || n.eq_ignore_ascii_case("steam.exe"))
}

fn quote(path: &Path) -> String {
    format!("\"{}\"", path.display())
}

/// The Steam folder: `GAMEUNITE_STEAM_DIR`, the platform's usual places, or the Flatpak.
pub fn steam_dir() -> Option<PathBuf> {
    if let Some(dir) = gu_pcgames::platform::steam_dir() {
        return Some(dir);
    }
    let home = dirs::home_dir()?;
    [
        home.join(".local/share/Steam"),
        home.join(".steam/steam"),
        home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam"),
    ]
    .into_iter()
    .find(|d| d.is_dir())
}

/// Steam accounts: `userdata/<digits>/config`.
pub fn users(steam_dir: &Path) -> Vec<PathBuf> {
    let Ok(rd) = std::fs::read_dir(steam_dir.join("userdata")) else {
        return Vec::new();
    };
    let mut out: Vec<PathBuf> = rd
        .flatten()
        .filter(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            name.chars().all(|c| c.is_ascii_digit()) && e.path().join("config").is_dir()
        })
        .map(|e| e.path().join("config"))
        .collect();
    out.sort();
    out
}

fn copy_artwork(grid: &Path, appid: u32, artwork: &Artwork) -> Result<(), SteamError> {
    std::fs::create_dir_all(grid).map_err(io)?;
    for (source, suffix) in [
        (&artwork.cover, "p.png"),
        (&artwork.hero, "_hero.png"),
        (&artwork.logo, "_logo.png"),
    ] {
        if let Some(source) = source {
            std::fs::copy(source, grid.join(format!("{appid}{suffix}"))).map_err(io)?;
        }
    }
    Ok(())
}

fn write_shortcut(
    config: &Path,
    exe: &Path,
    artwork: &Artwork,
    stamp: &str,
) -> Result<(bool, Option<PathBuf>), SteamError> {
    let file = config.join("shortcuts.vdf");
    let mut tree = match std::fs::read(&file) {
        Ok(bytes) => vdf_binary::parse(&bytes).map_err(SteamError::Io)?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Value::Map(Vec::new()),
        Err(e) => return Err(io(e)),
    };
    let quoted = quote(exe);
    let start_dir = exe.parent().map(quote).unwrap_or_default();
    let added = vdf_binary::add_shortcut(&mut tree, &quoted, "GameUnite", &start_dir, "");
    if !added {
        return Ok((false, None));
    }
    let backup = if file.is_file() {
        let backup = config.join(format!("shortcuts.vdf.bak-{stamp}"));
        std::fs::copy(&file, &backup).map_err(io)?;
        Some(backup)
    } else {
        None
    };
    let bytes = vdf_binary::write(&tree);
    let tmp = file.with_extension("vdf.tmp");
    std::fs::write(&tmp, bytes).map_err(io)?;
    if file.exists() {
        std::fs::remove_file(&file).map_err(io)?;
    }
    std::fs::rename(&tmp, &file).map_err(io)?;
    let appid = vdf_binary::shortcut_app_id(&quoted, "GameUnite");
    copy_artwork(&config.join("grid"), appid, artwork)?;
    Ok((true, backup))
}

/// Adds GameUnite for every Steam account; nothing when Steam is running.
pub fn install(
    steam_dir: &Path,
    exe: &Path,
    artwork: &Artwork,
    stamp: &str,
) -> Result<Report, SteamError> {
    install_with(
        &gu_launcher::process::process_names(),
        steam_dir,
        exe,
        artwork,
        stamp,
    )
}

/// Same, with the process list given (tests never look at the real machine).
pub fn install_with(
    names: &[(u32, String)],
    steam_dir: &Path,
    exe: &Path,
    artwork: &Artwork,
    stamp: &str,
) -> Result<Report, SteamError> {
    if is_steam_running(names) {
        return Err(SteamError::SteamRunning);
    }
    let configs = users(steam_dir);
    if configs.is_empty() {
        return Err(SteamError::NoUsers(steam_dir.to_path_buf()));
    }
    let mut report = Report::default();
    for config in configs {
        let (added, backup) = write_shortcut(&config, exe, artwork, stamp)?;
        report.users += 1;
        report.added += usize::from(added);
        if let Some(b) = backup {
            report.backups.push(b);
        }
    }
    Ok(report)
}

/// Copies a Steam Input template to where Steam lists personal templates. The template is
/// made by hand on the Deck (L3.2 Step 1): GameUnite never invents one.
pub fn install_template_in(steam_dir: &Path, template: &Path) -> Result<PathBuf, SteamError> {
    let dir = steam_dir.join("controller_base").join("templates");
    std::fs::create_dir_all(&dir).map_err(io)?;
    let dest = dir.join("gameunite.vdf");
    std::fs::copy(template, &dest).map_err(io)?;
    Ok(dest)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn steam(tmp: &Path) -> PathBuf {
        let steam = tmp.join("Steam");
        std::fs::create_dir_all(steam.join("userdata/100/config")).unwrap();
        std::fs::create_dir_all(steam.join("userdata/200/config")).unwrap();
        std::fs::create_dir_all(steam.join("userdata/not-an-account/config")).unwrap();
        steam
    }

    #[test]
    fn accounts_are_the_numeric_userdata_folders_with_a_config() {
        let tmp = tempfile::tempdir().unwrap();
        let steam = steam(tmp.path());
        let users = users(&steam);
        assert_eq!(users.len(), 2);
        assert!(users[0].ends_with("100/config"));
        assert!(users[1].ends_with("200/config"));
    }

    #[test]
    fn the_shortcut_is_added_once_with_a_backup() {
        let tmp = tempfile::tempdir().unwrap();
        let steam = steam(tmp.path());
        let existing = steam.join("userdata/100/config/shortcuts.vdf");
        std::fs::write(
            &existing,
            &std::fs::read("tests/fixtures/steam/shortcuts.vdf").unwrap(),
        )
        .unwrap();
        let exe = tmp.path().join("Applications/GameUnite.AppImage");
        std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
        std::fs::write(&exe, b"x").unwrap();
        let report =
            install_with(&[], &steam, &exe, &Artwork::default(), "20261113-120000").unwrap();
        assert_eq!((report.users, report.added), (2, 2));
        assert_eq!(
            report.backups.len(),
            1,
            "only the existing file is backed up"
        );
        let tree = vdf_binary::parse(&std::fs::read(&existing).unwrap()).unwrap();
        assert_eq!(tree.entries().len(), 3);
        assert_eq!(
            tree.get("2").unwrap().get("Exe").unwrap().str(),
            Some(format!("\"{}\"", exe.display()).as_str())
        );
        assert!(report.backups[0].is_file());

        let again = install_with(&[], &steam, &exe, &Artwork::default(), "later").unwrap();
        assert_eq!((again.users, again.added), (2, 0));
        assert!(again.backups.is_empty());
    }

    #[test]
    fn artwork_is_named_after_the_shortcut() {
        let tmp = tempfile::tempdir().unwrap();
        let steam = steam(tmp.path());
        let dir = tmp.path().join("art");
        std::fs::create_dir_all(&dir).unwrap();
        for name in ["cover.png", "hero.png", "logo.png"] {
            std::fs::write(dir.join(name), b"img").unwrap();
        }
        let exe = tmp.path().join("GameUnite.AppImage");
        std::fs::write(&exe, b"x").unwrap();
        install_with(&[], &steam, &exe, &Artwork::from_dir(&dir), "s").unwrap();
        let appid = vdf_binary::shortcut_app_id(&format!("\"{}\"", exe.display()), "GameUnite");
        let grid = steam.join("userdata/100/config/grid");
        assert!(grid.join(format!("{appid}p.png")).is_file());
        assert!(grid.join(format!("{appid}_hero.png")).is_file());
        assert!(grid.join(format!("{appid}_logo.png")).is_file());
    }

    #[test]
    fn a_steam_input_template_is_copied_where_steam_lists_templates() {
        let tmp = tempfile::tempdir().unwrap();
        let template = tmp.path().join("exported.vdf");
        std::fs::write(&template, b"template").unwrap();
        let dest = install_template_in(tmp.path(), &template).unwrap();
        assert_eq!(
            dest,
            tmp.path().join("controller_base/templates/gameunite.vdf")
        );
        assert_eq!(std::fs::read(dest).unwrap(), b"template");
    }

    #[test]
    fn steam_running_refuses_and_a_folder_without_accounts_fails() {
        assert!(is_steam_running(&[(1, "steam".into())]));
        assert!(is_steam_running(&[(1, "Steam.exe".into())]));
        assert!(!is_steam_running(&[(1, "steamwebhelper".into())]));
        let tmp = tempfile::tempdir().unwrap();
        let running = install_with(
            &[(1, "steam".into())],
            tmp.path(),
            Path::new("/x/GameUnite.AppImage"),
            &Artwork::default(),
            "s",
        )
        .unwrap_err();
        assert!(matches!(running, SteamError::SteamRunning));
        let err = install_with(
            &[],
            tmp.path(),
            Path::new("/x/GameUnite.AppImage"),
            &Artwork::default(),
            "s",
        )
        .unwrap_err();
        assert!(matches!(err, SteamError::NoUsers(_)));
    }
}
