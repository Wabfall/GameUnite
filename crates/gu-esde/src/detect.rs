//! Locating ES-DE: its data folder (gamelists, settings…) and its install folder (`%ESPATH%`).

use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq)]
pub struct EsdeLocation {
    pub data_dir: PathBuf,
    /// Folder of `ES-DE.exe`, i.e. `%ESPATH%`.
    pub install_dir: Option<PathBuf>,
}

impl EsdeLocation {
    /// Bundled `es_systems.xml` and `es_find_rules.xml`.
    pub fn systems_dir(&self) -> Option<PathBuf> {
        self.install_dir
            .as_ref()
            .map(|d| d.join("resources").join("systems").join("windows"))
    }
}

/// Default places, in ES-DE's own order, then Scoop and the installers.
pub fn default_candidates(home: &Path) -> (Vec<PathBuf>, Vec<PathBuf>) {
    let data = vec![home.join("ES-DE"), home.join("scoop/persist/es-de/ES-DE")];
    let mut install = vec![home.join("scoop/apps/es-de/current")];
    if let Some(pf) = std::env::var_os("ProgramFiles") {
        install.push(PathBuf::from(pf).join("ES-DE"));
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        install.push(PathBuf::from(local).join("Programs").join("ES-DE"));
    }
    (data, install)
}

pub fn detect(data_candidates: &[PathBuf], install_candidates: &[PathBuf]) -> Option<EsdeLocation> {
    let data_dir = data_candidates
        .iter()
        .find(|d| {
            d.join("settings").join("es_settings.xml").is_file() || d.join("gamelists").is_dir()
        })?
        .clone();
    let has_exe = |d: &Path| d.join("ES-DE.exe").is_file();
    let install_dir = data_dir
        .parent()
        .filter(|p| has_exe(p))
        .map(Path::to_path_buf)
        .or_else(|| install_candidates.iter().find(|d| has_exe(d)).cloned());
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
            Some(app.join("resources/systems/windows"))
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
}
