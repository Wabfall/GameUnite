//! Which network this device is on, as seen from a paired host: a host that does not answer may
//! be asleep, or this device may be somewhere else, where no magic packet reaches it.
//!
//! The networks where a host answered are remembered. Two houses often use the same addresses
//! (`192.168.1.x`), so a network is known by its router, not by its addresses alone.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::ErrorKind;
use std::net::{IpAddr, Ipv4Addr, UdpSocket};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// Networks remembered for one host; the oldest leaves first.
const MAX_SEEN: usize = 12;

/// What tells one router from another, the surest first. Two houses may share the last two.
const KINDS: [&str; 4] = ["mac:", "gw6:", "gw4:", "domain:"];

/// What this device knows of the network it reaches a host through.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Surroundings {
    /// `mac:…`, `gw6:…` (IPv6 router), `gw4:…` (IPv4 router), `domain:…`.
    pub routers: Vec<String>,
    /// The way to the host is a VPN.
    pub tunnel: bool,
}

/// Reads the [`Surroundings`] of the way to a host (first address) from this device (second).
pub type Look = Arc<dyn Fn(IpAddr, IpAddr) -> Surroundings + Send + Sync>;

/// A network where a host answered.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Seen {
    /// The three first numbers of this device's address there.
    from: String,
    routers: Vec<String>,
}

impl Seen {
    /// Says nothing more than `other`.
    fn within(&self, other: &Seen) -> bool {
        self.from == other.from && self.routers.iter().all(|r| other.routers.contains(r))
    }

    /// The same router, as far as both say: the surest thing they have in common decides.
    fn same_router(&self, other: &Seen) -> bool {
        let of = |seen: &Seen, kind: &str| -> Vec<String> {
            let mine = seen.routers.iter().filter(|r| r.starts_with(kind));
            mine.cloned().collect()
        };
        for kind in KINDS {
            let (a, b) = (of(self, kind), of(other, kind));
            if a.is_empty() || b.is_empty() {
                continue;
            }
            let shared = a.iter().any(|r| b.contains(r));
            let sure = matches!(kind, "mac:" | "gw6:");
            if sure || !shared {
                return shared;
            }
        }
        true
    }
}

/// This device's address on the way to a host.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Source {
    At(IpAddr),
    /// No network at all.
    Offline,
    Unknown,
}

/// Asks the system which address it would use; nothing is sent.
fn source(host: IpAddr) -> Source {
    let any = match host {
        IpAddr::V4(_) => "0.0.0.0:0",
        IpAddr::V6(_) => "[::]:0",
    };
    let asked = UdpSocket::bind(any).and_then(|socket| {
        socket.connect((host, 9))?;
        socket.local_addr()
    });
    match asked {
        Ok(addr) if !addr.ip().is_unspecified() => Source::At(addr.ip()),
        Err(e) if e.kind() == ErrorKind::NetworkUnreachable => Source::Offline,
        _ => Source::Unknown,
    }
}

fn subnet(ip: IpAddr) -> Option<String> {
    match ip {
        IpAddr::V4(v4) => {
            let [a, b, c, _] = v4.octets();
            Some(format!("{a}.{b}.{c}"))
        }
        IpAddr::V6(_) => None,
    }
}

/// An address only its own network, or a VPN to it, leads to.
fn is_local(ip: IpAddr) -> bool {
    let shared = |v4: Ipv4Addr| v4.octets()[0] == 100 && (64..128).contains(&v4.octets()[1]);
    matches!(ip, IpAddr::V4(v4) if v4.is_private() || shared(v4))
}

/// True only when it is sure enough: this device is not where `host` ever answered.
fn elsewhere(host: IpAddr, source: Source, around: &Surroundings, seen: &[Seen]) -> bool {
    let from = match source {
        Source::Offline => return true,
        Source::Unknown => return false,
        Source::At(ip) => subnet(ip),
    };
    let (Some(from), Some(house)) = (from, subnet(host)) else {
        return false;
    };
    if !is_local(host) || seen.is_empty() {
        return false;
    }
    let here = Seen {
        from,
        routers: around.routers.clone(),
    };
    let known: Vec<&Seen> = seen.iter().filter(|s| s.from == here.from).collect();
    if known.is_empty() {
        // Never used until now: a new VPN, or the house itself, only ever reached through one.
        return !around.tunnel && here.from != house;
    }
    !around.tunnel && !known.iter().any(|s| s.same_router(&here))
}

