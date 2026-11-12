//! Wake-on-LAN packets for a sleeping host (R1 data, used by clients in R2).

use std::net::{IpAddr, SocketAddr, UdpSocket};

/// Port Wake-on-LAN listens on.
pub const WOL_PORT: u16 = 9;
/// 6 × `FF`, then the MAC 16 times.
pub const PACKET_LEN: usize = 102;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum WakeError {
    #[error("a MAC address needs six bytes, like A8:A1:59:15:9F:2D")]
    BadMac,
    #[error("sending the magic packet: {0}")]
    Send(String),
}

/// `AA:BB:CC:DD:EE:FF`, `AA-BB-CC-DD-EE-FF` or `AABBCCDDEEFF`.
pub fn parse_mac(mac: &str) -> Result<[u8; 6], WakeError> {
    let hex: String = mac
        .chars()
        .filter(|c| *c != ':' && *c != '-' && *c != ' ')
        .collect();
    if hex.len() != 12 || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(WakeError::BadMac);
    }
    let mut out = [0u8; 6];
    for (i, byte) in out.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).map_err(|_| WakeError::BadMac)?;
    }
    Ok(out)
}

/// The 102-byte magic packet of `mac`.
pub fn magic_packet(mac: &str) -> Result<[u8; PACKET_LEN], WakeError> {
    let bytes = parse_mac(mac)?;
    let mut packet = [0u8; PACKET_LEN];
    packet[..6].fill(0xFF);
    for chunk in packet[6..].chunks_mut(6) {
        chunk.copy_from_slice(&bytes);
    }
    Ok(packet)
}

/// Sends the packet to every target on UDP 9 (broadcast and the host's last address).
pub fn send(mac: &str, targets: &[IpAddr]) -> Result<(), WakeError> {
    let packet = magic_packet(mac)?;
    let socket = UdpSocket::bind("0.0.0.0:0").map_err(|e| WakeError::Send(e.to_string()))?;
    socket
        .set_broadcast(true)
        .map_err(|e| WakeError::Send(e.to_string()))?;
    for target in targets {
        socket
            .send_to(&packet, SocketAddr::new(*target, WOL_PORT))
            .map_err(|e| WakeError::Send(e.to_string()))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_packet_is_six_ff_then_the_mac_sixteen_times() {
        let packet = magic_packet("A8:A1:59:15:9F:2D").unwrap();
        assert_eq!(packet.len(), 102);
        assert_eq!(&packet[..6], &[0xFF; 6]);
        let mac = [0xA8, 0xA1, 0x59, 0x15, 0x9F, 0x2D];
        for chunk in packet[6..].chunks(6) {
            assert_eq!(chunk, mac);
        }
        assert_eq!(packet[6..].chunks(6).count(), 16);
    }

    #[test]
    fn mac_forms_are_accepted_and_bad_ones_refused() {
        let expected = [0xA8, 0xA1, 0x59, 0x15, 0x9F, 0x2D];
        assert_eq!(parse_mac("A8:A1:59:15:9F:2D").unwrap(), expected);
        assert_eq!(parse_mac("a8-a1-59-15-9f-2d").unwrap(), expected);
        assert_eq!(parse_mac("A8A159159F2D").unwrap(), expected);
        for bad in ["", "A8:A1:59", "GG:A1:59:15:9F:2D", "A8:A1:59:15:9F:2D:00"] {
            assert_eq!(parse_mac(bad), Err(WakeError::BadMac), "{bad}");
        }
        assert_eq!(magic_packet("nope"), Err(WakeError::BadMac));
    }
}
