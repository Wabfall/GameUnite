//! System files: GameUnite never downloads them; it checks what is there and copies, from a
//! folder the user picks, the files it recognises by MD5 (spec emulation §5.7).

use md5::{Digest, Md5};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Purpose {
    pub fr: String,
    pub en: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BiosFile {
    pub name: String,
    pub md5: Vec<String>,
    pub required: bool,
    pub purpose: Purpose,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SystemBios {
    pub emulator: String,
    pub folder: String,
    pub files: Vec<BiosFile>,
}

pub type BiosTable = BTreeMap<String, SystemBios>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Ok,
    Unknown,
    Missing,
}

pub fn table_embedded() -> BiosTable {
    serde_json::from_str(include_str!("../bios/bios.json"))
        .expect("bios.json is checked by its test")
}

pub fn md5_file(p: &Path) -> Option<String> {
    let bytes = std::fs::read(p).ok()?;
    Some(format!("{:x}", Md5::digest(&bytes)))
}

/// State of each file of a system in `folder`.
pub fn check(sys: &SystemBios, folder: &Path) -> Vec<(String, State)> {
    sys.files
        .iter()
        .map(|f| {
            let p = folder.join(&f.name);
            let state = match md5_file(&p) {
                None => State::Missing,
                Some(m) if f.md5.contains(&m) => State::Ok,
                Some(_) => State::Unknown,
            };
            (f.name.clone(), state)
        })
        .collect()
}

/// Copies every file of `from` (recursively, files up to 64 MB) whose MD5 is in the table to
/// the folder of its system (`folder_of(system)`), under its expected name, unless a good
/// copy is already there. Returns `(system, file name)` of what was copied.
pub fn import(
    table: &BiosTable,
    from: &Path,
    folder_of: &dyn Fn(&str) -> Option<PathBuf>,
) -> Vec<(String, String)> {
    let mut by_md5: BTreeMap<&str, Vec<(&str, &str)>> = BTreeMap::new();
    for (sys, s) in table {
        for f in &s.files {
            for m in &f.md5 {
                by_md5
                    .entry(m.as_str())
                    .or_default()
                    .push((sys.as_str(), f.name.as_str()));
            }
        }
    }
    let mut copied = Vec::new();
    let Ok(files) = crate::extract::list_files(from) else {
        return copied;
    };
    for rel in files {
        let p = from.join(&rel);
        if std::fs::metadata(&p).map_or(true, |m| m.len() > 64 << 20) {
            continue;
        }
        let Some(m) = md5_file(&p) else { continue };
        for (sys, name) in by_md5.get(m.as_str()).cloned().unwrap_or_default() {
            let Some(dir) = folder_of(sys) else { continue };
            let to = dir.join(name);
            if md5_file(&to).as_deref() == Some(m.as_str()) {
                continue;
            }
            if std::fs::create_dir_all(&dir).is_ok() && std::fs::copy(&p, &to).is_ok() {
                copied.push((sys.to_string(), name.to_string()));
            }
        }
    }
    copied
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table() -> BiosTable {
        serde_json::from_str(
            r#"{"psx":{"emulator":"retroarch","folder":"%RA_SYSTEM%","files":[
            {"name":"scph5501.bin","md5":["900150983cd24fb0d6963f7d28e17f72"],"required":true,
             "purpose":{"fr":"f","en":"e"}}]}}"#,
        )
        .unwrap()
    }

    #[test]
    fn the_shipped_table_is_well_formed() {
        for (sys, s) in table_embedded() {
            assert!(gu_emu::by_id(&s.emulator).is_some(), "{sys}");
            for f in &s.files {
                assert!(
                    !f.purpose.fr.is_empty() && !f.purpose.en.is_empty(),
                    "{sys}/{}",
                    f.name
                );
                assert!(
                    f.md5.iter().all(|m| m.len() == 32
                        && m.chars()
                            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())),
                    "{sys}/{}",
                    f.name
                );
            }
        }
    }

    #[test]
    fn checks_present_unknown_and_missing() {
        let d = tempfile::tempdir().unwrap();
        let t = table();
        assert_eq!(check(&t["psx"], d.path())[0].1, State::Missing);
        std::fs::write(d.path().join("scph5501.bin"), b"zzz").unwrap();
        assert_eq!(check(&t["psx"], d.path())[0].1, State::Unknown);
        std::fs::write(d.path().join("scph5501.bin"), b"abc").unwrap();
        assert_eq!(check(&t["psx"], d.path())[0].1, State::Ok);
    }

    #[test]
    fn imports_recognised_files_by_md5_under_their_expected_name() {
        let d = tempfile::tempdir().unwrap();
        let from = d.path().join("mine");
        std::fs::create_dir_all(from.join("sub")).unwrap();
        std::fs::write(from.join("sub").join("whatever.BIN"), b"abc").unwrap();
        std::fs::write(from.join("other.bin"), b"no").unwrap();
        let to = d.path().join("system");
        let t = table();
        let copied = import(&t, &from, &|_| Some(to.clone()));
        assert_eq!(
            copied,
            vec![("psx".to_string(), "scph5501.bin".to_string())]
        );
        assert_eq!(std::fs::read(to.join("scph5501.bin")).unwrap(), b"abc");
        assert!(
            from.join("sub").join("whatever.BIN").exists(),
            "never moved"
        );
    }
}
