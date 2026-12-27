//! HTTP behind a trait: the sources never touch the network in tests (`FakeHttp`).
//! URLs are never logged: ScreenScraper's carry passwords.

use std::path::Path;
use std::sync::Mutex;
use std::time::Duration;

/// Cached lists and bases are refreshed after this long.
pub const MONTH: Duration = Duration::from_secs(30 * 86_400);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Response {
    pub status: u16,
    pub body: Vec<u8>,
}

pub trait Http: Send + Sync {
    fn get(&self, url: &str) -> Result<Response, String>;

    /// A large file straight to disk (LaunchBox base). Returns the HTTP status.
    fn download(&self, url: &str, dest: &Path) -> Result<u16, String> {
        let r = self.get(url)?;
        if r.status == 200 {
            std::fs::write(dest, &r.body).map_err(|e| e.to_string())?;
        }
        Ok(r.status)
    }

    /// POST of an `application/x-www-form-urlencoded` body. URLs and bodies are never logged.
    fn post_form(&self, _url: &str, _form: &[(&str, &str)]) -> Result<Response, String> {
        Err("POST is not supported here".into())
    }

    /// Appends to `dest` from byte `offset` (HTTP `Range`). Returns 206 when the server resumed,
    /// 200 when it sent the whole file again (then `dest` is rewritten from the start).
    fn download_from(&self, url: &str, dest: &Path, offset: u64) -> Result<u16, String> {
        let _ = offset;
        self.download(url, dest)
    }
}

pub struct ReqwestHttp {
    client: reqwest::blocking::Client,
    github_token: Option<String>,
}

impl ReqwestHttp {
    /// Builds the blocking client on its own thread: reqwest refuses to start one inside an
    /// asynchronous runtime (Tauri commands).
    pub fn on_own_thread() -> Option<Self> {
        std::thread::spawn(Self::new)
            .join()
            .ok()
            .and_then(Result::ok)
    }

    pub fn new() -> Result<Self, String> {
        let client = reqwest::blocking::Client::builder()
            .user_agent(concat!("GameUnite/", env!("CARGO_PKG_VERSION")))
            .connect_timeout(Duration::from_secs(20))
            .timeout(Duration::from_secs(900))
            .build()
            .map_err(|e| e.without_url().to_string())?;
        Ok(Self {
            client,
            github_token: None,
        })
    }

    /// For the maintenance commands: without a token, GitHub answers 60 questions an hour.
    pub fn with_github_token(mut self, token: Option<String>) -> Self {
        self.github_token = token.filter(|t| !t.is_empty());
        self
    }
}

impl Http for ReqwestHttp {
    fn get(&self, url: &str) -> Result<Response, String> {
        let mut req = self.client.get(url);
        if let Some(token) = &self.github_token {
            if url.starts_with("https://api.github.com/") {
                req = req.bearer_auth(token);
            }
        }
        let r = req.send().map_err(|e| e.without_url().to_string())?;
        let status = r.status().as_u16();
        let body = r.bytes().map_err(|e| e.without_url().to_string())?.to_vec();
        Ok(Response { status, body })
    }

    fn download(&self, url: &str, dest: &Path) -> Result<u16, String> {
        let mut r = self
            .client
            .get(url)
            .send()
            .map_err(|e| e.without_url().to_string())?;
        let status = r.status().as_u16();
        if status == 200 {
            let tmp = dest.with_extension("part");
            let mut f = std::fs::File::create(&tmp).map_err(|e| e.to_string())?;
            r.copy_to(&mut f).map_err(|e| e.without_url().to_string())?;
            drop(f);
            std::fs::rename(&tmp, dest).map_err(|e| e.to_string())?;
        }
        Ok(status)
    }

    fn post_form(&self, url: &str, form: &[(&str, &str)]) -> Result<Response, String> {
        let r = self
            .client
            .post(url)
            .form(form)
            .send()
            .map_err(|e| e.without_url().to_string())?;
        let status = r.status().as_u16();
        let body = r.bytes().map_err(|e| e.without_url().to_string())?.to_vec();
        Ok(Response { status, body })
    }

    fn download_from(&self, url: &str, dest: &Path, offset: u64) -> Result<u16, String> {
        use std::io::Write;
        let mut req = self.client.get(url);
        if offset > 0 {
            req = req.header(reqwest::header::RANGE, format!("bytes={offset}-"));
        }
        let mut r = req.send().map_err(|e| e.without_url().to_string())?;
        let status = r.status().as_u16();
        let mut f = match status {
            206 => std::fs::OpenOptions::new().append(true).open(dest),
            200 => std::fs::File::create(dest),
            _ => return Ok(status),
        }
        .map_err(|e| e.to_string())?;
        r.copy_to(&mut f).map_err(|e| e.without_url().to_string())?;
        f.flush().map_err(|e| e.to_string())?;
        Ok(status)
    }
}

/// Test double: answers by part of URL (the route added last wins), 404 otherwise.
#[derive(Default)]
pub struct FakeHttp {
    routes: Mutex<Vec<(String, u16, Vec<u8>)>>,
    calls: Mutex<Vec<String>>,
}

impl FakeHttp {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn on(&self, part: &str, status: u16, body: impl Into<Vec<u8>>) -> &Self {
        self.routes.lock().expect("no test panicked here").push((
            part.to_string(),
            status,
            body.into(),
        ));
        self
    }

