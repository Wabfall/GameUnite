//! Reading ES-DE files (gamelists, systems, find rules, settings, collections, media).

pub mod collections;
pub mod detect;
pub mod extras;
pub mod find_rules;
pub mod gamelist;
pub mod m3u;
pub mod media;
pub mod scan;
pub mod settings;
pub mod systems;
pub mod write;
pub mod xml;

use std::path::{Path, PathBuf};

#[derive(Debug, thiserror::Error)]
pub enum EsdeError {
    #[error("XML error: {0}")]
    Xml(String),
    #[error("I/O error on {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
}

/// Reads a UTF-8 text file, dropping a byte order mark.
pub fn read_to_string(path: &Path) -> Result<String, EsdeError> {
    let s = std::fs::read_to_string(path).map_err(|source| EsdeError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    Ok(s.strip_prefix('\u{feff}').map(str::to_string).unwrap_or(s))
}
