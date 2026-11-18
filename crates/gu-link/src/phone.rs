//! A one-time form a phone fills in for the TV (UX audit 2026-11-17).
//!
//! What is long to type with a controller (a Steam Web API key, a RetroAchievements web API key
//! and password) is typed on the phone instead: GameUnite shows a QR code, the phone opens this
//! page on the local network, the fields come back to the application.
//!
//! Plain HTTP on the local network, like a TV's "type on your phone" page: a phone browser
//! would refuse the self-signed certificate of the host link. The page is only reachable with a
//! random 128-bit token in its path, lives ten minutes, accepts five attempts and closes after
//! one success. Nothing typed is logged.

use axum::extract::{Path, State};
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Form, Router};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use ts_rs::TS;

/// How long the page stays open.
pub const LIFETIME: Duration = Duration::from_secs(10 * 60);
/// Wrong or refused submissions before the page closes.
pub const MAX_ATTEMPTS: u32 = 5;

/// One field of the form.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PhoneField {
    /// Form name, sent back as the key of the answer.
    pub name: String,
    pub label: String,
    #[ts(optional)]
    pub hint: Option<String>,
    /// Shown as dots.
    #[serde(default)]
    pub secret: bool,
    /// May be left empty.
    #[serde(default)]
    pub optional: bool,
}

/// A link shown above the fields (where to find a key), opened on the phone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PhoneLink {
    pub label: String,
    pub url: String,
}

/// The page, its texts already in the interface's language (the interface translates them).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PhonePage {
    /// BCP 47 language of the texts (`fr-FR`).
    pub lang: String,
    pub title: String,
    pub intro: String,
    pub fields: Vec<PhoneField>,
    pub links: Vec<PhoneLink>,
    pub submit: String,
    /// Shown on the phone once the application accepted the answer.
    pub done: String,
    /// Shown above the error when the application refused it.
    pub failed: String,
    /// Shown when the page is no longer open (expired, done, too many attempts).
    pub closed: String,
}

/// The application side: checks and uses the answer. `Err` is shown on the phone.
pub trait PhoneApi: Send + Sync + 'static {
    fn submit(&self, fields: &HashMap<String, String>) -> Result<(), String>;
}

pub struct PhoneHandle {
    /// What the QR code holds: `http://<lan ip>:<port>/p/<token>`.
    pub url: String,
    handle: axum_server::Handle<SocketAddr>,
    join: Option<std::thread::JoinHandle<()>>,
}

impl PhoneHandle {
    pub fn stop(&mut self) {
        self.handle
            .graceful_shutdown(Some(Duration::from_millis(200)));
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
    }
}

impl Drop for PhoneHandle {
    fn drop(&mut self) {
        self.stop();
    }
}

struct Inner {
    token: String,
    page: PhonePage,
    api: Arc<dyn PhoneApi>,
    opened: Instant,
    life: Duration,
    tries: Mutex<Tries>,
}

#[derive(Default)]
struct Tries {
    failed: u32,
    done: bool,
}

impl Inner {
    fn open(&self) -> bool {
        let t = self.tries.lock().unwrap_or_else(|e| e.into_inner());
        !t.done && t.failed < MAX_ATTEMPTS && self.opened.elapsed() < self.life
    }
}

/// `&`, `<`, `>`, `"` and `'` for HTML text and attributes.
pub fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

const STYLE: &str = "body{margin:0;background:#0b0c10;color:#f4f5f7;font:16px/1.5 system-ui,-apple-system,sans-serif}\
main{max-width:520px;margin:0 auto;padding:28px 20px 48px}h1{font-size:26px;margin:0 0 8px}\
p{color:#b8bcc6;margin:0 0 18px}label{display:block;font-weight:600;margin:18px 0 6px}\
small{display:block;color:#8a8f9c;margin-top:4px}input{box-sizing:border-box;width:100%;padding:14px;border-radius:12px;\
border:1px solid #2a2e38;background:#161a22;color:#f4f5f7;font-size:17px}\
button{margin-top:26px;width:100%;padding:16px;border:0;border-radius:14px;background:#f4f5f7;color:#0b0c10;\
font-size:18px;font-weight:700}a{color:#4da3ff;display:block;margin:6px 0}.err{background:#2a1419;color:#ffb3bd;\
padding:12px 14px;border-radius:12px;margin-bottom:8px}.ok{font-size:20px;color:#3ddc84}";