/// The networks where the paired hosts answered, kept next to them.
#[derive(Clone)]
pub struct Networks {
    path: PathBuf,
    look: Look,
}

/// Several hosts are asked at once.
static FILE: Mutex<()> = Mutex::new(());

impl Networks {
    /// `dir`: the folder of the paired hosts.
    pub fn new(dir: &Path, look: Look) -> Self {
        Self {
            path: dir.join("networks.json"),
            look,
        }
    }

    /// As this computer sees its networks.
    pub fn of_this_computer(dir: &Path) -> Self {
        Self::new(dir, Arc::new(surroundings))
    }

    fn load(&self) -> BTreeMap<String, Vec<Seen>> {
        std::fs::read_to_string(&self.path)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    /// The host `id` answered: this network leads to it.
    pub fn answered(&self, id: &str, host: IpAddr) {
        let Source::At(ip) = source(host) else {
            return;
        };
        let Some(from) = subnet(ip).filter(|_| is_local(host)) else {
            return;
        };
        let around = (self.look)(host, ip);
        // Without its router, the network of any house with the same addresses would do.
        if around.routers.is_empty() && !around.tunnel {
            return;
        }
        self.remember(
            id,
            Seen {
                from,
                routers: if around.tunnel {
                    Vec::new()
                } else {
                    around.routers
                },
            },
        );
    }

    fn remember(&self, id: &str, here: Seen) {
        let _file = FILE.lock().unwrap_or_else(|e| e.into_inner());
        let mut all = self.load();
        let seen = all.entry(id.to_string()).or_default();
        if seen.iter().any(|s| here.within(s)) {
            return;
        }
        seen.retain(|s| !s.within(&here));
        seen.push(here);
        let extra = seen.len().saturating_sub(MAX_SEEN);
        seen.drain(..extra);
        self.save(&all);
    }

    pub fn forget(&self, id: &str) {
        let _file = FILE.lock().unwrap_or_else(|e| e.into_inner());
        let mut all = self.load();
        if all.remove(id).is_some() {
            self.save(&all);
        }
    }

    fn save(&self, all: &BTreeMap<String, Vec<Seen>>) {
        let written = serde_json::to_vec_pretty(all)
            .map_err(anyhow::Error::from)
            .and_then(|json| Ok(std::fs::write(&self.path, json)?));
        if let Err(e) = written {
            tracing::warn!("remembering the network of a host: {e:#}");
        }
    }

    /// The host `id` does not answer, and this device is not on a network that leads to it.
    pub fn elsewhere(&self, id: &str, host: IpAddr) -> bool {
        let source = source(host);
        let around = match source {
            Source::At(ip) => (self.look)(host, ip),
            _ => Surroundings::default(),
        };
        let seen = self.load().remove(id).unwrap_or_default();
        elsewhere(host, source, &around, &seen)
    }
}

/// `a8:a1:59:5:9f:2d` → `mac:A8:A1:59:05:9F:2D`; nothing for an empty or unfinished one.
#[cfg_attr(not(any(unix, windows, test)), allow(dead_code))]
fn mac_token(text: &str) -> Option<String> {
    let bytes: Vec<u8> = text
        .split([':', '-'])
        .map(|b| u8::from_str_radix(b, 16))
        .collect::<Result<_, _>>()
        .ok()?;
    if bytes.len() != 6 || bytes.iter().all(|b| *b == 0) {
        return None;
    }
    let hex: Vec<String> = bytes.iter().map(|b| format!("{b:02X}")).collect();
    Some(format!("mac:{}", hex.join(":")))
}

/// An interface of a VPN, by the names macOS and Linux give them.
#[cfg_attr(
    not(any(target_os = "macos", target_os = "linux", test)),
    allow(dead_code)
)]
fn is_tunnel(interface: &str) -> bool {
    ["utun", "ipsec", "ppp", "tun", "tap", "wg", "tailscale"]
        .iter()
        .any(|p| interface.starts_with(p))
}

