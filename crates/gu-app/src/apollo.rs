//! The "GameUnite" application in Apollo/Sunshine's `apps.json`.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
#[cfg(windows)]
use std::process::Command;
use ts_rs::TS;

pub const APP_NAME: &str = "GameUnite";
pub const STREAM_SESSION_FLAG: &str = "--stream-session";
/// Tauri's 32x32 icon, copied next to the config when the app is added.
pub const GAMEUNITE_ICON: &[u8] = include_bytes!("../../../src-tauri/icons/32x32.png");

/// What Settings › Remote play shows about Apollo/Sunshine and this PC's readiness.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ApolloStatus {
    pub installed: bool,
    /// "Apollo" or "Sunshine".
    pub name: Option<String>,
    pub service: Option<String>,
    pub service_running: bool,
    pub apps_path: Option<String>,
    /// The "GameUnite" app is there and starts this executable.
    pub app_present: bool,
    /// The firewall lets other devices reach GameUnite; `None` where it is not checked.
    pub firewall_open: Option<bool>,
    /// Nothing is left for "Prepare this PC" to do.
    pub ready: bool,
    /// GameUnite installs a streamer here when none is found (Windows: Apollo); elsewhere the
    /// player installs Sunshine.
    pub can_install: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Located {
    /// "Apollo" or "Sunshine".
    pub name: String,
    pub apps: PathBuf,
    pub service: Option<String>,
    /// Writing `apps` needs an administrator (a folder under Program Files).
    pub admin: bool,
}

#[cfg(windows)]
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

/// The install folder of a service's `ImagePath`: `"C:\X\tools\sunshinesvc.exe" args` → `C:\X`.
pub fn install_dir_from_image(image: &str) -> Option<PathBuf> {
    let image = image.trim();
    let exe = if let Some(rest) = image.strip_prefix('"') {
        &rest[..rest.find('"')?]
    } else {
        let lower = image.to_ascii_lowercase();
        &image[..lower.find(".exe").map(|i| i + 4).unwrap_or(image.len())]
    };
    // Windows paths, split by hand so that the tests run everywhere.
    let mut parts: Vec<&str> = exe.trim().split(['\\', '/']).collect();
    parts.pop()?;
    if parts
        .last()
        .is_some_and(|p| p.eq_ignore_ascii_case("tools"))
    {
        parts.pop();
    }
    (!parts.is_empty() && parts.iter().any(|p| !p.is_empty()))
        .then(|| PathBuf::from(parts.join("\\")))
}

/// The streamer whose configuration lives in `config` (`apps.json` or `sunshine.conf` there).
fn located_in(name: &str, config: &Path, service: Option<&str>, admin: bool) -> Option<Located> {
    let default = config.join("apps.json");
    let conf = config.join("sunshine.conf");
    if !default.is_file() && !conf.is_file() {
        return None;
    }
    Some(Located {
        name: name.to_string(),
        apps: apps_from_conf(&conf, &default),
        service: service.map(str::to_string),
        admin,
    })
}

/// The folders where Apollo then Sunshine may be: where their service points, then Program Files.
#[cfg(windows)]
fn candidates() -> Vec<(&'static str, PathBuf, Option<&'static str>, bool)> {
    use winreg::enums::{HKEY_LOCAL_MACHINE, KEY_READ};
    let mut out = Vec::new();
    for (name, service) in [("Apollo", "ApolloService"), ("Sunshine", "SunshineService")] {
        let image = winreg::RegKey::predef(HKEY_LOCAL_MACHINE)
            .open_subkey_with_flags(
                format!(r"SYSTEM\CurrentControlSet\Services\{service}"),
                KEY_READ,
            )
            .and_then(|k| k.get_value::<String, _>("ImagePath"))
            .ok();
        if let Some(dir) = image.as_deref().and_then(install_dir_from_image) {
            out.push((name, dir.join("config"), Some(service), true));
        }
        out.push((
            name,
            program_files().join(name).join("config"),
            Some(service),
            true,
        ));
    }
    out
}

/// Sunshine's per-user folders on Linux and macOS (the Flatpak one included).
#[cfg(not(windows))]
fn candidates() -> Vec<(&'static str, PathBuf, Option<&'static str>, bool)> {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default();
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| home.join(".config"));
    vec![
        ("Sunshine", config.join("sunshine"), None, false),
        (
            "Sunshine",
            home.join(".var/app/dev.lizardbyte.app.Sunshine/config/sunshine"),
            None,
            false,
        ),
    ]
}

/// Apollo first, then Sunshine; `sunshine.conf`'s `file_apps` wins for both.
pub fn locate() -> Option<Located> {
    candidates()
        .into_iter()
        .find_map(|(name, config, service, admin)| located_in(name, &config, service, admin))
}

