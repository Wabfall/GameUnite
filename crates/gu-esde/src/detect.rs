//! Locating ES-DE: its data folder (gamelists, settings…) and its install folder (`%ESPATH%`).

use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq)]
pub struct EsdeLocation {
    pub data_dir: PathBuf,
    /// `%ESPATH%`: the folder of `ES-DE.exe`, or `ES-DE.app/Contents/MacOS`.
    pub install_dir: Option<PathBuf>,
}

impl EsdeLocation {
    /// Bundled `es_systems.xml` and `es_find_rules.xml` of this platform.
    pub fn systems_dir(&self) -> Option<PathBuf> {
        let install = self.install_dir.as_ref()?;
        let key = gu_core::platform::current().key();
        let candidates = [
            install.join("resources").join("systems").join(key),
            // macOS bundle: `%ESPATH%` is `ES-DE.app/Contents/MacOS`.
            install.join("../Resources/resources/systems").join(key),
        ];
        candidates
            .iter()
            .find(|d| d.is_dir())
            .cloned()
            .or_else(|| Some(candidates[0].clone()))
    }
}

/// Default places, in ES-DE's own order, then Scoop, the installers and the macOS bundles.
pub fn default_candidates(home: &Path) -> (Vec<PathBuf>, Vec<PathBuf>) {
    let data = vec![home.join("ES-DE"), home.join("scoop/persist/es-de/ES-DE")];
    let mut install = vec![home.join("scoop/apps/es-de/current")];
    if let Some(pf) = std::env::var_os("ProgramFiles") {
        install.push(PathBuf::from(pf).join("ES-DE"));
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        install.push(PathBuf::from(local).join("Programs").join("ES-DE"));
    }
    if cfg!(target_os = "macos") {
        install.push(PathBuf::from("/Applications/ES-DE.app"));
        install.push(home.join("Applications/ES-DE.app"));
    }
    (data, install)
}

/// `%ESPATH%` of an install folder: the folder of `ES-DE.exe`, or for a macOS bundle
/// (`ES-DE.app` or its `Contents/MacOS`) the folder of the `ES-DE` executable.
fn espath_of(d: &Path) -> Option<PathBuf> {
    if d.join("ES-DE.exe").is_file() {
        return Some(d.to_path_buf());
    }
    let macos = if d.extension().is_some_and(|e| e == "app") {
        d.join("Contents/MacOS")
    } else {
        d.to_path_buf()
    };
    macos.join("ES-DE").is_file().then_some(macos)
}

pub fn detect(data_candidates: &[PathBuf], install_candidates: &[PathBuf]) -> Option<EsdeLocation> {
    let data_dir = data_candidates
        .iter()
        .find(|d| {
            d.join("settings").join("es_settings.xml").is_file() || d.join("gamelists").is_dir()
        })?
        .clone();
    let install_dir = data_dir
        .parent()
        .and_then(espath_of)
        .or_else(|| install_candidates.iter().find_map(|d| espath_of(d)));
    Some(EsdeLocation {
        data_dir,
        install_dir,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn finds_data_and_install_dirs() {
        let tmp = tempfile::tempdir().unwrap();
        let data = tmp.path().join("persist/ES-DE");
        fs::create_dir_all(data.join("gamelists")).unwrap();
        let app = tmp.path().join("apps/es-de/current");
        fs::create_dir_all(&app).unwrap();
        fs::write(app.join("ES-DE.exe"), "").unwrap();

        let missing = tmp.path().join("nope");
        let loc = detect(&[missing.clone(), data.clone()], &[missing, app.clone()]).unwrap();
        assert_eq!(loc.data_dir, data);
        assert_eq!(loc.install_dir, Some(app.clone()));
        assert_eq!(
            loc.systems_dir(),
            Some(
                app.join("resources/systems")
                    .join(gu_core::platform::current().key())
            )
        );
    }

    #[test]
    fn portable_install_is_parent_of_data() {
        let tmp = tempfile::tempdir().unwrap();
        let data = tmp.path().join("ES-DE");
        fs::create_dir_all(data.join("settings")).unwrap();
        fs::write(data.join("settings/es_settings.xml"), "").unwrap();
        fs::write(tmp.path().join("ES-DE.exe"), "").unwrap();
        let loc = detect(&[data], &[]).unwrap();
        assert_eq!(loc.install_dir.as_deref(), Some(tmp.path()));
    }

    #[test]
    fn nothing_found() {
        assert_eq!(detect(&[PathBuf::from("Z:/none")], &[]), None);
    }

    #[test]
    fn a_macos_bundle_is_found_with_its_resources() {
        let tmp = tempfile::tempdir().unwrap();
        let data = tmp.path().join("home/ES-DE");
        fs::create_dir_all(data.join("gamelists")).unwrap();
        let app = tmp.path().join("Applications/ES-DE.app");
        fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
        fs::write(app.join("Contents/MacOS/ES-DE"), "").unwrap();
        let key = gu_core::platform::current().key();
        let systems = app.join("Contents/Resources/resources/systems").join(key);
        fs::create_dir_all(&systems).unwrap();
        let loc = detect(&[data], &[tmp.path().join("nope"), app.clone()]).unwrap();
        assert_eq!(loc.install_dir, Some(app.join("Contents/MacOS")));
        let found = loc.systems_dir().unwrap();
        assert_eq!(
            found.canonicalize().unwrap(),
            systems.canonicalize().unwrap()
        );
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn the_es_de_of_this_mac() {
        let app = Path::new("/Applications/ES-DE.app");
        if !app.is_dir() {
            return;
        }
        let espath = espath_of(app).unwrap();
        let loc = EsdeLocation {
            data_dir: PathBuf::new(),
            install_dir: Some(espath),
        };
        assert!(loc
            .systems_dir()
            .unwrap()
            .join("es_find_rules.xml")
            .is_file());
    }
}
