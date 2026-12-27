//! Moonlight's own settings on this client: what the player chose there, and the list of
//! applications it remembers for each host.
//!
//! Moonlight keeps them with Qt's `QSettings`: the registry on Windows, a preferences domain on
//! macOS, an ini file on Linux (inside the sandbox for Flatpak).

use crate::moonlight::{Moonlight, MoonlightKind, Screen};
use std::time::{Duration, Instant};

/// One setting is a path: `["width"]`, `["hosts", "1", "apps", "13", "id"]`.
pub trait Settings {
    fn get(&self, path: &[&str]) -> Option<String>;
    fn set_int(&self, path: &[&str], value: i64) -> anyhow::Result<()>;
}

/// The settings of the Moonlight installed here.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub struct Installed<'a>(pub &'a MoonlightKind);

#[cfg(windows)]
impl Settings for Installed<'_> {
    fn get(&self, path: &[&str]) -> Option<String> {
        use winreg::enums::{RegType, HKEY_CURRENT_USER};
        let (name, folders) = path.split_last()?;
        let raw = winreg::RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey(windows_key(folders))
            .ok()?
            .get_raw_value(name)
            .ok()?;
        // Qt writes an int as a DWORD, anything else as a string.
        if raw.vtype == RegType::REG_DWORD {
            let bytes: [u8; 4] = raw.bytes.get(..4)?.try_into().ok()?;
            return Some(u32::from_le_bytes(bytes).to_string());
        }
        use winreg::types::FromRegValue;
        String::from_reg_value(&raw).ok()
    }

    fn set_int(&self, path: &[&str], value: i64) -> anyhow::Result<()> {
        use winreg::enums::{HKEY_CURRENT_USER, KEY_SET_VALUE};
        let Some((name, folders)) = path.split_last() else {
            anyhow::bail!("no setting named");
        };
        winreg::RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey_with_flags(windows_key(folders), KEY_SET_VALUE)?
            .set_value(name, &u32::try_from(value)?)?;
        Ok(())
    }
}

#[cfg(windows)]
fn windows_key(folders: &[&str]) -> String {
    let mut key = r"Software\Moonlight Game Streaming Project\Moonlight".to_string();
    for f in folders {
        key.push('\\');
        key.push_str(f);
    }
    key
}

#[cfg(target_os = "macos")]
const DOMAIN: &str = "com.moonlight-stream.Moonlight";

#[cfg(target_os = "macos")]
impl Settings for Installed<'_> {
    fn get(&self, path: &[&str]) -> Option<String> {
        let out = std::process::Command::new("/usr/bin/defaults")
            .args(["read", DOMAIN, &path.join(".")])
            .output()
            .ok()?;
        out.status
            .success()
            .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
    }

    fn set_int(&self, path: &[&str], value: i64) -> anyhow::Result<()> {
        let status = std::process::Command::new("/usr/bin/defaults")
            .args(["write", DOMAIN, &path.join("."), "-int", &value.to_string()])
            .status()?;
        anyhow::ensure!(status.success(), "defaults write: {status}");
        Ok(())
    }
}

#[cfg(target_os = "linux")]
impl Installed<'_> {
    fn file(&self) -> Option<std::path::PathBuf> {
        let config = match self.0 {
            MoonlightKind::Flatpak => {
                dirs::home_dir()?.join(".var/app/com.moonlight_stream.Moonlight/config")
            }
            MoonlightKind::Exe(_) => dirs::config_dir()?,
        };
        Some(config.join("Moonlight Game Streaming Project/Moonlight.conf"))
    }
}

#[cfg(target_os = "linux")]
impl Settings for Installed<'_> {
    fn get(&self, path: &[&str]) -> Option<String> {
        ini_get(&std::fs::read_to_string(self.file()?).ok()?, path)
    }

    fn set_int(&self, path: &[&str], value: i64) -> anyhow::Result<()> {
        let file = self
            .file()
            .ok_or_else(|| anyhow::anyhow!("no settings folder"))?;
        let text = std::fs::read_to_string(&file)?;
        let next = ini_replace(&text, path, &value.to_string())
            .ok_or_else(|| anyhow::anyhow!("{} is not in Moonlight's settings", path.join("/")))?;
        // The file holds Moonlight's private key: the copy keeps the same permissions.
        let part = file.with_extension("conf.gu-tmp");
        std::fs::copy(&file, &part)?;
        std::fs::write(&part, next)?;
        std::fs::rename(&part, &file)?;
        Ok(())
    }
}

#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
impl Settings for Installed<'_> {
    fn get(&self, _: &[&str]) -> Option<String> {
        None
    }

    fn set_int(&self, _: &[&str], _: i64) -> anyhow::Result<()> {
        anyhow::bail!("Moonlight's settings are not readable here")
    }
}