fn shell(lang: &str, title: &str, body: &str) -> String {
    format!(
        "<!doctype html><html lang=\"{}\"><head><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\
         <meta name=\"referrer\" content=\"no-referrer\"><title>{}</title><style>{STYLE}</style></head>\
         <body><main>{body}</main></body></html>",
        escape(lang),
        escape(title)
    )
}

/// The form, with the values already typed (except secrets) and an error above when refused.
pub fn form_html(page: &PhonePage, error: Option<&str>, typed: &HashMap<String, String>) -> String {
    let mut body = format!(
        "<h1>{}</h1><p>{}</p>",
        escape(&page.title),
        escape(&page.intro)
    );
    if let Some(e) = error {
        body.push_str(&format!(
            "<div class=\"err\"><b>{}</b><br>{}</div>",
            escape(&page.failed),
            escape(e)
        ));
    }
    for l in &page.links {
        body.push_str(&format!(
            "<a href=\"{}\" target=\"_blank\" rel=\"noopener noreferrer\">{} ↗</a>",
            escape(&l.url),
            escape(&l.label)
        ));
    }
    body.push_str("<form method=\"post\" autocomplete=\"off\">");
    for f in &page.fields {
        let value = if f.secret {
            String::new()
        } else {
            typed.get(&f.name).cloned().unwrap_or_default()
        };
        body.push_str(&format!(
            "<label for=\"{n}\">{l}</label><input id=\"{n}\" name=\"{n}\" type=\"{t}\" value=\"{v}\"{r} \
             autocapitalize=\"off\" autocorrect=\"off\" spellcheck=\"false\">",
            n = escape(&f.name),
            l = escape(&f.label),
            t = if f.secret { "password" } else { "text" },
            v = escape(&value),
            r = if f.optional { "" } else { " required" },
        ));
        if let Some(h) = &f.hint {
            body.push_str(&format!("<small>{}</small>", escape(h)));
        }
    }
    body.push_str(&format!(
        "<button type=\"submit\">{}</button></form>",
        escape(&page.submit)
    ));
    shell(&page.lang, &page.title, &body)
}

fn html(status: StatusCode, body: String) -> Response {
    (
        status,
        [
            (header::CONTENT_TYPE, "text/html; charset=utf-8"),
            (header::CACHE_CONTROL, "no-store"),
        ],
        body,
    )
        .into_response()
}

fn closed(inner: &Inner) -> Response {
    let p = &inner.page;
    html(
        StatusCode::GONE,
        shell(
            &p.lang,
            &p.title,
            &format!("<h1>{}</h1><p>{}</p>", escape(&p.title), escape(&p.closed)),
        ),
    )
}

async fn show(State(inner): State<Arc<Inner>>, Path(token): Path<String>) -> Response {
    if token != inner.token {
        return StatusCode::NOT_FOUND.into_response();
    }
    if !inner.open() {
        return closed(&inner);
    }
    html(
        StatusCode::OK,
        form_html(&inner.page, None, &HashMap::new()),
    )
}

async fn answer(
    State(inner): State<Arc<Inner>>,
    Path(token): Path<String>,
    Form(fields): Form<HashMap<String, String>>,
) -> Response {
    if token != inner.token {
        return StatusCode::NOT_FOUND.into_response();
    }
    if !inner.open() {
        return closed(&inner);
    }
    // Only the fields of the page, trimmed (a key copied with a space or a line break).
    let fields: HashMap<String, String> = inner
        .page
        .fields
        .iter()
        .map(|f| {
            let v = fields
                .get(&f.name)
                .map(|v| v.trim().to_string())
                .unwrap_or_default();
            (f.name.clone(), v)
        })
        .collect();
    let missing = inner
        .page
        .fields
        .iter()
        .any(|f| !f.optional && fields.get(&f.name).is_none_or(|v| v.is_empty()));
    if missing {
        return html(StatusCode::OK, form_html(&inner.page, None, &fields));
    }
    let api = inner.api.clone();
    let sent = fields.clone();
    let result = tokio::task::spawn_blocking(move || api.submit(&sent))
        .await
        .unwrap_or_else(|e| Err(e.to_string()));
    let mut tries = inner.tries.lock().unwrap_or_else(|e| e.into_inner());
    match result {
        Ok(()) => {
            tries.done = true;
            let p = &inner.page;
            html(
                StatusCode::OK,
                shell(
                    &p.lang,
                    &p.title,
                    &format!(
                        "<h1>{}</h1><p class=\"ok\">{}</p>",
                        escape(&p.title),
                        escape(&p.done)
                    ),
                ),
            )
        }
        Err(e) => {
            tries.failed += 1;
            if tries.failed >= MAX_ATTEMPTS {
                drop(tries);
                return closed(&inner);
            }
            html(StatusCode::OK, form_html(&inner.page, Some(&e), &fields))
        }
    }
}

