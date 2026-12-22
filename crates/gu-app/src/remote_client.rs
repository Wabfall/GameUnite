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
        self.addr
            .parse()
            .map_err(|_| anyhow::anyhow!("invalid host address {}", self.addr))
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
    client_for_timeout(host, secrets, Duration::from_secs(10))
}

pub fn client_for_timeout(
    host: &PairedHost,
    secrets: &dyn Secrets,
    timeout: Duration,
) -> anyhow::Result<LinkClient> {
    let token = secrets
        .get(&token_entry(&host.id))
        .ok_or_else(|| anyhow::anyhow!("no token for {}", host.name))?;
    LinkClient::with_timeout(
        host.socket_addr()?,
        &host.fingerprint,
        Some(&token),
        timeout,
    )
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

/// What one host brought to the library.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostSync {
    pub host: String,
    pub report: gu_library::RemoteReport,
    /// The host did not answer; its rows are left as they are.
    pub error: Option<String>,
}

/// Imports the games of every reachable host. An unreachable host changes nothing.
pub fn sync_hosts(
    lib: &mut gu_library::Library,
    media_dir: &Path,
    hosts: &[PairedHost],
    secrets: &dyn Secrets,
    now: i64,
) -> Vec<HostSync> {
    hosts
        .iter()
        .map(|host| match sync_one(lib, media_dir, host, secrets, now) {
            Ok(report) => HostSync {
                host: host.name.clone(),
                report,
                error: None,
            },
            Err(e) => {
                tracing::warn!("remote library of {}: {e:#}", host.name);
                HostSync {
                    host: host.name.clone(),
                    report: gu_library::RemoteReport::default(),
                    error: Some(format!("{e:#}")),
                }
            }
        })
        .collect()
}

/// One host's download queue, or why it could not be fetched.
#[derive(Debug, Clone, PartialEq)]
pub struct HostDownloads {
    pub host: PairedHost,
    pub downloads: Option<gu_link::DownloadsView>,
    pub error: Option<String>,
}

/// The download queue of every paired host; an unreachable one is reported, never retried.
pub fn downloads(hosts: &[PairedHost], secrets: &dyn Secrets) -> Vec<HostDownloads> {
    hosts
        .iter()
        .map(|host| match downloads_one(host, secrets) {
            Ok(view) => HostDownloads {
                host: host.clone(),
                downloads: Some(view),
                error: None,
            },
            Err(e) => {
                tracing::warn!("downloads of {}: {e:#}", host.name);
                HostDownloads {
                    host: host.clone(),
                    downloads: None,
                    error: Some(format!("{e:#}")),
                }
            }
        })
        .collect()
}

fn downloads_one(
    host: &PairedHost,
    secrets: &dyn Secrets,
) -> anyhow::Result<gu_link::DownloadsView> {
    client_for_timeout(host, secrets, Duration::from_secs(2))?.downloads()
}

/// Asks a host to install one of the games it shares.
pub fn install(host: &PairedHost, secrets: &dyn Secrets, game: &str) -> anyhow::Result<()> {
    client_for(host, secrets)?.install(game)
}

fn sync_one(
    lib: &mut gu_library::Library,
    media_dir: &Path,
    host: &PairedHost,
    secrets: &dyn Secrets,
    now: i64,
) -> anyhow::Result<gu_library::RemoteReport> {
    let client = client_for_timeout(host, secrets, Duration::from_secs(2))?;
    let items = client.library()?;
    let dir = media_dir.join("remote").join(safe_id(&host.id));
    std::fs::create_dir_all(&dir)?;
    let mut games = Vec::with_capacity(items.len());
    for item in items {
        let mut media = Vec::new();
        for (kind, _) in &item.images {
            if let Ok(bytes) = client.image(&item.id, kind) {
                let path = dir.join(format!(
                    "{}-{}.{}",
                    safe_id(&item.id),
                    safe_id(kind),
                    image_extension(&bytes)
                ));
                if std::fs::write(&path, &bytes).is_ok() {
                    if let Some(k) = gu_core::MediaKind::parse(kind) {
                        media.push((k, path));
                    }
                }
            }
        }
        games.push(gu_library::RemoteGame {
            host_id: host.id.clone(),
            game_id: item.id,
            system_name: item.system.to_uppercase(),
            system: item.system,
            name: item.name,
            key: item.key,
            installed: item.installed,
            playtime_s: item.playtime_s,
            last_played: item.last_played,
            players_max: item.players_max,
            genre: item.genre,
            year: item.year,
            description: item.description,
            media,
        });
    }
    Ok(lib.sync_remote(&host.id, &games, now)?)
}