/// The line of a setting in Qt's ini format: `width` is in `[General]`, `hosts/1/uuid` is the
/// key `1\uuid` of `[hosts]`.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn ini_line(text: &str, path: &[&str]) -> Option<usize> {
    let (section, key) = match path {
        [] => return None,
        [name] => ("General", (*name).to_string()),
        [section, rest @ ..] => (*section, rest.join("\\")),
    };
    let mut inside = false;
    text.lines().position(|line| {
        let line = line.trim();
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            inside = name.eq_ignore_ascii_case(section);
            return false;
        }
        inside && line.split_once('=').is_some_and(|(k, _)| k.trim() == key)
    })
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn ini_get(text: &str, path: &[&str]) -> Option<String> {
    let line = text.lines().nth(ini_line(text, path)?)?;
    let value = line.split_once('=')?.1.trim();
    Some(value.trim_matches('"').to_string())
}

/// `text` with one existing setting changed, everything else as it was.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn ini_replace(text: &str, path: &[&str], value: &str) -> Option<String> {
    let at = ini_line(text, path)?;
    Some(
        text.split_inclusive('\n')
            .enumerate()
            .map(|(i, line)| {
                if i != at {
                    return line.to_string();
                }
                let end = &line[line.trim_end_matches(['\r', '\n']).len()..];
                let key = line.split_once('=').map(|(k, _)| k).unwrap_or(line);
                format!("{key}={value}{end}")
            })
            .collect(),
    )
}

// ---------------------------------------------------------------------------
// What the player chose
// ---------------------------------------------------------------------------

/// Only a bitrate set by hand counts: with the automatic one on (or unknown), Moonlight's own
/// choice follows the resolution of the stream.
pub fn bitrate(settings: &dyn Settings) -> Option<u32> {
    if !matches!(
        settings.get(&["autoadjustbitrate"])?.as_str(),
        "0" | "false"
    ) {
        return None;
    }
    // The range Moonlight accepts.
    number(settings, "bitrate").filter(|b| (500..=500_000).contains(b))
}

/// Resolutions Moonlight starts with (1080p, then 720p in newer versions): they say nothing
/// about what the player wants.
const DEFAULT_MODES: [(u32, u32); 2] = [(1920, 1080), (1280, 720)];

/// The stream for this client: the resolution chosen in Moonlight, else the one of the screen;
/// Moonlight's frame rate when it has one.
pub fn stream_mode(settings: &dyn Settings, screen: Option<Screen>) -> Option<Screen> {
    let chosen = number(settings, "width")
        .zip(number(settings, "height"))
        .filter(|m| !DEFAULT_MODES.contains(m) && m.0 >= 256 && m.1 >= 256);
    let (width, height, fps) = match (chosen, screen) {
        (Some((w, h)), s) => (w, h, s.map_or(60, |s| s.fps)),
        (None, Some(s)) => (s.width, s.height, s.fps),
        (None, None) => return None,
    };
    let fps = number(settings, "fps")
        .filter(|f| (10..=1000).contains(f))
        .unwrap_or(fps);
    Some(Screen { width, height, fps })
}

fn number(settings: &dyn Settings, name: &str) -> Option<u32> {
    settings.get(&[name])?.trim().parse().ok()
}

// ---------------------------------------------------------------------------
// The host's applications
// ---------------------------------------------------------------------------
//
// `moonlight stream <host> <app>` turns the name into an identifier with the list it saved the
// last time its window was open, and does not ask the host again when the name is there. The
// streamer computes that identifier from the name and the image of the application: when either
// changes, every launch fails ("Couldn't find app with ID …") until the player opens Moonlight.

/// The "GameUnite" application as Moonlight remembers it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Remembered {
    host: String,
    app: String,
    id: i64,
}

/// More hosts or applications than this is a damaged file.
const MAX_ENTRIES: u32 = 512;

fn remembered(settings: &dyn Settings, addr: &str, app: &str) -> Option<Remembered> {
    let count = |path: &[&str]| -> u32 {
        settings
            .get(path)
            .and_then(|n| n.parse().ok())
            .unwrap_or(0)
            .min(MAX_ENTRIES)
    };
    for host in (1..=count(&["hosts", "size"])).map(|n| n.to_string()) {
        let here = [
            "manualaddress",
            "localaddress",
            "remoteaddress",
            "ipv6address",
        ]
        .iter()
        .any(|kind| {
            settings
                .get(&["hosts", &host, kind])
                .is_some_and(|a| a.eq_ignore_ascii_case(addr))
        });
        if !here {
            continue;
        }
        for n in (1..=count(&["hosts", &host, "apps", "size"])).map(|n| n.to_string()) {
            let name = settings.get(&["hosts", &host, "apps", &n, "name"]);
            if name.is_some_and(|name| name.eq_ignore_ascii_case(app)) {
                let id = settings
                    .get(&["hosts", &host, "apps", &n, "id"])?
                    .parse()
                    .ok()?;
                return Some(Remembered { host, app: n, id });
            }
        }
    }
    None
}

