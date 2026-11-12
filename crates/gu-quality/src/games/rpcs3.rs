//! RPCS3: PARAM.SFO of the game (TITLE_ID, APP_VER), patches of its official base whose game
//! entry matches, enabled in `patch_config.yml`.

use crate::games::names::{kind, Kind};
use gu_emu::{Domain, Intent, KeyPath, Value};
use gu_http::Http;
use sha2::{Digest, Sha256};
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sfo {
    pub title_id: String,
    pub app_ver: String,
}

pub fn param_sfo(b: &[u8]) -> Option<Sfo> {
    if b.get(0..4)? != b"\0PSF" {
        return None;
    }
    let u32_at = |o: usize| Some(u32::from_le_bytes(b.get(o..o + 4)?.try_into().ok()?));
    let u16_at = |o: usize| Some(u16::from_le_bytes(b.get(o..o + 2)?.try_into().ok()?));
    let (key_off, data_off, n) = (
        u32_at(8)? as usize,
        u32_at(12)? as usize,
        u32_at(16)? as usize,
    );
    let mut title_id = None;
    let mut app_ver = None;
    for i in 0..n {
        let e = 20 + i * 16;
        let ko = key_off + u16_at(e)? as usize;
        let len = u32_at(e + 4)? as usize;
        let doff = data_off + u32_at(e + 12)? as usize;
        let key_end = b[ko..].iter().position(|c| *c == 0)? + ko;
        let key = std::str::from_utf8(&b[ko..key_end]).ok()?;
        let val = String::from_utf8_lossy(b.get(doff..doff + len)?)
            .trim_end_matches('\0')
            .to_string();
        match key {
            "TITLE_ID" => title_id = Some(val),
            "APP_VER" => app_ver = Some(val),
            _ => {}
        }
    }
    Some(Sfo {
        title_id: title_id?,
        app_ver: app_ver.unwrap_or_default(),
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Patch {
    pub hash: String,
    pub name: String,
    pub title: String,
    pub serial: String,
    pub version: String,
    pub kind: Kind,
}

/// Patches of `patch.yml` (RPCS3's format: hash, patch name, `Games:` title → serial → versions)
/// for this serial and version, widescreen or 60 fps only. Parsed line by line by indentation,
/// like the base's own layout (its anchors and lists of bytes are skipped).
pub fn patches_for(patch_yml: &str, serial: &str, version: &str) -> Vec<Patch> {
    let mut out = Vec::new();
    let (mut hash, mut name, mut title) = (String::new(), String::new(), String::new());
    let mut in_games = false;
    for line in patch_yml.lines() {
        let indent = line.len() - line.trim_start().len();
        let t = line.trim();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        match indent {
            0 => {
                hash = t.trim_end_matches(':').to_string();
                in_games = false;
            }
            2 => {
                name = t.trim_end_matches(':').trim_matches('"').to_string();
                in_games = false;
            }
            4 => in_games = t == "Games:",
            6 if in_games => title = t.trim_end_matches(':').trim_matches('"').to_string(),
            8 if in_games => {
                let Some((s, vers)) = t.split_once(':') else {
                    continue;
                };
                if s.trim().trim_matches('"') != serial {
                    continue;
                }
                let listed = vers
                    .trim()
                    .trim_start_matches('[')
                    .trim_end_matches(']')
                    .split(',')
                    .any(|v| v.trim().trim_matches('"') == version || v.trim() == "All");
                if let (true, Some(k)) = (listed, kind(&name)) {
                    out.push(Patch {
                        hash: hash.clone(),
                        name: name.clone(),
                        title: title.clone(),
                        serial: serial.into(),
                        version: version.into(),
                        kind: k,
                    });
                }
            }
            _ => {}
        }
    }
    out
}

/// Intents enabling or disabling one patch in both `patch_config.yml` copies RPCS3 reads.
pub fn patch_intents(p: &Patch, enabled: bool) -> Vec<Intent> {
    let why = if enabled {
        format!("patch « {} » activé (RPCS3)", p.name)
    } else {
        format!("patch « {} » désactivé (RPCS3)", p.name)
    };
    ["patches", "patches-root"]
        .into_iter()
        .map(|role| {
            Intent::new(
                role,
                KeyPath::new(&[
                    p.hash.as_str(),
                    p.name.as_str(),
                    p.title.as_str(),
                    p.serial.as_str(),
                    p.version.as_str(),
                    "enabled",
                ]),
                Value::Bool(enabled),
                Domain::Quality,
                why.clone(),
            )
        })
        .collect()
}

/// `TITLE_ID` and `APP_VER` of a folder game (`PS3_GAME/PARAM.SFO`) or a disc image.
pub fn param_sfo_of_game(path: &Path) -> Option<Sfo> {
    let b = if path.is_dir() {
        std::fs::read(path.join("PS3_GAME").join("PARAM.SFO")).ok()?
    } else {
        let mut iso = std::io::BufReader::new(std::fs::File::open(path).ok()?);
        crate::games::iso9660::read_file_from(&mut iso, "PS3_GAME/PARAM.SFO")?
    };
    param_sfo(&b)
}

const PATCH_URL: &str = "https://rpcs3.net/compatibility?patch&api=v1&v=1.2";
const WEEK: i64 = 7 * 86_400;

/// The base `patch.yml`: a copy younger than a week, else downloaded once and checked against
/// the API's SHA-256, else RPCS3's own `patches/patch.yml`.
pub fn load_patch_yml(
    http: &dyn Http,
    cache_file: &Path,
    rpcs3_root: &Path,
    now: i64,
) -> Option<String> {
    if is_fresh(cache_file, now) {
        if let Ok(s) = std::fs::read_to_string(cache_file) {
            return Some(s);
        }
    }
    if let Some(s) = download(http, cache_file) {
        return Some(s);
    }
    std::fs::read_to_string(rpcs3_root.join("patches").join("patch.yml")).ok()
}

fn is_fresh(file: &Path, now: i64) -> bool {
    std::fs::metadata(file)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .is_some_and(|d| (now - d.as_secs() as i64).abs() < WEEK)
}

fn download(http: &dyn Http, cache_file: &Path) -> Option<String> {
    let r = http.get(PATCH_URL).ok()?;
    if r.status != 200 {
        return None;
    }
    let v: serde_json::Value = serde_json::from_slice(&r.body).ok()?;
    let patch = v.get("patch")?.as_str()?;
    let want = v.get("sha256")?.as_str()?;
    if hex(&Sha256::digest(patch.as_bytes())) != want.to_lowercase() {
        return None;
    }
    if let Some(p) = cache_file.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(p).ok()?;
    }
    let tmp = cache_file.with_extension("part");
    std::fs::write(&tmp, patch.as_bytes()).ok()?;
    std::fs::rename(&tmp, cache_file).ok()?;
    Some(patch.to_string())
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use gu_http::FakeHttp;

    fn sfo(entries: &[(&str, &str)]) -> Vec<u8> {
        // Minimal PARAM.SFO: header, index table, key table, data table (UTF-8 strings).
        let mut keys = Vec::new();
        let mut data = Vec::new();
        let mut index = Vec::new();
        for (k, v) in entries {
            let ko = keys.len() as u16;
            keys.extend_from_slice(k.as_bytes());
            keys.push(0);
            let doff = data.len() as u32;
            let mut val = v.as_bytes().to_vec();
            val.push(0);
            let len = val.len() as u32;
            data.extend_from_slice(&val);
            index.extend_from_slice(&ko.to_le_bytes());
            index.extend_from_slice(&0x0204u16.to_le_bytes());
            index.extend_from_slice(&len.to_le_bytes());
            index.extend_from_slice(&len.to_le_bytes());
            index.extend_from_slice(&doff.to_le_bytes());
        }
        let key_off = 20 + index.len() as u32;
        let data_off = key_off + keys.len() as u32;
        let mut out = b"\0PSF".to_vec();
        out.extend_from_slice(&0x0101u32.to_le_bytes());
        out.extend_from_slice(&key_off.to_le_bytes());
        out.extend_from_slice(&data_off.to_le_bytes());
        out.extend_from_slice(&(entries.len() as u32).to_le_bytes());
        out.extend(index);
        out.extend(keys);
        out.extend(data);
        out
    }

    #[test]
    fn reads_param_sfo() {
        let b = sfo(&[("TITLE_ID", "BLUS30443"), ("APP_VER", "01.00")]);
        let p = param_sfo(&b).unwrap();
        assert_eq!(
            (p.title_id.as_str(), p.app_ver.as_str()),
            ("BLUS30443", "01.00")
        );
    }

    const PATCH_YML: &str = r#"Version: 1.2

PPU-abc123:
  "Unlock FPS":
    Games:
      "Demon's Souls":
        BLUS30443: [ 01.00 ]
    Author: x
    Patch Version: 1.0
    Patch:
      - [ be32, 0x1, 0x2 ]
  "Widescreen 21:9":
    Games:
      "Demon's Souls":
        BLUS30443: [ 01.00, 01.04 ]
    Patch:
      - [ be32, 0x3, 0x4 ]
  "Infinite HP":
    Games:
      "Demon's Souls":
        BLUS30443: [ 01.00 ]
    Patch:
      - [ be32, 0x5, 0x6 ]
"#;

    #[test]
    fn finds_patches_for_a_serial_and_version() {
        let found = patches_for(PATCH_YML, "BLUS30443", "01.00");
        assert_eq!(found.len(), 2);
        assert!(found.iter().any(|p| p.name == "Unlock FPS"
            && p.kind == crate::games::names::Kind::Fps60
            && p.hash == "PPU-abc123"));
        assert!(found
            .iter()
            .any(|p| p.name == "Widescreen 21:9" && p.title == "Demon's Souls"));
        assert!(patches_for(PATCH_YML, "BLUS30443", "01.04")
            .iter()
            .all(|p| p.name != "Unlock FPS"));
    }

    fn patch() -> Patch {
        Patch {
            hash: "PPU-abc123".into(),
            name: "Unlock FPS".into(),
            title: "Demon's Souls".into(),
            serial: "BLUS30443".into(),
            version: "01.00".into(),
            kind: Kind::Fps60,
        }
    }

    #[test]
    fn intents_touch_both_patch_configs() {
        let i = patch_intents(&patch(), true);
        assert_eq!(i.len(), 2);
        assert_eq!(i[0].role, "patches");
        assert_eq!(i[1].role, "patches-root");
        for x in &i {
            assert_eq!(
                x.key.0,
                [
                    "PPU-abc123",
                    "Unlock FPS",
                    "Demon's Souls",
                    "BLUS30443",
                    "01.00",
                    "enabled"
                ]
            );
            assert_eq!(x.value, Value::Bool(true));
            assert_eq!(x.domain, Domain::Quality);
            assert!(x.reason.contains("Unlock FPS"));
        }
        assert_eq!(patch_intents(&patch(), false)[0].value, Value::Bool(false));
    }

    fn unix_now() -> i64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64
            + 60
    }

    #[test]
    fn a_valid_json_and_hash_caches_the_patch() {
        let patch = "Version: 1.2\n";
        let sha = hex(&Sha256::digest(patch.as_bytes()));
        let http = FakeHttp::new();
        http.on(
            "rpcs3.net",
            200,
            serde_json::json!({ "patch": patch, "sha256": sha }).to_string(),
        );
        let d = tempfile::tempdir().unwrap();
        let cache = d.path().join("quality").join("rpcs3-patch.yml");
        let root = d.path().join("rpcs3");
        assert_eq!(
            load_patch_yml(&http, &cache, &root, unix_now()).as_deref(),
            Some(patch)
        );
        assert_eq!(std::fs::read_to_string(&cache).unwrap(), patch);
        assert_eq!(http.calls().len(), 1);
    }

    #[test]
    fn a_wrong_hash_falls_back_to_rpcs3s_copy() {
        let http = FakeHttp::new();
        http.on(
            "rpcs3.net",
            200,
            serde_json::json!({ "patch": "x", "sha256": "00" }).to_string(),
        );
        let d = tempfile::tempdir().unwrap();
        let root = d.path().join("rpcs3");
        std::fs::create_dir_all(root.join("patches")).unwrap();
        std::fs::write(root.join("patches").join("patch.yml"), "own").unwrap();
        let cache = d.path().join("cache.yml");
        assert_eq!(
            load_patch_yml(&http, &cache, &root, unix_now()).as_deref(),
            Some("own")
        );
        assert!(!cache.exists());
    }

    #[test]
    fn a_fresh_cache_is_used_without_http() {
        let http = FakeHttp::new();
        let d = tempfile::tempdir().unwrap();
        let cache = d.path().join("cache.yml");
        std::fs::write(&cache, "cached").unwrap();
        let root = d.path().join("rpcs3");
        assert_eq!(
            load_patch_yml(&http, &cache, &root, unix_now()).as_deref(),
            Some("cached")
        );
        assert!(http.calls().is_empty());
    }
}