fn service_running(service: &str) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let mut c = Command::new("sc");
        c.args(["query", service]);
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        let Ok(out) = c.output() else {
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

/// The streamer, its "GameUnite" app for `exe` and the firewall, as Settings shows them.
pub fn status_for(exe: &Path) -> ApolloStatus {
    let firewall_open =
        crate::firewall::state(exe).map(|s| s == crate::firewall::FirewallState::Open);
    let Some(loc) = locate() else {
        return ApolloStatus {
            firewall_open,
            can_install: cfg!(windows),
            ..ApolloStatus::default()
        };
    };
    let text = std::fs::read_to_string(&loc.apps).unwrap_or_default();
    let app_present = app_index(&text).is_some() && ensure_app(&text, exe).is_none();
    ApolloStatus {
        installed: true,
        name: Some(loc.name.clone()),
        service_running: loc.service.as_deref().is_some_and(service_running),
        service: loc.service,
        apps_path: Some(loc.apps.to_string_lossy().into_owned()),
        app_present,
        firewall_open,
        ready: app_present && firewall_open != Some(false),
        can_install: cfg!(windows),
    }
}

/// [`status_for`] this executable.
pub fn status() -> ApolloStatus {
    match std::env::current_exe() {
        Ok(exe) => status_for(&exe),
        Err(_) => ApolloStatus::default(),
    }
}

/// The number Sunshine and Apollo give an application, as `calculate_app_id` does there: its
/// name and its image, a PNG only. Two identical ones differ by their rank; GameUnite has one.
fn app_id(name: &str, png: Option<&[u8]>) -> i64 {
    use sha2::{Digest, Sha256};
    let mut text = name.to_string();
    if let Some(png) = png {
        text.push_str(&hex::encode(Sha256::digest(png)));
    }
    i64::from((crc32fast::hash(text.as_bytes()) as i32).unsigned_abs())
}

/// The number of the "GameUnite" app in the streamer of this PC, when it has one.
pub fn stream_app_id() -> Option<i64> {
    let text = std::fs::read_to_string(locate()?.apps).ok()?;
    app_id_in(&text)
}

/// The UUID Apollo gives that app; Sunshine has none.
pub fn stream_app_uuid() -> Option<String> {
    app_uuid_in(&std::fs::read_to_string(locate()?.apps).ok()?)
}

fn app_uuid_in(apps_json: &str) -> Option<String> {
    let root: Value = serde_json::from_str(apps_json).ok()?;
    let uuid = root["apps"][app_index(apps_json)?].get("uuid")?.as_str()?;
    (!uuid.is_empty()).then(|| uuid.to_string())
}

fn app_id_in(apps_json: &str) -> Option<i64> {
    let root: Value = serde_json::from_str(apps_json).ok()?;
    let image = root["apps"][app_index(apps_json)?]
        .get("image-path")
        .and_then(Value::as_str)
        .map(Path::new)
        .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("png")))
        .and_then(|p| std::fs::read(p).ok());
    Some(app_id(APP_NAME, image.as_deref()))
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
    serde_json::to_string_pretty(&root).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_uuid_of_the_app_is_apollos_own() {
        let apps = r#"{"apps":[{"name":"Desktop","uuid":"A"},{"name":"GameUnite","uuid":"B"}]}"#;
        assert_eq!(app_uuid_in(apps).as_deref(), Some("B"));
        assert_eq!(app_uuid_in(r#"{"apps":[{"name":"GameUnite"}]}"#), None);
        assert_eq!(
            app_uuid_in(r#"{"apps":[{"name":"Desktop","uuid":"A"}]}"#),
            None
        );
    }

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
    fn the_apps_number_is_the_streamers() {
        // What Apollo gave the icon of 0.5.0-rc.4.
        assert_eq!(app_id(APP_NAME, Some(GAMEUNITE_ICON)), 1_575_735_289);
        let dir = tempfile::tempdir().unwrap();
        let png = dir.path().join("gameunite.png");
        std::fs::write(&png, GAMEUNITE_ICON).unwrap();
        let apps = |image: Value| {
            json!({"apps": [{"name": "Desktop"}, {"name": APP_NAME, "image-path": image}]})
                .to_string()
        };
        assert_eq!(app_id_in(&apps(json!(png))), Some(1_575_735_289));
        assert_eq!(
            app_id_in(&apps(json!("gone.png"))),
            Some(app_id(APP_NAME, None))
        );
        assert_eq!(app_id_in(r#"{"apps": []}"#), None);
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

    #[test]
    fn the_service_path_gives_the_install_folder() {
        assert_eq!(
            install_dir_from_image(r"C:\Program Files\Apollo\tools\sunshinesvc.exe"),
            Some(PathBuf::from(r"C:\Program Files\Apollo"))
        );
        assert_eq!(
            install_dir_from_image(r#""D:\Apps\Sunshine\tools\sunshinesvc.exe" --flag"#),
            Some(PathBuf::from(r"D:\Apps\Sunshine"))
        );
        assert_eq!(
            install_dir_from_image(r"C:\scoop\apps\sunshine\current\sunshine.exe -x"),
            Some(PathBuf::from(r"C:\scoop\apps\sunshine\current"))
        );
        assert_eq!(install_dir_from_image("sunshinesvc.exe"), None);
        assert_eq!(install_dir_from_image(r#""unterminated"#), None);
    }

    #[test]
    fn a_folder_counts_only_with_apps_json_or_sunshine_conf() {
        let dir = tempfile::tempdir().unwrap();
        assert!(located_in("Sunshine", dir.path(), None, false).is_none());
        std::fs::write(dir.path().join("sunshine.conf"), "file_apps = jeux.json\n").unwrap();
        let loc = located_in("Sunshine", dir.path(), None, false).unwrap();
        assert_eq!(loc.apps, dir.path().join("jeux.json"));
        assert_eq!(loc.name, "Sunshine");
        assert!(!loc.admin);
    }
}
