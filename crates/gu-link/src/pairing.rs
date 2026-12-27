//! Pairing codes and paired devices (host side).
//!
//! A code lives two minutes and allows five attempts; a successful pairing gives a token whose
//! SHA-256 is the only thing kept, so `devices.json` never holds a usable secret. The code
//! itself never travels: the device proves that it has it ([`crate::proof`]).
//!
//! Anyone on the network can ask for a code, so asking code after code must not give more
//! guesses: a new code waits [`START_INTERVAL_S`], and pairing pauses once [`MAX_FAILURES`]
//! wrong codes were typed within [`FAILURE_WINDOW_S`], whatever the code they were for.

use crate::proof::{constant_eq, Exchange, Proofs};
use rand::Rng;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::Path;

/// Lifetime of a pairing code.
pub const CODE_TTL_S: i64 = 120;
/// Wrong codes allowed before the code is dropped.
pub const MAX_ATTEMPTS: u32 = 5;
/// Seconds before a new code may replace the one on the host's screen.
pub const START_INTERVAL_S: i64 = 10;
/// Wrong codes allowed within [`FAILURE_WINDOW_S`], all codes together, before pairing pauses.
pub const MAX_FAILURES: usize = 20;
/// The window over which wrong codes are counted (one hour).
pub const FAILURE_WINDOW_S: i64 = 3600;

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
    /// What the device must send, once it exchanged messages with this host.
    proofs: Option<Proofs>,
}

/// Codes waiting and devices paired so far.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Pairing {
    #[serde(skip)]
    pending: Option<Pending>,
    /// When the last code was made.
    #[serde(skip)]
    last_start: Option<i64>,
    /// When each recent wrong code was typed.
    #[serde(skip)]
    failures: Vec<i64>,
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
    #[error("a code was just shown: wait a few seconds")]
    TooSoon,
    #[error("too many wrong codes: pairing is paused for an hour")]
    Paused,
    #[error("the pairing messages came in the wrong order")]
    BadMessage,
}

impl PairingError {
    /// Stable code sent to the client, which shows it in the user's language.
    pub fn code(&self) -> &'static str {
        match self {
            Self::NoCode | Self::Expired | Self::Locked | Self::BadMessage => "pairing_new_code",
            Self::WrongCode => "pairing_wrong_code",
            Self::TooSoon => "pairing_wait",
            Self::Paused => "pairing_paused",
        }
    }
}

fn sha256_hex(text: &str) -> String {
    hex::encode(Sha256::digest(text.as_bytes()))
}

fn random_hex(rng: &mut impl Rng, bytes: usize) -> String {
    let mut out = vec![0u8; bytes];
    rng.fill_bytes(&mut out);
    hex::encode(out)
}

impl Pairing {
    /// Forgets wrong codes older than the window; true while pairing is paused.
    fn paused(&mut self, now: i64) -> bool {
        self.failures
            .retain(|t| now.saturating_sub(*t) < FAILURE_WINDOW_S);
        self.failures.len() >= MAX_FAILURES
    }

    /// A six-digit code shown on the host for `name`; the previous pending code is dropped.
    pub fn start(
        &mut self,
        name: &str,
        now: i64,
        rng: &mut impl Rng,
    ) -> Result<String, PairingError> {
        if self.paused(now) {
            self.pending = None;
            return Err(PairingError::Paused);
        }
        if self
            .last_start
            .is_some_and(|t| now.saturating_sub(t) < START_INTERVAL_S)
        {
            return Err(PairingError::TooSoon);
        }
        self.last_start = Some(now);
        let code = format!("{:06}", rng.next_u32() % 1_000_000);
        self.pending = Some(Pending {
            code: code.clone(),
            name: name.to_string(),
            started: now,
            attempts: 0,
            proofs: None,
        });
        Ok(code)
    }

    /// The code being typed at `now`, or why there is none.
    fn current(&mut self, now: i64) -> Result<&mut Pending, PairingError> {
        if self.paused(now) {
            self.pending = None;
            return Err(PairingError::Paused);
        }
        if self
            .pending
            .as_ref()
            .is_some_and(|p| now.saturating_sub(p.started) > CODE_TTL_S)
        {
            self.pending = None;
            return Err(PairingError::Expired);
        }
        let pending = self.pending.as_mut().ok_or(PairingError::NoCode)?;
        if pending.attempts >= MAX_ATTEMPTS {
            return Err(PairingError::Locked);
        }
        Ok(pending)
    }

