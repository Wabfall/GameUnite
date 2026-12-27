//! The host's HTTPS server: pairing, library, images, play, quit and status.

use crate::cert::CertPaths;
use crate::pairing::{Pairing, PairingError, CODE_TTL_S};
use crate::{DownloadsView, Info, InstallRequest, LibraryItem, PlayRequest, Status};
use axum::extract::{DefaultBodyLimit, Path, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::json;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

/// What the host application gives the server.
pub trait HostApi: Send + Sync + 'static {
    fn info(&self) -> Info;
    fn library(&self) -> Vec<LibraryItem>;
    /// The file for a media kind of a game the host shares, never a path from the request.
    fn image(&self, game: &str, kind: &str) -> Option<PathBuf>;
    fn play(&self, req: PlayRequest) -> Result<(), ApiError>;
    fn quit(&self) -> Result<(), ApiError>;
    fn status(&self) -> Status;
    fn downloads(&self) -> DownloadsView {
        DownloadsView::default()
    }
    fn install(&self, _game: &str) -> Result<(), ApiError> {
        Err(ApiError::unavailable("installs are not available"))
    }
    /// A paired device's Moonlight waits for `pin`; `client` is the device's name.
    fn moonlight_pin(&self, _pin: &str, _client: &str) -> Result<crate::PinAnswer, ApiError> {
        Err(ApiError::unavailable("this host cannot pair Moonlight"))
    }
    /// Shows the code on the host's screen (default: nothing, for tests and headless hosts).
    fn show_code(&self, _code: &str, _client: &str) {}
    /// The paired devices changed (default: nothing).
    fn devices_changed(&self, _devices: &[crate::pairing::Device]) {}
}

/// A request the host refuses, with the HTTP status to answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApiError {
    pub status: u16,
    pub message: String,
}

impl ApiError {
    pub fn conflict(message: impl Into<String>) -> Self {
        Self {
            status: 409,
            message: message.into(),
        }
    }

    pub fn bad_request(message: impl Into<String>) -> Self {
        Self {
            status: 400,
            message: message.into(),
        }
    }

    pub fn unavailable(message: impl Into<String>) -> Self {
        Self {
            status: 503,
            message: message.into(),
        }
    }
}

pub struct ServerState {
    /// Of the certificate this server presents: what a device proves it saw.
    pub fingerprint: String,
    pub api: Arc<dyn HostApi>,
    pub pairing: Arc<Mutex<Pairing>>,
    pub devices_path: Option<PathBuf>,
}

/// A running server, stopped when dropped.
pub struct ServerHandle {
    pub addr: SocketAddr,
    pub fingerprint: String,
    handle: axum_server::Handle<SocketAddr>,
    join: Option<std::thread::JoinHandle<()>>,
}

impl ServerHandle {
    pub fn stop(&mut self) {
        self.handle
            .graceful_shutdown(Some(Duration::from_millis(300)));
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
    }
}