/// The value of a `  gateway: 192.168.1.1` line of macOS's `route get`.
#[cfg_attr(not(any(target_os = "macos", test)), allow(dead_code))]
fn route_field(text: &str, field: &str) -> Option<String> {
    text.lines().find_map(|line| {
        let (name, value) = line.split_once(':')?;
        (name.trim() == field).then(|| value.trim().to_string())
    })
}

/// The router of `interface` in what macOS's `scutil` shows of the network services: its address,
/// and its hardware address as the system resolved it. `arp` says it too, but not to every app.
#[cfg_attr(not(any(target_os = "macos", test)), allow(dead_code))]
fn scutil_router(text: &str, interface: &str) -> Vec<String> {
    let field = |service: &str, name: &str| {
        service.lines().find_map(|line| {
            let (key, value) = line.split_once(" : ")?;
            (key.trim() == name).then(|| value.trim().to_string())
        })
    };
    // Each service starts on a line of its own; what it nests is indented.
    let Some(service) = text
        .split("\n<dictionary>")
        .find(|s| field(s, "InterfaceName").as_deref() == Some(interface))
    else {
        return Vec::new();
    };
    let mac = field(service, "ARPResolvedHardwareAddress").and_then(|m| mac_token(&m));
    let router = field(service, "Router").map(|r| format!("gw4:{r}"));
    mac.into_iter().chain(router).collect()
}

#[cfg(target_os = "macos")]
fn surroundings(host: IpAddr, _source: IpAddr) -> Surroundings {
    let route = std::process::Command::new("/sbin/route")
        .args(["-n", "get", &host.to_string()])
        .output()
        .map(|out| String::from_utf8_lossy(&out.stdout).into_owned());
    let Some(interface) = route.ok().and_then(|t| route_field(&t, "interface")) else {
        return Surroundings::default();
    };
    if is_tunnel(&interface) {
        return Surroundings {
            tunnel: true,
            ..Surroundings::default()
        };
    }
    let services: String = scutil("list State:/Network/Service/.*/IPv4\n")
        .lines()
        .filter_map(|line| line.split_once(" = "))
        .map(|(_, key)| format!("show {}\n", key.trim()))
        .collect();
    Surroundings {
        routers: scutil_router(&format!("\n{}", scutil(&services)), &interface),
        tunnel: false,
    }
}

/// What macOS's network configuration answers to these commands; nothing when it cannot.
#[cfg(target_os = "macos")]
fn scutil(commands: &str) -> String {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let run = || -> std::io::Result<String> {
        let mut child = Command::new("/usr/sbin/scutil")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        if let Some(mut stdin) = child.stdin.take() {
            stdin.write_all(commands.as_bytes())?;
        }
        let out = child.wait_with_output()?;
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    };
    run().unwrap_or_default()
}

/// The interface towards `host` and its router, from Linux's `/proc/net/route`.
#[cfg_attr(not(any(target_os = "linux", test)), allow(dead_code))]
fn linux_route(table: &str, host: Ipv4Addr) -> Option<(String, Option<Ipv4Addr>)> {
    // Addresses are written as the memory of a little-endian machine.
    let addr = |hex: &str| {
        Some(Ipv4Addr::from(
            u32::from_str_radix(hex, 16).ok()?.to_le_bytes(),
        ))
    };
    let routes: Vec<(String, Ipv4Addr, Ipv4Addr, Ipv4Addr)> = table
        .lines()
        .skip(1)
        .filter_map(|line| {
            let f: Vec<&str> = line.split_whitespace().collect();
            Some((
                f.first()?.to_string(),
                addr(f.get(1)?)?,
                addr(f.get(2)?)?,
                addr(f.get(7)?)?,
            ))
        })
        .collect();
    let host = u32::from(host);
    let (interface, ..) = routes
        .iter()
        .filter(|(_, to, _, mask)| host & u32::from(*mask) == u32::from(*to))
        .max_by_key(|(_, _, _, mask)| u32::from(*mask))?;
    let router = routes
        .iter()
        .find(|(i, to, _, _)| i == interface && to.is_unspecified())
        .map(|(_, _, gateway, _)| *gateway)
        .filter(|g| !g.is_unspecified());
    Some((interface.clone(), router))
}

