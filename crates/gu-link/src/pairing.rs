//! Pairing codes and paired devices (host side).
//!
//! A code lives two minutes and allows five attempts; a successful pairing gives a token whose
//! SHA-256 is the only thing kept, so `devices.json` never holds a usable secret.

use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::Path;

/// Lifetime of a pairing code.
pub const CODE_TTL_S: i64 = 120;
/// Wrong codes allowed before the code is dropped.
pub const MAX_ATTEMPTS: u32 = 5;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Device {
    pub id: String,
    pub name: String,
    /// Hex SHA-256 of the token; the token itself is never stored.
    pub token_hash: String,
    pub paired_at: i64,
    pub last_seen: Option<i64>,
}

#[derive(Debug, Clone)]
struct Pending {
    code: String,
    name: String,
    started: i64,
    attempts: u32,
}

/// Codes waiting and devices paired so far.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Pairing {
    #[serde(skip)]
    pending: Option<Pending>,
    devices: Vec<Device>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PairingError {
    #[error("no pairing is in progress")]
    NoCode,
    #[error("the pairing code expired")]
    Expired,
    #[error("too many wrong codes: try again from the host")]
    Locked,
    #[error("wrong pairing code")]
    WrongCode,
}

fn sha256_hex(text: &str) -> String {
    hex::encode(Sha256::digest(text.as_bytes()))
}

/// Compares without returning early, so the time does not reveal how much matched.
fn constant_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b) {
        diff |= x ^ y;
    }
    diff == 0
}

fn random_hex(rng: &mut impl RngCore, bytes: usize) -> String {
    let mut out = vec![0u8; bytes];
    rng.fill_bytes(&mut out);
    hex::encode(out)
}

impl Pairing {
    /// A six-digit code shown on the host for `name`; the previous pending code is dropped.
    pub fn start(&mut self, name: &str, now: i64, rng: &mut impl RngCore) -> String {
        let code = format!("{:06}", rng.next_u32() % 1_000_000);
        self.pending = Some(Pending {
            code: code.clone(),
            name: name.to_string(),
            started: now,
            attempts: 0,
        });
        code
    }

    /// The new device's token (64 hex characters), or why the code is refused.
    pub fn finish(
        &mut self,
        code: &str,
        now: i64,
        rng: &mut impl RngCore,
    ) -> Result<String, PairingError> {
        let Some(pending) = self.pending.as_mut() else {
            return Err(PairingError::NoCode);
        };
        if now.saturating_sub(pending.started) > CODE_TTL_S {
            self.pending = None;
            return Err(PairingError::Expired);
        }
        if pending.attempts >= MAX_ATTEMPTS {
            return Err(PairingError::Locked);
        }
        if !constant_eq(pending.code.as_bytes(), code.as_bytes()) {
            pending.attempts += 1;
            return Err(if pending.attempts >= MAX_ATTEMPTS {
                PairingError::Locked
            } else {
                PairingError::WrongCode
            });
        }
        let name = pending.name.clone();
        self.pending = None;
        let token = random_hex(rng, 32);
        self.devices.push(Device {
            id: random_hex(rng, 8),
            name,
            token_hash: sha256_hex(&token),
            paired_at: now,
            last_seen: None,
        });
        Ok(token)
    }

    pub fn devices(&self) -> &[Device] {
        &self.devices
    }

    /// The device holding this token, if any.
    pub fn check(&self, token: &str) -> Option<&Device> {
        let hash = sha256_hex(token);
        self.devices
            .iter()
            .find(|d| constant_eq(d.token_hash.as_bytes(), hash.as_bytes()))
    }

    pub fn revoke(&mut self, id: &str) {
        self.devices.retain(|d| d.id != id);
    }

    /// Records a device seen now (`last_seen`), keeping the caller's clock.
    pub fn touch(&mut self, id: &str, now: i64) {
        if let Some(d) = self.devices.iter_mut().find(|d| d.id == id) {
            d.last_seen = Some(now);
        }
    }

    pub fn load(path: &Path) -> anyhow::Result<Self> {
        match std::fs::read_to_string(path) {
            Ok(text) => Ok(serde_json::from_str(&text)?),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e.into()),
        }
    }

    pub fn save(&self, path: &Path) -> anyhow::Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_string_pretty(self)?)?;
        std::fs::rename(&tmp, path)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    fn fixed_rng(seed: u64) -> StdRng {
        StdRng::seed_from_u64(seed)
    }

    #[test]
    fn a_right_code_gives_a_token_once() {
        let mut p = Pairing::default();
        let code = p.start("Mac de Wabfall", 1000, &mut fixed_rng(7));
        assert_eq!(code.len(), 6);
        let token = p.finish(&code, 1010, &mut fixed_rng(8)).unwrap();
        assert_eq!(token.len(), 64);
        assert!(
            p.finish(&code, 1011, &mut fixed_rng(9)).is_err(),
            "a code works once"
        );
        assert_eq!(p.devices()[0].name, "Mac de Wabfall");
        assert!(p.check(&token).is_some());
    }

    #[test]
    fn codes_expire_and_attempts_are_limited() {
        let mut p = Pairing::default();
        let code = p.start("x", 0, &mut fixed_rng(1));
        assert!(
            p.finish(&code, 121, &mut fixed_rng(10)).is_err(),
            "expired after 2 minutes"
        );
        let code = p.start("x", 200, &mut fixed_rng(2));
        for _ in 0..5 {
            assert!(p.finish("000000", 201, &mut fixed_rng(11)).is_err());
        }
        assert!(
            p.finish(&code, 202, &mut fixed_rng(12)).is_err(),
            "locked after 5 wrong attempts"
        );
    }

    #[test]
    fn revoking_a_device_invalidates_its_token() {
        let mut p = Pairing::default();
        let code = p.start("x", 0, &mut fixed_rng(3));
        let token = p.finish(&code, 1, &mut fixed_rng(4)).unwrap();
        let id = p.devices()[0].id.clone();
        p.revoke(&id);
        assert!(p.check(&token).is_none());
    }

    #[test]
    fn devices_round_trip_without_the_pending_code() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("remote/devices.json");
        let mut p = Pairing::default();
        let code = p.start("x", 0, &mut fixed_rng(5));
        let token = p.finish(&code, 1, &mut fixed_rng(6)).unwrap();
        p.save(&path).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(!text.contains(&token), "the token itself is not written");
        let loaded = Pairing::load(&path).unwrap();
        assert_eq!(loaded.devices(), p.devices());
        assert!(loaded.check(&token).is_some());
    }
}
