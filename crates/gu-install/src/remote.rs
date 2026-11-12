//! A newer catalogue from the GameUnite repository, used only when its ed25519 signature is
//! valid for the public key built into GameUnite (spec emulation §5.1). Off until the
//! repository is public (`REMOTE_URL` empty).

use crate::catalog::Catalog;
use base64::Engine;
use ed25519_dalek::{Signature, Verifier, VerifyingKey};
use gu_http::Http;
use std::path::Path;

/// Raw URL of `catalog/emulators.json` once the repository is public; empty: off.
pub const REMOTE_URL: &str = "";
/// Public key (base64, 32 bytes). The private key is a GitHub Actions secret that signs
/// `emulators.json` into `emulators.json.sig` on every catalogue change.
pub const PUBLIC_KEY: &str = "";

/// The catalogue in `bytes` if `sig` (base64) is valid and its version is above `min`.
pub fn verify(bytes: &[u8], sig: &str, pubkey: &str, min: u32) -> Option<Catalog> {
    let b64 = base64::engine::general_purpose::STANDARD;
    let key: [u8; 32] = b64.decode(pubkey).ok()?.try_into().ok()?;
    let sig: [u8; 64] = b64.decode(sig.trim()).ok()?.try_into().ok()?;
    VerifyingKey::from_bytes(&key)
        .ok()?
        .verify(bytes, &Signature::from_bytes(&sig))
        .ok()?;
    let cat: Catalog = serde_json::from_slice(bytes).ok()?;
    (cat.catalog_version > min && cat.validate().is_empty()).then_some(cat)
}

/// Downloads the remote catalogue and its signature into `cache` when valid and newer.
pub fn fetch_remote(
    http: &dyn Http,
    cache: &Path,
    url: &str,
    pubkey: &str,
    min: u32,
) -> Option<Catalog> {
    if url.is_empty() || pubkey.is_empty() {
        return None;
    }
    let body = http.get(url).ok().filter(|r| r.status == 200)?.body;
    let sig = http
        .get(&format!("{url}.sig"))
        .ok()
        .filter(|r| r.status == 200)?
        .body;
    let cat = verify(&body, &String::from_utf8_lossy(&sig), pubkey, min)?;
    let _ = std::fs::create_dir_all(cache);
    let _ = std::fs::write(cache.join("emulators.json"), &body);
    let _ = std::fs::write(cache.join("emulators.json.sig"), &sig);
    Some(cat)
}

/// The cached remote catalogue when valid and newer than the embedded one, else the
/// embedded one. Reads `%LOCALAPPDATA%\GameUnite\cache\catalog`.
pub fn current_or_embedded() -> Catalog {
    let embedded = Catalog::embedded();
    let dir = gu_core::AppPaths::detect().cache_dir.join("catalog");
    let cached = std::fs::read(dir.join("emulators.json"))
        .ok()
        .zip(std::fs::read_to_string(dir.join("emulators.json.sig")).ok());
    cached
        .and_then(|(b, s)| verify(&b, &s, PUBLIC_KEY, embedded.catalog_version))
        .unwrap_or(embedded)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};

    fn key() -> SigningKey {
        SigningKey::from_bytes(&[7u8; 32])
    }

    #[test]
    fn accepts_a_valid_newer_catalogue_only() {
        let k = key();
        let pubkey = base64::engine::general_purpose::STANDARD.encode(k.verifying_key().to_bytes());
        let newer = br#"{"catalogVersion": 99, "emulators": []}"#.to_vec();
        let sig = base64::engine::general_purpose::STANDARD.encode(k.sign(&newer).to_bytes());
        assert_eq!(
            verify(&newer, &sig, &pubkey, 5).unwrap().catalog_version,
            99
        );
        assert!(
            verify(&newer, &sig, &pubkey, 100).is_none(),
            "older than the embedded one"
        );
        let mut tampered = newer.clone();
        tampered[20] = b'8';
        assert!(verify(&tampered, &sig, &pubkey, 5).is_none());
    }

    #[test]
    fn off_without_url_or_key() {
        let d = tempfile::tempdir().unwrap();
        assert!(fetch_remote(&gu_http::FakeHttp::new(), d.path(), "", "", 0).is_none());
    }
}
