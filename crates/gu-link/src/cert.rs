//! Self-signed certificate of the host, created once; clients pin its fingerprint.

use anyhow::{anyhow, Context};
use base64::Engine;
use rcgen::{date_time_ymd, CertificateParams, DnType, KeyPair};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

/// Files made by [`ensure`], and the fingerprint clients pin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CertPaths {
    pub cert: PathBuf,
    pub key: PathBuf,
    pub fingerprint: String,
}

const CERT_PEM: &str = "cert.pem";
const KEY_PEM: &str = "key.pem";

/// The certificate and key in `dir`, made on first use and kept afterwards.
pub fn ensure(dir: &Path, host_name: &str) -> anyhow::Result<CertPaths> {
    std::fs::create_dir_all(dir)?;
    let cert = dir.join(CERT_PEM);
    let key = dir.join(KEY_PEM);
    if !(cert.is_file() && key.is_file()) {
        let mut params = CertificateParams::new(vec![
            "gameunite.local".to_string(),
            "localhost".to_string(),
            "127.0.0.1".to_string(),
        ])?;
        params.distinguished_name.push(
            DnType::CommonName,
            format!("GameUnite {}", host_name.trim()),
        );
        params.not_before = date_time_ymd(2025, 1, 1);
        params.not_after = date_time_ymd(2035, 1, 1);
        let pair = KeyPair::generate()?;
        let pem = params.self_signed(&pair)?.pem();
        std::fs::write(&cert, pem)?;
        crate::write_private(&key, pair.serialize_pem().as_bytes())?;
    }
    // Also a key written by an older version, with the default mode.
    crate::restrict(&key)?;
    let pem = std::fs::read_to_string(&cert).context("reading the host certificate")?;
    Ok(CertPaths {
        cert,
        key,
        fingerprint: fingerprint(&pem)?,
    })
}

/// Lower-case hex SHA-256 of the certificate's DER.
pub fn fingerprint(pem: &str) -> anyhow::Result<String> {
    let lines: Vec<&str> = pem.lines().collect();
    let begin = lines
        .iter()
        .position(|l| l.starts_with("-----BEGIN CERTIFICATE-----"))
        .ok_or_else(|| anyhow!("not a PEM certificate"))?;
    let end = lines
        .iter()
        .skip(begin + 1)
        .position(|l| l.starts_with("-----END CERTIFICATE-----"))
        .map(|i| begin + 1 + i)
        .ok_or_else(|| anyhow!("incomplete PEM certificate"))?;
    let body: String = lines[begin + 1..end].concat();
    let der = base64::engine::general_purpose::STANDARD
        .decode(body.trim())
        .map_err(|e| anyhow!("reading the certificate: {e}"))?;
    Ok(hex::encode(Sha256::digest(der)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ensure_makes_the_files_once_and_keeps_the_fingerprint() {
        let dir = tempfile::tempdir().unwrap();
        let first = ensure(dir.path(), "Wabfall-PC").unwrap();
        assert!(first.cert.is_file() && first.key.is_file());
        assert_eq!(first.fingerprint.len(), 64);
        let second = ensure(dir.path(), "Wabfall-PC").unwrap();
        assert_eq!(first.fingerprint, second.fingerprint);
        let cert_text = std::fs::read_to_string(&first.cert).unwrap();
        assert_eq!(fingerprint(&cert_text).unwrap(), first.fingerprint);
    }

    #[cfg(unix)]
    #[test]
    fn the_private_key_is_readable_by_its_owner_only() {
        use std::os::unix::fs::PermissionsExt;
        let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
        let dir = tempfile::tempdir().unwrap();
        let paths = ensure(dir.path(), "x").unwrap();
        assert_eq!(mode(&paths.key), 0o600);
        // A key written by an older version is tightened.
        std::fs::set_permissions(&paths.key, std::fs::Permissions::from_mode(0o644)).unwrap();
        ensure(dir.path(), "x").unwrap();
        assert_eq!(mode(&paths.key), 0o600);
    }

    #[test]
    fn a_broken_pem_is_refused() {
        assert!(fingerprint("not a certificate").is_err());
    }
}
