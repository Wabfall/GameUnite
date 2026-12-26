//! Pairing with remote-play hosts and the hosts' libraries on this client (R2).

use crate::credentials::Secrets;
use crate::network::Networks;
use gu_link::client::LinkClient;
use gu_link::mdns::FoundHost;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::time::Duration;
use ts_rs::TS;

/// Sunshine/Apollo's default GameStream HTTP port, where `/serverinfo` gives the host UUID.
pub const GAMESTREAM_HTTP_PORT: u16 = 47989;

/// A host this client paired with. Its token lives in the credential manager, never here.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PairedHost {
    /// This device's name for the host, given at the first pairing: its games are stored under it.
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

/// How a paired host answers the two-second probe. Asleep and off look the same from here: a
/// silent host is never said to be one or the other.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum HostState {
    /// GameUnite answers there, or only the streamer: Play opens GameUnite then.
    Online,
    NoAnswer,
    /// This device is not on a network that leads to the host.
    Away,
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

/// The ids of the paired hosts, or `None` when their file is missing or cannot be read: only a
/// list that was read may take games out of the library. Forgetting the last host leaves an
/// empty list, not a missing file.
pub fn paired_ids(dir: &Path) -> Option<Vec<String>> {
    let text = std::fs::read_to_string(hosts_path(dir)).ok()?;
    let hosts: Vec<PairedHost> = serde_json::from_str(&text).ok()?;
    Some(hosts.into_iter().map(|h| h.id).collect())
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

/// Ends pairing with the code shown on the host and stores the host and its token. Every pairing
/// gives a new id: a host already here, known by its certificate, keeps its own, or its games
/// would be listed twice.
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
    let mut hosts = load_hosts(dir);
    let id = hosts
        .iter()
        .find(|h| h.fingerprint == fingerprint)
        .map(|h| h.id.clone())
        .or_else(|| paired.device.as_ref().map(|d| d.id.clone()))
        .unwrap_or_else(|| info.id.clone());
    secrets.set(&token_entry(&id), &paired.token)?;
    let host = PairedHost {
        id: id.clone(),
        name: info.name,
        addr: addr.to_string(),
        fingerprint: fingerprint.to_string(),
        macs: info.macs,
    };
    match hosts.iter_mut().find(|h| h.id == id) {
        Some(existing) => *existing = host.clone(),
        None => hosts.push(host.clone()),
    }
    // Listed twice by an earlier version.
    for twin in hosts
        .iter()
        .filter(|h| h.id != id && h.fingerprint == fingerprint)
    {
        let _ = secrets.delete(&token_entry(&twin.id));
    }
    hosts.retain(|h| h.id == id || h.fingerprint != fingerprint);
    save_hosts(dir, &hosts)?;
    Ok(host)
}

pub fn forget(dir: &Path, secrets: &dyn Secrets, id: &str) -> anyhow::Result<()> {
    secrets.delete(&token_entry(id))?;
    let mut hosts = load_hosts(dir);
    hosts.retain(|h| h.id != id);
    save_hosts(dir, &hosts)?;
    Networks::of_this_computer(dir).forget(id);
    Ok(())
}

/// Hosts announced on the network that are not paired yet.
pub fn unpaired(found: &[FoundHost], hosts: &[PairedHost]) -> Vec<FoundHost> {
    found
        .iter()
        .filter(|f| !hosts.iter().any(|h| h.id == f.id))
        .cloned()
        .collect()
}

/// The streamer of a host answers: the PC is on, whether GameUnite is open there or not.
pub fn streamer_answers(host: IpAddr) -> bool {
    let addr = SocketAddr::new(host, GAMESTREAM_HTTP_PORT);
    TcpStream::connect_timeout(&addr, Duration::from_secs(2)).is_ok()
}

/// Asks the host, for two seconds at most, and remembers the network it answered on.
pub fn probe(host: &PairedHost, secrets: &dyn Secrets, networks: &Networks) -> HostState {
    let Ok(ip) = host.socket_addr().map(|a| a.ip()) else {
        return HostState::NoAnswer;
    };
    let open = || {
        let open = client_for_timeout(host, secrets, Duration::from_secs(2))
            .and_then(|c| c.info())
            .is_ok();
        if open {
            // Its certificate says it is this host; the streamer could be another PC's.
            networks.answered(&host.id, ip);
        }
        open
    };
    state_of(
        open,
        move || streamer_answers(ip),
        || networks.elsewhere(&host.id, ip),
    )
}

