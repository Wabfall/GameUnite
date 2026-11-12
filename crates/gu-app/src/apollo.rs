//! The "GameUnite" application in Apollo/Sunshine's `apps.json`.

use anyhow::{anyhow, bail, Context};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::Command;
use ts_rs::TS;

pub const APP_NAME: &str = "GameUnite";
pub const STREAM_SESSION_FLAG: &str = "--stream-session";
/// Tauri's 32x32 icon, copied next to the config when the app is added.
pub const GAMEUNITE_ICON: &[u8] = include_bytes!("../../../src-tauri/icons/32x32.png");

/// What Settings › Remote play shows about Apollo/Sunshine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ApolloStatus {
    pub installed: bool,
    pub service: Option<String>,
    pub service_running: bool,
    pub apps_path: Option<String>,
    pub app_present: bool,
}

impl Default for ApolloStatus {
    fn default() -> Self {
        Self {
            installed: false,
            service: None,
            service_running: false,
            apps_path: None,
            app_present: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Located {
    pub apps: PathBuf,
    pub service: Option<String>,
}

fn program_files() -> PathBuf {
    std::env::var_os("ProgramFiles")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Program Files"))
}

/// `file_apps` of `sunshine.conf`, relative to the config folder when needed.
fn apps_from_conf(conf: &Path, default: &Path) -> PathBuf {
    let Ok(text) = std::fs::read_to_string(conf) else {
        return default.to_path_buf();
    };
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        if key.trim() == "file_apps" && !value.trim().is_empty() {
            let path = PathBuf::from(value.trim());
            return if path.is_absolute() {
                path
            } else {
                conf.parent().unwrap_or(Path::new(".")).join(path)
            };
        }
    }
    default.to_path_buf()
}

/// Apollo first, then Sunshine; `sunshine.conf`'s `file_apps` wins for both.
pub fn locate() -> Option<Located> {
    let candidates = [
        (program_files().join("Apollo"), "ApolloService"),
        (program_files().join("Sunshine"), "SunshineService"),
    ];
    for (dir, service) in candidates {
        let config = dir.join("config");
        let default = config.join("apps.json");
        if !default.is_file() && !config.join("sunshine.conf").is_file() {
            continue;
        }
        let apps = apps_from_conf(&config.join("sunshine.conf"), &default);
        if apps.is_file() || config.is_dir() {
            return Some(Located {
                apps,
                service: Some(service.to_string()),
            });
        }
    }
    None
}

fn service_running(service: &str) -> bool {
    #[cfg(windows)]
    {
        let Ok(out) = Command::new("sc").args(["query", service]).output() else {
            return false;
        };
        String::from_utf8_lossy(&out.stdout).contains("RUNNING")
    }
    #[cfg(not(windows))]
    {
        let _ = service;
        false
    }
}

pub fn status() -> ApolloStatus {
    let Some(loc) = locate() else {
        return ApolloStatus::default();
    };
    let text = std::fs::read_to_string(&loc.apps).unwrap_or_default();
    let app_present = app_index(&text).is_some();
    ApolloStatus {
        installed: true,
        service_running: loc.service.as_deref().is_some_and(service_running),
        service: loc.service,
        apps_path: Some(loc.apps.to_string_lossy().into_owned()),
        app_present,
    }
}

fn app_index(text: &str) -> Option<usize> {
    let root: Value = serde_json::from_str(text).ok()?;
    root.get("apps")?
        .as_array()?
        .iter()
        .position(|a| a.get("name").and_then(Value::as_str) == Some(APP_NAME))
}

/// Adds or updates the GameUnite app; `None` when the file already says it.
pub fn ensure_app(apps_json: &str, exe: &Path) -> Option<String> {
    ensure_app_with_icon(apps_json, exe, None)
}

/// Same as [`ensure_app`], with an `image-path` for the app's tile.
pub fn ensure_app_with_icon(apps_json: &str, exe: &Path, icon: Option<&Path>) -> Option<String> {
    let mut root: Value = serde_json::from_str(apps_json).ok()?;
    let apps = root.get_mut("apps")?.as_array_mut()?;
    let cmd = format!("\"{}\" {STREAM_SESSION_FLAG}", exe.display());
    if let Some(app) = apps
        .iter_mut()
        .find(|a| a.get("name").and_then(Value::as_str) == Some(APP_NAME))
    {
        if app.get("cmd").and_then(Value::as_str) == Some(cmd.as_str()) {
            return None;
        }
        app.as_object_mut()?
            .insert("cmd".into(), Value::String(cmd));
    } else {
        let mut app = serde_json::Map::new();
        app.insert("name".into(), json!(APP_NAME));
        app.insert("cmd".into(), json!(cmd));
        app.insert("auto-detach".into(), json!(false));
        app.insert("wait-all".into(), json!(true));
        app.insert("exit-timeout".into(), json!(5));
        if let Some(icon) = icon {
            app.insert("image-path".into(), json!(icon.to_string_lossy()));
        }
        apps.push(Value::Object(app));
    }
    Some(serde_json::to_string_pretty(&root).ok()?)
}

/// Writes the app into the real `apps.json` (one UAC prompt) and restarts the service.
pub fn add_gameunite(exe: &Path, icon: Option<&Path>) -> anyhow::Result<ApolloStatus> {
    let loc = locate().ok_or_else(|| anyhow!("Apollo or Sunshine is not installed"))?;
    let text = std::fs::read_to_string(&loc.apps)
        .with_context(|| format!("reading {}", loc.apps.display()))?;
    let Some(next) = ensure_app_with_icon(&text, exe, icon) else {
        return Ok(status());
    };
    let tmp = std::env::temp_dir().join(format!("gameunite-apps-{}.json", std::process::id()));
    std::fs::write(&tmp, next)?;
    let result = elevated_write(&tmp, &loc.apps, loc.service.as_deref());
    let _ = std::fs::remove_file(&tmp);
    result?;
    Ok(status())
}

fn ps_quote(text: &str) -> String {
    text.replace('\'', "''")
}

#[cfg(windows)]
fn elevated_write(tmp: &Path, dest: &Path, service: Option<&str>) -> anyhow::Result<()> {
    use base64::Engine;
    let stop = match service {
        Some(s) => format!(
            "Stop-Service -Name '{}' -ErrorAction SilentlyContinue; Start-Sleep -Milliseconds 500; ",
            ps_quote(s)
        ),
        None => String::new(),
    };
    let start = match service {
        Some(s) => format!(
            "; Start-Service -Name '{}' -ErrorAction SilentlyContinue",
            ps_quote(s)
        ),
        None => String::new(),
    };
    let script = format!(
        "$ErrorActionPreference='Stop'; {stop}Copy-Item -LiteralPath '{}' -Destination '{}' -Force{start}",
        ps_quote(&tmp.to_string_lossy()),
        ps_quote(&dest.to_string_lossy()),
    );
    let utf16: Vec<u8> = script
        .encode_utf16()
        .flat_map(|c| c.to_le_bytes())
        .collect();
    let encoded = base64::engine::general_purpose::STANDARD.encode(utf16);
    let status = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-EncodedCommand", &encoded])
        .status()
        .context("starting PowerShell for the administrator prompt")?;
    if !status.success() {
        bail!("the change was not allowed (administrator prompt refused)");
    }
    Ok(())
}

#[cfg(not(windows))]
fn elevated_write(_tmp: &Path, _dest: &Path, _service: Option<&str>) -> anyhow::Result<()> {
    bail!("adding the GameUnite app is only implemented on Windows")
}

#[cfg(test)]
mod tests {
    use super::*;

    const APPS: &str = r#"{
  "env": ["LANG=fr_FR"],
  "apps": [
    {
      "name": "Desktop",
      "image-path": "desktop.png",
      "virtual-display": true,
      "uuid": "5D829413-FE2B-470A-DF0A-38C93E35FCA0"
    },
    {
      "name": "Un jeu",
      "cmd": "\"C:\\Games\\launcher.exe\" play",
      "working-dir": "C:\\Games",
      "exit-timeout": 10,
      "prep-cmd": [{"do": "setup", "undo": "cleanup", "elevated": false}]
    }
  ]
}"#;

    #[test]
    fn adds_the_app_and_keeps_every_other_entry() {
        let exe = Path::new(r"C:\Program Files\GameUnite\gameunite.exe");
        let next = ensure_app(APPS, exe).expect("changed");
        let before: Value = serde_json::from_str(APPS).unwrap();
        let after: Value = serde_json::from_str(&next).unwrap();
        assert_eq!(before["env"], after["env"]);
        let apps = after["apps"].as_array().unwrap();
        assert_eq!(apps.len(), 3);
        assert_eq!(apps[0], before["apps"][0]);
        assert_eq!(apps[1], before["apps"][1]);
        assert_eq!(apps[2]["name"], APP_NAME);
        assert_eq!(
            apps[2]["cmd"],
            "\"C:\\Program Files\\GameUnite\\gameunite.exe\" --stream-session"
        );
        assert_eq!(apps[2]["auto-detach"], false);
        assert_eq!(apps[2]["wait-all"], true);
        assert_eq!(apps[2]["exit-timeout"], 5);
        assert!(ensure_app(&next, exe).is_none(), "nothing to change");
    }

    #[test]
    fn a_moved_executable_updates_only_the_command() {
        let exe = Path::new(r"C:\Program Files\GameUnite\gameunite.exe");
        let with_app = ensure_app(APPS, exe).unwrap();
        let moved = Path::new(r"D:\Apps\GameUnite\gameunite.exe");
        let next = ensure_app(&with_app, moved).expect("changed");
        let before: Value = serde_json::from_str(&with_app).unwrap();
        let after: Value = serde_json::from_str(&next).unwrap();
        let app = after["apps"]
            .as_array()
            .unwrap()
            .iter()
            .find(|a| a["name"] == APP_NAME)
            .unwrap()
            .clone();
        assert_eq!(
            app["cmd"],
            "\"D:\\Apps\\GameUnite\\gameunite.exe\" --stream-session"
        );
        assert_eq!(app["wait-all"], before["apps"][2]["wait-all"]);
        assert_eq!(after["apps"][0], before["apps"][0]);
    }

    #[test]
    fn an_unreadable_file_changes_nothing() {
        assert!(ensure_app("{", Path::new("x")).is_none());
        assert!(ensure_app("{}", Path::new("x")).is_none());
    }

    #[test]
    fn file_apps_from_the_conf_is_used() {
        let dir = tempfile::tempdir().unwrap();
        let conf = dir.path().join("sunshine.conf");
        std::fs::write(&conf, "port = 47989\nfile_apps = mes-apps.json\n").unwrap();
        assert_eq!(
            apps_from_conf(&conf, &dir.path().join("apps.json")),
            dir.path().join("mes-apps.json")
        );
    }
}