    /// Answers the device's message with this host's, for the code on the screen and the
    /// certificate of `fingerprint`. Says nothing about the code: [`Self::finish`] does.
    pub fn exchange(
        &mut self,
        message: &str,
        fingerprint: &str,
        now: i64,
    ) -> Result<String, PairingError> {
        let pending = self.current(now)?;
        let (half, answer) = Exchange::host(&pending.code, fingerprint);
        pending.proofs = Some(half.finish(message).ok_or(PairingError::BadMessage)?);
        Ok(answer)
    }

    /// The new device's token (64 hex characters) and the host's own proof, or why the device's
    /// is refused. Each exchange allows one try.
    pub fn finish(
        &mut self,
        proof: &str,
        now: i64,
        rng: &mut impl Rng,
    ) -> Result<(String, String), PairingError> {
        let pending = self.current(now)?;
        let proofs = pending.proofs.take().ok_or(PairingError::BadMessage)?;
        if !constant_eq(proofs.device.as_bytes(), proof.as_bytes()) {
            pending.attempts += 1;
            let locked = pending.attempts >= MAX_ATTEMPTS;
            self.failures.push(now);
            return Err(if locked {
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
        Ok((token, proofs.host))
    }

    pub fn devices(&self) -> &[Device] {
        &self.devices
    }

    /// The code still waiting at `now` and the device it is for: the host shows it again when its
    /// interface was not listening yet (the request came while it started) or was reloaded.
    pub fn pending(&self, now: i64) -> Option<(&str, &str)> {
        self.pending
            .as_ref()
            .filter(|p| now.saturating_sub(p.started) <= CODE_TTL_S && p.attempts < MAX_ATTEMPTS)
            .map(|p| (p.code.as_str(), p.name.as_str()))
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

    const CERTIFICATE: &str = "ab12";

    /// What a device does with the code typed on it: the exchange, then its proof.
    fn enter(
        p: &mut Pairing,
        code: &str,
        now: i64,
        rng: &mut StdRng,
    ) -> Result<String, PairingError> {
        enter_seeing(p, CERTIFICATE, code, now, rng)
    }

    /// Same, for a device that sees another certificate than the host's.
    fn enter_seeing(
        p: &mut Pairing,
        certificate: &str,
        code: &str,
        now: i64,
        rng: &mut StdRng,
    ) -> Result<String, PairingError> {
        let (half, message) = Exchange::device(code, certificate);
        let answer = p.exchange(&message, CERTIFICATE, now)?;
        let proofs = half.finish(&answer).expect("the host's message");
        let (token, host) = p.finish(&proofs.device, now, rng)?;
        assert_eq!(host, proofs.host, "the host proves it had the code too");
        Ok(token)
    }

    #[test]
    fn a_computer_in_between_cannot_pair_with_the_code_it_relays() {
        let mut p = Pairing::default();
        let code = p.start("Mac", 0, &mut fixed_rng(1)).unwrap();
        // The device typed the right code, but talks to another computer, which passes every
        // message on to the host.
        assert_eq!(
            enter_seeing(&mut p, "cd34", &code, 1, &mut fixed_rng(2)),
            Err(PairingError::WrongCode)
        );
        assert!(p.devices().is_empty());
    }

    #[test]
    fn a_proof_needs_its_exchange_and_works_once() {
        let mut p = Pairing::default();
        let code = p.start("Mac", 0, &mut fixed_rng(1)).unwrap();
        assert_eq!(
            p.finish(&code, 1, &mut fixed_rng(2)),
            Err(PairingError::BadMessage),
            "the code itself, as earlier versions sent it, opens nothing"
        );
        let (half, message) = Exchange::device("000000", CERTIFICATE);
        let answer = p.exchange(&message, CERTIFICATE, 1).unwrap();
        let wrong = half.finish(&answer).unwrap().device;
        assert_eq!(
            p.finish(&wrong, 1, &mut fixed_rng(3)),
            Err(PairingError::WrongCode)
        );
        assert_eq!(
            p.finish(&wrong, 1, &mut fixed_rng(4)),
            Err(PairingError::BadMessage),
            "one try for each exchange"
        );
        assert_eq!(
            p.exchange("not a message", CERTIFICATE, 1),
            Err(PairingError::BadMessage)
        );
    }

    #[test]
    fn a_right_code_gives_a_token_once() {
        let mut p = Pairing::default();
        let code = p.start("Mac de Wabfall", 1000, &mut fixed_rng(7)).unwrap();
        assert_eq!(code.len(), 6);
        let token = enter(&mut p, &code, 1010, &mut fixed_rng(8)).unwrap();
        assert_eq!(token.len(), 64);
        assert!(
            enter(&mut p, &code, 1011, &mut fixed_rng(9)).is_err(),
            "a code works once"
        );
        assert_eq!(p.devices()[0].name, "Mac de Wabfall");
        assert!(p.check(&token).is_some());
    }

    #[test]
    fn codes_expire_and_attempts_are_limited() {
        let mut p = Pairing::default();
        let code = p.start("x", 0, &mut fixed_rng(1)).unwrap();
        assert!(
            enter(&mut p, &code, 121, &mut fixed_rng(10)).is_err(),
            "expired after 2 minutes"
        );
        let code = p.start("x", 200, &mut fixed_rng(2)).unwrap();
        for _ in 0..5 {
            assert!(enter(&mut p, "000000", 201, &mut fixed_rng(11)).is_err());
        }
        assert!(
            enter(&mut p, &code, 202, &mut fixed_rng(12)).is_err(),
            "locked after 5 wrong attempts"
        );
    }

    #[test]
    fn the_pending_code_is_readable_until_it_is_spent() {
        let mut p = Pairing::default();
        assert_eq!(p.pending(0), None);
        let code = p.start("Mac", 0, &mut fixed_rng(1)).unwrap();
        assert_eq!(p.pending(CODE_TTL_S), Some((code.as_str(), "Mac")));
        assert_eq!(p.pending(CODE_TTL_S + 1), None, "expired");
        let code = p.start("Mac", 200, &mut fixed_rng(2)).unwrap();
        enter(&mut p, &code, 201, &mut fixed_rng(3)).unwrap();
        assert_eq!(p.pending(201), None, "used");
    }

    #[test]
    fn a_new_code_waits_a_few_seconds() {
        let mut p = Pairing::default();
        p.start("x", 1000, &mut fixed_rng(1)).unwrap();
        assert_eq!(
            p.start("y", 1000 + START_INTERVAL_S - 1, &mut fixed_rng(2)),
            Err(PairingError::TooSoon),
            "the code on the host's screen is not replaced right away"
        );
        assert!(p
            .start("y", 1000 + START_INTERVAL_S, &mut fixed_rng(3))
            .is_ok());
    }

    #[test]
    fn asking_code_after_code_gives_no_more_guesses() {
        let mut p = Pairing::default();
        let mut rng = fixed_rng(20);
        let mut now = 0;
        let mut compared = 0;
        let mut paused = false;
        // Someone on the network asks a code, burns its attempts, and asks another one.
        for _ in 0..100 {
            match p.start("x", now, &mut rng) {
                Ok(_) => {}
                Err(e) => {
                    assert_eq!(e, PairingError::Paused);
                    paused = true;
                    break;
                }
            }
            for _ in 0..MAX_ATTEMPTS {
                match enter(&mut p, "bad", now, &mut rng) {
                    Err(PairingError::WrongCode | PairingError::Locked) => compared += 1,
                    Err(PairingError::Paused) => break,
                    other => panic!("unexpected {other:?}"),
                }
            }
            now += START_INTERVAL_S;
        }
        assert!(paused, "pairing pauses after too many wrong codes");
        assert_eq!(compared, MAX_FAILURES);
        // The right code is refused too while paused.
        assert_eq!(
            enter(&mut p, "123456", now, &mut rng),
            Err(PairingError::Paused)
        );
        // It opens again once the window has passed.
        let code = p.start("x", now + FAILURE_WINDOW_S, &mut rng).unwrap();
        assert!(enter(&mut p, &code, now + FAILURE_WINDOW_S, &mut rng).is_ok());
    }

    #[test]
    fn errors_have_codes_the_client_translates() {
        assert_eq!(PairingError::TooSoon.code(), "pairing_wait");
        assert_eq!(PairingError::Paused.code(), "pairing_paused");
        assert_eq!(PairingError::WrongCode.code(), "pairing_wrong_code");
        for e in [
            PairingError::NoCode,
            PairingError::Expired,
            PairingError::Locked,
        ] {
            assert_eq!(e.code(), "pairing_new_code");
        }
    }

    #[test]
    fn revoking_a_device_invalidates_its_token() {
        let mut p = Pairing::default();
        let code = p.start("x", 0, &mut fixed_rng(3)).unwrap();
        let token = enter(&mut p, &code, 1, &mut fixed_rng(4)).unwrap();
        let id = p.devices()[0].id.clone();
        p.revoke(&id);
        assert!(p.check(&token).is_none());
    }

    #[test]
    fn devices_round_trip_without_the_pending_code() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("remote/devices.json");
        let mut p = Pairing::default();
        let code = p.start("x", 0, &mut fixed_rng(5)).unwrap();
        let token = enter(&mut p, &code, 1, &mut fixed_rng(6)).unwrap();
        p.save(&path).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(!text.contains(&token), "the token itself is not written");
        let loaded = Pairing::load(&path).unwrap();
        assert_eq!(loaded.devices(), p.devices());
        assert!(loaded.check(&token).is_some());
    }
}