/// The hardware address of `ip` in Linux's `/proc/net/arp`.
#[cfg_attr(not(any(target_os = "linux", test)), allow(dead_code))]
fn linux_mac(table: &str, ip: Ipv4Addr) -> Option<String> {
    let ip = ip.to_string();
    table.lines().skip(1).find_map(|line| {
        let f: Vec<&str> = line.split_whitespace().collect();
        (f.first() == Some(&ip.as_str())).then(|| mac_token(f.get(3)?))?
    })
}

#[cfg(target_os = "linux")]
fn surroundings(host: IpAddr, _source: IpAddr) -> Surroundings {
    let IpAddr::V4(host) = host else {
        return Surroundings::default();
    };
    let read = |path: &str| std::fs::read_to_string(path).unwrap_or_default();
    let Some((interface, router)) = linux_route(&read("/proc/net/route"), host) else {
        return Surroundings::default();
    };
    let mut routers = Vec::new();
    if let Some(router) = router {
        routers.extend(linux_mac(&read("/proc/net/arp"), router));
        routers.push(format!("gw4:{router}"));
    }
    Surroundings {
        routers,
        tunnel: is_tunnel(&interface),
    }
}

#[cfg(windows)]
fn surroundings(_host: IpAddr, source: IpAddr) -> Surroundings {
    use windows::Win32::NetworkManagement::IpHelper::{
        GetAdaptersAddresses, SendARP, GAA_FLAG_INCLUDE_GATEWAYS, GAA_FLAG_SKIP_ANYCAST,
        GAA_FLAG_SKIP_DNS_SERVER, GAA_FLAG_SKIP_MULTICAST, IF_TYPE_PPP, IF_TYPE_PROP_VIRTUAL,
        IF_TYPE_TUNNEL, IP_ADAPTER_ADDRESSES_LH,
    };
    use windows::Win32::Networking::WinSock::{AF_INET, SOCKADDR, SOCKADDR_IN};

    const ERROR_BUFFER_OVERFLOW: u32 = 111;
    let v4 = |address: *const SOCKADDR| -> Option<Ipv4Addr> {
        if address.is_null() || unsafe { (*address).sa_family } != AF_INET {
            return None;
        }
        let address = unsafe { &*(address as *const SOCKADDR_IN) };
        Some(Ipv4Addr::from(
            unsafe { address.sin_addr.S_un.S_addr }.to_ne_bytes(),
        ))
    };
    let flags = GAA_FLAG_INCLUDE_GATEWAYS
        | GAA_FLAG_SKIP_ANYCAST
        | GAA_FLAG_SKIP_MULTICAST
        | GAA_FLAG_SKIP_DNS_SERVER;
    let family = AF_INET.0 as u32;
    let mut size = 0u32;
    let first = unsafe { GetAdaptersAddresses(family, flags, None, None, &mut size) };
    if first != ERROR_BUFFER_OVERFLOW || size == 0 {
        return Surroundings::default();
    }
    let mut buffer = vec![0u64; (size as usize).div_ceil(8)];
    let list = buffer.as_mut_ptr() as *mut IP_ADAPTER_ADDRESSES_LH;
    if unsafe { GetAdaptersAddresses(family, flags, None, Some(list), &mut size) } != 0 {
        return Surroundings::default();
    }
    let mut current = list as *const IP_ADAPTER_ADDRESSES_LH;
    while !current.is_null() {
        let adapter = unsafe { &*current };
        current = adapter.Next;
        let mut address = adapter.FirstUnicastAddress;
        let mut ours = false;
        while !address.is_null() {
            let a = unsafe { &*address };
            ours |= v4(a.Address.lpSockaddr).map(IpAddr::V4) == Some(source);
            address = a.Next;
        }
        if !ours {
            continue;
        }
        let mut routers = Vec::new();
        let mut gateway = adapter.FirstGatewayAddress;
        while !gateway.is_null() {
            let g = unsafe { &*gateway };
            if let Some(ip) = v4(g.Address.lpSockaddr) {
                let mut mac = [0u8; 8];
                let mut len = mac.len() as u32;
                let to = u32::from_ne_bytes(ip.octets());
                let asked = unsafe { SendARP(to, 0, mac.as_mut_ptr().cast(), &mut len) };
                if asked == 0 && len == 6 {
                    let text: Vec<String> = mac[..6].iter().map(|b| format!("{b:02X}")).collect();
                    routers.extend(mac_token(&text.join(":")));
                }
                routers.push(format!("gw4:{ip}"));
            }
            gateway = g.Next;
        }
        return Surroundings {
            routers,
            tunnel: matches!(
                adapter.IfType,
                IF_TYPE_PPP | IF_TYPE_PROP_VIRTUAL | IF_TYPE_TUNNEL
            ),
        };
    }
    Surroundings::default()
}

