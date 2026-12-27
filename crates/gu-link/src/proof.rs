//! The proof that a device and a host know the same pairing code, without sending it.
//!
//! Pairing is the one moment when a device trusts a certificate it has never seen. A computer
//! of the network that answers in the host's place would receive the code, hand it on and keep
//! the token. So the code stays where it is shown and typed: SPAKE2 turns it into a key that
//! both sides share only when they have the same code **and** the same certificate in mind. A
//! computer in the middle gets one guess in a million per attempt, and nothing to try at home.
//!
//! 1. Both make a message from the code ([`Exchange::device`], [`Exchange::host`]) and send it.
//! 2. Each works out the key, and from it one proof per side ([`Proofs`]).
//! 3. The device sends its own first; the host checks it, then answers with the token and its
//!    own, which the device checks before it keeps anything.

use sha2::{Digest, Sha256};
use spake2::{Ed25519Group, Identity, Password, Spake2};

/// One side's half of an exchange.
pub struct Exchange {
    half: Spake2<Ed25519Group>,
    fingerprint: String,
}

/// How a side begins, by its role in SPAKE2.
type Start = fn(&Password, &Identity, &Identity) -> (Spake2<Ed25519Group>, Vec<u8>);

/// What each side sends to show that it has the key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Proofs {
    pub device: String,
    pub host: String,
}

impl Exchange {
    /// The device's half and the message for the host. `fingerprint` is the one of the
    /// certificate the device sees.
    pub fn device(code: &str, fingerprint: &str) -> (Self, String) {
        Self::new(code, fingerprint, Spake2::<Ed25519Group>::start_a)
    }

    /// The host's half and the message for the device. `fingerprint` is its own certificate's.
    pub fn host(code: &str, fingerprint: &str) -> (Self, String) {
        Self::new(code, fingerprint, Spake2::<Ed25519Group>::start_b)
    }

    fn new(code: &str, fingerprint: &str, start: Start) -> (Self, String) {
        let fingerprint = fingerprint.trim().to_ascii_lowercase();
        let (half, message) = start(
            &Password::new(code.trim()),
            &Identity::new(b"gameunite device"),
            &Identity::new(format!("gameunite host {fingerprint}").as_bytes()),
        );
        let exchange = Self { half, fingerprint };
        (exchange, hex::encode(message))
    }

    /// The proofs, once the other side's message is here. `None`: that message is not one. A
    /// wrong code does not show yet: the proofs differ.
    pub fn finish(self, message: &str) -> Option<Proofs> {
        let key = self.half.finish(&hex::decode(message).ok()?).ok()?;
        let proof = |side: &str| {
            let mut hash = Sha256::new();
            hash.update(format!("gameunite pairing, {side}\0{}\0", self.fingerprint));
            hash.update(&key);
            hex::encode(hash.finalize())
        };
        Some(Proofs {
            device: proof("device"),
            host: proof("host"),
        })
    }
}

/// Compares without returning early, so the time does not reveal how much matched.
pub fn constant_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b) {
        diff |= x ^ y;
    }
    diff == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exchange(device: (&str, &str), host: (&str, &str)) -> (Proofs, Proofs) {
        let (d, to_host) = Exchange::device(device.0, device.1);
        let (h, to_device) = Exchange::host(host.0, host.1);
        (d.finish(&to_device).unwrap(), h.finish(&to_host).unwrap())
    }

    #[test]
    fn the_same_code_and_certificate_give_the_same_proofs() {
        let (device, host) = exchange((" 482913", "AB12"), ("482913", "ab12"));
        assert_eq!(device, host);
        assert_ne!(device.device, device.host, "one side's is not the other's");
    }

    #[test]
    fn another_code_or_another_certificate_gives_other_proofs() {
        let (device, host) = exchange(("482913", "ab12"), ("482914", "ab12"));
        assert_ne!(device.device, host.device);
        // The right code, typed on a device that sees the certificate of a computer in between.
        let (device, host) = exchange(("482913", "cd34"), ("482913", "ab12"));
        assert_ne!(device.device, host.device);
        assert_ne!(device.host, host.host);
    }

    #[test]
    fn the_messages_do_not_show_the_code_and_never_repeat() {
        let (_, first) = Exchange::device("482913", "ab12");
        let (_, second) = Exchange::device("482913", "ab12");
        assert_ne!(first, second);
        assert!(!first.contains(&hex::encode("482913")));
    }

    #[test]
    fn a_message_that_is_not_one_is_refused() {
        for bad in ["", "zz", "00", &"ff".repeat(33)] {
            let (d, _) = Exchange::device("482913", "ab12");
            assert_eq!(d.finish(bad), None, "{bad}");
        }
        // Its own message sent back.
        let (d, sent) = Exchange::device("482913", "ab12");
        assert_eq!(d.finish(&sent), None);
    }
}