/// Both questions at once: a silent host costs two seconds, not four.
fn state_of(
    open: impl FnOnce() -> bool,
    streamer: impl FnOnce() -> bool + Send + 'static,
    elsewhere: impl FnOnce() -> bool,
) -> HostState {
    let on = std::thread::spawn(streamer);
    if open() || on.join().unwrap_or(false) {
        HostState::Online
    } else if elsewhere() {
        HostState::Away
    } else {
        HostState::NoAnswer
    }
}

/// What one host brought to the library.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostSync {
    pub host: String,
    pub report: gu_library::RemoteReport,
    /// The host did not answer; its rows are left as they are.
    pub error: Option<String>,
}

/// A downloaded image is asked for again after this long: the host may have a better one.
const IMAGE_MAX_AGE: Duration = Duration::from_secs(30 * 24 * 3600);
/// Images refused in a row before giving up until the next sync (the host went to sleep).
const IMAGE_FAILURES: u32 = 5;

/// Writes one host's games in the library. The caller takes its lock in there and nowhere else:
/// everything slow (the network, hundreds of images) happens outside.
pub type StoreGames<'a> =
    dyn FnMut(&str, &[gu_library::RemoteGame]) -> anyhow::Result<gu_library::RemoteReport> + 'a;

/// Imports the games of every reachable host. An unreachable host changes nothing.
pub fn sync_hosts(
    store: &mut StoreGames,
    media_dir: &Path,
    hosts: &[PairedHost],
    secrets: &dyn Secrets,
) -> Vec<HostSync> {
    hosts
        .iter()
        .map(|host| match sync_one(store, media_dir, host, secrets) {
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
                // Asked every few seconds: a PC that is off would fill the log.
                tracing::debug!("downloads of {}: {e:#}", host.name);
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

/// The games first, with the images already here, then the missing images.
fn sync_one(
    store: &mut StoreGames,
    media_dir: &Path,
    host: &PairedHost,
    secrets: &dyn Secrets,
) -> anyhow::Result<gu_library::RemoteReport> {
    let client = client_for_timeout(host, secrets, Duration::from_secs(2))?;
    let items = client.library()?;
    let dir = media_dir.join("remote").join(safe_id(&host.id));
    std::fs::create_dir_all(&dir)?;
    let mut cached = cached_images(&dir);
    let mut games = Vec::with_capacity(items.len());
    // (index in `games`, kind) of each image to download.
    let mut wanted = Vec::new();
    for item in items {
        let mut media = Vec::new();
        for (name, _) in &item.images {
            let Some(kind) = gu_core::MediaKind::parse(name) else {
                continue;
            };
            let known = cached.remove(&image_stem(&item.id, name));
            if known.as_ref().is_none_or(|(_, fresh)| !fresh) {
                wanted.push((games.len(), name.clone(), kind));
            }
            if let Some((path, _)) = known {
                media.push((kind, path));
            }
        }
        games.push(gu_library::RemoteGame {
            host_id: host.id.clone(),
            game_id: item.id,
            // The console's name, the same as for the games of this device.
            system_name: gu_systems::catalog()
                .get(&item.system)
                .map_or_else(|| item.system.to_uppercase(), |s| s.name.clone()),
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
    let report = store(&host.id, &games)?;
    let mut downloaded = false;
    let mut failures = 0;
    for (index, name, kind) in wanted {
        let game = &mut games[index];
        let saved = client.image(&game.game_id, &name).and_then(|bytes| {
            bytes
                .map(|b| save_image(&dir, &image_stem(&game.game_id, &name), &b))
                .transpose()
        });
        match saved {
            // The host answers, it just lacks this one: no reason to give up on the others.
            Ok(None) => failures = 0,
            Ok(Some(path)) => {
                failures = 0;
                downloaded = true;
                game.media.retain(|(k, _)| *k != kind);
                game.media.push((kind, path));
            }
            Err(e) => {
                failures += 1;
                if failures == IMAGE_FAILURES {
                    tracing::warn!("images of {}: {e:#}; the rest next time", host.name);
                    break;
                }
            }
        }
    }
    if downloaded {
        store(&host.id, &games)?;
    }
    Ok(report)
}

fn image_stem(game: &str, kind: &str) -> String {
    format!("{}-{}", safe_id(game), safe_id(kind))
}

/// The images already downloaded, by stem, and whether each is recent enough to keep as it is.
fn cached_images(dir: &Path) -> HashMap<String, (PathBuf, bool)> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return HashMap::new();
    };
    entries
        .flatten()
        .filter_map(|e| {
            let mut path = e.path();
            if path.extension()? == "part" {
                return None;
            }
            if path.extension()? == UNKNOWN_TYPE {
                path = named_by_content(path);
            }
            let stem = path.file_stem()?.to_str()?.to_string();
            let fresh = e
                .metadata()
                .and_then(|m| m.modified())
                .is_ok_and(|t| t.elapsed().map_or(true, |age| age < IMAGE_MAX_AGE));
            Some((stem, (path, fresh)))
        })
        .collect()
}

/// Written aside then renamed: an interrupted download never passes for an image.
fn save_image(dir: &Path, stem: &str, bytes: &[u8]) -> anyhow::Result<PathBuf> {
    let part = dir.join(format!("{stem}.part"));
    let path = dir.join(format!("{stem}.{}", image_extension(bytes)));
    std::fs::write(&part, bytes)?;
    std::fs::rename(&part, &path)?;
    Ok(path)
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

/// Extension of a file whose content is not recognised.
const UNKNOWN_TYPE: &str = "img";

/// Videos and manuals were first saved as `.img`: the interface got no type for them and showed
/// nothing.
fn named_by_content(path: PathBuf) -> PathBuf {
    use std::io::Read;
    let mut head = Vec::new();
    let read = std::fs::File::open(&path).and_then(|f| f.take(64).read_to_end(&mut head));
    let ext = image_extension(&head);
    if read.is_err() || ext == UNKNOWN_TYPE {
        return path;
    }
    let named = path.with_extension(ext);
    match std::fs::rename(&path, &named) {
        Ok(()) => named,
        Err(_) => path,
    }
}

fn image_extension(bytes: &[u8]) -> &'static str {
    if bytes.starts_with(b"\x89PNG") {
        "png"
    } else if bytes.starts_with(b"\xFF\xD8") {
        "jpg"
    } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        "webp"
    } else if bytes.starts_with(b"GIF8") {
        "gif"
    } else if bytes.get(4..8) == Some(b"ftyp") {
        "mp4"
    } else if bytes.starts_with(b"\x1A\x45\xDF\xA3") {
        // Matroska: its header names the kind, "webm" or "matroska".
        let head = &bytes[..bytes.len().min(64)];
        if head.windows(4).any(|w| w == b"webm") {
            "webm"
        } else {
            "mkv"
        }
    } else if bytes.starts_with(b"%PDF") {
        "pdf"
    } else {
        UNKNOWN_TYPE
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
    fn videos_and_manuals_are_named_by_their_type() {
        assert_eq!(image_extension(b"\0\0\0\x20ftypisom"), "mp4");
        assert_eq!(
            image_extension(b"\x1A\x45\xDF\xA3\x01B\x82\x84webm"),
            "webm"
        );
        assert_eq!(
            image_extension(b"\x1A\x45\xDF\xA3\x01B\x82\x88matroska"),
            "mkv"
        );
        assert_eq!(image_extension(b"%PDF-1.7"), "pdf");
        assert_eq!(image_extension(b"?"), "img");
    }

    #[test]
    fn videos_saved_without_a_type_get_theirs() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("7-video.img"), b"\0\0\0\x20ftypisom").unwrap();
        std::fs::write(dir.path().join("8-video.img"), b"?").unwrap();
        let cached = cached_images(dir.path());
        let named = dir.path().join("7-video.mp4");
        assert_eq!(cached["7-video"].0, named);
        assert!(named.is_file() && !dir.path().join("7-video.img").exists());
        assert_eq!(cached["8-video"].0, dir.path().join("8-video.img"));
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
        /// Times the cover was asked for.
        images: Mutex<u32>,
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
                // More images the host lacks than `IMAGE_FAILURES`, then one it has.
                images: [
                    "fanart",
                    "screenshot",
                    "titlescreen",
                    "marquee",
                    "3dbox",
                    "video",
                    "cover",
                ]
                .map(|k| (k.to_string(), format!("/v1/image/1/{k}")))
                .to_vec(),
                playtime_s: 42,
                last_played: Some(7),
                players_max: Some(1),
                genre: Some("RPG".into()),
                year: Some(2009),
                description: None,
            }]
        }

        fn image(&self, game: &str, kind: &str) -> Option<PathBuf> {
            if kind == "cover" {
                *self.images.lock().unwrap() += 1;
            }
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
            images: Mutex::new(0),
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
        let networks = Networks::of_this_computer(tmp.path());
        assert_eq!(probe(&host, &secrets, &networks), HostState::Online);
        forget(&tmp.path().join("remote"), &secrets, &host.id).unwrap();
        assert!(load_hosts(&tmp.path().join("remote")).is_empty());
        assert!(secrets.get(&token_entry(&host.id)).is_none());
    }

    #[test]
    fn pairing_the_same_host_again_keeps_one_entry_and_the_new_token() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("remote");
        let mut server = serve(tmp.path());
        let (first, _, secrets) = paired(&tmp, &server);
        let old_token = secrets.get(&token_entry(&first.id)).unwrap();
        // What an earlier version left: the same host under a second id.
        let twin = PairedHost {
            id: "twin".into(),
            ..first.clone()
        };
        let other = PairedHost {
            id: "other".into(),
            fingerprint: "another certificate".into(),
            ..first.clone()
        };
        secrets.set(&token_entry("twin"), "t").unwrap();
        save_hosts(&dir, &[first.clone(), twin, other.clone()]).unwrap();

        // The same PC (same certificate) at another address: a second code right after the
        // first is refused.
        server.handle.stop();
        let server = serve(tmp.path());
        assert_eq!(server.handle.fingerprint, first.fingerprint);
        let client = pairing_client(server.handle.addr, &first.fingerprint).unwrap();
        client.start_pairing("Mac").unwrap();
        let code = server.host.code.lock().unwrap().clone().unwrap();
        let again = finish_pairing(
            &dir,
            &secrets,
            &client,
            server.handle.addr,
            &server.handle.fingerprint,
            &code,
        )
        .unwrap();
        assert_eq!(again.id, first.id);
        assert_eq!(again.addr, server.handle.addr.to_string());
        assert_eq!(load_hosts(&dir), vec![again.clone(), other]);
        assert_ne!(secrets.get(&token_entry(&first.id)).unwrap(), old_token);
        assert!(secrets.get(&token_entry("twin")).is_none());
        let networks = Networks::of_this_computer(tmp.path());
        assert_eq!(probe(&again, &secrets, &networks), HostState::Online);
    }

    #[test]
    fn an_unreadable_host_list_is_not_an_empty_one() {
        let tmp = tempfile::tempdir().unwrap();
        assert_eq!(paired_ids(tmp.path()), None, "missing");
        std::fs::write(hosts_path(tmp.path()), "[{").unwrap();
        assert_eq!(paired_ids(tmp.path()), None, "cut off");
        std::fs::write(hosts_path(tmp.path()), "").unwrap();
        assert_eq!(paired_ids(tmp.path()), None, "empty file");
        let server = serve(tmp.path());
        let (host, _, secrets) = paired(&tmp, &server);
        let dir = tmp.path().join("remote");
        // The token's store does not matter: a host without its token is still paired.
        secrets.delete(&token_entry(&host.id)).unwrap();
        assert_eq!(paired_ids(&dir), Some(vec![host.id.clone()]));
        forget(&dir, &secrets, &host.id).unwrap();
        assert_eq!(paired_ids(&dir), Some(Vec::new()));
    }

    #[test]
    fn a_silent_host_is_not_said_to_be_asleep() {
        let tmp = tempfile::tempdir().unwrap();
        let mut server = serve(tmp.path());
        let (host, _, secrets) = paired(&tmp, &server);
        let open = || {
            client_for_timeout(&host, &secrets, Duration::from_secs(2))
                .and_then(|c| c.info())
                .is_ok()
        };
        let state = |streamer: bool, away: bool| state_of(open, move || streamer, || away);
        assert_eq!(state(false, true), HostState::Online);
        server.handle.stop();
        assert_eq!(state(false, false), HostState::NoAnswer);
        assert_eq!(state(true, true), HostState::Online, "GameUnite is closed");
        assert_eq!(state(false, true), HostState::Away, "the VPN is off");
    }

    #[test]
    fn a_host_library_lands_in_the_client_with_its_image() {
        let tmp = tempfile::tempdir().unwrap();
        let mut server = serve(tmp.path());
        let (host, _, secrets) = paired(&tmp, &server);
        let mut lib = gu_library::Library::open_in_memory().unwrap();
        let media = tmp.path().join("media");
        let covers = Mutex::new(Vec::new());
        let sync = |lib: &mut gu_library::Library| {
            sync_hosts(
                &mut |id, games| {
                    covers.lock().unwrap().push(games[0].media.len());
                    Ok(lib.sync_remote(id, games, 10)?)
                },
                &media,
                std::slice::from_ref(&host),
                &secrets,
            )
        };
        let out = sync(&mut lib);
        assert_eq!(
            *covers.lock().unwrap(),
            [0, 1],
            "the games are stored before their images are downloaded"
        );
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
        assert_eq!(sync(&mut lib)[0].report.updated, 1);
        assert_eq!(
            *server.host.images.lock().unwrap(),
            1,
            "an image already here is not downloaded again"
        );
        assert_eq!(*covers.lock().unwrap(), [0, 1, 1], "and is kept");
        server.handle.stop();
        let again = sync(&mut lib);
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
