//! The client side of the link: a host's HTTPS API, with its certificate pinned at pairing.

use crate::proof::{constant_eq, Exchange};
use crate::{DownloadsView, Info, InstallRequest, LibraryItem, Status};
use anyhow::{anyhow, Context};
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{DigitallySignedStruct, SignatureScheme};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

/// A device the host paired with us.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PairedDevice {
    pub id: String,
    pub name: String,
}

/// What `/v1/pair/finish` answers.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PairResult {
    pub token: String,
    pub device: Option<PairedDevice>,
    /// That the host has the code too, checked before anything is kept.
    #[serde(default)]
    proof: String,
}

/// Refuses a server whose certificate is not the one pinned at pairing.
#[derive(Debug)]
struct PinnedCertificate {
    expected: [u8; 32],
    provider: Arc<rustls::crypto::CryptoProvider>,
}

impl ServerCertVerifier for PinnedCertificate {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        let got = Sha256::digest(end_entity.as_ref());
        if got.as_slice() == self.expected {
            Ok(ServerCertVerified::assertion())
        } else {
            Err(rustls::Error::General(
                "the host certificate does not match the one pinned at pairing".into(),
            ))
        }
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls12_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.provider
            .signature_verification_algorithms
            .supported_schemes()
    }
}

/// Accepts the certificate once and records it: used to pin a host added by address.
#[derive(Debug)]
struct RecordCertificate {
    seen: Arc<std::sync::Mutex<Option<[u8; 32]>>>,
    provider: Arc<rustls::crypto::CryptoProvider>,
}

impl ServerCertVerifier for RecordCertificate {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        let hash = Sha256::digest(end_entity.as_ref());
        let mut seen = self.seen.lock().unwrap_or_else(|e| e.into_inner());
        *seen = Some(hash.into());
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls12_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.provider
            .signature_verification_algorithms
            .supported_schemes()
    }
}

/// The certificate fingerprint a host at `addr` presents, for a host added by address.
/// The caller stores it and pins it before sending the pairing code.
pub fn fetch_fingerprint(addr: SocketAddr, timeout: Duration) -> anyhow::Result<String> {
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let seen = Arc::new(std::sync::Mutex::new(None));
    let config = rustls::ClientConfig::builder_with_provider(provider.clone())
        .with_safe_default_protocol_versions()?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(RecordCertificate {
            seen: seen.clone(),
            provider,
        }))
        .with_no_client_auth();
    let http = reqwest::blocking::Client::builder()
        .use_preconfigured_tls(config)
        .connect_timeout(timeout.min(Duration::from_secs(5)))
        .timeout(timeout)
        .build()?;
    let response = http.get(format!("https://{addr}/v1/info")).send()?;
    if !response.status().is_success() {
        return Err(anyhow!("host answered {}", response.status()));
    }
    let seen = *seen.lock().unwrap_or_else(|e| e.into_inner());
    seen.map(hex::encode)
        .ok_or_else(|| anyhow!("the host presented no certificate"))
}

/// A paired host reached over HTTPS.
#[derive(Clone)]
pub struct LinkClient {
    base: String,
    /// Of the certificate this client accepts.
    fingerprint: String,
    token: Option<String>,
    http: reqwest::blocking::Client,
}

impl LinkClient {
    /// `fingerprint` is the hex SHA-256 pinned when the host was paired; any other certificate
    /// is refused before a request is sent.
    pub fn new(addr: SocketAddr, fingerprint: &str, token: Option<&str>) -> anyhow::Result<Self> {
        Self::with_timeout(addr, fingerprint, token, Duration::from_secs(10))
    }

