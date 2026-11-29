//! LAN discovery of GameUnite hosts over mDNS (`_gameunite._tcp`).

use crate::Info;
use mdns_sd::{ServiceDaemon, ServiceEvent, ServiceInfo};
use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, UdpSocket};
use std::time::{Duration, Instant};

pub const SERVICE: &str = "_gameunite._tcp.local.";

/// A host seen on the network.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoundHost {
    pub id: String,
    pub name: String,
    pub version: String,
    pub fingerprint: String,
    pub host_name: String,
    pub addresses: Vec<IpAddr>,
    pub port: u16,
}

/// The mDNS daemon used to announce this host and to find others.
pub struct Mdns {
    daemon: ServiceDaemon,
}

/// The address a phone or another machine on the same network can reach.
///
/// The default route alone is not enough: with a VPN on, it goes through the tunnel and gives the
/// tunnel's address (`10.2.0.2` on a `utun` interface), which nothing on the home network can
/// reach. So the LAN interfaces are listed and the route's address is kept only when it is one of
/// them (several network cards: the one the system prefers).
pub fn local_ip() -> Option<IpAddr> {
    let route = route_ip();
    let ifaces: Vec<Iface> = if_addrs::get_if_addrs()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|i| match &i.addr {
            if_addrs::IfAddr::V4(a) => Some(Iface {
                name: i.name.clone(),
                ip: a.ip,
                prefix: a.prefixlen,
                p2p: i.is_p2p(),
                up: i.is_oper_up(),
            }),
            if_addrs::IfAddr::V6(_) => None,
        })
        .collect();
    pick_lan_ip(route, &ifaces).or(route)
}

/// The source address of the default route (no packet is sent).
fn route_ip() -> Option<IpAddr> {
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("8.8.8.8:80").ok()?;
    Some(socket.local_addr().ok()?.ip())
}

/// One IPv4 address of a network interface.
#[derive(Debug, Clone)]
struct Iface {
    name: String,
    ip: Ipv4Addr,
    prefix: u8,
    p2p: bool,
    up: bool,
}

/// Interfaces that are never the home network: VPN tunnels, containers, virtual machines.
const VIRTUAL: [&str; 12] = [
    "utun", "tun", "tap", "wg", "ppp", "ipsec", "docker", "br-", "veth", "vmnet", "vboxnet",
    "virbr",
];

fn is_lan(i: &Iface) -> bool {
    let name = i.name.to_ascii_lowercase();
    i.up
        && !i.p2p
        // A /32 (or /31) is a tunnel end, not a network others are on.
        && i.prefix < 31
        && i.ip.is_private()
        && !VIRTUAL.iter().any(|v| name.starts_with(v))
}

/// The home network's address among `ifaces`: the route's own when it is on the LAN, else the
/// most likely home network (192.168/16, then 10/8, then 172.16/12, where Docker lives).
fn pick_lan_ip(route: Option<IpAddr>, ifaces: &[Iface]) -> Option<IpAddr> {
    let lan: Vec<&Iface> = ifaces.iter().filter(|i| is_lan(i)).collect();
    if let Some(r) = route.filter(|r| lan.iter().any(|i| IpAddr::V4(i.ip) == *r)) {
        return Some(r);
    }
    let rank = |ip: &Ipv4Addr| match ip.octets() {
        [192, 168, ..] => 0,
        [10, ..] => 1,
        _ => 2,
    };
    lan.into_iter()
        .min_by_key(|i| rank(&i.ip))
        .map(|i| IpAddr::V4(i.ip))
}

impl Mdns {
    pub fn new() -> anyhow::Result<Self> {
        Ok(Self {
            daemon: ServiceDaemon::new()?,
        })
    }

    /// Publishes `info` on `port`, with the certificate fingerprint clients pin.
    pub fn announce(&self, info: &Info, port: u16, fingerprint: &str) -> anyhow::Result<()> {
        let ip = local_ip().unwrap_or(IpAddr::V4(std::net::Ipv4Addr::LOCALHOST));
        let host = format!("{}.local.", info.id);
        let props = HashMap::from([
            ("id".to_string(), info.id.clone()),
            ("name".to_string(), info.name.clone()),
            ("version".to_string(), info.version.clone()),
            ("fp".to_string(), fingerprint.to_string()),
        ]);
        let service = ServiceInfo::new(SERVICE, &info.name, &host, ip, port, props)?;
        self.daemon.register(service)?;
        Ok(())
    }

