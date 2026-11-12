//! Downloads into `<dir>\<name>.part`, resuming a previous attempt, then checks SHA-256 and
//! renames. A wrong hash deletes the file: nothing unchecked is ever kept.

use gu_http::Http;
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DownloadError {
    #[error("download failed: {0}")]
    Http(String),
    #[error("HTTP {0}")]
    Status(u16),
    #[error("the file is not the expected one (SHA-256 differs): deleted")]
    Hash,
    #[error("{0}")]
    Io(String),
}

/// SHA-256 of a file, hex, lower case.
pub fn sha256_file(path: &Path) -> std::io::Result<String> {
    let mut f = std::fs::File::open(path)?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(format!("{:x}", h.finalize()))
}

/// `dir\name` once it has the expected SHA-256.
pub fn fetch(
    http: &dyn Http,
    url: &str,
    sha256: &str,
    dir: &Path,
    name: &str,
) -> Result<PathBuf, DownloadError> {
    let io = |e: std::io::Error| DownloadError::Io(e.to_string());
    std::fs::create_dir_all(dir).map_err(io)?;
    let done = dir.join(name);
    if done.is_file() && sha256_file(&done).map_err(io)? == sha256 {
        return Ok(done);
    }
    let part = dir.join(format!("{name}.part"));
    let offset = std::fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
    let mut status = http
        .download_from(url, &part, offset)
        .map_err(DownloadError::Http)?;
    if status == 416 && offset > 0 {
        // The partial file is already as long as (or longer than) the file: start over.
        let _ = std::fs::remove_file(&part);
        status = http
            .download_from(url, &part, 0)
            .map_err(DownloadError::Http)?;
    }
    if status != 200 && status != 206 {
        return Err(DownloadError::Status(status));
    }
    if sha256_file(&part).map_err(io)? != sha256 {
        let _ = std::fs::remove_file(&part);
        return Err(DownloadError::Hash);
    }
    std::fs::rename(&part, &done).map_err(io)?;
    Ok(done)
}

#[cfg(test)]
mod tests {
    use super::*;
    use gu_http::FakeHttp;

    const BODY: &[u8] = b"abc";
    const SHA: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

    #[test]
    fn downloads_checks_and_renames() {
        let d = tempfile::tempdir().unwrap();
        let h = FakeHttp::new();
        h.on("x.7z", 200, BODY.to_vec());
        let p = fetch(&h, "https://s/x.7z", SHA, d.path(), "x.7z").unwrap();
        assert_eq!(p, d.path().join("x.7z"));
        assert_eq!(std::fs::read(&p).unwrap(), BODY);
        assert!(!d.path().join("x.7z.part").exists());
    }

    #[test]
    fn resumes_a_partial_file() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join("x.7z.part"), b"a").unwrap();
        let h = FakeHttp::new();
        h.on("x.7z", 200, BODY.to_vec());
        fetch(&h, "https://s/x.7z", SHA, d.path(), "x.7z").unwrap();
        assert_eq!(std::fs::read(d.path().join("x.7z")).unwrap(), BODY);
    }

    #[test]
    fn a_wrong_hash_deletes_everything() {
        let d = tempfile::tempdir().unwrap();
        let h = FakeHttp::new();
        h.on("x.7z", 200, b"evil".to_vec());
        assert_eq!(
            fetch(&h, "https://s/x.7z", SHA, d.path(), "x.7z"),
            Err(DownloadError::Hash)
        );
        assert!(!d.path().join("x.7z").exists() && !d.path().join("x.7z.part").exists());
    }

    #[test]
    fn an_existing_good_file_is_not_downloaded_again() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join("x.7z"), BODY).unwrap();
        let h = FakeHttp::new();
        fetch(&h, "https://s/x.7z", SHA, d.path(), "x.7z").unwrap();
        assert!(h.calls().is_empty());
    }

    #[test]
    fn http_errors() {
        let d = tempfile::tempdir().unwrap();
        let h = FakeHttp::new();
        assert_eq!(
            fetch(&h, "https://s/x.7z", SHA, d.path(), "x.7z"),
            Err(DownloadError::Status(404))
        );
    }
}
