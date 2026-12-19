//! The streamer's web interface (Sunshine or Apollo, `https://localhost:47990`): the login
//! GameUnite keeps for it and the call that accepts a Moonlight pairing PIN (R1).
//!
//! GameUnite creates the login itself when it installed the streamer (`--creds`); for a
//! streamer the player installed, the player gives theirs once (or types the PIN in its page).
//! Sunshine checks HTTP Basic on `POST /api/pin`; Apollo wants a session cookie from
//! `POST /api/login` first. Both take `{"pin", "name"}`.

use crate::credentials::Secrets;
use serde::{Deserialize, Serialize};

/// Credential-store entry of the login, as JSON.
pub const SECRET_ENTRY: &str = "remote/streamer-web";
/// User name of a login GameUnite created.
pub const GAMEUNITE_USER: &str = "gameunite";
/// The web interface of the streamer on this PC.
pub const LOCAL_URL: &str = "https://localhost:47990";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WebLogin {
    pub user: String,
    pub password: String,
}

/// A new login for a streamer GameUnite installs: letters and digits only, so it passes
/// unquoted through PowerShell and the streamer's command line.
pub fn new_login() -> WebLogin {
    use rand::Rng;
    const CHARS: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz23456789";
    let mut rng = rand::rng();
    let password = (0..24)
        .map(|_| CHARS[(rng.next_u32() as usize) % CHARS.len()] as char)
        .collect();
    WebLogin {
        user: GAMEUNITE_USER.into(),
        password,
    }
}

pub fn load(secrets: &dyn Secrets) -> Option<WebLogin> {
    serde_json::from_str(&secrets.get(SECRET_ENTRY)?).ok()
}

pub fn save(secrets: &dyn Secrets, login: &WebLogin) -> anyhow::Result<()> {
    secrets.set(SECRET_ENTRY, &serde_json::to_string(login)?)
}

/// What became of a PIN sent to the streamer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PinResult {
    /// The streamer took it: Moonlight's pairing completes.
    Accepted,
    /// No Moonlight is waiting yet (or the PIN did not match); worth trying again shortly.
    NotWaiting,
    /// The login was refused: the player must give it again or type the PIN themselves.
    LoginRefused,
}

/// Sends `pin` for the device `name` to the streamer at `base` (normally [`LOCAL_URL`]).
pub fn send_pin(base: &str, login: &WebLogin, pin: &str, name: &str) -> anyhow::Result<PinResult> {
    // The streamer's certificate is its own self-signed one; only localhost is ever called.
    let client = reqwest::blocking::Client::builder()
        .danger_accept_invalid_certs(true)
        .timeout(std::time::Duration::from_secs(10))
        .build()?;
    let json = |v: serde_json::Value| serde_json::to_vec(&v).unwrap_or_default();
    let body = json(serde_json::json!({ "pin": pin, "name": name }));
    let url = format!("{base}/api/pin");
    let post = |url: &str, body: Vec<u8>| {
        client
            .post(url)
            .header(reqwest::header::CONTENT_TYPE, "application/json")
            .body(body)
    };
    // Sunshine: HTTP Basic.
    let resp = post(&url, body.clone())
        .basic_auth(&login.user, Some(&login.password))
        .send()?;
    let resp = if resp.status() == reqwest::StatusCode::UNAUTHORIZED {
        // Apollo: a session cookie first.
        let logged = post(
            &format!("{base}/api/login"),
            json(serde_json::json!({ "username": login.user, "password": login.password })),
        )
        .send()?;
        let cookie = logged
            .headers()
            .get_all(reqwest::header::SET_COOKIE)
            .iter()
            .filter_map(|v| v.to_str().ok())
            .find_map(auth_cookie);
        let Some(cookie) = cookie.filter(|_| logged.status().is_success()) else {
            return Ok(PinResult::LoginRefused);
        };
        let resp = post(&url, body)
            .header(reqwest::header::COOKIE, cookie)
            .send()?;
        if resp.status() == reqwest::StatusCode::UNAUTHORIZED {
            return Ok(PinResult::LoginRefused);
        }
        resp
    } else {
        resp
    };
    if !resp.status().is_success() {
        anyhow::bail!("the streamer answered {} to the PIN", resp.status());
    }
    Ok(pin_status(&resp.text().unwrap_or_default()))
}

/// `auth=<value>` of Apollo's `Set-Cookie: auth=…; Secure; …`.
fn auth_cookie(set_cookie: &str) -> Option<String> {
    let first = set_cookie.split(';').next()?.trim();
    first.starts_with("auth=").then(|| first.to_string())
}

/// `{"status": true}` (older builds: `"true"`) when a pairing was waiting for this PIN.
pub fn pin_status(body: &str) -> PinResult {
    let v: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
    match v.get("status") {
        Some(serde_json::Value::Bool(true)) => PinResult::Accepted,
        Some(serde_json::Value::String(s)) if s == "true" => PinResult::Accepted,
        _ => PinResult::NotWaiting,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_logins_are_long_and_plain() {
        let a = new_login();
        assert_eq!(a.user, "gameunite");
        assert_eq!(a.password.len(), 24);
        assert!(a.password.chars().all(|c| c.is_ascii_alphanumeric()));
        assert_ne!(a.password, new_login().password);
    }

    #[test]
    fn the_pin_status_is_read_from_either_form() {
        assert_eq!(pin_status(r#"{"status":true}"#), PinResult::Accepted);
        assert_eq!(pin_status(r#"{"status":"true"}"#), PinResult::Accepted);
        assert_eq!(pin_status(r#"{"status":false}"#), PinResult::NotWaiting);
        assert_eq!(pin_status(""), PinResult::NotWaiting);
    }

    #[test]
    fn apollos_session_cookie_is_kept_without_its_attributes() {
        assert_eq!(
            auth_cookie("auth=abc123; Secure; SameSite=Strict; Max-Age=2592000; Path=/").as_deref(),
            Some("auth=abc123")
        );
        assert_eq!(auth_cookie("other=1; Path=/"), None);
    }

    #[test]
    fn the_login_round_trips_through_the_store() {
        let s = crate::credentials::MemSecrets::default();
        assert!(load(&s).is_none());
        let l = new_login();
        save(&s, &l).unwrap();
        assert_eq!(load(&s), Some(l));
    }
}