fn token() -> String {
    let mut bytes = [0u8; 16];
    rand::rng().fill_bytes(&mut bytes);
    hex::encode(bytes)
}

/// Opens the page on `ip` (the address the phone reaches), on a free port, in its own thread.
pub fn start(ip: IpAddr, page: PhonePage, api: Arc<dyn PhoneApi>) -> anyhow::Result<PhoneHandle> {
    start_with(ip, page, api, LIFETIME)
}

fn start_with(
    ip: IpAddr,
    page: PhonePage,
    api: Arc<dyn PhoneApi>,
    life: Duration,
) -> anyhow::Result<PhoneHandle> {
    let listener = std::net::TcpListener::bind(SocketAddr::new(ip, 0))?;
    let port = listener.local_addr()?.port();
    let inner = Arc::new(Inner {
        token: token(),
        page,
        api,
        opened: Instant::now(),
        life,
        tries: Mutex::new(Tries::default()),
    });
    let host = match ip {
        IpAddr::V6(v6) => format!("[{v6}]"),
        IpAddr::V4(v4) => v4.to_string(),
    };
    let url = format!("http://{host}:{port}/p/{}", inner.token);
    let app = Router::new()
        .route("/p/{token}", get(show).post(answer))
        .with_state(inner);
    let handle: axum_server::Handle<SocketAddr> = axum_server::Handle::new();
    let server_handle = handle.clone();
    let join = std::thread::Builder::new()
        .name("gu-link-phone".into())
        .spawn(move || {
            let rt = match tokio::runtime::Builder::new_multi_thread()
                .worker_threads(1)
                .enable_all()
                .build()
            {
                Ok(rt) => rt,
                Err(e) => {
                    tracing::error!("phone form runtime: {e}");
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
                            tracing::error!("phone form: {e}");
                        }
                    }
                    Err(e) => tracing::error!("phone form: {e}"),
                }
            });
        })?;
    Ok(PhoneHandle {
        url,
        handle,
        join: Some(join),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::Ipv4Addr;

    fn page() -> PhonePage {
        PhonePage {
            lang: "fr-FR".into(),
            title: "Steam".into(),
            intro: "Colle ta clé <ici>".into(),
            fields: vec![
                PhoneField {
                    name: "key".into(),
                    label: "Clé".into(),
                    hint: None,
                    secret: true,
                    optional: false,
                },
                PhoneField {
                    name: "account".into(),
                    label: "Profil".into(),
                    hint: Some("facultatif".into()),
                    secret: false,
                    optional: true,
                },
            ],
            links: vec![PhoneLink {
                label: "Obtenir une clé".into(),
                url: "https://steamcommunity.com/dev/apikey".into(),
            }],
            submit: "Envoyer".into(),
            done: "C'est bon, regarde la TV".into(),
            failed: "Refusé".into(),
            closed: "Cette page est fermée".into(),
        }
    }

    /// Accepts the key `good`, refuses anything else; remembers what it got.
    struct Api {
        got: Mutex<Vec<HashMap<String, String>>>,
    }
    impl PhoneApi for Api {
        fn submit(&self, fields: &HashMap<String, String>) -> Result<(), String> {
            self.got.lock().unwrap().push(fields.clone());
            if fields.get("key").map(String::as_str) == Some("good") {
                Ok(())
            } else {
                Err("Steam answered 403".into())
            }
        }
    }

    fn api() -> Arc<Api> {
        Arc::new(Api {
            got: Mutex::new(Vec::new()),
        })
    }

    fn client() -> reqwest::blocking::Client {
        reqwest::blocking::Client::new()
    }

    fn post(url: &str, form: &[(&str, &str)]) -> (u16, String) {
        let r = client().post(url).form(form).send().unwrap();
        (r.status().as_u16(), r.text().unwrap())
    }

    #[test]
    fn escape_neutralises_html() {
        assert_eq!(
            escape("<a href=\"x\">'&'</a>"),
            "&lt;a href=&quot;x&quot;&gt;&#39;&amp;&#39;&lt;/a&gt;"
        );
    }

    #[test]
    fn the_form_shows_escaped_texts_and_never_a_typed_secret() {
        let typed = HashMap::from([
            ("key".to_string(), "s3cret".to_string()),
            ("account".to_string(), "gaben".to_string()),
        ]);
        let h = form_html(&page(), Some("<b>no</b>"), &typed);
        assert!(h.contains("Colle ta clé &lt;ici&gt;"));
        assert!(h.contains("&lt;b&gt;no&lt;/b&gt;"));
        assert!(h.contains("value=\"gaben\""));
        assert!(!h.contains("s3cret"));
        assert!(h.contains("type=\"password\""));
        assert!(h.contains("https://steamcommunity.com/dev/apikey"));
    }

    #[test]
    fn wrong_token_is_not_found_and_the_page_opens_with_the_right_one() {
        let server = start(IpAddr::V4(Ipv4Addr::LOCALHOST), page(), api()).unwrap();
        let wrong = server.url.rsplit_once('/').unwrap().0.to_string() + "/0000";
        assert_eq!(client().get(&wrong).send().unwrap().status().as_u16(), 404);
        let r = client().get(&server.url).send().unwrap();
        assert_eq!(r.status().as_u16(), 200);
        assert!(r.text().unwrap().contains("<form method=\"post\""));
    }

    #[test]
    fn refused_then_accepted_then_closed() {
        let a = api();
        let server = start(IpAddr::V4(Ipv4Addr::LOCALHOST), page(), a.clone()).unwrap();
        let (status, body) = post(&server.url, &[("key", " bad \n"), ("account", "gaben")]);
        assert_eq!(status, 200);
        assert!(body.contains("Steam answered 403"));
        assert!(body.contains("value=\"gaben\""));
        let (_, body) = post(&server.url, &[("key", "good"), ("account", "")]);
        assert!(body.contains("C&#39;est bon, regarde la TV"));
        // Trimmed, and only the page's fields.
        let got = a.got.lock().unwrap().clone();
        assert_eq!(got[0]["key"], "bad");
        assert_eq!(got[1].len(), 2);
        // Done: the page no longer takes anything.
        assert_eq!(
            client().get(&server.url).send().unwrap().status().as_u16(),
            410
        );
        assert_eq!(post(&server.url, &[("key", "good")]).0, 410);
        assert_eq!(a.got.lock().unwrap().len(), 2);
    }

    #[test]
    fn a_missing_required_field_is_not_sent() {
        let a = api();
        let server = start(IpAddr::V4(Ipv4Addr::LOCALHOST), page(), a.clone()).unwrap();
        let (status, body) = post(&server.url, &[("account", "gaben")]);
        assert_eq!(status, 200);
        assert!(body.contains("required"));
        assert!(a.got.lock().unwrap().is_empty());
    }

    #[test]
    fn too_many_attempts_close_the_page() {
        let server = start(IpAddr::V4(Ipv4Addr::LOCALHOST), page(), api()).unwrap();
        for _ in 0..MAX_ATTEMPTS - 1 {
            assert_eq!(post(&server.url, &[("key", "bad")]).0, 200);
        }
        let (status, body) = post(&server.url, &[("key", "bad")]);
        assert_eq!(status, 410);
        assert!(body.contains("Cette page est fermée"));
        assert_eq!(post(&server.url, &[("key", "good")]).0, 410);
    }

    #[test]
    fn the_page_expires() {
        let server = start_with(
            IpAddr::V4(Ipv4Addr::LOCALHOST),
            page(),
            api(),
            Duration::from_millis(50),
        )
        .unwrap();
        std::thread::sleep(Duration::from_millis(120));
        assert_eq!(
            client().get(&server.url).send().unwrap().status().as_u16(),
            410
        );
    }
}