/// The identifier of `app` in the output of `moonlight list <host> --csv`.
fn listed_id(csv: &str, app: &str) -> Option<i64> {
    let quoted = format!("\"{}\",", app.replace('"', "\"\""));
    csv.lines().find_map(|line| {
        let rest = line.trim().strip_prefix(&quoted)?;
        rest.split(',').next()?.trim().parse().ok()
    })
}

/// Gives Moonlight the identifier the host uses now for `app`; `true` when the remembered one
/// was another. `expected` is what the host announced: when Moonlight already has it, nothing
/// is asked. `list` is the host's list as Moonlight reads it (CSV).
fn correct(
    settings: &dyn Settings,
    addr: &str,
    app: &str,
    expected: Option<i64>,
    list: impl FnOnce() -> Option<String>,
) -> bool {
    // Nothing remembered: Moonlight reads the list itself.
    let Some(known) = remembered(settings, addr, app) else {
        return false;
    };
    if expected == Some(known.id) {
        return false;
    }
    let Some(id) = list().and_then(|csv| listed_id(&csv, app)) else {
        return false;
    };
    if id == known.id {
        return false;
    }
    let path = ["hosts", &known.host, "apps", &known.app, "id"];
    match settings.set_int(&path, id) {
        Ok(()) => {
            tracing::info!(
                "Moonlight remembered {app} as {}, the host has {id}: corrected",
                known.id
            );
            true
        }
        Err(e) => {
            tracing::warn!("Moonlight's identifier of {app}: {e:#}");
            false
        }
    }
}

const LIST_TIMEOUT: Duration = Duration::from_secs(12);

/// See [`correct`], with the Moonlight installed here.
pub fn refresh_app(moon: &Moonlight, addr: &str, app: &str, expected: Option<i64>) -> bool {
    correct(&Installed(&moon.kind), addr, app, expected, || {
        list(moon, addr)
    })
}

