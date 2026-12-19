//! Wake-on-LAN packets for a sleeping host (R1 data, used by clients in R2).

use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};

/// Port Wake-on-LAN listens on.
pub const WOL_PORT: u16 = 9;
/// The other usual port: some adapters and routers only pass this one.
pub const WOL_PORT_ALT: u16 = 7;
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

/// Where to send the packet for a host last seen at `host`: the host itself (its address may
/// still be known to the router), every device of this network, and every device of the host's
/// network (`192.168.1.255` for `192.168.1.4`), which a VPN or a router may pass on.
pub fn targets(host: IpAddr) -> Vec<IpAddr> {
    let mut out = vec![host, IpAddr::V4(Ipv4Addr::BROADCAST)];
    if let IpAddr::V4(v4) = host {
        if v4.is_private() {
            let [a, b, c, _] = v4.octets();
            let subnet = IpAddr::V4(Ipv4Addr::new(a, b, c, 255));
            if subnet != host {
                out.push(subnet);
            }
        }
    }
    out
}

/// Sends the packet to every target on UDP 9 and 7. One target failing (a network that is not
/// there) does not stop the others; it is an error only when nothing could be sent.
pub fn send(mac: &str, targets: &[IpAddr]) -> Result<(), WakeError> {
    let packet = magic_packet(mac)?;
    let socket = UdpSocket::bind("0.0.0.0:0").map_err(|e| WakeError::Send(e.to_string()))?;
    socket
        .set_broadcast(true)
        .map_err(|e| WakeError::Send(e.to_string()))?;
    let mut sent = false;
    let mut last_error = None;
    for target in targets {
        for port in [WOL_PORT, WOL_PORT_ALT] {
            match socket.send_to(&packet, SocketAddr::new(*target, port)) {
                Ok(_) => sent = true,
                Err(e) => last_error = Some(e.to_string()),
            }
        }
    }
    match (sent, last_error) {
        (false, Some(e)) => Err(WakeError::Send(e)),
        _ => Ok(()),
    }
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

    #[test]
    fn the_host_this_network_and_the_host_network_are_targets() {
        let host: IpAddr = "192.168.1.4".parse().unwrap();
        assert_eq!(
            targets(host),
            vec![
                host,
                IpAddr::V4(Ipv4Addr::BROADCAST),
                "192.168.1.255".parse::<IpAddr>().unwrap()
            ]
        );
        let public: IpAddr = "203.0.113.7".parse().unwrap();
        assert_eq!(
            targets(public),
            vec![public, IpAddr::V4(Ipv4Addr::BROADCAST)]
        );
    }
}