fn safe_id(id: &str) -> String {
    id.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

fn image_extension(bytes: &[u8]) -> &'static str {
    if bytes.starts_with(b"\x89PNG") {
        "png"
    } else if bytes.starts_with(b"\xFF\xD8") {
        "jpg"
    } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        "webp"
    } else {
        "img"
    }
}

/// How pairing this device's Moonlight with a host ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MoonlightPairing {
    Paired,
    Failed(String),
}

/// Pairs Moonlight with a host without anyone typing the PIN: `poll` says whether
/// `moonlight pair` exited (and how), `send` hands the PIN to the host over gu-link until the
/// host's streamer took it or the host asked its player ([`gu_link::PinAnswer::AskedOnHost`],
/// told once through `asked`). Ends when Moonlight exits or after `timeout`.
pub fn pair_moonlight(
    mut poll: impl FnMut() -> Option<bool>,
    mut send: impl FnMut() -> anyhow::Result<gu_link::PinAnswer>,
    mut asked: impl FnMut(),
    step: Duration,
    timeout: Duration,
) -> MoonlightPairing {
    use gu_link::PinAnswer;
    let start = std::time::Instant::now();
    let mut done_sending = false;
    let mut last_error = None;
    loop {
        if let Some(ok) = poll() {
            return if ok {
                MoonlightPairing::Paired
            } else {
                MoonlightPairing::Failed(
                    last_error.unwrap_or_else(|| "Moonlight could not pair with the PC".into()),
                )
            };
        }
        if start.elapsed() >= timeout {
            return MoonlightPairing::Failed("Moonlight did not pair in time".into());
        }
        if !done_sending {
            match send() {
                Ok(PinAnswer::Accepted) => done_sending = true,
                Ok(PinAnswer::NotWaiting) => {}
                Ok(PinAnswer::AskedOnHost) => {
                    done_sending = true;
                    asked();
                }
                Err(e) => last_error = Some(format!("{e:#}")),
            }
        }
        std::thread::sleep(step);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answers(
        list: Vec<gu_link::PinAnswer>,
    ) -> impl FnMut() -> anyhow::Result<gu_link::PinAnswer> {
        let mut it = list.into_iter();
        move || Ok(it.next().unwrap_or(gu_link::PinAnswer::NotWaiting))
    }

    #[test]
    fn the_pin_is_sent_until_the_streamer_takes_it() {
        use gu_link::PinAnswer::*;
        let mut polls = 0;
        let mut sent = 0;
        let mut next = answers(vec![NotWaiting, NotWaiting, Accepted]);
        let r = pair_moonlight(
            || {
                polls += 1;
                (polls == 6).then_some(true)
            },
            || {
                sent += 1;
                next()
            },
            || panic!("nobody was asked"),
            Duration::ZERO,
            Duration::from_secs(5),
        );
        assert_eq!(r, MoonlightPairing::Paired);
        assert_eq!(sent, 3, "nothing sent once accepted");
    }

    #[test]
    fn the_host_asking_its_player_is_told_once() {
        let mut asked = 0;
        let mut polls = 0;
        let r = pair_moonlight(
            || {
                polls += 1;
                (polls == 4).then_some(false)
            },
            answers(vec![gu_link::PinAnswer::AskedOnHost]),
            || asked += 1,
            Duration::ZERO,
            Duration::from_secs(5),
        );
        assert_eq!(asked, 1);
        assert!(matches!(r, MoonlightPairing::Failed(_)));
    }

    #[test]
    fn a_silent_moonlight_times_out() {
        let r = pair_moonlight(
            || None,
            || anyhow::bail!("host offline"),
            || {},
            Duration::from_millis(1),
            Duration::from_millis(20),
        );
        assert_eq!(
            r,
            MoonlightPairing::Failed("Moonlight did not pair in time".into())
        );
    }
    use gu_link::server::{self, ApiError, HostApi};
    use gu_link::{DownloadsView, Info, LibraryItem, PlayRequest, RemoteDownload, Status};
    use std::net::SocketAddr;
    use std::path::PathBuf;
    use std::sync::{Arc, Mutex};
    use tempfile::TempDir;

    struct FakeHost {
        code: Mutex<Option<String>>,
        image: PathBuf,
        downloads: Mutex<DownloadsView>,
        installed: Mutex<Vec<String>>,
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
            vec![LibraryItem {
                id: "1".into(),
                system: "ps3".into(),
                name: "Demon's Souls".into(),
                key: None,
                installed: true,
                images: vec![("cover".into(), "/v1/image/1/cover".into())],
                playtime_s: 42,
                last_played: Some(7),
                players_max: Some(1),
                genre: Some("RPG".into()),
                year: Some(2009),
                description: None,
            }]
        }

        fn image(&self, game: &str, kind: &str) -> Option<PathBuf> {
            (game == "1" && kind == "cover").then(|| self.image.clone())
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

        fn downloads(&self) -> DownloadsView {
            self.downloads.lock().unwrap().clone()
        }

        fn install(&self, game: &str) -> Result<(), ApiError> {
            self.installed.lock().unwrap().push(game.to_string());
            Ok(())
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
        let image = dir.join("cover.png");
        std::fs::write(&image, b"\x89PNG\r\n\x1a\n").unwrap();
        let download = gu_downloads::Download::new(
            "steam:1",
            "Demon's Souls",
            gu_downloads::Backend::Steam,
            5,
        );
        let host = Arc::new(FakeHost {
            code: Mutex::new(None),
            image,
            downloads: Mutex::new(DownloadsView {
                items: vec![RemoteDownload::new(&download, Some("1".into()))],
                completed: Vec::new(),
            }),
            installed: Mutex::new(Vec::new()),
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
        let host = finish_pairing(
            &tmp.path().join("remote"),
            &secrets,
            &client,
            addr,
            &fp,
            &code,
        )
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
        assert_eq!(load_hosts(&tmp.path().join("remote")), vec![host.clone()]);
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
    fn a_host_library_lands_in_the_client_with_its_image() {
        let tmp = tempfile::tempdir().unwrap();
        let mut server = serve(tmp.path());
        let (host, _, secrets) = paired(&tmp, &server);
        let mut lib = gu_library::Library::open_in_memory().unwrap();
        let media = tmp.path().join("media");
        let out = sync_hosts(&mut lib, &media, std::slice::from_ref(&host), &secrets, 10);
        assert_eq!(out[0].error, None);
        assert_eq!(out[0].report.added, 1);
        let games = lib.list_games(&gu_library::GameQuery::default()).unwrap();
        assert_eq!(games[0].name, "Demon's Souls");
        assert_eq!(games[0].remote_host.as_deref(), Some(host.id.as_str()));
        assert_eq!(games[0].playtime_s, 42);
        let files = std::fs::read_dir(media.join("remote").join(safe_id(&host.id)))
            .unwrap()
            .count();
        assert_eq!(files, 1, "the cover was downloaded");
        server.handle.stop();
        let again = sync_hosts(&mut lib, &media, &[host], &secrets, 20);
        assert!(
            again[0].error.is_some(),
            "an unreachable host changes nothing"
        );
        assert_eq!(
            lib.list_games(&gu_library::GameQuery::default())
                .unwrap()
                .len(),
            1
        );
    }

    #[test]
    fn a_host_queue_is_fetched_and_an_install_is_forwarded() {
        let tmp = tempfile::tempdir().unwrap();
        let mut server = serve(tmp.path());
        let (host, _, secrets) = paired(&tmp, &server);
        let out = downloads(std::slice::from_ref(&host), &secrets);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].error, None);
        let view = out[0].downloads.as_ref().unwrap();
        assert_eq!(view.items[0].key, "steam:1");
        assert_eq!(view.items[0].game.as_deref(), Some("1"));
        install(&host, &secrets, "1").unwrap();
        assert_eq!(server.host.installed.lock().unwrap().as_slice(), ["1"]);
        server.handle.stop();
        let out = downloads(&[host], &secrets);
        assert!(out[0].downloads.is_none());
        assert!(out[0].error.is_some(), "an unreachable host is reported");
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
