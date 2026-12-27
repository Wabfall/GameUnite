//! Sign-in windows for Epic (through Legendary) and GOG (through gogdl): the store's own page
//! runs in a GameUnite window with no IPC permission, and only the authorization code it
//! returns leaves it.

use crate::state::AppState;
use gu_app::store_auth::{self, EPIC_REDIRECT_PAGE};
use gu_pcgames::Store;
use std::sync::mpsc;
use std::time::Duration;
use tauri::{AppHandle, Manager as _, WebviewUrl, WebviewWindowBuilder};

const LABEL: &str = "store-auth";
/// How long the window may stay open.
const TIMEOUT: Duration = Duration::from_secs(300);

/// `epic` or `gog`.
pub fn store_of(name: &str) -> Result<Store, String> {
    match name {
        "epic" => Ok(Store::Epic),
        "gog" => Ok(Store::Gog),
        other => Err(format!("unknown store {other}")),
    }
}

/// Opens the store's page, waits for the code (or the user closing the window) and exchanges
/// it. Blocking: run it on a worker thread.
pub fn connect(app: &AppHandle, store: Store) -> Result<(), String> {
    if let Some(old) = app.get_webview_window(LABEL) {
        let _ = old.close();
    }
    let url = match store {
        Store::Epic => store_auth::epic_login_url(),
        Store::Gog => store_auth::gog_login_url(),
        _ => return Err("sign-in is for Epic and GOG only".into()),
    };
    let url = tauri::Url::parse(&url).map_err(|e| e.to_string())?;
    let (tx, rx) = mpsc::channel::<String>();

    let nav_app = app.clone();
    let nav_tx = tx.clone();
    let nav_store = store;
    let mut builder = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::External(url))
        .title(match store {
            Store::Epic => "Epic Games",
            _ => "GOG",
        })
        .inner_size(560.0, 780.0)
        .on_navigation(move |url| {
            let code = match nav_store {
                Store::Epic => url
                    .as_str()
                    .strip_prefix("gameunite-auth://epic?code=")
                    .and_then(urlencoding_decode),
                _ => store_auth::gog_code(url.as_str()),
            };
            if let Some(code) = code {
                let _ = nav_tx.send(code);
                if let Some(w) = nav_app.get_webview_window(LABEL) {
                    let _ = w.close();
                }
                return false;
            }
            true
        });

    if store == Store::Epic {
        builder = builder.on_page_load(|window, payload| {
            if payload.url().as_str().starts_with(EPIC_REDIRECT_PAGE) {
                // Only the page's own JSON is read, and only its authorization code is kept.
                let _ = window.eval(
                    "try{const j=JSON.parse(document.body.innerText);\
                     if(j.authorizationCode){location.replace('gameunite-auth://epic?code='+\
                     encodeURIComponent(j.authorizationCode));}}catch(e){}",
                );
            }
        });
    }

    let window = builder.build().map_err(|e| e.to_string())?;
    let code = match rx.recv_timeout(TIMEOUT) {
        Ok(c) => c,
        Err(_) => {
            let _ = window.close();
            return Err("sign-in cancelled".into());
        }
    };
    let _ = window.close();
    let state = app.state::<AppState>();
    state
        .store_connect_code(store, &code)
        .map_err(|e| format!("{e:#}"))?;
    crate::commands::library::start_import(app.clone());
    Ok(())
}

/// `encodeURIComponent` made the code URL-safe; put the few characters it escapes back.
fn urlencoding_decode(s: &str) -> Option<String> {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = s.get(i + 1..i + 3)?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stores_are_named_epic_and_gog() {
        assert_eq!(store_of("epic").unwrap(), Store::Epic);
        assert_eq!(store_of("gog").unwrap(), Store::Gog);
        assert!(store_of("steam").is_err());
    }

    #[test]
    fn encoded_codes_are_decoded() {
        assert_eq!(urlencoding_decode("a%2Bb%20c").as_deref(), Some("a+b c"));
        assert_eq!(urlencoding_decode("plain").as_deref(), Some("plain"));
        assert_eq!(urlencoding_decode("%zz"), None);
    }
}
