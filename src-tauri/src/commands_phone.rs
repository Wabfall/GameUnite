//! Signing in from a phone (UX audit 2026-11-17): Steam and RetroAchievements ask for a long
//! key, painful to type with a controller. GameUnite opens a one-time form on the local network
//! (`gu_link::phone`), shows its address as a QR code, and the phone fills it in.

use crate::state::AppState;
use gu_link::phone::{PhoneApi, PhoneHandle, PhonePage};
use serde::Serialize;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager as _};
use ts_rs::TS;

type CmdResult<T> = Result<T, String>;

/// What the phone signs in to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Steam,
    Cheevos,
}

impl Kind {
    fn parse(s: &str) -> CmdResult<Self> {
        match s {
            "steam" => Ok(Self::Steam),
            "cheevos" => Ok(Self::Cheevos),
            _ => Err(format!("unknown phone form: {s}")),
        }
    }

    fn id(self) -> &'static str {
        match self {
            Self::Steam => "steam",
            Self::Cheevos => "cheevos",
        }
    }
}

/// The open form: one at a time.
static OPEN: Mutex<Option<PhoneHandle>> = Mutex::new(None);

/// The address to show: the page and its QR code.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PhoneFormInfo {
    pub url: String,
    /// The QR code of `url`, as an SVG document.
    pub qr_svg: String,
}

/// Sent once the phone's answer was accepted (the dialog closes, the settings reload).
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PhoneFormDone {
    pub kind: String,
    /// Steam: games owned.
    #[ts(optional)]
    pub games: Option<usize>,
}

struct Api {
    app: AppHandle,
    kind: Kind,
}

fn field<'a>(fields: &'a HashMap<String, String>, name: &str) -> &'a str {
    fields.get(name).map(String::as_str).unwrap_or("")
}

impl PhoneApi for Api {
    fn submit(&self, fields: &HashMap<String, String>) -> Result<(), String> {
        // reqwest's blocking client must run outside any asynchronous runtime: own thread.
        let app = self.app.clone();
        let kind = self.kind;
        let fields = fields.clone();
        let games = std::thread::spawn(move || -> Result<Option<usize>, String> {
            let state = app.state::<AppState>();
            match kind {
                Kind::Steam => state
                    .steam_connect(field(&fields, "key"), Some(field(&fields, "account")))
                    .map(Some),
                Kind::Cheevos => state
                    .cheevos_login(
                        field(&fields, "user"),
                        field(&fields, "key"),
                        field(&fields, "password"),
                    )
                    .map(|()| None),
            }
            .map_err(|e| format!("{e:#}"))
        })
        .join()
        .map_err(|_| "background task failed".to_string())??;
        tracing::info!("{} signed in from a phone", kind.id());
        if kind == Kind::Steam {
            crate::commands::start_import(self.app.clone());
        }
        let _ = self.app.emit(
            "phone_form_done",
            PhoneFormDone {
                kind: kind.id().to_string(),
                games,
            },
        );
        Ok(())
    }
}

fn qr_svg(url: &str) -> CmdResult<String> {
    let code = qrcode::QrCode::new(url.as_bytes()).map_err(|e| e.to_string())?;
    Ok(code
        .render::<qrcode::render::svg::Color>()
        .min_dimensions(240, 240)
        .quiet_zone(true)
        .dark_color(qrcode::render::svg::Color("#0b0c10"))
        .light_color(qrcode::render::svg::Color("#ffffff"))
        .build())
}

/// Opens the form for `kind` (`steam`, `cheevos`) with the texts of the interface's language.
#[tauri::command(async)]
pub fn phone_form_start(app: AppHandle, kind: String, page: PhonePage) -> CmdResult<PhoneFormInfo> {
    let kind = Kind::parse(&kind)?;
    app.state::<AppState>()
        .require_full()
        .map_err(|e| e.to_string())?;
    // Listens on the local-network address only, not on every interface.
    let ip = gu_link::mdns::local_ip()
        .filter(|ip| !ip.is_loopback() && !ip.is_unspecified())
        .ok_or_else(|| "no_network".to_string())?;
    let mut open = OPEN.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(mut old) = open.take() {
        old.stop();
    }
    let handle =
        gu_link::phone::start(ip, page, Arc::new(Api { app, kind })).map_err(|e| e.to_string())?;
    let url = handle.url.clone();
    let info = PhoneFormInfo {
        qr_svg: qr_svg(&url)?,
        url,
    };
    *open = Some(handle);
    Ok(info)
}

/// Closes the form (the dialog closed, or the answer was accepted).
#[tauri::command(async)]
pub fn phone_form_stop() {
    if let Some(mut h) = OPEN.lock().unwrap_or_else(|e| e.into_inner()).take() {
        h.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_qr_code_is_an_svg() {
        let svg = qr_svg("http://192.168.1.20:52000/p/0123456789abcdef0123456789abcdef").unwrap();
        assert!(svg.starts_with("<?xml") || svg.starts_with("<svg"));
        assert!(svg.contains("</svg>"));
    }

    #[test]
    fn only_known_forms() {
        assert_eq!(Kind::parse("steam").unwrap(), Kind::Steam);
        assert_eq!(Kind::parse("cheevos").unwrap(), Kind::Cheevos);
        assert!(Kind::parse("epic").is_err());
    }
}