/// Android asks its own way: `src-tauri` gives the [`Look`].
#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
fn surroundings(_host: IpAddr, _source: IpAddr) -> Surroundings {
    Surroundings::default()
}

#[cfg(test)]
mod tests {
    use super::*;

    const PC: &str = "192.168.1.4";
    const BOX: &str = "mac:02:00:00:00:00:01";
    const OTHER_BOX: &str = "mac:02:00:00:00:00:02";

    fn ip(text: &str) -> IpAddr {
        text.parse().unwrap()
    }

    fn at(text: &str) -> Source {
        Source::At(ip(text))
    }

    fn seen(from: &str, routers: &[&str]) -> Seen {
        Seen {
            from: from.into(),
            routers: routers.iter().map(|r| r.to_string()).collect(),
        }
    }

    fn around(routers: &[&str], tunnel: bool) -> Surroundings {
        Surroundings {
            routers: routers.iter().map(|r| r.to_string()).collect(),
            tunnel,
        }
    }

    /// The owner's case: both boxes give 192.168.1.x and are 192.168.1.1.
    #[test]
    fn another_house_with_the_same_addresses_is_elsewhere() {
        let home = [seen("192.168.1", &[BOX, "gw4:192.168.1.1"])];
        let there = around(&[OTHER_BOX, "gw4:192.168.1.1"], false);
        assert!(elsewhere(ip(PC), at("192.168.1.23"), &there, &home));
        let here = around(&[BOX, "gw4:192.168.1.1"], false);
        assert!(!elsewhere(ip(PC), at("192.168.1.57"), &here, &home));
    }

    #[test]
    fn android_tells_two_boxes_apart_by_what_it_knows_of_them() {
        let home = [seen(
            "192.168.1",
            &["gw6:fe80::1111", "gw4:192.168.1.1", "domain:home"],
        )];
        let away = |routers: &[&str]| {
            elsewhere(ip(PC), at("192.168.1.23"), &around(routers, false), &home)
        };
        assert!(away(&["gw6:fe80::2222", "gw4:192.168.1.1", "domain:home"]));
        assert!(!away(&["gw6:fe80::1111", "gw4:192.168.1.254"]));
        // IPv6 comes a moment after the Wi-Fi: the rest decides.
        assert!(!away(&["gw4:192.168.1.1", "domain:home"]));
        assert!(away(&["gw4:192.168.1.1", "domain:lan"]));
        assert!(away(&["gw4:192.168.1.254"]));
        // Nothing known: not a reason to say so.
        assert!(!away(&[]));
    }

    #[test]
    fn mobile_data_is_elsewhere_and_the_vpn_is_not() {
        let known = [seen("192.168.1", &[BOX]), seen("10.8.0", &[])];
        let data = around(&[], false);
        assert!(elsewhere(ip(PC), at("10.133.7.9"), &data, &known));
        let vpn = around(&[], true);
        assert!(!elsewhere(ip(PC), at("10.8.0.2"), &vpn, &known));
        // Used for the first time, with the PC asleep.
        assert!(!elsewhere(ip(PC), at("10.9.0.2"), &vpn, &known));
    }

    #[test]
    fn a_house_only_reached_by_vpn_until_now_is_not_elsewhere() {
        let known = [seen("10.8.0", &[])];
        let lan = around(&[BOX], false);
        assert!(!elsewhere(ip(PC), at("192.168.1.23"), &lan, &known));
        assert!(elsewhere(ip(PC), at("192.168.0.23"), &lan, &known));
    }