/// `moonlight list <host> --csv`, stopped after [`LIST_TIMEOUT`].
fn list(moon: &Moonlight, addr: &str) -> Option<String> {
    use std::io::Read;
    let (program, args) = moon.list_command(addr);
    let mut child = std::process::Command::new(program)
        .args(args)
        // macOS: no Dock icon for a command that only prints.
        .env("QT_MAC_DISABLE_FOREGROUND_APPLICATION_TRANSFORM", "1")
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .inspect_err(|e| tracing::warn!("moonlight list: {e}"))
        .ok()?;
    let mut stdout = child.stdout.take()?;
    let reader = std::thread::spawn(move || {
        let mut out = Vec::new();
        let _ = stdout.read_to_end(&mut out);
        String::from_utf8_lossy(&out).into_owned()
    });
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if start.elapsed() < LIST_TIMEOUT => {
                std::thread::sleep(Duration::from_millis(50));
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
    reader.join().ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::BTreeMap;

    struct Fake(RefCell<BTreeMap<String, String>>);

    impl Fake {
        fn new(values: &[(&str, &str)]) -> Self {
            Self(RefCell::new(
                values
                    .iter()
                    .map(|(k, v)| (k.to_string(), v.to_string()))
                    .collect(),
            ))
        }
    }

    impl Settings for Fake {
        fn get(&self, path: &[&str]) -> Option<String> {
            self.0.borrow().get(&path.join("/")).cloned()
        }

        fn set_int(&self, path: &[&str], value: i64) -> anyhow::Result<()> {
            self.0
                .borrow_mut()
                .insert(path.join("/"), value.to_string());
            Ok(())
        }
    }

    const SCREEN: Screen = Screen {
        width: 3024,
        height: 1890,
        fps: 60,
    };

    #[test]
    fn only_a_bitrate_set_by_hand_is_passed() {
        let of = |auto: Option<&str>, rate: Option<&str>| {
            let mut v = Vec::new();
            v.extend(auto.map(|a| ("autoadjustbitrate", a)));
            v.extend(rate.map(|r| ("bitrate", r)));
            bitrate(&Fake::new(&v))
        };
        assert_eq!(of(Some("0"), Some("30000")), Some(30_000));
        assert_eq!(of(Some("false"), Some("30000")), Some(30_000));
        assert_eq!(of(Some("1"), Some("30000")), None);
        assert_eq!(of(Some("true"), Some("30000")), None);
        assert_eq!(of(None, Some("30000")), None);
        assert_eq!(of(Some("0"), None), None);
        assert_eq!(of(Some("0"), Some("7")), None);
    }

    #[test]
    fn the_resolution_chosen_in_moonlight_wins_over_the_screen() {
        let chosen = Fake::new(&[("width", "2500"), ("height", "1600"), ("fps", "120")]);
        let mode = stream_mode(&chosen, Some(SCREEN)).unwrap();
        assert_eq!((mode.width, mode.height, mode.fps), (2500, 1600, 120));
    }

    #[test]
    fn moonlights_starting_resolution_leaves_the_screens() {
        for (w, h) in [("1920", "1080"), ("1280", "720")] {
            let s = Fake::new(&[("width", w), ("height", h), ("fps", "60")]);
            assert_eq!(stream_mode(&s, Some(SCREEN)), Some(SCREEN));
        }
        assert_eq!(stream_mode(&Fake::new(&[]), Some(SCREEN)), Some(SCREEN));
        assert_eq!(stream_mode(&Fake::new(&[]), None), None);
    }

    fn two_hosts() -> Fake {
        Fake::new(&[
            ("hosts/size", "2"),
            ("hosts/1/localaddress", "192.168.1.9"),
            ("hosts/1/apps/size", "1"),
            ("hosts/1/apps/1/name", "GameUnite"),
            ("hosts/1/apps/1/id", "11"),
            ("hosts/2/localaddress", "192.168.1.4"),
            ("hosts/2/apps/size", "2"),
            ("hosts/2/apps/1/name", "Desktop"),
            ("hosts/2/apps/1/id", "881448767"),
            ("hosts/2/apps/2/name", "GameUnite"),
            ("hosts/2/apps/2/id", "1487559837"),
        ])
    }

    const LIST: &str =
        "Name, ID, HDR Support, App Collection Game, Hidden, Direct Launch, Boxart URL\n\
        \"Desktop\",881448767,true,false,false,false,\"file:///a.png\"\n\
        \"GameUnite\",1575735289,true,false,false,false,\"file:///b.png\"\n";

    #[test]
    fn an_identifier_that_changed_on_the_host_is_corrected_for_that_host_only() {
        let s = two_hosts();
        assert!(correct(
            &s,
            "192.168.1.4",
            "GameUnite",
            Some(1575735289),
            || Some(LIST.into())
        ));
        let v = s.0.borrow();
        assert_eq!(v["hosts/2/apps/2/id"], "1575735289");
        assert_eq!(v["hosts/1/apps/1/id"], "11");
        assert_eq!(v["hosts/2/apps/1/id"], "881448767");
    }

    #[test]
    fn nothing_is_asked_when_moonlight_already_has_it() {
        let ask = || -> Option<String> { panic!("Moonlight was started for nothing") };
        let s = two_hosts();
        assert!(!correct(
            &s,
            "192.168.1.4",
            "GameUnite",
            Some(1487559837),
            ask
        ));
        assert!(!correct(&s, "10.0.0.1", "GameUnite", Some(5), ask));
    }

    #[test]
    fn the_hosts_list_decides_not_the_announced_identifier() {
        let s = two_hosts();
        let same = LIST.replace("1575735289", "1487559837");
        assert!(!correct(&s, "192.168.1.4", "GameUnite", Some(5), || Some(
            same
        )));
        assert!(!correct(&s, "192.168.1.4", "GameUnite", None, || None));
        assert_eq!(s.0.borrow()["hosts/2/apps/2/id"], "1487559837");
    }

    #[test]
    fn names_are_read_as_moonlight_quotes_them() {
        assert_eq!(listed_id(LIST, "GameUnite"), Some(1575735289));
        assert_eq!(listed_id("\"A \"\"B\"\"\",7,true", "A \"B\""), Some(7));
        assert_eq!(listed_id("", "GameUnite"), None);
    }

    const INI: &str = "[General]\r\nbitrate=30000\r\nwidth=2500\r\n\r\n[hosts]\r\n1\\apps\\1\\id=42\r\n1\\apps\\1\\name=GameUnite\r\nsize=1\r\n";

    #[test]
    fn the_linux_file_is_read_by_section_and_changed_in_one_place() {
        let id = ["hosts", "1", "apps", "1", "id"];
        assert_eq!(ini_get(INI, &["width"]).as_deref(), Some("2500"));
        assert_eq!(ini_get(INI, &["size"]), None);
        assert_eq!(ini_get(INI, &["hosts", "size"]).as_deref(), Some("1"));
        assert_eq!(ini_get(INI, &id).as_deref(), Some("42"));
        assert_eq!(
            ini_replace(INI, &id, "77").unwrap(),
            INI.replace("id=42", "id=77")
        );
        assert_eq!(ini_replace(INI, &["hosts", "2", "uuid"], "1"), None);
    }
}