    /// Hosts found during `timeout`.
    pub fn browse(&self, timeout: Duration) -> anyhow::Result<Vec<FoundHost>> {
        let receiver = self.daemon.browse(SERVICE)?;
        let deadline = Instant::now() + timeout;
        let mut out = Vec::new();
        while let Some(left) = deadline.checked_duration_since(Instant::now()) {
            match receiver.recv_timeout(left) {
                Ok(ServiceEvent::ServiceResolved(info)) => {
                    let id = info.get_property_val_str("id").unwrap_or_default();
                    if id.is_empty() || out.iter().any(|h: &FoundHost| h.id == id) {
                        continue;
                    }
                    out.push(FoundHost {
                        id: id.to_string(),
                        name: info
                            .get_property_val_str("name")
                            .unwrap_or(info.get_fullname())
                            .to_string(),
                        version: info
                            .get_property_val_str("version")
                            .unwrap_or_default()
                            .to_string(),
                        fingerprint: info
                            .get_property_val_str("fp")
                            .unwrap_or_default()
                            .to_string(),
                        host_name: info.get_hostname().to_string(),
                        addresses: info
                            .get_addresses_v4()
                            .into_iter()
                            .map(IpAddr::V4)
                            .collect(),
                        port: info.get_port(),
                    });
                }
                Ok(_) => {}
                Err(_) => break,
            }
        }
        let _ = self.daemon.stop_browse(SERVICE);
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn iface(name: &str, ip: [u8; 4], prefix: u8, p2p: bool) -> Iface {
        Iface {
            name: name.into(),
            ip: Ipv4Addr::from(ip),
            prefix,
            p2p,
            up: true,
        }
    }

    fn mac_with_vpn() -> Vec<Iface> {
        vec![
            iface("lo0", [127, 0, 0, 1], 8, false),
            iface("en0", [192, 168, 1, 91], 24, false),
            iface("utun5", [10, 8, 0, 4], 32, true),
            iface("utun4", [10, 2, 0, 2], 32, true),
        ]
    }

    #[test]
    fn a_vpn_route_gives_the_wifi_address() {
        let route = Some(IpAddr::V4(Ipv4Addr::new(10, 2, 0, 2)));
        assert_eq!(
            pick_lan_ip(route, &mac_with_vpn()),
            Some(IpAddr::V4(Ipv4Addr::new(192, 168, 1, 91)))
        );
    }

    #[test]
    fn without_a_vpn_the_route_address_is_kept() {
        let mut ifaces = mac_with_vpn();
        ifaces.push(iface("en7", [10, 0, 0, 12], 24, false));
        let route = Some(IpAddr::V4(Ipv4Addr::new(10, 0, 0, 12)));
        assert_eq!(pick_lan_ip(route, &ifaces), route);
    }

    #[test]
    fn tunnels_containers_and_machines_are_not_the_home_network() {
        let ifaces = vec![
            iface("wg0", [10, 66, 0, 2], 24, false),
            iface("docker0", [172, 17, 0, 1], 16, false),
            iface("vboxnet0", [192, 168, 56, 1], 24, false),
            iface("ProtonVPN", [10, 2, 0, 2], 32, false),
            iface("Ethernet", [172, 20, 1, 5], 16, false),
        ];
        assert_eq!(
            pick_lan_ip(None, &ifaces),
            Some(IpAddr::V4(Ipv4Addr::new(172, 20, 1, 5)))
        );
    }

    #[test]
    fn a_down_interface_or_a_public_address_is_skipped() {
        let mut down = iface("en0", [192, 168, 1, 91], 24, false);
        down.up = false;
        let public = iface("en1", [84, 12, 3, 4], 24, false);
        assert_eq!(pick_lan_ip(None, &[down, public]), None);
    }

    /// Multicast is not available on every CI runner: run by hand.
    #[test]
    #[ignore]
    fn announce_and_browse_find_each_other() {
        let info = Info {
            id: "0011223344556677".into(),
            name: "Test host".into(),
            version: "0.1.0".into(),
            platform: "windows".into(),
            macs: vec![],
            moonlight_app: "GameUnite".into(),
        };
        let server = Mdns::new().unwrap();
        server.announce(&info, 47800, "abc").unwrap();
        let client = Mdns::new().unwrap();
        let found = client.browse(Duration::from_secs(3)).unwrap();
        let host = found.iter().find(|h| h.id == info.id).expect("host found");
        assert_eq!(host.port, 47800);
        assert_eq!(host.fingerprint, "abc");
    }
}