    pub fn with_timeout(
        addr: SocketAddr,
        fingerprint: &str,
        token: Option<&str>,
        timeout: Duration,
    ) -> anyhow::Result<Self> {
        let raw = hex::decode(fingerprint.trim())
            .map_err(|e| anyhow!("invalid certificate fingerprint: {e}"))?;
        let expected: [u8; 32] = raw
            .try_into()
            .map_err(|_| anyhow!("the certificate fingerprint must be 32 bytes"))?;
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let config = rustls::ClientConfig::builder_with_provider(provider.clone())
            .with_safe_default_protocol_versions()?
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(PinnedCertificate { expected, provider }))
            .with_no_client_auth();
        let http = reqwest::blocking::Client::builder()
            .use_preconfigured_tls(config)
            .connect_timeout(timeout.min(Duration::from_secs(5)))
            .timeout(timeout)
            .build()?;
        Ok(Self {
            base: format!("https://{addr}"),
            fingerprint: hex::encode(expected),
            token: token.map(str::to_string),
            http,
        })
    }

    fn request(&self, method: reqwest::Method, path: &str) -> reqwest::blocking::RequestBuilder {
        let mut r = self.http.request(method, format!("{}{path}", self.base));
        if let Some(token) = &self.token {
            r = r.bearer_auth(token);
        }
        r
    }

    /// The host's identity; the only route that needs no token.
    pub fn info(&self) -> anyhow::Result<Info> {
        let response = self.request(reqwest::Method::GET, "/v1/info").send()?;
        if !response.status().is_success() {
            return Err(anyhow!("host answered {}", response.status()));
        }
        Ok(response.json()?)
    }

    pub fn start_pairing(&self, name: &str) -> anyhow::Result<()> {
        let response = self
            .request(reqwest::Method::POST, "/v1/pair/start")
            .json(&serde_json::json!({ "name": name }))
            .send()?;
        if response.status().as_u16() != 202 {
            return Err(pairing_refused(response));
        }
        Ok(())
    }

    /// Ends pairing with the code typed on this device. The code stays here: the host only gets
    /// the proof that both have the same one and that this client sees the host's certificate.
    pub fn finish_pairing(&self, code: &str) -> anyhow::Result<PairResult> {
        #[derive(Deserialize)]
        struct Answer {
            message: String,
        }
        let (half, message) = Exchange::device(code, &self.fingerprint);
        let response = self
            .request(reqwest::Method::POST, "/v1/pair/exchange")
            .json(&serde_json::json!({ "message": message }))
            .send()?;
        if response.status() == reqwest::StatusCode::NOT_FOUND {
            // Never the code instead: a computer in between would only have to answer this.
            return Err(anyhow!(
                "pairing_update_host: this host has a version of GameUnite that is too old"
            ));
        }
        if !response.status().is_success() {
            return Err(pairing_refused(response));
        }
        let proofs = half
            .finish(&response.json::<Answer>()?.message)
            .ok_or_else(not_proven)?;
        let response = self
            .request(reqwest::Method::POST, "/v1/pair/finish")
            .json(&serde_json::json!({ "proof": proofs.device }))
            .send()?;
        if !response.status().is_success() {
            return Err(pairing_refused(response));
        }
        let paired: PairResult = response.json()?;
        if !constant_eq(paired.proof.as_bytes(), proofs.host.as_bytes()) {
            return Err(not_proven());
        }
        Ok(paired)
    }

    pub fn library(&self) -> anyhow::Result<Vec<LibraryItem>> {
        let response = self.request(reqwest::Method::GET, "/v1/library").send()?;
        if !response.status().is_success() {
            return Err(anyhow!("host answered {}", response.status()));
        }
        Ok(response.json()?)
    }

    /// The bytes of a shared image; the path comes from the host's library, never from here.
    /// `None` when the host answers that it does not have this image.
    pub fn image(&self, game: &str, kind: &str) -> anyhow::Result<Option<Vec<u8>>> {
        let response = self
            .request(reqwest::Method::GET, &format!("/v1/image/{game}/{kind}"))
            .send()?;
        if response.status() == reqwest::StatusCode::NOT_FOUND {
            return Ok(None);
        }
        if !response.status().is_success() {
            return Err(anyhow!("host answered {}", response.status()));
        }
        Ok(Some(response.bytes()?.to_vec()))
    }

    pub fn play(&self, game: &str) -> anyhow::Result<()> {
        let response = self
            .request(reqwest::Method::POST, "/v1/play")
            .json(&serde_json::json!({ "game": game }))
            .send()?;
        if !response.status().is_success() {
            let status = response.status();
            let said = response
                .json::<serde_json::Value>()
                .ok()
                .and_then(|v| v["error"].as_str().map(str::to_string));
            return Err(match said {
                Some(message) => anyhow!(message),
                None => anyhow!("the host refused to play: {status}"),
            });
        }
        Ok(())
    }

    pub fn quit(&self) -> anyhow::Result<()> {
        let response = self.request(reqwest::Method::POST, "/v1/quit").send()?;
        if !response.status().is_success() {
            return Err(anyhow!("the host refused to quit: {}", response.status()));
        }
        Ok(())
    }

    pub fn status(&self) -> anyhow::Result<Status> {
        let response = self.request(reqwest::Method::GET, "/v1/status").send()?;
        if !response.status().is_success() {
            return Err(anyhow!("host answered {}", response.status()));
        }
        response.json().context("reading the host status")
    }

    pub fn downloads(&self) -> anyhow::Result<DownloadsView> {
        let response = self.request(reqwest::Method::GET, "/v1/downloads").send()?;
        if !response.status().is_success() {
            return Err(anyhow!("host answered {}", response.status()));
        }
        response.json().context("reading the host downloads")
    }

    /// Gives the host the PIN this device's Moonlight waits for.
    pub fn moonlight_pin(&self, pin: &str) -> anyhow::Result<crate::PinAnswer> {
        let response = self
            .request(reqwest::Method::POST, "/v1/moonlight/pin")
            .json(&crate::MoonlightPinRequest {
                pin: pin.to_string(),
            })
            .send()?;
        let status = response.status();
        if !status.is_success() {
            let error = response
                .json::<serde_json::Value>()
                .ok()
                .and_then(|v| v["error"].as_str().map(str::to_string))
                .unwrap_or_else(|| status.to_string());
            return Err(anyhow!("the host refused the PIN: {error}"));
        }
        let v: serde_json::Value = response.json().context("reading the PIN answer")?;
        serde_json::from_value(v["answer"].clone()).context("reading the PIN answer")
    }

    pub fn install(&self, game: &str) -> anyhow::Result<()> {
        let response = self
            .request(reqwest::Method::POST, "/v1/install")
            .json(&InstallRequest {
                game: game.to_string(),
            })
            .send()?;
        let status = response.status();
        if !status.is_success() {
            let error = response
                .json::<serde_json::Value>()
                .ok()
                .and_then(|v| v["error"].as_str().map(str::to_string))
                .unwrap_or_else(|| status.to_string());
            return Err(anyhow!("the host refused to install: {error}"));
        }
        Ok(())
    }
}

