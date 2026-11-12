//! LAN discovery of GameUnite hosts over mDNS (`_gameunite._tcp`).

use crate::Info;
use mdns_sd::{ServiceDaemon, ServiceEvent, ServiceInfo};
use std::collections::HashMap;
use std::net::{IpAddr, UdpSocket};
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

/// The address other machines can reach first (no packet is sent).
pub fn local_ip() -> Option<IpAddr> {
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("8.8.8.8:80").ok()?;
    Some(socket.local_addr().ok()?.ip())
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
