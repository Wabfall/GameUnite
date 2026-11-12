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
}

pub struct ReqwestHttp {
    client: reqwest::blocking::Client,
}

impl ReqwestHttp {
    pub fn new() -> Result<Self, String> {
        let client = reqwest::blocking::Client::builder()
            .user_agent(concat!("GameUnite/", env!("CARGO_PKG_VERSION")))
            .connect_timeout(Duration::from_secs(20))
            .timeout(Duration::from_secs(900))
            .build()
            .map_err(|e| e.without_url().to_string())?;
        Ok(Self { client })
    }
}

impl Http for ReqwestHttp {
    fn get(&self, url: &str) -> Result<Response, String> {
        let r = self
            .client
            .get(url)
            .send()
            .map_err(|e| e.without_url().to_string())?;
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
        self.routes
            .lock()
            .unwrap()
            .push((part.to_string(), status, body.into()));
        self
    }

    pub fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }
}

impl Http for FakeHttp {
    fn get(&self, url: &str) -> Result<Response, String> {
        self.calls.lock().unwrap().push(url.to_string());
        let routes = self.routes.lock().unwrap();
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
}