/// Something answered in the host's place.
fn not_proven() -> anyhow::Error {
    anyhow!("pairing_not_proven: the host did not prove that it shows this code")
}

/// `pairing_wait: …`: the host's code first, which the interface translates.
fn pairing_refused(response: reqwest::blocking::Response) -> anyhow::Error {
    let status = response.status();
    let body = response.json::<serde_json::Value>().unwrap_or_default();
    match (body["code"].as_str(), body["error"].as_str()) {
        (Some(code), Some(error)) => anyhow!("{code}: {error}"),
        _ => anyhow!("pairing refused: {status}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cert;
    use crate::pairing::Pairing;
    use crate::server::{self, HostApi, ServerHandle};
    use crate::{PlayRequest, RemoteDownload, Status};
    use std::path::PathBuf;
    use std::sync::Mutex;

    struct FakeHost {
        code: Mutex<Option<String>>,
        installed: Mutex<Vec<String>>,
    }

    impl HostApi for FakeHost {
        fn info(&self) -> Info {
            Info {
                id: "host-1".into(),
                name: "Test PC".into(),
                version: "0.1.0".into(),
                platform: "windows".into(),
                macs: vec![],
                moonlight_app: "GameUnite".into(),
            }
        }

        fn library(&self) -> Vec<LibraryItem> {
            vec![LibraryItem {
                id: "7".into(),
                system: "pcgames".into(),
                name: "Game".into(),
                key: Some("steam:7".into()),
                installed: true,
                images: vec![("cover".into(), "/v1/image/7/cover".into())],
                playtime_s: 60,
                last_played: None,
                players_max: None,
                genre: None,
                year: None,
                description: None,
            }]
        }

        fn image(&self, game: &str, kind: &str) -> Option<PathBuf> {
            (game == "7" && kind == "cover").then(|| PathBuf::from("cover.png"))
        }

        fn play(&self, req: PlayRequest) -> Result<(), server::ApiError> {
            if req.game == "8" {
                return Err(server::ApiError::conflict("Celeste is already running"));
            }
            Ok(())
        }

        fn quit(&self) -> Result<(), server::ApiError> {
            Ok(())
        }

        fn status(&self) -> Status {
            Status::default()
        }

        fn downloads(&self) -> DownloadsView {
            let download =
                gu_downloads::Download::new("steam:7", "Game", gu_downloads::Backend::Steam, 100);
            DownloadsView {
                items: vec![RemoteDownload::new(&download, Some("7".into()))],
                completed: Vec::new(),
            }
        }

        fn install(&self, game: &str) -> Result<(), server::ApiError> {
            if game != "7" {
                return Err(server::ApiError::bad_request("unknown game"));
            }
            self.installed.lock().unwrap().push(game.to_string());
            Ok(())
        }

        fn show_code(&self, code: &str, _client: &str) {
            *self.code.lock().unwrap() = Some(code.to_string());
        }
    }

    fn serve(dir: &std::path::Path) -> (ServerHandle, Arc<FakeHost>) {
        let cert = cert::ensure(&dir.join("remote"), "test").unwrap();
        let host = Arc::new(FakeHost {
            code: Mutex::new(None),
            installed: Mutex::new(Vec::new()),
        });
        let server = server::start(
            "127.0.0.1:0".parse().unwrap(),
            &cert,
            Arc::new(Mutex::new(Pairing::default())),
            None,
            host.clone(),
        )
        .unwrap();
        (server, host)
    }

    #[test]
    fn only_the_pinned_certificate_is_accepted() {
        let dir = tempfile::tempdir().unwrap();
        let (server, _) = serve(dir.path());
        let other = cert::ensure(&dir.path().join("other"), "other").unwrap();
        let good = LinkClient::new(server.addr, &server.fingerprint, None).unwrap();
        assert_eq!(good.info().unwrap().id, "host-1");
        let bad = LinkClient::new(server.addr, &other.fingerprint, None).unwrap();
        assert!(bad.info().is_err(), "another certificate is refused");
        assert_eq!(
            fetch_fingerprint(server.addr, Duration::from_secs(2)).unwrap(),
            server.fingerprint,
            "a host added by address gives its fingerprint before pairing"
        );
    }

    #[test]
    fn pairing_gives_a_token_that_opens_the_library() {
        let dir = tempfile::tempdir().unwrap();
        let (server, host) = serve(dir.path());
        let client = LinkClient::new(server.addr, &server.fingerprint, None).unwrap();
        client.start_pairing("Mac").unwrap();
        let code = host.code.lock().unwrap().clone().expect("a code was shown");
        let paired = client.finish_pairing(&code).unwrap();
        assert_eq!(paired.token.len(), 64);
        let with_token =
            LinkClient::new(server.addr, &server.fingerprint, Some(&paired.token)).unwrap();
        assert_eq!(with_token.library().unwrap()[0].name, "Game");
    }

    /// Another computer of the network, with a certificate of its own, that passes everything on
    /// to the host at `to`.
    fn relay(dir: &std::path::Path, to: SocketAddr) -> (SocketAddr, String) {
        let cert = cert::ensure(&dir.join("relay"), "Test PC").unwrap();
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let fingerprint = cert.fingerprint.clone();
        std::thread::spawn(move || {
            let rt = tokio::runtime::Runtime::new().unwrap();
            rt.block_on(async move {
                let forward = move |request: axum::extract::Request| async move {
                    let (head, body) = request.into_parts();
                    let body = axum::body::to_bytes(body, 1 << 20).await.unwrap();
                    let answer = reqwest::Client::builder()
                        .danger_accept_invalid_certs(true)
                        .build()
                        .unwrap()
                        .request(head.method, format!("https://{to}{}", head.uri.path()))
                        .header("content-type", "application/json")
                        .body(body)
                        .send()
                        .await
                        .unwrap();
                    let status = answer.status();
                    (status, answer.bytes().await.unwrap())
                };
                let tls = axum_server::tls_rustls::RustlsConfig::from_pem_file(cert.cert, cert.key)
                    .await
                    .unwrap();
                axum_server::from_tcp_rustls(listener, tls)
                    .unwrap()
                    .serve(axum::Router::new().fallback(forward).into_make_service())
                    .await
                    .unwrap();
            });
        });
        (addr, fingerprint)
    }

    #[test]
    fn a_computer_that_relays_the_pairing_gets_no_token() {
        let dir = tempfile::tempdir().unwrap();
        let (server, host) = serve(dir.path());
        let (addr, fingerprint) = relay(dir.path(), server.addr);
        // The device found the relay first: same name, the host's own answers, another certificate.
        let device = LinkClient::new(addr, &fingerprint, None).unwrap();
        assert_eq!(device.info().unwrap().id, "host-1");
        device.start_pairing("Mac").unwrap();
        let code = host.code.lock().unwrap().clone().expect("a code was shown");
        let refused = device.finish_pairing(&code).unwrap_err().to_string();
        assert!(refused.starts_with("pairing_wrong_code: "), "{refused}");
        // The same code, straight to the host.
        let device = LinkClient::new(server.addr, &server.fingerprint, None).unwrap();
        assert_eq!(device.finish_pairing(&code).unwrap().token.len(), 64);
    }

    #[test]
    fn the_code_is_never_sent_to_a_host_that_only_knows_the_old_way() {
        let dir = tempfile::tempdir().unwrap();
        let cert = cert::ensure(&dir.path().join("old"), "Old PC").unwrap();
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let fingerprint = cert.fingerprint.clone();
        let asked = Arc::new(Mutex::new(Vec::new()));
        let seen = asked.clone();
        std::thread::spawn(move || {
            let rt = tokio::runtime::Runtime::new().unwrap();
            rt.block_on(async move {
                let answer = move |uri: axum::http::Uri| {
                    seen.lock().unwrap().push(uri.path().to_string());
                    async { axum::http::StatusCode::NOT_FOUND }
                };
                let tls = axum_server::tls_rustls::RustlsConfig::from_pem_file(cert.cert, cert.key)
                    .await
                    .unwrap();
                axum_server::from_tcp_rustls(listener, tls)
                    .unwrap()
                    .serve(axum::Router::new().fallback(answer).into_make_service())
                    .await
                    .unwrap();
            });
        });
        let device = LinkClient::new(addr, &fingerprint, None).unwrap();
        let refused = device.finish_pairing("482913").unwrap_err().to_string();
        assert!(refused.starts_with("pairing_update_host: "), "{refused}");
        assert_eq!(asked.lock().unwrap().as_slice(), ["/v1/pair/exchange"]);
    }

    #[test]
    fn a_refused_pairing_gives_the_hosts_code() {
        let dir = tempfile::tempdir().unwrap();
        let (server, _) = serve(dir.path());
        let client = LinkClient::new(server.addr, &server.fingerprint, None).unwrap();
        client.start_pairing("Mac").unwrap();
        let again = client.start_pairing("Mac").unwrap_err().to_string();
        assert!(again.starts_with("pairing_wait: "), "{again}");
        let wrong = client.finish_pairing("x").unwrap_err().to_string();
        assert!(wrong.starts_with("pairing_wrong_code: "), "{wrong}");
    }

    #[test]
    fn paired_client_reads_downloads_and_installs() {
        let dir = tempfile::tempdir().unwrap();
        let (server, host) = serve(dir.path());
        let client = LinkClient::new(server.addr, &server.fingerprint, None).unwrap();
        client.start_pairing("Mac").unwrap();
        let code = host.code.lock().unwrap().clone().expect("a code was shown");
        let paired = client.finish_pairing(&code).unwrap();
        let with_token =
            LinkClient::new(server.addr, &server.fingerprint, Some(&paired.token)).unwrap();

        let downloads = with_token.downloads().unwrap();
        assert_eq!(downloads.items[0].key, "steam:7");
        assert_eq!(downloads.items[0].game.as_deref(), Some("7"));

        with_token.install("7").unwrap();
        assert_eq!(host.installed.lock().unwrap().as_slice(), ["7"]);

        with_token.play("7").unwrap();
        assert_eq!(
            with_token.play("8").unwrap_err().to_string(),
            "Celeste is already running",
            "the host's own words, which name the game"
        );
        let refused = with_token.install("9").unwrap_err().to_string();
        assert!(refused.contains("unknown game"), "{refused}");
    }
}