impl Drop for ServerHandle {
    fn drop(&mut self) {
        self.stop();
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn unix_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn bearer(headers: &HeaderMap) -> Option<&str> {
    headers
        .get(header::AUTHORIZATION)?
        .to_str()
        .ok()?
        .strip_prefix("Bearer ")
}

fn device_for(
    state: &ServerState,
    headers: &HeaderMap,
) -> Result<crate::pairing::Device, StatusCode> {
    let token = bearer(headers).ok_or(StatusCode::UNAUTHORIZED)?;
    let mut pairing = lock(&state.pairing);
    let device = pairing
        .check(token)
        .cloned()
        .ok_or(StatusCode::UNAUTHORIZED)?;
    pairing.touch(&device.id, unix_now());
    Ok(device)
}

fn persist(state: &ServerState) {
    if let Some(path) = &state.devices_path {
        if let Err(e) = lock(&state.pairing).save(path) {
            tracing::warn!("remote devices: {e:#}");
        }
    }
}

/// A refused pairing: its message and the code the client translates.
fn pairing_refused(e: PairingError) -> Response {
    let status = match e {
        PairingError::TooSoon | PairingError::Paused => StatusCode::TOO_MANY_REQUESTS,
        _ => StatusCode::FORBIDDEN,
    };
    (
        status,
        Json(json!({"error": e.to_string(), "code": e.code()})),
    )
        .into_response()
}

#[derive(Deserialize)]
struct PairStart {
    name: String,
}

#[derive(Deserialize)]
struct PairExchange {
    message: String,
}

#[derive(Deserialize)]
struct PairFinish {
    /// Missing from a version that still sends the code itself.
    proof: Option<String>,
}

async fn info(State(state): State<Arc<ServerState>>) -> Json<Info> {
    Json(state.api.info())
}

async fn library(
    State(state): State<Arc<ServerState>>,
    headers: HeaderMap,
) -> Result<Json<Vec<LibraryItem>>, StatusCode> {
    device_for(&state, &headers)?;
    Ok(Json(state.api.library()))
}

async fn image(
    State(state): State<Arc<ServerState>>,
    headers: HeaderMap,
    Path((game, kind)): Path<(String, String)>,
) -> Response {
    if let Err(code) = device_for(&state, &headers) {
        return code.into_response();
    }
    let Some(path) = state.api.image(&game, &kind) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    match tokio::fs::read(&path).await {
        Ok(bytes) => {
            let mime = match path
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or_default()
                .to_ascii_lowercase()
                .as_str()
            {
                "png" => "image/png",
                "jpg" | "jpeg" => "image/jpeg",
                "webp" => "image/webp",
                "gif" => "image/gif",
                _ => "application/octet-stream",
            };
            let mut response = bytes.into_response();
            response
                .headers_mut()
                .insert(header::CONTENT_TYPE, HeaderValue::from_static(mime));
            response
        }
        Err(_) => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn pair_start(
    State(state): State<Arc<ServerState>>,
    Json(body): Json<PairStart>,
) -> Response {
    let name: String = body.name.trim().chars().take(60).collect();
    if name.is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({"error": "name required"})),
        )
            .into_response();
    }
    let started = {
        let mut pairing = lock(&state.pairing);
        pairing.start(&name, unix_now(), &mut rand::rng())
    };
    let code = match started {
        Ok(code) => code,
        Err(e) => return pairing_refused(e),
    };
    state.api.show_code(&code, &name);
    (StatusCode::ACCEPTED, Json(json!({"expiresIn": CODE_TTL_S}))).into_response()
}

async fn pair_exchange(
    State(state): State<Arc<ServerState>>,
    Json(body): Json<PairExchange>,
) -> Response {
    let answer = lock(&state.pairing).exchange(&body.message, &state.fingerprint, unix_now());
    match answer {
        Ok(message) => Json(json!({"message": message})).into_response(),
        Err(e) => pairing_refused(e),
    }
}

async fn pair_finish(
    State(state): State<Arc<ServerState>>,
    Json(body): Json<PairFinish>,
) -> Response {
    let Some(proof) = body.proof else {
        // Shown as it is by the versions this is for: they do not know the code below.
        return (
            StatusCode::UPGRADE_REQUIRED,
            Json(json!({
                "error": "update GameUnite on this device, then pair again",
                "code": "pairing_update_device",
            })),
        )
            .into_response();
    };
    let result = {
        let mut pairing = lock(&state.pairing);
        pairing.finish(&proof, unix_now(), &mut rand::rng())
    };
    match result {
        Ok((token, proof)) => {
            persist(&state);
            let device = lock(&state.pairing).devices().last().cloned();
            state.api.devices_changed(lock(&state.pairing).devices());
            (
                StatusCode::OK,
                Json(json!({"token": token, "device": device, "proof": proof})),
            )
                .into_response()
        }
        Err(e) => pairing_refused(e),
    }
}

async fn play(
    State(state): State<Arc<ServerState>>,
    headers: HeaderMap,
    Json(mut body): Json<PlayRequest>,
) -> Response {
    let device = match device_for(&state, &headers) {
        Ok(d) => d,
        Err(code) => return code.into_response(),
    };
    body.client_id = device.id;
    match state.api.play(body) {
        Ok(()) => (StatusCode::ACCEPTED, Json(json!({"ok": true}))).into_response(),
        Err(e) => (
            StatusCode::from_u16(e.status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR),
            Json(json!({"error": e.message})),
        )
            .into_response(),
    }
}

async fn quit(State(state): State<Arc<ServerState>>, headers: HeaderMap) -> Response {
    if let Err(code) = device_for(&state, &headers) {
        return code.into_response();
    }
    match state.api.quit() {
        Ok(()) => (StatusCode::ACCEPTED, Json(json!({"ok": true}))).into_response(),
        Err(e) => (
            StatusCode::from_u16(e.status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR),
            Json(json!({"error": e.message})),
        )
            .into_response(),
    }
}

async fn status(State(state): State<Arc<ServerState>>, headers: HeaderMap) -> Response {
    if let Err(code) = device_for(&state, &headers) {
        return code.into_response();
    }
    Json(state.api.status()).into_response()
}

async fn downloads(State(state): State<Arc<ServerState>>, headers: HeaderMap) -> Response {
    if let Err(code) = device_for(&state, &headers) {
        return code.into_response();
    }
    Json(state.api.downloads()).into_response()
}

async fn install(
    State(state): State<Arc<ServerState>>,
    headers: HeaderMap,
    Json(body): Json<InstallRequest>,
) -> Response {
    if let Err(code) = device_for(&state, &headers) {
        return code.into_response();
    }
    match state.api.install(&body.game) {
        Ok(()) => (StatusCode::ACCEPTED, Json(json!({"ok": true}))).into_response(),
        Err(e) => (
            StatusCode::from_u16(e.status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR),
            Json(json!({"error": e.message})),
        )
            .into_response(),
    }
}

async fn moonlight_pin(
    State(state): State<Arc<ServerState>>,
    headers: HeaderMap,
    Json(body): Json<crate::MoonlightPinRequest>,
) -> Response {
    let device = match device_for(&state, &headers) {
        Ok(d) => d,
        Err(code) => return code.into_response(),
    };
    if body.pin.len() != 4 || !body.pin.chars().all(|c| c.is_ascii_digit()) {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({"error": "the PIN has 4 digits"})),
        )
            .into_response();
    }
    // The host calls its streamer over HTTP: off the async workers.
    let api = state.api.clone();
    let answer = tokio::task::spawn_blocking(move || api.moonlight_pin(&body.pin, &device.name))
        .await
        .unwrap_or_else(|e| Err(ApiError::unavailable(e.to_string())));
    match answer {
        Ok(answer) => Json(json!({ "answer": answer })).into_response(),
        Err(e) => (
            StatusCode::from_u16(e.status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR),
            Json(json!({"error": e.message})),
        )
            .into_response(),
    }
}