    pub fn calls(&self) -> Vec<String> {
        self.calls.lock().expect("no test panicked here").clone()
    }
}

impl Http for FakeHttp {
    fn get(&self, url: &str) -> Result<Response, String> {
        self.calls
            .lock()
            .expect("no test panicked here")
            .push(url.to_string());
        let routes = self.routes.lock().expect("no test panicked here");
        // Status 0: the network is cut.
        if routes
            .iter()
            .rev()
            .find(|(p, ..)| url.contains(p.as_str()))
            .is_some_and(|(_, status, _)| *status == 0)
        {
            return Err("error sending request".into());
        }
        Ok(routes
            .iter()
            .rev()
            .find(|(part, _, _)| url.contains(part.as_str()))
            .map(|(_, status, body)| Response {
                status: *status,
                body: body.clone(),
            })
            .unwrap_or(Response {
                status: 404,
                body: Vec::new(),
            }))
    }

    fn post_form(&self, url: &str, form: &[(&str, &str)]) -> Result<Response, String> {
        let body: Vec<String> = form.iter().map(|(k, v)| format!("{k}={v}")).collect();
        self.calls
            .lock()
            .expect("no test panicked here")
            .push(format!("POST {url} {}", body.join("&")));
        let routes = self.routes.lock().expect("no test panicked here");
        // Status 0: the network is cut.
        if routes
            .iter()
            .rev()
            .find(|(p, ..)| url.contains(p.as_str()))
            .is_some_and(|(_, status, _)| *status == 0)
        {
            return Err("error sending request".into());
        }
        Ok(routes
            .iter()
            .rev()
            .find(|(part, _, _)| url.contains(part.as_str()))
            .map(|(_, status, body)| Response {
                status: *status,
                body: body.clone(),
            })
            .unwrap_or(Response {
                status: 404,
                body: Vec::new(),
            }))
    }

    fn download_from(&self, url: &str, dest: &Path, offset: u64) -> Result<u16, String> {
        use std::io::Write;
        let r = self.get(url)?;
        if r.status != 200 {
            return Ok(r.status);
        }
        let start = (offset as usize).min(r.body.len());
        let mut f = std::fs::OpenOptions::new()
            .append(true)
            .create(true)
            .open(dest)
            .map_err(|e| e.to_string())?;
        f.write_all(&r.body[start..]).map_err(|e| e.to_string())?;
        Ok(if offset > 0 { 206 } else { 200 })
    }
}

/// A list kept in `file` for `max_age`; an old copy is used when the download fails.
pub fn cached(
    http: &dyn Http,
    file: &Path,
    url: &str,
    max_age: Duration,
) -> Result<Vec<u8>, String> {
    let fresh = std::fs::metadata(file)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.elapsed().ok())
        .is_some_and(|age| age < max_age);
    if fresh {
        if let Ok(b) = std::fs::read(file) {
            return Ok(b);
        }
    }
    match http.get(url) {
        Ok(r) if r.status == 200 => {
            if let Some(d) = file.parent() {
                let _ = std::fs::create_dir_all(d);
            }
            let _ = std::fs::write(file, &r.body);
            Ok(r.body)
        }
        other => std::fs::read(file).map_err(|_| match other {
            Ok(r) => format!("HTTP {}", r.status),
            Err(e) => e,
        }),
    }
}

/// Percent-encoding of a query value or a path segment.
pub fn enc(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fake_routes_and_cache() {
        let http = FakeHttp::new();
        http.on("a.txt", 200, "one");
        let tmp = tempfile::tempdir().unwrap();
        let f = tmp.path().join("c/a.txt");
        assert_eq!(cached(&http, &f, "https://x/a.txt", MONTH).unwrap(), b"one");
        http.on("a.txt", 500, "");
        assert_eq!(
            cached(&http, &f, "https://x/a.txt", MONTH).unwrap(),
            b"one",
            "fresh copy"
        );
        assert_eq!(
            cached(&http, &f, "https://x/a.txt", Duration::ZERO).unwrap(),
            b"one",
            "old copy when the download fails"
        );
        assert!(cached(&http, &tmp.path().join("none"), "https://x/b", MONTH).is_err());
        assert_eq!(http.calls().len(), 3);
        assert_eq!(enc("Zelda & co/é"), "Zelda%20%26%20co%2F%C3%A9");
    }

    #[test]
    fn fake_post_form_answers_by_url_and_records_the_body() {
        let http = FakeHttp::new();
        http.on("dorequest.php", 200, b"{\"Success\":true}".to_vec());
        let r = http
            .post_form("https://x/dorequest.php", &[("r", "login2"), ("u", "me")])
            .unwrap();
        assert_eq!(r.status, 200);
        assert_eq!(
            http.calls(),
            vec!["POST https://x/dorequest.php r=login2&u=me"]
        );
    }

    #[test]
    fn fake_download_from_skips_the_bytes_already_there() {
        let http = FakeHttp::new();
        http.on("file.7z", 200, b"0123456789".to_vec());
        let dir = tempfile::tempdir().unwrap();
        let dest = dir.path().join("file.part");
        std::fs::write(&dest, b"0123").unwrap();
        let status = http.download_from("https://x/file.7z", &dest, 4).unwrap();
        assert_eq!(status, 206);
        assert_eq!(std::fs::read(&dest).unwrap(), b"0123456789");
    }
}
