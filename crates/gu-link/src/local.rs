//! The host's local endpoint: what `gameunite --stream-session` asks the running instance.
//!
//! Plain HTTP on 127.0.0.1 with a random secret: Apollo/Sunshine starts the process on the
//! same PC, and the file is readable by the user only.

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

/// `local.json`: where the running GameUnite listens for its stream session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalInfo {
    pub port: u16,
    pub secret: String,
}

/// Answer of `POST /local/session`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionReply {
    /// A game was requested and has ended.
    Played { played_s: u64 },
    /// No game requested: the interface is shown in the stream.
    Ui,
}

/// The application side of the local endpoint.
pub trait SessionApi: Send + Sync + 'static {
    /// Blocks while the requested game runs.
    fn session(&self) -> SessionReply;

    /// A game was asked for while the stream shows the interface: it must ask for a session
    /// again, no other stream will.
    fn waiting(&self) -> bool {
        false
    }
}

pub struct LocalHandle {
    pub port: u16,
    handle: axum_server::Handle<SocketAddr>,
    join: Option<std::thread::JoinHandle<()>>,
}

impl LocalHandle {
    pub fn stop(&mut self) {
        self.handle
            .graceful_shutdown(Some(Duration::from_millis(200)));
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
    }
}

impl Drop for LocalHandle {
    fn drop(&mut self) {
        self.stop();
    }
}

pub fn info_path(remote_dir: &Path) -> PathBuf {
    remote_dir.join("local.json")
}

pub fn write_info(remote_dir: &Path, info: &LocalInfo) -> anyhow::Result<()> {
    std::fs::create_dir_all(remote_dir)?;
    let path = info_path(remote_dir);
    let tmp = path.with_extension("json.tmp");
    crate::write_private(&tmp, &serde_json::to_vec(info)?)?;
    std::fs::rename(&tmp, &path)?;
    Ok(())
}

pub fn read_info(remote_dir: &Path) -> Option<LocalInfo> {
    std::fs::read_to_string(info_path(remote_dir))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
}

pub fn remove_info(remote_dir: &Path) {
    let _ = std::fs::remove_file(info_path(remote_dir));
}

struct State_ {
    secret: String,
    api: Arc<dyn SessionApi>,
}

fn secret_ok(headers: &HeaderMap, secret: &str) -> bool {
    let given = headers
        .get("x-gameunite-secret")
        .and_then(|v| v.to_str().ok())
        .or_else(|| {
            headers
                .get(axum::http::header::AUTHORIZATION)
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.strip_prefix("Bearer "))
        });
    given.is_some_and(|g| g == secret)
}

async fn session(State(state): State<Arc<State_>>, headers: HeaderMap) -> Response {
    if !secret_ok(&headers, &state.secret) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let api = state.api.clone();
    let reply = tokio::task::spawn_blocking(move || api.session())
        .await
        .unwrap_or(SessionReply::Ui);
    match reply {
        SessionReply::Played { played_s } => {
            Json(serde_json::json!({"played_s": played_s})).into_response()
        }
        SessionReply::Ui => Json(serde_json::json!({"ui": true})).into_response(),
    }
}

async fn alive(State(state): State<Arc<State_>>, headers: HeaderMap) -> Response {
    if secret_ok(&headers, &state.secret) {
        Json(serde_json::json!({"waiting": state.api.waiting()})).into_response()
    } else {
        StatusCode::UNAUTHORIZED.into_response()
    }
}

/// Starts the local endpoint on 127.0.0.1:0 in its own thread.
pub fn start(secret: &str, api: Arc<dyn SessionApi>) -> anyhow::Result<LocalHandle> {
    let listener = std::net::TcpListener::bind("127.0.0.1:0")?;
    let port = listener.local_addr()?.port();
    let state = Arc::new(State_ {
        secret: secret.to_string(),
        api,
    });
    let app = Router::new()
        .route("/local/session", post(session))
        .route("/local/alive", get(alive))
        .with_state(state);
    let handle: axum_server::Handle<SocketAddr> = axum_server::Handle::new();
    let server_handle = handle.clone();
    let join = std::thread::Builder::new()
        .name("gu-link-local".into())
        .spawn(move || {
            let rt = match tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()
            {
                Ok(rt) => rt,
                Err(e) => {
                    tracing::error!("local session runtime: {e}");
                    return;
                }
            };
            rt.block_on(async move {
                match axum_server::from_tcp(listener) {
                    Ok(server) => {
                        if let Err(e) = server
                            .handle(server_handle)
                            .serve(app.into_make_service())
                            .await
                        {
                            tracing::error!("local session: {e}");
                        }
                    }
                    Err(e) => tracing::error!("local session: {e}"),
                }
            });
        })?;
    Ok(LocalHandle {
        port,
        handle,
        join: Some(join),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    #[cfg(unix)]
    #[test]
    fn the_local_secret_is_readable_by_its_owner_only() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let info = LocalInfo {
            port: 1,
            secret: "s".into(),
        };
        write_info(dir.path(), &info).unwrap();
        let path = info_path(dir.path());
        let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
        assert_eq!(read_info(dir.path()), Some(info));
    }

    struct UiApi;
    impl SessionApi for UiApi {
        fn session(&self) -> SessionReply {
            SessionReply::Ui
        }
    }

    struct PlayApi {
        rx: std::sync::Mutex<Option<mpsc::Receiver<u64>>>,
    }
    impl SessionApi for PlayApi {
        fn session(&self) -> SessionReply {
            let rx = self.rx.lock().unwrap().take().expect("one session");
            SessionReply::Played {
                played_s: rx.recv().unwrap_or(0),
            }
        }
    }

    fn client() -> reqwest::blocking::Client {
        reqwest::blocking::Client::new()
    }

    #[test]
    fn ui_reply_is_immediate() {
        let server = start("s3cret", Arc::new(UiApi)).unwrap();
        let body: serde_json::Value = client()
            .post(format!("http://127.0.0.1:{}/local/session", server.port))
            .header("x-gameunite-secret", "s3cret")
            .send()
            .unwrap()
            .json()
            .unwrap();
        assert_eq!(body["ui"], true);
        assert_eq!(
            client()
                .post(format!("http://127.0.0.1:{}/local/session", server.port))
                .send()
                .unwrap()
                .status(),
            reqwest::StatusCode::UNAUTHORIZED
        );
    }

    #[test]
    fn played_reply_waits_for_the_game() {
        let (tx, rx) = mpsc::channel();
        let server = start(
            "s3cret",
            Arc::new(PlayApi {
                rx: std::sync::Mutex::new(Some(rx)),
            }),
        )
        .unwrap();
        let url = format!("http://127.0.0.1:{}/local/session", server.port);
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(250));
            let _ = tx.send(42);
        });
        let started = std::time::Instant::now();
        let body: serde_json::Value = client()
            .post(url)
            .header("x-gameunite-secret", "s3cret")
            .send()
            .unwrap()
            .json()
            .unwrap();
        assert_eq!(body["played_s"], 42);
        assert!(started.elapsed() >= Duration::from_millis(200));
    }
}