fn router(state: Arc<ServerState>) -> Router {
    Router::new()
        .route("/v1/info", get(info))
        .route("/v1/pair/start", post(pair_start))
        .route("/v1/pair/exchange", post(pair_exchange))
        .route("/v1/pair/finish", post(pair_finish))
        .route("/v1/library", get(library))
        .route("/v1/image/{game}/{kind}", get(image))
        .route("/v1/play", post(play))
        .route("/v1/quit", post(quit))
        .route("/v1/status", get(status))
        .route("/v1/downloads", get(downloads))
        .route("/v1/install", post(install))
        .route("/v1/moonlight/pin", post(moonlight_pin))
        .layer(DefaultBodyLimit::max(64 * 1024))
        .with_state(state)
}

/// Starts the HTTPS server on `addr` in its own thread; pairing devices are shared with the caller.
pub fn start(
    addr: SocketAddr,
    cert: &CertPaths,
    pairing: Arc<Mutex<Pairing>>,
    devices_path: Option<PathBuf>,
    api: Arc<dyn HostApi>,
) -> anyhow::Result<ServerHandle> {
    let listener = std::net::TcpListener::bind(addr)?;
    let local = listener.local_addr()?;
    let cert_path = cert.cert.clone();
    let key_path = cert.key.clone();
    let fingerprint = cert.fingerprint.clone();
    let state = Arc::new(ServerState {
        fingerprint: fingerprint.clone(),
        api,
        pairing,
        devices_path,
    });
    let app = router(state);
    let handle: axum_server::Handle<SocketAddr> = axum_server::Handle::new();
    let server_handle = handle.clone();
    let join = std::thread::Builder::new()
        .name("gu-link-server".into())
        .spawn(move || {
            let rt = match tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()
            {
                Ok(rt) => rt,
                Err(e) => {
                    tracing::error!("link server runtime: {e}");
                    return;
                }
            };
            rt.block_on(async move {
                let config =
                    match axum_server::tls_rustls::RustlsConfig::from_pem_file(cert_path, key_path)
                        .await
                    {
                        Ok(c) => c,
                        Err(e) => {
                            tracing::error!("link server certificate: {e}");
                            return;
                        }
                    };
                match axum_server::from_tcp_rustls(listener, config) {
                    Ok(server) => {
                        if let Err(e) = server
                            .handle(server_handle)
                            .serve(app.into_make_service())
                            .await
                        {
                            tracing::error!("link server: {e}");
                        }
                    }
                    Err(e) => tracing::error!("link server: {e}"),
                }
            });
        })?;
    Ok(ServerHandle {
        addr: local,
        fingerprint,
        handle,
        join: Some(join),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cert;
    use crate::pairing::Device;
    use crate::RemoteDownload;
    use std::sync::atomic::{AtomicBool, Ordering};

    struct FakeHost {
        items: Vec<LibraryItem>,
        image_path: PathBuf,
        code: Mutex<Option<String>>,
        played: Mutex<Vec<PlayRequest>>,
        quit: AtomicBool,
        downloads: Mutex<DownloadsView>,
        installed: Mutex<Vec<String>>,
        pins: Mutex<Vec<(String, String)>>,
    }

    impl HostApi for FakeHost {
        fn info(&self) -> Info {
            Info {
                id: "host-1".into(),
                name: "Test PC".into(),
                version: "0.1.0".into(),
                platform: "windows".into(),
                macs: vec!["AA:BB:CC:DD:EE:FF".into()],
                moonlight_app: "GameUnite".into(),
            }
        }

        fn library(&self) -> Vec<LibraryItem> {
            self.items.clone()
        }

        fn image(&self, game: &str, kind: &str) -> Option<PathBuf> {
            (game == "7" && kind == "cover").then(|| self.image_path.clone())
        }

        fn play(&self, req: PlayRequest) -> Result<(), ApiError> {
            self.played.lock().unwrap().push(req);
            Ok(())
        }

        fn quit(&self) -> Result<(), ApiError> {
            self.quit.store(true, Ordering::SeqCst);
            Ok(())
        }

        fn status(&self) -> Status {
            Status::default()
        }

        fn downloads(&self) -> DownloadsView {
            self.downloads.lock().unwrap().clone()
        }

        fn install(&self, game: &str) -> Result<(), ApiError> {
            if game != "7" {
                return Err(ApiError::bad_request("unknown game"));
            }
            self.installed.lock().unwrap().push(game.to_string());
            Ok(())
        }

        fn moonlight_pin(&self, pin: &str, client: &str) -> Result<crate::PinAnswer, ApiError> {
            self.pins
                .lock()
                .unwrap()
                .push((pin.to_string(), client.to_string()));
            Ok(crate::PinAnswer::Accepted)
        }

        fn show_code(&self, code: &str, _client: &str) {
            *self.code.lock().unwrap() = Some(code.to_string());
        }

        fn devices_changed(&self, _devices: &[Device]) {}
    }

    fn fake() -> (Arc<FakeHost>, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        let image = dir.path().join("cover.png");
        std::fs::write(&image, b"png").unwrap();
        let mut download =
            gu_downloads::Download::new("steam:7", "Game", gu_downloads::Backend::Steam, 100);
        download.progress = gu_downloads::Progress {
            done: 5,
            total: Some(10),
            speed_bps: Some(1),
            eta_s: Some(5),
        };
        let downloads = DownloadsView {
            items: vec![RemoteDownload::new(&download, Some("7".into()))],
            completed: Vec::new(),
        };
        let host = Arc::new(FakeHost {
            items: vec![LibraryItem {
                id: "7".into(),
                system: "pcgames".into(),
                name: "Game".into(),
                key: Some("steam:7".into()),
                installed: true,
                images: vec![("cover".into(), "/v1/image/7/cover".into())],
                playtime_s: 60,
                last_played: None,
                players_max: Some(1),
                genre: Some("Action".into()),
                year: Some(2020),
                description: None,
            }],
            image_path: image,
            code: Mutex::new(None),
            played: Mutex::new(Vec::new()),
            quit: AtomicBool::new(false),
            downloads: Mutex::new(downloads),
            installed: Mutex::new(Vec::new()),
            pins: Mutex::new(Vec::new()),
        });
        (host, dir)
    }

    /// The device's side of a pairing: its token, or the status of the refusal.
    async fn pair(
        client: &reqwest::Client,
        base: &str,
        fingerprint: &str,
        code: &str,
    ) -> Result<String, reqwest::StatusCode> {
        let post = async |path: &str, body: serde_json::Value| {
            let response = client
                .post(format!("{base}/v1/pair/{path}"))
                .json(&body)
                .send()
                .await
                .unwrap();
            match response.status() {
                reqwest::StatusCode::OK => Ok(response.json::<serde_json::Value>().await.unwrap()),
                status => Err(status),
            }
        };
        let (half, message) = crate::proof::Exchange::device(code, fingerprint);
        let answer = post("exchange", json!({"message": message})).await?;
        let proofs = half.finish(answer["message"].as_str().unwrap()).unwrap();
        let paired = post("finish", json!({"proof": proofs.device})).await?;
        assert_eq!(paired["proof"], proofs.host);
        Ok(paired["token"].as_str().unwrap().to_string())
    }

    #[tokio::test]
    async fn serves_info_pairing_library_images_play_and_quit() {
        let (host, dir) = fake();
        let cert = cert::ensure(&dir.path().join("remote"), "test").unwrap();
        let pairing = Arc::new(Mutex::new(Pairing::default()));
        let server = start(
            "127.0.0.1:0".parse().unwrap(),
            &cert,
            pairing.clone(),
            Some(dir.path().join("remote/devices.json")),
            host.clone(),
        )
        .unwrap();
        let base = format!("https://{}", server.addr);
        let client = reqwest::Client::builder()
            .danger_accept_invalid_certs(true)
            .build()
            .unwrap();

        let info: serde_json::Value = client
            .get(format!("{base}/v1/info"))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(info["id"], "host-1");

        assert_eq!(
            client
                .get(format!("{base}/v1/library"))
                .send()
                .await
                .unwrap()
                .status(),
            reqwest::StatusCode::UNAUTHORIZED
        );

        let response = client
            .post(format!("{base}/v1/pair/start"))
            .json(&json!({"name": "Mac"}))
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), reqwest::StatusCode::ACCEPTED);
        let code = host.code.lock().unwrap().clone().expect("a code was shown");
        assert_eq!(code.len(), 6);

        assert_eq!(
            pair(&client, &base, &server.fingerprint, "a wrong code").await,
            Err(reqwest::StatusCode::FORBIDDEN)
        );
        // A version that still sends the code itself, even the right one.
        let old = client
            .post(format!("{base}/v1/pair/finish"))
            .json(&json!({"code": code}))
            .send()
            .await
            .unwrap();
        assert_eq!(old.status(), reqwest::StatusCode::UPGRADE_REQUIRED);
        let token = pair(&client, &base, &server.fingerprint, &code)
            .await
            .unwrap();
        assert_eq!(token.len(), 64);
        assert_eq!(pairing.lock().unwrap().devices().len(), 1);

        let library: Vec<serde_json::Value> = client
            .get(format!("{base}/v1/library"))
            .bearer_auth(&token)
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(library.len(), 1);
        assert_eq!(library[0]["key"], "steam:7");

        let image = client
            .get(format!("{base}/v1/image/7/cover"))
            .bearer_auth(&token)
            .send()
            .await
            .unwrap();
        assert_eq!(image.status(), reqwest::StatusCode::OK);
        assert_eq!(image.bytes().await.unwrap().as_ref(), b"png");
        assert_eq!(
            client
                .get(format!("{base}/v1/image/../secret/cover"))
                .bearer_auth(&token)
                .send()
                .await
                .unwrap()
                .status(),
            reqwest::StatusCode::NOT_FOUND
        );

        assert_eq!(
            client
                .post(format!("{base}/v1/play"))
                .bearer_auth(&token)
                .json(&json!({"game": "7"}))
                .send()
                .await
                .unwrap()
                .status(),
            reqwest::StatusCode::ACCEPTED
        );
        {
            let played = host.played.lock().unwrap();
            assert_eq!(played[0].game, "7");
            assert_eq!(played[0].client_id.len(), 16);
        }

        assert_eq!(
            client
                .post(format!("{base}/v1/quit"))
                .bearer_auth(&token)
                .send()
                .await
                .unwrap()
                .status(),
            reqwest::StatusCode::ACCEPTED
        );
        assert!(host.quit.load(Ordering::SeqCst));
    }

    #[tokio::test]
    async fn downloads_and_install_routes() {
        let (host, dir) = fake();
        let cert = cert::ensure(&dir.path().join("remote"), "test").unwrap();
        let pairing = Arc::new(Mutex::new(Pairing::default()));
        let server = start(
            "127.0.0.1:0".parse().unwrap(),
            &cert,
            pairing,
            None,
            host.clone(),
        )
        .unwrap();
        let base = format!("https://{}", server.addr);
        let client = reqwest::Client::builder()
            .danger_accept_invalid_certs(true)
            .build()
            .unwrap();

        assert_eq!(
            client
                .get(format!("{base}/v1/downloads"))
                .send()
                .await
                .unwrap()
                .status(),
            reqwest::StatusCode::UNAUTHORIZED
        );
        assert_eq!(
            client
                .post(format!("{base}/v1/install"))
                .json(&json!({"game": "7"}))
                .send()
                .await
                .unwrap()
                .status(),
            reqwest::StatusCode::UNAUTHORIZED
        );

        client
            .post(format!("{base}/v1/pair/start"))
            .json(&json!({"name": "Mac"}))
            .send()
            .await
            .unwrap();
        let code = host.code.lock().unwrap().clone().expect("a code was shown");
        let token = pair(&client, &base, &server.fingerprint, &code)
            .await
            .unwrap();

        let downloads: serde_json::Value = client
            .get(format!("{base}/v1/downloads"))
            .bearer_auth(&token)
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(downloads["items"][0]["key"], "steam:7");
        assert_eq!(downloads["items"][0]["game"], "7");

        assert_eq!(
            client
                .post(format!("{base}/v1/install"))
                .bearer_auth(&token)
                .json(&json!({"game": "7"}))
                .send()
                .await
                .unwrap()
                .status(),
            reqwest::StatusCode::ACCEPTED
        );
        assert_eq!(host.installed.lock().unwrap().as_slice(), ["7"]);

        let refused = client
            .post(format!("{base}/v1/install"))
            .bearer_auth(&token)
            .json(&json!({"game": "9"}))
            .send()
            .await
            .unwrap();
        assert_eq!(refused.status(), reqwest::StatusCode::BAD_REQUEST);
        let body: serde_json::Value = refused.json().await.unwrap();
        assert_eq!(body["error"], "unknown game");
    }

    #[tokio::test]
    async fn a_paired_device_hands_its_moonlight_pin_to_the_host() {
        let (host, dir) = fake();
        let cert = cert::ensure(&dir.path().join("remote"), "test").unwrap();
        let pairing = Arc::new(Mutex::new(Pairing::default()));
        let server = start(
            "127.0.0.1:0".parse().unwrap(),
            &cert,
            pairing,
            None,
            host.clone(),
        )
        .unwrap();
        let base = format!("https://{}", server.addr);
        let client = reqwest::Client::builder()
            .danger_accept_invalid_certs(true)
            .build()
            .unwrap();
        let pin = |token: Option<String>, pin: &'static str| {
            let mut r = client
                .post(format!("{base}/v1/moonlight/pin"))
                .json(&json!({ "pin": pin }));
            if let Some(t) = token {
                r = r.bearer_auth(t);
            }
            r.send()
        };
        assert_eq!(
            pin(None, "1234").await.unwrap().status(),
            reqwest::StatusCode::UNAUTHORIZED
        );
        client
            .post(format!("{base}/v1/pair/start"))
            .json(&json!({"name": "Mac"}))
            .send()
            .await
            .unwrap();
        let code = host.code.lock().unwrap().clone().expect("a code was shown");
        let token = pair(&client, &base, &server.fingerprint, &code)
            .await
            .unwrap();
        assert_eq!(
            pin(Some(token.clone()), "12a4").await.unwrap().status(),
            reqwest::StatusCode::BAD_REQUEST
        );
        let ok: serde_json::Value = pin(Some(token), "0420")
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(ok["answer"], "accepted");
        assert_eq!(
            host.pins.lock().unwrap().as_slice(),
            [("0420".to_string(), "Mac".to_string())]
        );
    }

    #[tokio::test]
    async fn a_second_code_right_away_is_refused() {
        let (host, dir) = fake();
        let cert = cert::ensure(&dir.path().join("remote"), "test").unwrap();
        let server = start(
            "127.0.0.1:0".parse().unwrap(),
            &cert,
            Arc::new(Mutex::new(Pairing::default())),
            None,
            host.clone(),
        )
        .unwrap();
        let client = reqwest::Client::builder()
            .danger_accept_invalid_certs(true)
            .build()
            .unwrap();
        let url = format!("https://{}/v1/pair/start", server.addr);
        let first = client
            .post(&url)
            .json(&json!({"name": "Mac"}))
            .send()
            .await
            .unwrap();
        assert_eq!(first.status(), reqwest::StatusCode::ACCEPTED);
        let shown = host.code.lock().unwrap().clone();
        let second = client
            .post(&url)
            .json(&json!({"name": "Other"}))
            .send()
            .await
            .unwrap();
        assert_eq!(second.status(), reqwest::StatusCode::TOO_MANY_REQUESTS);
        let body: serde_json::Value = second.json().await.unwrap();
        assert_eq!(body["code"], "pairing_wait");
        assert_eq!(
            *host.code.lock().unwrap(),
            shown,
            "the code on the host's screen stays"
        );
    }

    #[tokio::test]
    async fn bodies_are_limited() {
        let (host, dir) = fake();
        let cert = cert::ensure(&dir.path().join("remote"), "test").unwrap();
        let server = start(
            "127.0.0.1:0".parse().unwrap(),
            &cert,
            Arc::new(Mutex::new(Pairing::default())),
            None,
            host,
        )
        .unwrap();
        let client = reqwest::Client::builder()
            .danger_accept_invalid_certs(true)
            .build()
            .unwrap();
        let response = client
            .post(format!("https://{}/v1/pair/start", server.addr))
            .body("x".repeat(70 * 1024))
            .header(header::CONTENT_TYPE, "application/json")
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), reqwest::StatusCode::PAYLOAD_TOO_LARGE);
    }
}