    #[test]
    fn nothing_is_said_without_a_memory_but_no_network_is_sure() {
        let lan = around(&[BOX], false);
        assert!(!elsewhere(ip(PC), at("10.133.7.9"), &lan, &[]));
        assert!(!elsewhere(ip(PC), Source::Unknown, &lan, &[]));
        assert!(elsewhere(ip(PC), Source::Offline, &lan, &[]));
        // A public address is reached from everywhere.
        let known = [seen("192.168.1", &[BOX])];
        assert!(!elsewhere(ip("203.0.113.7"), at("10.0.0.2"), &lan, &known));
    }

    #[test]
    fn a_network_is_remembered_once_and_the_fuller_view_of_it_is_kept() {
        let tmp = tempfile::tempdir().unwrap();
        let networks = Networks::new(tmp.path(), Arc::new(|_, _| Surroundings::default()));
        networks.remember("pc", seen("192.168.1", &["gw4:192.168.1.1"]));
        networks.remember("pc", seen("192.168.1", &[BOX, "gw4:192.168.1.1"]));
        networks.remember("pc", seen("192.168.1", &["gw4:192.168.1.1"]));
        let all = networks.load();
        assert_eq!(all["pc"], [seen("192.168.1", &[BOX, "gw4:192.168.1.1"])]);
        for i in 0..20 {
            networks.remember("pc", seen(&format!("10.0.{i}"), &[]));
        }
        assert_eq!(networks.load()["pc"].len(), MAX_SEEN);
        networks.forget("pc");
        assert!(networks.load().is_empty());
    }

    #[test]
    fn a_mac_reads_its_router() {
        let route = "   route to: 192.168.1.4\ndestination: 192.168.1.4\n  interface: en0\n";
        assert_eq!(route_field(route, "interface").as_deref(), Some("en0"));
        let services = "\n<dictionary> {\n  InterfaceName : utun4\n  Router : 10.8.0.1\n}\n\
            <dictionary> {\n  ARPResolvedHardwareAddress : 2:0:0:0:0:1\n  \
            Addresses : <array> {\n    0 : 192.168.1.23\n  }\n  InterfaceName : en0\n  \
            NetworkSignature : IPv4.Router=192.168.1.1\n  Router : 192.168.1.1\n}\n";
        assert_eq!(scutil_router(services, "en0"), [BOX, "gw4:192.168.1.1"]);
        assert_eq!(scutil_router(services, "en7"), Vec::<String>::new());
        assert!(is_tunnel("utun4") && !is_tunnel("en0"));
    }

    #[test]
    fn a_linux_reads_its_router() {
        let table =
            "Iface\tDestination\tGateway\tFlags\tRefCnt\tUse\tMetric\tMask\tMTU\tWindow\tIRTT\n\
            wlan0\t00000000\t0101A8C0\t0003\t0\t0\t600\t00000000\t0\t0\t0\n\
            wlan0\t0001A8C0\t00000000\t0001\t0\t0\t600\t00FFFFFF\t0\t0\t0\n\
            wg0\t0005A8C0\t00000000\t0001\t0\t0\t0\t00FFFFFF\t0\t0\t0\n";
        let router = Some("192.168.1.1".parse().unwrap());
        assert_eq!(
            linux_route(table, PC.parse().unwrap()),
            Some(("wlan0".into(), router))
        );
        assert_eq!(
            linux_route(table, "192.168.5.2".parse().unwrap()),
            Some(("wg0".into(), None))
        );
        let arp =
            "IP address       HW type     Flags       HW address            Mask     Device\n\
            192.168.1.1      0x1         0x2         02:00:00:00:00:01     *        wlan0\n\
            192.168.1.9      0x1         0x0         00:00:00:00:00:00     *        wlan0\n";
        assert_eq!(
            linux_mac(arp, "192.168.1.1".parse().unwrap()).as_deref(),
            Some(BOX)
        );
        assert_eq!(linux_mac(arp, "192.168.1.9".parse().unwrap()), None);
    }

    /// The real reading, on whatever computer runs the tests.
    #[test]
    fn this_computer_can_be_asked() {
        let tmp = tempfile::tempdir().unwrap();
        let networks = Networks::of_this_computer(tmp.path());
        let host = ip("127.0.0.1");
        networks.answered("pc", host);
        assert!(!networks.elsewhere("pc", host));
        assert!(!tmp.path().join("networks.json").exists(), "not a network");
    }
}
