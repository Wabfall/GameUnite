//! Pairing with remote-play hosts and the hosts' libraries on this client (R2).

use crate::credentials::Secrets;
use gu_link::client::LinkClient;
use gu_link::mdns::FoundHost;
use serde::{Deserialize, Serialize};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// A host this client paired with. Its token lives in the credential manager, never here.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PairedHost {
    /// Host id (its certificate fingerprint).
    pub id: String,
    pub name: String,
    /// `ip:port` of its HTTPS server.
    pub addr: String,
    /// Certificate fingerprint pinned at pairing.
    pub fingerprint: String,
    pub macs: Vec<String>,
}

impl PairedHost {
    pub fn socket_addr(&self) -> anyhow::Result<SocketAddr> {
        Ok(self
            .addr
            .parse()
            .map_err(|_| anyhow::anyhow!("invalid host address {}", self.addr))?)
    }
}

/// How a paired host answers the two-second probe.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostState {
    Online,
    Asleep,
}

pub fn hosts_path(dir: &Path) -> PathBuf {
    dir.join("hosts.json")
}

pub fn load_hosts(dir: &Path) -> Vec<PairedHost> {
    std::fs::read_to_string(hosts_path(dir))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

pub fn save_hosts(dir: &Path, hosts: &[PairedHost]) -> anyhow::Result<()> {
    std::fs::create_dir_all(dir)?;
    std::fs::write(hosts_path(dir), serde_json::to_vec_pretty(hosts)?)?;
    Ok(())
}

/// Credential entry of a host's token.
pub fn token_entry(id: &str) -> String {
    format!("remote-{id}")
}

/// The client for a paired host, with its token.
pub fn client_for(host: &PairedHost, secrets: &dyn Secrets) -> anyhow::Result<LinkClient> {
    let token = secrets
        .get(&token_entry(&host.id))
        .ok_or_else(|| anyhow::anyhow!("no token for {}", host.name))?;
    LinkClient::new(host.socket_addr()?, &host.fingerprint, Some(&token))
}

/// A client without a token, for pairing.
pub fn pairing_client(addr: SocketAddr, fingerprint: &str) -> anyhow::Result<LinkClient> {
    LinkClient::new(addr, fingerprint, None)
}

/// Ends pairing with the code shown on the host and stores the host and its token.
pub fn finish_pairing(
    dir: &Path,
    secrets: &dyn Secrets,
    client: &LinkClient,
    addr: SocketAddr,
    fingerprint: &str,
    code: &str,
) -> anyhow::Result<PairedHost> {
    let info = client.info()?;
    let paired = client.finish_pairing(code)?;
    let id = paired
        .device
        .as_ref()
        .map(|d| d.id.clone())
        .unwrap_or_else(|| info.id.clone());
    secrets.set(&token_entry(&id), &paired.token)?;
    let host = PairedHost {
        id: id.clone(),
        name: info.name,
        addr: addr.to_string(),
        fingerprint: fingerprint.to_string(),
        macs: info.macs,
    };
    let mut hosts = load_hosts(dir);
    match hosts.iter_mut().find(|h| h.id == id) {
        Some(existing) => *existing = host.clone(),
        None => hosts.push(host.clone()),
    }
    save_hosts(dir, &hosts)?;
    Ok(host)
}

pub fn forget(dir: &Path, secrets: &dyn Secrets, id: &str) -> anyhow::Result<()> {
    secrets.delete(&token_entry(id))?;
    let mut hosts = load_hosts(dir);
    hosts.retain(|h| h.id != id);
    save_hosts(dir, &hosts)
}

/// Hosts announced on the network that are not paired yet.
pub fn unpaired(found: &[FoundHost], hosts: &[PairedHost]) -> Vec<FoundHost> {
    found
        .iter()
        .filter(|f| !hosts.iter().any(|h| h.id == f.id))
        .cloned()
        .collect()
}

/// Online when `/v1/info` answers within two seconds.
pub fn probe(host: &PairedHost, secrets: &dyn Secrets) -> HostState {
    with_token(host, secrets)
        .and_then(|token| {
            LinkClient::with_timeout(
                host.socket_addr()?,
                &host.fingerprint,
                Some(&token),
                Duration::from_secs(2),
            )
        })
        .ok()
        .and_then(|c| c.info().ok())
        .map(|_| HostState::Online)
        .unwrap_or(HostState::Asleep)
}

fn with_token(host: &PairedHost, secrets: &dyn Secrets) -> anyhow::Result<String> {
    secrets
        .get(&token_entry(&host.id))
        .ok_or_else(|| anyhow::anyhow!("no token for {}", host.name))
}

#[cfg(test)]
mod tests {
    use super::*;
    use gu_link::server::{self, ApiError, HostApi};
    use gu_link::{Info, LibraryItem, PlayRequest, Status};
    use std::net::SocketAddr;
    use std::path::PathBuf;
    use std::sync::{Arc, Mutex};
    use tempfile::TempDir;

    struct FakeHost {
        code: Mutex<Option<String>>,
    }

    impl HostApi for FakeHost {
        fn info(&self) -> Info {
            Info {
                id: "host-1".into(),
                name: "Wabfall-PC".into(),
                version: "0.1.0".into(),
                platform: "windows".into(),
                macs: vec!["AA:BB:CC:DD:EE:FF".into()],
                moonlight_app: "GameUnite".into(),
            }
        }

        fn library(&self) -> Vec<LibraryItem> {
            Vec::new()
        }

        fn image(&self, _game: &str, _kind: &str) -> Option<PathBuf> {
            None
        }

        fn play(&self, _req: PlayRequest) -> Result<(), ApiError> {
            Ok(())
        }

        fn quit(&self) -> Result<(), ApiError> {
            Ok(())
        }

        fn status(&self) -> Status {
            Status::default()
        }

        fn show_code(&self, code: &str, _client: &str) {
            *self.code.lock().unwrap() = Some(code.to_string());
        }
    }

    struct Server {
        handle: server::ServerHandle,
        host: Arc<FakeHost>,
    }

    fn serve(dir: &Path) -> Server {
        let cert = gu_link::cert::ensure(&dir.join("remote"), "test").unwrap();
        let host = Arc::new(FakeHost {
            code: Mutex::new(None),
        });
        let handle = server::start(
            "127.0.0.1:0".parse::<SocketAddr>().unwrap(),
            &cert,
            Arc::new(Mutex::new(gu_link::pairing::Pairing::default())),
            None,
            host.clone(),
        )
        .unwrap();
        Server { handle, host }
    }

    fn paired(
        tmp: &TempDir,
        server: &Server,
    ) -> (PairedHost, LinkClient, crate::credentials::MemSecrets) {
        let addr = server.handle.addr;
        let fp = server.handle.fingerprint.clone();
        let client = pairing_client(addr, &fp).unwrap();
        client.start_pairing("Mac").unwrap();
        let code = server.host.code.lock().unwrap().clone().unwrap();
        let secrets = crate::credentials::MemSecrets::default();
        let host = finish_pairing(&tmp.path().join("remote"), &secrets, &client, addr, &fp, &code)
            .unwrap();
        (host, client, secrets)
    }

    #[test]
    fn pairing_stores_the_host_and_keeps_the_token_out_of_the_json() {
        let tmp = tempfile::tempdir().unwrap();
        let server = serve(tmp.path());
        let secrets = crate::credentials::MemSecrets::default();
        let addr = server.handle.addr;
        let fp = server.handle.fingerprint.clone();
        let client = pairing_client(addr, &fp).unwrap();
        client.start_pairing("Mac").unwrap();
        let code = server.host.code.lock().unwrap().clone().unwrap();
        let host = finish_pairing(
            &tmp.path().join("remote"),
            &secrets,
            &client,
            addr,
            &fp,
            &code,
        )
        .unwrap();
        assert_eq!(host.name, "Wabfall-PC");
        assert_eq!(host.macs, vec!["AA:BB:CC:DD:EE:FF"]);
        let json = std::fs::read_to_string(hosts_path(&tmp.path().join("remote"))).unwrap();
        assert!(!json.contains("token"));
        assert!(!json.contains(&secrets.get(&token_entry(&host.id)).unwrap()));
        assert_eq!(
            load_hosts(&tmp.path().join("remote")),
            vec![host.clone()]
        );
        assert_eq!(probe(&host, &secrets), HostState::Online);
        forget(&tmp.path().join("remote"), &secrets, &host.id).unwrap();
        assert!(load_hosts(&tmp.path().join("remote")).is_empty());
        assert!(secrets.get(&token_entry(&host.id)).is_none());
    }

    #[test]
    fn a_host_that_stopped_answering_is_asleep() {
        let tmp = tempfile::tempdir().unwrap();
        let mut server = serve(tmp.path());
        let (host, _, secrets) = paired(&tmp, &server);
        assert_eq!(probe(&host, &secrets), HostState::Online);
        server.handle.stop();
        assert_eq!(probe(&host, &secrets), HostState::Asleep);
    }

    #[test]
    fn already_paired_hosts_are_not_offered_again() {
        let found = |id: &str| FoundHost {
            id: id.into(),
            name: id.into(),
            version: String::new(),
            fingerprint: String::new(),
            host_name: String::new(),
            addresses: Vec::new(),
            port: 47800,
        };
        let hosts = vec![PairedHost {
            id: "a".into(),
            name: "A".into(),
            addr: "127.0.0.1:47800".into(),
            fingerprint: String::new(),
            macs: Vec::new(),
        }];
        let left = unpaired(&[found("a"), found("b")], &hosts);
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].id, "b");
    }
}
