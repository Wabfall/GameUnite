//! End-to-end bridge, for the tests only (cargo feature `e2e-bridge`, never in a release).
//!
//! With `GAMEUNITE_E2E_BRIDGE=<port>`, the core serves on 127.0.0.1 the built interface
//! (`GAMEUNITE_E2E_UI`, `ui/dist` by default), its media (`/gu/…`, as the `gu:` scheme) and its own
//! IPC: `/__e2e/invoke` runs a command exactly as the webview would (same handlers, same ACL),
//! `/__e2e/listen` + `/__e2e/events` forward the core's events. A test browser (Playwright's
//! Chromium) loads the interface from there with `e2e/bridge-shim.js` standing in for Tauri's
//! internals: the real core, driven where the webview has no DevTools port (macOS WKWebView).
//! The app's own window stays hidden, on a blank page.

use crate::state::AppState;
use axum::body::Bytes;
use axum::extract::{Query, State};
use axum::http::{header, HeaderMap, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use axum::routing::{any, get, post};
use axum::{Json, Router};
use gu_core::sync::locked;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::{HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::ipc::{CallbackFn, InvokeBody, InvokeResponse, InvokeResponseBody};
use tauri::webview::InvokeRequest;
use tauri::{AppHandle, Listener, Manager};

/// Events kept for the browser to read; far more than a test emits between two reads.
const KEPT: usize = 20_000;

struct Bridge {
    app: AppHandle,
    /// The main webview's own URL: requests carry it, so the core sees a local origin.
    url: tauri::Url,
    ui: PathBuf,
    /// The app's Content-Security-Policy, as the bridge serves it with `index.html`.
    csp: Option<String>,
    events: Mutex<Events>,
    notify: tokio::sync::Notify,
}

#[derive(Default)]
struct Events {
    next: u64,
    queue: VecDeque<(u64, Value)>,
    listening: HashSet<String>,
}

impl Bridge {
    fn push(&self, event: &str, payload: &str) {
        let mut ev = locked(&self.events);
        ev.next += 1;
        let seq = ev.next;
        let payload: Value = serde_json::from_str(payload).unwrap_or(Value::Null);
        ev.queue.push_back((
            seq,
            json!({ "seq": seq, "event": event, "payload": payload }),
        ));
        while ev.queue.len() > KEPT {
            ev.queue.pop_front();
        }
        drop(ev);
        self.notify.notify_waiters();
    }
}

/// `npm run coverage` counts the lines these tests run too. A program writes them down when it ends by
/// itself, and the tests stop the app from outside: it writes them all along instead. (LLVM's own mode
/// for this, `%c`, counts nothing on macOS.)
#[cfg(coverage)]
fn keep_coverage() {
    std::thread::spawn(|| loop {
        std::thread::sleep(Duration::from_millis(400));
        write_coverage();
    });
}

#[cfg(coverage)]
fn write_coverage() {
    extern "C" {
        fn __llvm_profile_write_file() -> std::ffi::c_int;
    }
    // One write at a time: the thread's, or the one asked for just before the end of a test.
    static WRITING: Mutex<()> = Mutex::new(());
    let _one = locked(&WRITING);
    // SAFETY: a function of LLVM's profiling runtime, linked in every instrumented build; it takes
    // nothing and may be called at any time.
    unsafe { __llvm_profile_write_file() };
}

/// The process id: the harness checks that its own core answers, not a leftover one still holding
/// the port. It asks again before it ends the core, whose last lines are then counted.
async fn ping() -> String {
    #[cfg(coverage)]
    write_coverage();
    std::process::id().to_string()
}

/// Starts the bridge when the environment asks for it; does nothing otherwise.
pub fn start_if_asked(app: &mut tauri::App) {
    let Some(port) = std::env::var("GAMEUNITE_E2E_BRIDGE")
        .ok()
        .and_then(|p| p.parse::<u16>().ok())
    else {
        return;
    };
    #[cfg(coverage)]
    keep_coverage();
    // Tests run while Wabfall works: no Dock icon, no window, never in front of his apps.
    crate::foreground::keep_hidden();
    #[cfg(target_os = "macos")]
    app.set_activation_policy(tauri::ActivationPolicy::Prohibited);
    let app = app.handle();
    let Some(window) = app.get_webview_window("main") else {
        tracing::error!("e2e bridge: no main window");
        return;
    };
    let Ok(url) = window.url() else {
        tracing::error!("e2e bridge: the main window has no URL");
        return;
    };
    // The interface runs in the test browser only: one copy, not two talking to the same core.
    if let Ok(blank) = "about:blank".parse() {
        let _ = window.navigate(blank);
    }
    let ui = std::env::var_os("GAMEUNITE_E2E_UI")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../ui/dist"));
    let bridge = Arc::new(Bridge {
        app: app.clone(),
        url,
        ui,
        csp: {
            let security = &app.config().app.security;
            let modify = &security.dangerous_disable_asset_csp_modification;
            security
                .csp
                .as_ref()
                .map(|c| bridge_csp(&c.to_string(), |d| modify.can_modify(d)))
        },
        events: Mutex::default(),
        notify: tokio::sync::Notify::new(),
    });
    let router = Router::new()
        .route("/__e2e/ping", get(ping))
        .route("/__e2e/seq", get(seq))
        .route("/__e2e/invoke", post(invoke))
        .route("/__e2e/listen", post(listen))
        .route("/__e2e/events", get(events))
        .route("/gu/{*rest}", any(media))
        .fallback(get(file))
        .with_state(bridge);
    tauri::async_runtime::spawn(async move {
        match tokio::net::TcpListener::bind(("127.0.0.1", port)).await {
            Ok(listener) => {
                tracing::warn!("e2e bridge on http://127.0.0.1:{port}");
                if let Err(e) = axum::serve(listener, router).await {
                    tracing::error!("e2e bridge: {e}");
                }
            }
            Err(e) => tracing::error!("e2e bridge: port {port}: {e}"),
        }
    });
}

#[derive(Deserialize)]
struct Call {
    cmd: String,
    #[serde(default)]
    args: Value,
}

/// A command, through the main webview's own IPC entry: what the interface's `invoke` does.
async fn invoke(State(b): State<Arc<Bridge>>, Json(call): Json<Call>) -> Response {
    let Some(window) = b.app.get_webview_window("main") else {
        return (StatusCode::SERVICE_UNAVAILABLE, "no main window").into_response();
    };
    let webview = AsRef::<tauri::Webview>::as_ref(&window).clone();
    let args = if call.args.is_null() {
        json!({})
    } else {
        call.args
    };
    let request = InvokeRequest {
        cmd: call.cmd,
        callback: CallbackFn(0),
        error: CallbackFn(1),
        url: b.url.clone(),
        body: InvokeBody::Json(args),
        headers: Default::default(),
        invoke_key: b.app.invoke_key().to_string(),
    };
    let (tx, rx) = tokio::sync::oneshot::channel::<InvokeResponse>();
    // Synchronous commands run on the main thread, as they do when the webview calls them.
    let sent = b.app.run_on_main_thread(move || {
        webview.on_message(
            request,
            Box::new(move |_webview, _cmd, response, _ok, _err| {
                let _ = tx.send(response);
            }),
        );
    });
    if let Err(e) = sent {
        return (StatusCode::SERVICE_UNAVAILABLE, e.to_string()).into_response();
    }
    match rx.await {
        Ok(InvokeResponse::Ok(InvokeResponseBody::Json(s))) => {
            ([(header::CONTENT_TYPE, "application/json")], s).into_response()
        }
        Ok(InvokeResponse::Ok(InvokeResponseBody::Raw(bytes))) => {
            ([(header::CONTENT_TYPE, "application/octet-stream")], bytes).into_response()
        }
        Ok(InvokeResponse::Err(e)) => (
            StatusCode::UNPROCESSABLE_ENTITY,
            [(header::CONTENT_TYPE, "application/json")],
            e.0.to_string(),
        )
            .into_response(),
        // Refused before a handler ran (invoke key): the responder was dropped.
        Err(_) => (StatusCode::INTERNAL_SERVER_ERROR, "no response").into_response(),
    }
}

#[derive(Deserialize)]
struct ListenTo {
    event: String,
}

/// The browser listens to `event`: the core's emits of it are queued for `/__e2e/events`.
async fn listen(State(b): State<Arc<Bridge>>, Json(l): Json<ListenTo>) -> StatusCode {
    let new = locked(&b.events).listening.insert(l.event.clone());
    if new {
        let bridge = b.clone();
        let name = l.event.clone();
        b.app
            .listen_any(l.event, move |e| bridge.push(&name, e.payload()));
    }
    StatusCode::NO_CONTENT
}

/// The last event's number: a page that (re)loads starts after it, not with the past ones.
async fn seq(State(b): State<Arc<Bridge>>) -> String {
    locked(&b.events).next.to_string()
}

#[derive(Deserialize)]
struct After {
    #[serde(default)]
    after: u64,
}

/// Events after `after`, waiting up to 20 s for one (long polling).
async fn events(State(b): State<Arc<Bridge>>, Query(a): Query<After>) -> Json<Vec<Value>> {
    for _ in 0..2 {
        // Registered before reading the queue: an event pushed in between still wakes it.
        let notified = b.notify.notified();
        let out: Vec<Value> = locked(&b.events)
            .queue
            .iter()
            .filter(|(seq, _)| *seq > a.after)
            .map(|(_, v)| v.clone())
            .collect();
        if !out.is_empty() {
            return Json(out);
        }
        let _ = tokio::time::timeout(Duration::from_secs(20), notified).await;
    }
    Json(Vec::new())
}

/// `/gu/<path>`: what the `gu:` scheme answers.
async fn media(State(b): State<Arc<Bridge>>, uri: Uri, headers: HeaderMap) -> Response {
    let rest = uri.path().trim_start_matches("/gu");
    let query = uri.query().map(|q| format!("?{q}")).unwrap_or_default();
    let mut req = tauri::http::Request::builder().uri(format!("gu://localhost{rest}{query}"));
    if let Some(range) = headers.get(header::RANGE).and_then(|v| v.to_str().ok()) {
        req = req.header(tauri::http::header::RANGE, range);
    }
    let Ok(req) = req.body(Vec::new()) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    let app = b.app.clone();
    let Ok(resp) = tokio::task::spawn_blocking(move || {
        crate::protocol::respond(&app.state::<AppState>(), &req)
    })
    .await
    else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    let mut out = Response::builder().status(resp.status().as_u16());
    for (k, v) in resp.headers() {
        out = out.header(k.as_str(), v.as_bytes());
    }
    out.body(axum::body::Body::from(resp.into_body()))
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

/// The built interface (`index.html` for `/`).
async fn file(State(b): State<Arc<Bridge>>, uri: Uri) -> Response {
    let rel = uri.path().trim_start_matches('/');
    let rel = if rel.is_empty() { "index.html" } else { rel };
    if rel.split('/').any(|p| p == ".." || p.contains('\\')) {
        return StatusCode::BAD_REQUEST.into_response();
    }
    let path = b.ui.join(rel);
    let Ok(bytes) = tokio::fs::read(&path).await else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let mime = match path.extension().and_then(|e| e.to_str()).unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript",
        "css" => "text/css",
        "json" => "application/json",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "woff2" => "font/woff2",
        "woff" => "font/woff",
        "wasm" => "application/wasm",
        "mp3" => "audio/mpeg",
        "ogg" => "audio/ogg",
        "wav" => "audio/wav",
        "mp4" => "video/mp4",
        _ => "application/octet-stream",
    };
    let mut resp = ([(header::CONTENT_TYPE, mime)], Bytes::from(bytes)).into_response();
    if mime.starts_with("text/html") {
        if let Some(csp) = b.csp.as_deref().and_then(|c| c.parse().ok()) {
            resp.headers_mut()
                .insert(header::CONTENT_SECURITY_POLICY, csp);
        }
    }
    resp
}

/// The app's policy for the test browser, as the WebView applies it: the same directives, with
/// `'self'` wherever the app names its own schemes (`ipc:`, `gu:`, `http://*.localhost`), which
/// the bridge serves from its own origin, and the nonce Tauri adds to `script-src` and
/// `style-src` unless the config turns that off (`can_modify`). With a nonce the browser ignores
/// `'unsafe-inline'`: a run-time `<style>` the app refuses is refused here too. Without it the
/// macOS and Linux suites missed the blocked theme stylesheets that only Windows showed.
fn bridge_csp(csp: &str, can_modify: impl Fn(&str) -> bool) -> String {
    csp.split(';')
        .map(str::trim)
        .filter(|d| !d.is_empty())
        .map(|d| {
            let name = d.split_whitespace().next().unwrap_or("");
            let mut out = d.to_string();
            let own = d.split_whitespace().skip(1).any(|s| {
                s.starts_with("ipc:") || s.starts_with("gu:") || s.ends_with(".localhost")
            });
            if own && !d.split_whitespace().any(|s| s == "'self'") {
                out.push_str(" 'self'");
            }
            if matches!(name, "script-src" | "style-src") && can_modify(name) {
                out.push_str(" 'nonce-gu-e2e'");
            }
            out
        })
        .collect::<Vec<_>>()
        .join("; ")
}

#[cfg(test)]
mod tests {
    use super::bridge_csp;

    const APP: &str = "default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; media-src http://gu.localhost gu:; connect-src ipc: http://ipc.localhost";

    #[test]
    fn the_app_policy_with_self_where_it_names_its_own_schemes() {
        assert_eq!(
            bridge_csp(APP, |d| d != "style-src"),
            "default-src 'self'; script-src 'self' 'nonce-gu-e2e'; style-src 'self' 'unsafe-inline'; media-src http://gu.localhost gu: 'self'; connect-src ipc: http://ipc.localhost 'self'"
        );
    }

    #[test]
    fn the_nonce_tauri_adds_is_added_unless_turned_off() {
        assert!(
            bridge_csp(APP, |_| true).contains("style-src 'self' 'unsafe-inline' 'nonce-gu-e2e'")
        );
        assert!(!bridge_csp(APP, |_| false).contains("nonce"));
    }
}
