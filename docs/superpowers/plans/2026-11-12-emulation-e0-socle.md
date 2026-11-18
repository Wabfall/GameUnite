# Émulation E0 — socle : implementation plan

> **Status:** done, merged into `main` in November 2026. The checkboxes below were not ticked as the work went: they are not open work.

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Give GameUnite a safe way to change emulator configuration files: a table of known emulators, detection of where their files are, format editors that only touch the lines they change, an `apply` step with a registry of owned keys, "release" back to the original files, and a hook that runs before every launch.

**Architecture:** New crate `gu-emu` (no network, no Tauri). Domains (pads, quality, achievements: later milestones) produce `Intent`s; only `gu-emu::apply` writes. `gu-app::prepare` runs the registered intent sources before each launch from `play::start`. The HTTP trait of `gu-scraper` moves to a new crate `gu-http` so later crates share it. Spec: `docs/superpowers/specs/2026-11-12-emulation-unifiee-design.md` §4.

**Tech Stack:** Rust 2021, `toml_edit`, `quick-xml`, `serde_json`, `thiserror`, `tempfile` (tests).

**Conventions (whole repo):** code, comments and commits in English; `cargo` is in `~/.cargo/bin` (absent from Git Bash's PATH: use `~/.cargo/bin/cargo`). Run tests with `~/.cargo/bin/cargo test -p <crate>`. Commit after each task with the trailer `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`. Work on branch `emulation-e0` from `main`.

---

## File structure

```
crates/gu-http/                  NEW  (moved from gu-scraper/src/http.rs)
  Cargo.toml
  src/lib.rs                     Http trait (+ post_form, download_from), ReqwestHttp, FakeHttp, cached()
crates/gu-scraper/src/lib.rs     MODIFY: `pub use gu_http as http;` (file http.rs deleted)
crates/gu-emu/                   NEW
  Cargo.toml
  src/lib.rs                     re-exports
  src/model.rs                   Value, KeyPath, Domain, Intent, Format, Sep
  src/doc.rs                     Doc trait, open(), EditError
  src/text.rs                    Lines: BOM / line ends / trailing newline kept
  src/ini.rs                     INI (spaced and tight; Qt files are tight INI)
  src/cfg.rs                     RetroArch .cfg
  src/toml.rs                    TOML (toml_edit)
  src/json.rs                    JSON
  src/yaml.rs                    YAML subset of RPCS3 (indented maps, scalars)
  src/xml.rs                     XML element text (Cemu)
  src/whole.rs                   whole-file content
  src/known.rs                   EmulatorDef table
  src/detect.rs                  Detected, DirEnv, detect()
  src/registry.rs                Registry (registre.json)
  src/apply.rs                   apply(), release(), Report
crates/gu-app/src/prepare.rs     NEW  EmuState (etat.json), IntentSource, Preparer
crates/gu-app/src/play.rs        MODIFY: PlayConfig.prepare, hook in start()
crates/gu-app/src/cli.rs         MODIFY: --prepare, --dry-run, --release, --domain, --emulators
docs/manual-tests/emulation-e0.md NEW
```

---

### Task 1: Move the HTTP trait to `gu-http`

**Files:**
- Create: `crates/gu-http/Cargo.toml`, `crates/gu-http/src/lib.rs`
- Delete: `crates/gu-scraper/src/http.rs`
- Modify: `crates/gu-scraper/src/lib.rs`, `crates/gu-scraper/Cargo.toml`, `Cargo.toml` (workspace)

- [ ] **Step 1: Create the crate by moving the file**

```bash
cd /c/Users/Wabfall/Documents/Git/GameUnite
mkdir -p crates/gu-http/src
git mv crates/gu-scraper/src/http.rs crates/gu-http/src/lib.rs
```

`crates/gu-http/Cargo.toml`:

```toml
[package]
name = "gu-http"
version.workspace = true
edition.workspace = true
license.workspace = true
publish.workspace = true

[dependencies]
reqwest.workspace = true

[dev-dependencies]
tempfile.workspace = true
```

In the workspace `Cargo.toml`, `[workspace.dependencies]`, add after `gu-events`:

```toml
gu-http = { path = "crates/gu-http" }
gu-emu = { path = "crates/gu-emu" }
toml_edit = "0.22"
```

In `crates/gu-scraper/Cargo.toml` `[dependencies]` add `gu-http.workspace = true`. In `crates/gu-scraper/src/lib.rs` replace the line `pub mod http;` with:

```rust
pub use gu_http as http;
```

- [ ] **Step 2: Build everything**

Run: `~/.cargo/bin/cargo build --workspace`
Expected: success (all `gu_scraper::http::…` paths still resolve). If `gu-scraper` still lists `reqwest` and nothing else in it uses `reqwest`, leave it: removing it is not part of this task.

- [ ] **Step 3: Write failing tests for the two new methods**

Append to `crates/gu-http/src/lib.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fake_post_form_answers_by_url_and_records_the_body() {
        let http = FakeHttp::new();
        http.on("dorequest.php", 200, b"{\"Success\":true}".to_vec());
        let r = http
            .post_form("https://x/dorequest.php", &[("r", "login2"), ("u", "me")])
            .unwrap();
        assert_eq!(r.status, 200);
        assert_eq!(http.calls(), vec!["POST https://x/dorequest.php r=login2&u=me"]);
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
```

- [ ] **Step 4: Run them to see them fail**

Run: `~/.cargo/bin/cargo test -p gu-http`
Expected: FAIL to compile (`post_form`, `download_from` not found).

- [ ] **Step 5: Add the methods**

In the `Http` trait add (default implementations so other implementors keep compiling):

```rust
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
```

In `impl Http for ReqwestHttp` add:

```rust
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
```

In `impl Http for FakeHttp` add:

```rust
    fn post_form(&self, url: &str, form: &[(&str, &str)]) -> Result<Response, String> {
        let body: Vec<String> = form.iter().map(|(k, v)| format!("{k}={v}")).collect();
        self.calls
            .lock()
            .unwrap()
            .push(format!("POST {url} {}", body.join("&")));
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
```

- [ ] **Step 6: Run the tests of both crates**

Run: `~/.cargo/bin/cargo test -p gu-http -p gu-scraper`
Expected: PASS.

- [ ] **Step 7: Commit**

```bash
git add -A crates/gu-http crates/gu-scraper Cargo.toml Cargo.lock
git commit -m "refactor(http): move the HTTP trait to gu-http; add POST form and resumable download"
```

---

### Task 2: `gu-emu` crate and model

**Files:**
- Create: `crates/gu-emu/Cargo.toml`, `crates/gu-emu/src/lib.rs`, `crates/gu-emu/src/model.rs`

- [ ] **Step 1: Create the crate**

`crates/gu-emu/Cargo.toml`:

```toml
[package]
name = "gu-emu"
version.workspace = true
edition.workspace = true
license.workspace = true
publish.workspace = true

[dependencies]
dirs.workspace = true
quick-xml.workspace = true
serde.workspace = true
serde_json.workspace = true
thiserror.workspace = true
toml_edit.workspace = true

[dev-dependencies]
tempfile.workspace = true
```

`crates/gu-emu/src/lib.rs`:

```rust
//! Emulator configuration, changed safely (spec emulation §4): known emulators, where their
//! files are, editors that only touch the lines they change, and `apply` with a registry of the
//! keys GameUnite owns, so a user's own change is never overwritten and everything can be
//! given back.

pub mod apply;
pub mod cfg;
pub mod detect;
pub mod doc;
pub mod ini;
pub mod json;
pub mod known;
pub mod model;
pub mod registry;
pub mod text;
pub mod toml;
pub mod whole;
pub mod xml;
pub mod yaml;

pub use apply::{apply, release, ApplyOpts, Change, Report};
pub use detect::{detect, Detected, DirEnv, Layout, RealDirs};
pub use doc::{open, Doc, EditError};
pub use known::{by_id, identify, EmulatorDef, FileDef, Marker, KNOWN};
pub use model::{Domain, Format, Intent, KeyPath, Sep, Value};
pub use registry::Registry;
```

Until each module exists, create it as an empty file with a one-line `//!` doc comment so the crate builds (later tasks fill them):

```bash
cd crates/gu-emu/src
for m in apply cfg detect doc ini json known registry text toml whole xml yaml; do
  echo "//! (filled in by a later task)" > $m.rs
done
```

and temporarily comment out the `pub use` lines whose modules are still empty. Each later task uncomments its line.

- [ ] **Step 2: Write the model with its tests**

`crates/gu-emu/src/model.rs`:

```rust
//! What a domain asks for: a value at a key of an emulator's file.

use serde::{Deserialize, Serialize};

/// A configuration value. `Absent` removes the key.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "t", content = "v", rename_all = "lowercase")]
pub enum Value {
    Str(String),
    Int(i64),
    Float(f64),
    Bool(bool),
    Absent,
}

impl Value {
    pub fn str(s: impl Into<String>) -> Self {
        Value::Str(s.into())
    }

    /// The text form, used to compare values across formats (`None` for `Absent`).
    pub fn text(&self) -> Option<String> {
        match self {
            Value::Str(s) => Some(s.clone()),
            Value::Int(i) => Some(i.to_string()),
            Value::Float(f) => Some(f.to_string()),
            Value::Bool(b) => Some(b.to_string()),
            Value::Absent => None,
        }
    }
}

/// Text form of an optional value read from a file.
pub fn text_of(v: &Option<Value>) -> Option<String> {
    v.as_ref().and_then(Value::text)
}

/// Where a value lives: `[section, key]` or `[key]` for INI and `.cfg`; a path of keys for
/// TOML, JSON, YAML and XML (element names); empty for a whole file.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct KeyPath(pub Vec<String>);

impl KeyPath {
    pub fn new<S: AsRef<str>>(parts: &[S]) -> Self {
        KeyPath(parts.iter().map(|p| p.as_ref().to_string()).collect())
    }

    pub fn whole() -> Self {
        KeyPath(Vec::new())
    }

    /// Display and registry form: parts joined by ` › `.
    pub fn joined(&self) -> String {
        self.0.join(" › ")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Domain {
    Pads,
    Quality,
    Cheevos,
    /// Tests and `--prepare` checks.
    Test,
}

impl Domain {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "pads" => Some(Domain::Pads),
            "quality" => Some(Domain::Quality),
            "cheevos" => Some(Domain::Cheevos),
            _ => None,
        }
    }
}

/// `key = value` or `key=value`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sep {
    Spaced,
    Tight,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// INI; Qt files (`qt-config.ini`) are `Ini(Sep::Tight)`.
    Ini(Sep),
    /// RetroArch: `key = "value"`.
    RetroArchCfg,
    Toml,
    Json,
    Yaml,
    Xml,
    /// The whole file is one value.
    Whole,
}

/// One value a domain wants in an emulator's file.
#[derive(Debug, Clone, PartialEq)]
pub struct Intent {
    /// Role of the file in the emulator's definition (`main`, `gfx`, `gcpad`…).
    pub role: &'static str,
    pub key: KeyPath,
    pub value: Value,
    pub domain: Domain,
    /// Shown by `--prepare --dry-run` and in the reports.
    pub reason: String,
}

impl Intent {
    pub fn new(
        role: &'static str,
        key: KeyPath,
        value: Value,
        domain: Domain,
        reason: impl Into<String>,
    ) -> Self {
        Self {
            role,
            key,
            value,
            domain,
            reason: reason.into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_forms_compare_across_formats() {
        assert_eq!(Value::Bool(true).text().as_deref(), Some("true"));
        assert_eq!(Value::Int(6).text().as_deref(), Some("6"));
        assert_eq!(Value::Float(1.5).text().as_deref(), Some("1.5"));
        assert_eq!(Value::Absent.text(), None);
        assert_eq!(text_of(&Some(Value::str("x"))).as_deref(), Some("x"));
    }

    #[test]
    fn values_round_trip_in_json() {
        for v in [Value::str("a"), Value::Int(3), Value::Bool(false), Value::Absent] {
            let s = serde_json::to_string(&v).unwrap();
            assert_eq!(serde_json::from_str::<Value>(&s).unwrap(), v);
        }
    }

    #[test]
    fn key_paths_join_for_display() {
        assert_eq!(KeyPath::new(&["EmuCore/GS", "upscale_multiplier"]).joined(), "EmuCore/GS › upscale_multiplier");
        assert_eq!(KeyPath::whole().joined(), "");
    }
}
```

- [ ] **Step 3: Run the tests**

Run: `~/.cargo/bin/cargo test -p gu-emu model`
Expected: 3 passed.

- [ ] **Step 4: Commit**

```bash
git add Cargo.toml Cargo.lock crates/gu-emu
git commit -m "feat(emu): gu-emu crate and intent model"
```

---

### Task 3: Text lines that keep BOM, line ends and final newline

**Files:**
- Modify: `crates/gu-emu/src/text.rs`

- [ ] **Step 1: Write the failing tests**

`crates/gu-emu/src/text.rs`:

```rust
//! A text file as lines, written back exactly as read: BOM, `\r\n` or `\n`, final newline.

#[derive(Debug, Clone, PartialEq)]
pub struct Lines {
    pub lines: Vec<String>,
    bom: bool,
    crlf: bool,
    final_newline: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn untouched_text_comes_back_byte_for_byte() {
        for t in ["", "a\n", "a\r\nb\r\n", "\u{feff}[x]\r\nk=v", "a\n\nb\n", "no newline"] {
            assert_eq!(Lines::parse(t).render(), t, "{t:?}");
        }
    }

    #[test]
    fn new_lines_follow_the_file_line_ends() {
        let mut l = Lines::parse("a\r\nb\r\n");
        l.lines.push("c".into());
        assert_eq!(l.render(), "a\r\nb\r\nc\r\n");
    }

    #[test]
    fn an_empty_file_gets_lf_and_a_final_newline() {
        let mut l = Lines::parse("");
        l.lines.push("k=v".into());
        assert_eq!(l.render(), "k=v\n");
    }
}
```

- [ ] **Step 2: Run them to see them fail**

Run: `~/.cargo/bin/cargo test -p gu-emu text`
Expected: FAIL to compile (`parse`, `render` missing).

- [ ] **Step 3: Implement**

Add above the tests:

```rust
impl Lines {
    pub fn parse(text: &str) -> Self {
        let bom = text.starts_with('\u{feff}');
        let body = text.strip_prefix('\u{feff}').unwrap_or(text);
        let crlf = body.contains("\r\n");
        let final_newline = body.is_empty() || body.ends_with('\n');
        let mut lines: Vec<String> = if body.is_empty() {
            Vec::new()
        } else {
            body.split('\n')
                .map(|l| l.strip_suffix('\r').unwrap_or(l).to_string())
                .collect()
        };
        if !body.is_empty() && final_newline {
            lines.pop();
        }
        Self {
            lines,
            bom,
            crlf,
            final_newline,
        }
    }

    pub fn render(&self) -> String {
        let nl = if self.crlf { "\r\n" } else { "\n" };
        let mut s = String::new();
        if self.bom {
            s.push('\u{feff}');
        }
        s.push_str(&self.lines.join(nl));
        if self.final_newline && !self.lines.is_empty() {
            s.push_str(nl);
        }
        s
    }
}
```

- [ ] **Step 4: Run the tests**

Run: `~/.cargo/bin/cargo test -p gu-emu text`
Expected: 3 passed. (`""` renders `""`: no lines, nothing added.)

- [ ] **Step 5: Commit**

```bash
git add crates/gu-emu/src/text.rs
git commit -m "feat(emu): text lines kept byte for byte"
```

---

### Task 4: The `Doc` trait and the INI editor

**Files:**
- Modify: `crates/gu-emu/src/doc.rs`, `crates/gu-emu/src/ini.rs`

- [ ] **Step 1: Write `doc.rs` (trait, errors, dispatch)**

```rust
//! One open configuration file, whatever its format.

use crate::model::{Format, KeyPath, Value};

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum EditError {
    #[error("{0}: key path of the wrong length for this format")]
    BadPath(String),
    #[error("{0}: not found")]
    NotFound(String),
    #[error("{0}: parent missing")]
    MissingParent(String),
    #[error("{0}: not a single value")]
    NotScalar(String),
    #[error("parse error: {0}")]
    Parse(String),
}

pub trait Doc {
    /// The value at `key`, `None` when absent.
    fn get(&self, key: &KeyPath) -> Option<Value>;
    /// Sets (or removes, with `Value::Absent`) the value at `key`.
    fn set(&mut self, key: &KeyPath, value: &Value) -> Result<(), EditError>;
    /// The file's new content.
    fn render(&self) -> String;
}

pub fn open(format: Format, text: &str) -> Result<Box<dyn Doc>, EditError> {
    Ok(match format {
        Format::Ini(sep) => Box::new(crate::ini::Ini::parse(text, sep)),
        Format::RetroArchCfg => Box::new(crate::cfg::Cfg::parse(text)),
        Format::Toml => Box::new(crate::toml::Toml::parse(text)?),
        Format::Json => Box::new(crate::json::Json::parse(text)?),
        Format::Yaml => Box::new(crate::yaml::Yaml::parse(text)),
        Format::Xml => Box::new(crate::xml::Xml::parse(text)),
        Format::Whole => Box::new(crate::whole::Whole::parse(text)),
    })
}
```

(The arms for formats of later tasks do not compile yet: keep only the `Ini` arm and add each arm in its task.)

- [ ] **Step 2: Write the failing INI tests**

`crates/gu-emu/src/ini.rs`:

```rust
//! INI files: `[section]` then `key = value` (PCSX2, Dolphin, DuckStation, PPSSPP) or
//! `key=value` (Qt emulators: Eden, Azahar). Only touched lines change.

use crate::doc::{Doc, EditError};
use crate::model::{KeyPath, Sep, Value};
use crate::text::Lines;

pub struct Ini {
    text: Lines,
    sep: Sep,
}

#[cfg(test)]
mod tests {
    use super::*;

    const PCSX2: &str = "[UI]\r\n; comment\r\nStartFullscreen = false\r\n\r\n[EmuCore/GS]\r\nupscale_multiplier = 1\r\n";

    fn k(p: &[&str]) -> KeyPath {
        KeyPath::new(p)
    }

    #[test]
    fn reads_values_by_section() {
        let i = Ini::parse(PCSX2, Sep::Spaced);
        assert_eq!(i.get(&k(&["EmuCore/GS", "upscale_multiplier"])), Some(Value::str("1")));
        assert_eq!(i.get(&k(&["UI", "missing"])), None);
        assert_eq!(i.get(&k(&["Nope", "x"])), None);
    }

    #[test]
    fn changes_one_line_and_keeps_the_rest() {
        let mut i = Ini::parse(PCSX2, Sep::Spaced);
        i.set(&k(&["EmuCore/GS", "upscale_multiplier"]), &Value::Int(6)).unwrap();
        assert_eq!(i.render(), PCSX2.replace("upscale_multiplier = 1", "upscale_multiplier = 6"));
    }

    #[test]
    fn adds_a_key_at_the_end_of_its_section() {
        let mut i = Ini::parse(PCSX2, Sep::Spaced);
        i.set(&k(&["UI", "HideMouseCursor"]), &Value::Bool(true)).unwrap();
        assert!(i.render().contains("StartFullscreen = false\r\nHideMouseCursor = true\r\n\r\n[EmuCore/GS]"));
    }

    #[test]
    fn adds_a_missing_section_at_the_end() {
        let mut i = Ini::parse(PCSX2, Sep::Spaced);
        i.set(&k(&["Pad1", "Type"]), &Value::str("DualShock2")).unwrap();
        assert!(i.render().ends_with("upscale_multiplier = 1\r\n\r\n[Pad1]\r\nType = DualShock2\r\n"));
    }

    #[test]
    fn tight_files_stay_tight() {
        let mut i = Ini::parse("[Renderer]\nresolution_setup\\default=true\nresolution_setup=2\n", Sep::Spaced);
        i.set(&k(&["Renderer", "resolution_setup"]), &Value::Int(6)).unwrap();
        i.set(&k(&["Renderer", "resolution_setup\\default"]), &Value::Bool(false)).unwrap();
        assert_eq!(i.render(), "[Renderer]\nresolution_setup\\default=false\nresolution_setup=6\n");
    }

    #[test]
    fn removes_a_key() {
        let mut i = Ini::parse(PCSX2, Sep::Spaced);
        i.set(&k(&["UI", "StartFullscreen"]), &Value::Absent).unwrap();
        assert!(!i.render().contains("StartFullscreen"));
        assert!(i.render().contains("; comment"));
    }

    #[test]
    fn keys_before_any_section() {
        let mut i = Ini::parse("a = 1\n[S]\nb = 2\n", Sep::Spaced);
        assert_eq!(i.get(&k(&["a"])), Some(Value::str("1")));
        i.set(&k(&["c"]), &Value::Int(3)).unwrap();
        assert_eq!(i.render(), "a = 1\nc = 3\n[S]\nb = 2\n");
    }

    #[test]
    fn an_empty_file_uses_the_default_separator() {
        let mut i = Ini::parse("", Sep::Tight);
        i.set(&k(&["Controls", "x"]), &Value::str("y")).unwrap();
        assert_eq!(i.render(), "[Controls]\nx=y\n");
    }

    #[test]
    fn wrong_path_lengths_are_refused() {
        let mut i = Ini::parse("", Sep::Tight);
        assert!(matches!(i.set(&k(&["a", "b", "c"]), &Value::Int(1)), Err(EditError::BadPath(_))));
    }
}
```

- [ ] **Step 3: Run them to see them fail**

Run: `~/.cargo/bin/cargo test -p gu-emu ini`
Expected: FAIL to compile.

- [ ] **Step 4: Implement**

Add above the tests:

```rust
fn section_name(line: &str) -> Option<&str> {
    line.trim().strip_prefix('[')?.strip_suffix(']')
}

/// `(key, value, separator)` of a `key = value` line.
fn key_value(line: &str) -> Option<(&str, &str, Sep)> {
    let t = line.trim_start();
    if t.is_empty() || t.starts_with(';') || t.starts_with('#') || t.starts_with('[') {
        return None;
    }
    let i = line.find('=')?;
    let sep = if line[..i].ends_with(' ') {
        Sep::Spaced
    } else {
        Sep::Tight
    };
    Some((line[..i].trim(), line[i + 1..].trim(), sep))
}

fn split(key: &KeyPath) -> Result<(Option<&str>, &str), EditError> {
    match key.0.as_slice() {
        [k] => Ok((None, k.as_str())),
        [s, k] => Ok((Some(s.as_str()), k.as_str())),
        _ => Err(EditError::BadPath(key.joined())),
    }
}

impl Ini {
    pub fn parse(text: &str, default_sep: Sep) -> Self {
        let text = Lines::parse(text);
        let sep = text
            .lines
            .iter()
            .find_map(|l| key_value(l).map(|(_, _, s)| s))
            .unwrap_or(default_sep);
        Self { text, sep }
    }

    /// Lines of a section's body: `(first, end)`, end excluded. `None`: the part before any
    /// section. `Err(())`: no such section.
    fn body(&self, section: Option<&str>) -> Result<(usize, usize), ()> {
        let lines = &self.text.lines;
        let start = match section {
            None => 0,
            Some(s) => {
                lines
                    .iter()
                    .position(|l| section_name(l) == Some(s))
                    .ok_or(())?
                    + 1
            }
        };
        let end = lines[start..]
            .iter()
            .position(|l| section_name(l).is_some())
            .map_or(lines.len(), |p| start + p);
        Ok((start, end))
    }

    fn find(&self, section: Option<&str>, key: &str) -> Option<usize> {
        let (a, b) = self.body(section).ok()?;
        (a..b).find(|&i| key_value(&self.text.lines[i]).is_some_and(|(k, _, _)| k == key))
    }

    fn line(&self, key: &str, value: &str, sep: Sep) -> String {
        match sep {
            Sep::Spaced => format!("{key} = {value}"),
            Sep::Tight => format!("{key}={value}"),
        }
    }
}

impl Doc for Ini {
    fn get(&self, key: &KeyPath) -> Option<Value> {
        let (section, k) = split(key).ok()?;
        let i = self.find(section, k)?;
        key_value(&self.text.lines[i]).map(|(_, v, _)| Value::str(v))
    }

    fn set(&mut self, key: &KeyPath, value: &Value) -> Result<(), EditError> {
        let (section, k) = split(key)?;
        let Some(text) = value.text() else {
            while let Some(i) = self.find(section, k) {
                self.text.lines.remove(i);
            }
            return Ok(());
        };
        if let Some(i) = self.find(section, k) {
            let sep = key_value(&self.text.lines[i]).map_or(self.sep, |(_, _, s)| s);
            self.text.lines[i] = self.line(k, &text, sep);
            return Ok(());
        }
        let new = self.line(k, &text, self.sep);
        match self.body(section) {
            Ok((a, b)) => {
                // After the last non-blank line of the body (blank lines stay before the next
                // section).
                let at = (a..b)
                    .rev()
                    .find(|&i| !self.text.lines[i].trim().is_empty())
                    .map_or(a, |i| i + 1);
                self.text.lines.insert(at, new);
            }
            Err(()) => {
                let s = section.expect("the root body always exists");
                if self.text.lines.last().is_some_and(|l| !l.trim().is_empty()) {
                    self.text.lines.push(String::new());
                }
                self.text.lines.push(format!("[{s}]"));
                self.text.lines.push(new);
            }
        }
        Ok(())
    }

    fn render(&self) -> String {
        self.text.render()
    }
}
```

Uncomment `pub use doc::…` in `lib.rs`.

- [ ] **Step 5: Run the tests**

Run: `~/.cargo/bin/cargo test -p gu-emu ini`
Expected: 9 passed.

- [ ] **Step 6: Commit**

```bash
git add crates/gu-emu/src
git commit -m "feat(emu): Doc trait and INI editor"
```

---

### Task 5: RetroArch `.cfg` editor

**Files:**
- Modify: `crates/gu-emu/src/cfg.rs`, `crates/gu-emu/src/doc.rs` (dispatch arm)

- [ ] **Step 1: Failing tests**

`crates/gu-emu/src/cfg.rs`:

```rust
//! RetroArch configuration: one `key = "value"` per line, no sections.

use crate::doc::{Doc, EditError};
use crate::model::{KeyPath, Value};
use crate::text::Lines;

pub struct Cfg {
    text: Lines,
}

#[cfg(test)]
mod tests {
    use super::*;

    const RA: &str = "video_driver = \"gl\"\ncheevos_enable = \"false\"\n";

    #[test]
    fn reads_without_quotes() {
        let c = Cfg::parse(RA);
        assert_eq!(c.get(&KeyPath::new(&["video_driver"])), Some(Value::str("gl")));
        assert_eq!(c.get(&KeyPath::new(&["nope"])), None);
    }

    #[test]
    fn replaces_and_appends_quoted() {
        let mut c = Cfg::parse(RA);
        c.set(&KeyPath::new(&["video_driver"]), &Value::str("vulkan")).unwrap();
        c.set(&KeyPath::new(&["cheevos_username"]), &Value::str("me")).unwrap();
        assert_eq!(
            c.render(),
            "video_driver = \"vulkan\"\ncheevos_enable = \"false\"\ncheevos_username = \"me\"\n"
        );
    }

    #[test]
    fn removes() {
        let mut c = Cfg::parse(RA);
        c.set(&KeyPath::new(&["cheevos_enable"]), &Value::Absent).unwrap();
        assert_eq!(c.render(), "video_driver = \"gl\"\n");
    }
}
```

- [ ] **Step 2: Run them to see them fail**

Run: `~/.cargo/bin/cargo test -p gu-emu cfg`
Expected: FAIL to compile.

- [ ] **Step 3: Implement**

```rust
fn parse_line(line: &str) -> Option<(&str, &str)> {
    let (k, v) = line.split_once('=')?;
    let k = k.trim();
    if k.is_empty() || k.starts_with('#') {
        return None;
    }
    let v = v.trim();
    let v = v
        .strip_prefix('"')
        .and_then(|v| v.strip_suffix('"'))
        .unwrap_or(v);
    Some((k, v))
}

fn one_key(key: &KeyPath) -> Result<&str, EditError> {
    match key.0.as_slice() {
        [k] => Ok(k),
        _ => Err(EditError::BadPath(key.joined())),
    }
}

impl Cfg {
    pub fn parse(text: &str) -> Self {
        Self {
            text: Lines::parse(text),
        }
    }

    fn find(&self, key: &str) -> Option<usize> {
        self.text
            .lines
            .iter()
            .position(|l| parse_line(l).is_some_and(|(k, _)| k == key))
    }
}

impl Doc for Cfg {
    fn get(&self, key: &KeyPath) -> Option<Value> {
        let k = one_key(key).ok()?;
        let i = self.find(k)?;
        parse_line(&self.text.lines[i]).map(|(_, v)| Value::str(v))
    }

    fn set(&mut self, key: &KeyPath, value: &Value) -> Result<(), EditError> {
        let k = one_key(key)?;
        match (value.text(), self.find(k)) {
            (None, Some(i)) => {
                self.text.lines.remove(i);
            }
            (None, None) => {}
            (Some(v), Some(i)) => self.text.lines[i] = format!("{k} = \"{v}\""),
            (Some(v), None) => self.text.lines.push(format!("{k} = \"{v}\"")),
        }
        Ok(())
    }

    fn render(&self) -> String {
        self.text.render()
    }
}
```

In `doc.rs::open` add the arm `Format::RetroArchCfg => Box::new(crate::cfg::Cfg::parse(text)),`.

- [ ] **Step 4: Run the tests**

Run: `~/.cargo/bin/cargo test -p gu-emu cfg`
Expected: 3 passed.

- [ ] **Step 5: Commit**

```bash
git add crates/gu-emu/src
git commit -m "feat(emu): RetroArch cfg editor"
```

---

### Task 6: TOML and JSON editors

**Files:**
- Modify: `crates/gu-emu/src/toml.rs`, `crates/gu-emu/src/json.rs`, `crates/gu-emu/src/doc.rs`

- [ ] **Step 1: Failing tests**

`crates/gu-emu/src/toml.rs`:

```rust
//! TOML (xemu, Xenia) with `toml_edit`: comments and layout kept.

use crate::doc::{Doc, EditError};
use crate::model::{KeyPath, Value};
use toml_edit::{DocumentMut, Item};

pub struct Toml(DocumentMut);

#[cfg(test)]
mod tests {
    use super::*;

    const XEMU: &str = "# xemu\n[input.bindings]\nport1 = 'abc'\n\n[display]\nrender_scale = 1\n";

    #[test]
    fn reads_typed_values() {
        let t = Toml::parse(XEMU).unwrap();
        assert_eq!(t.get(&KeyPath::new(&["input", "bindings", "port1"])), Some(Value::str("abc")));
        assert_eq!(t.get(&KeyPath::new(&["display", "render_scale"])), Some(Value::Int(1)));
        assert_eq!(t.get(&KeyPath::new(&["display", "nope"])), None);
    }

    #[test]
    fn sets_creates_and_removes_keeping_comments() {
        let mut t = Toml::parse(XEMU).unwrap();
        t.set(&KeyPath::new(&["display", "render_scale"]), &Value::Int(4)).unwrap();
        t.set(&KeyPath::new(&["general", "show_welcome"]), &Value::Bool(false)).unwrap();
        t.set(&KeyPath::new(&["input", "bindings", "port1"]), &Value::Absent).unwrap();
        let out = t.render();
        assert!(out.starts_with("# xemu\n"));
        assert!(out.contains("render_scale = 4"));
        assert!(out.contains("[general]\nshow_welcome = false"));
        assert!(!out.contains("port1"));
    }
}
```

`crates/gu-emu/src/json.rs`:

```rust
//! JSON (Ryujinx `Config.json`). Written back pretty-printed with two spaces; key order
//! becomes alphabetical (serde_json without `preserve_order`), which Ryujinx accepts.

use crate::doc::{Doc, EditError};
use crate::model::{KeyPath, Value};
use serde_json::Value as J;

pub struct Json {
    root: J,
    final_newline: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_sets_and_removes_by_path() {
        let mut j = Json::parse("{\"a\": {\"b\": 1, \"c\": \"x\"}}\n").unwrap();
        assert_eq!(j.get(&KeyPath::new(&["a", "b"])), Some(Value::Int(1)));
        j.set(&KeyPath::new(&["a", "c"]), &Value::str("y")).unwrap();
        j.set(&KeyPath::new(&["a", "d", "e"]), &Value::Bool(true)).unwrap();
        j.set(&KeyPath::new(&["a", "b"]), &Value::Absent).unwrap();
        assert_eq!(
            j.render(),
            "{\n  \"a\": {\n    \"c\": \"y\",\n    \"d\": {\n      \"e\": true\n    }\n  }\n}\n"
        );
    }

    #[test]
    fn arrays_and_objects_are_not_single_values() {
        let j = Json::parse("{\"a\": [1]}").unwrap();
        assert_eq!(j.get(&KeyPath::new(&["a"])), None);
    }
}
```

- [ ] **Step 2: Run them to see them fail**

Run: `~/.cargo/bin/cargo test -p gu-emu toml json`
Expected: FAIL to compile.

- [ ] **Step 3: Implement TOML**

```rust
fn to_value(item: &Item) -> Option<Value> {
    let v = item.as_value()?;
    Some(if let Some(s) = v.as_str() {
        Value::str(s)
    } else if let Some(i) = v.as_integer() {
        Value::Int(i)
    } else if let Some(f) = v.as_float() {
        Value::Float(f)
    } else if let Some(b) = v.as_bool() {
        Value::Bool(b)
    } else {
        return None;
    })
}

impl Toml {
    pub fn parse(text: &str) -> Result<Self, EditError> {
        text.parse::<DocumentMut>()
            .map(Toml)
            .map_err(|e| EditError::Parse(e.to_string()))
    }
}

impl Doc for Toml {
    fn get(&self, key: &KeyPath) -> Option<Value> {
        let mut item = self.0.as_item();
        for part in &key.0 {
            item = item.get(part)?;
        }
        to_value(item)
    }

    fn set(&mut self, key: &KeyPath, value: &Value) -> Result<(), EditError> {
        let Some((last, parents)) = key.0.split_last() else {
            return Err(EditError::BadPath(key.joined()));
        };
        let mut table = self.0.as_table_mut();
        for p in parents {
            let item = table.entry(p).or_insert(toml_edit::table());
            table = item
                .as_table_mut()
                .ok_or_else(|| EditError::NotScalar(key.joined()))?;
        }
        match value {
            Value::Absent => {
                table.remove(last);
            }
            Value::Str(s) => table[last.as_str()] = toml_edit::value(s.as_str()),
            Value::Int(i) => table[last.as_str()] = toml_edit::value(*i),
            Value::Float(f) => table[last.as_str()] = toml_edit::value(*f),
            Value::Bool(b) => table[last.as_str()] = toml_edit::value(*b),
        }
        Ok(())
    }

    fn render(&self) -> String {
        self.0.to_string()
    }
}
```

- [ ] **Step 4: Implement JSON**

```rust
impl Json {
    pub fn parse(text: &str) -> Result<Self, EditError> {
        let root = if text.trim().is_empty() {
            J::Object(Default::default())
        } else {
            serde_json::from_str(text).map_err(|e| EditError::Parse(e.to_string()))?
        };
        Ok(Self {
            root,
            final_newline: text.is_empty() || text.ends_with('\n'),
        })
    }
}

fn to_json(v: &Value) -> J {
    match v {
        Value::Str(s) => J::String(s.clone()),
        Value::Int(i) => J::from(*i),
        Value::Float(f) => J::from(*f),
        Value::Bool(b) => J::Bool(*b),
        Value::Absent => J::Null,
    }
}

impl Doc for Json {
    fn get(&self, key: &KeyPath) -> Option<Value> {
        let mut j = &self.root;
        for p in &key.0 {
            j = j.get(p)?;
        }
        match j {
            J::String(s) => Some(Value::str(s)),
            J::Bool(b) => Some(Value::Bool(*b)),
            J::Number(n) => n
                .as_i64()
                .map(Value::Int)
                .or_else(|| n.as_f64().map(Value::Float)),
            _ => None,
        }
    }

    fn set(&mut self, key: &KeyPath, value: &Value) -> Result<(), EditError> {
        let Some((last, parents)) = key.0.split_last() else {
            return Err(EditError::BadPath(key.joined()));
        };
        let mut j = &mut self.root;
        for p in parents {
            let obj = j
                .as_object_mut()
                .ok_or_else(|| EditError::NotScalar(key.joined()))?;
            j = obj.entry(p.clone()).or_insert_with(|| J::Object(Default::default()));
        }
        let obj = j
            .as_object_mut()
            .ok_or_else(|| EditError::NotScalar(key.joined()))?;
        if *value == Value::Absent {
            obj.remove(last);
        } else {
            obj.insert(last.clone(), to_json(value));
        }
        Ok(())
    }

    fn render(&self) -> String {
        let mut s = serde_json::to_string_pretty(&self.root).unwrap_or_default();
        if self.final_newline {
            s.push('\n');
        }
        s
    }
}
```

Add both arms to `doc.rs::open`.

- [ ] **Step 5: Run the tests**

Run: `~/.cargo/bin/cargo test -p gu-emu toml json`
Expected: 4 passed.

- [ ] **Step 6: Commit**

```bash
git add crates/gu-emu/src
git commit -m "feat(emu): TOML and JSON editors"
```

---

### Task 7: YAML (RPCS3), XML (Cemu) and whole-file editors

**Files:**
- Modify: `crates/gu-emu/src/yaml.rs`, `crates/gu-emu/src/xml.rs`, `crates/gu-emu/src/whole.rs`, `crates/gu-emu/src/doc.rs`

- [ ] **Step 1: Failing tests**

`crates/gu-emu/src/yaml.rs`:

```rust
//! The YAML that RPCS3 writes: maps indented by two spaces, scalars after `key: `. Edited line
//! by line (a YAML library would reformat the file, and RPCS3 ignores a whole file that has
//! one unknown key: nothing is ever added but the asked key).

use crate::doc::{Doc, EditError};
use crate::model::{KeyPath, Value};
use crate::text::Lines;

pub struct Yaml {
    text: Lines,
}

#[cfg(test)]
mod tests {
    use super::*;

    const RPCS3: &str = "Core:\n  PPU Decoder: Recompiler (LLVM)\nVideo:\n  Renderer: Vulkan\n  Resolution Scale: 100\n  Vulkan:\n    Adapter: \"\"\nPlayer 1 Input:\n  Handler: SDL\n  Device: Xbox 360 Controller 1\n";

    #[test]
    fn reads_nested_scalars() {
        let y = Yaml::parse(RPCS3);
        assert_eq!(y.get(&KeyPath::new(&["Video", "Resolution Scale"])), Some(Value::str("100")));
        assert_eq!(y.get(&KeyPath::new(&["Video", "Vulkan", "Adapter"])), Some(Value::str("")));
        assert_eq!(y.get(&KeyPath::new(&["Video"])), None);
        assert_eq!(y.get(&KeyPath::new(&["Audio", "x"])), None);
    }

    #[test]
    fn replaces_in_place() {
        let mut y = Yaml::parse(RPCS3);
        y.set(&KeyPath::new(&["Player 1 Input", "Device"]), &Value::str("XInput Controller 1")).unwrap();
        assert_eq!(y.render(), RPCS3.replace("Xbox 360 Controller 1", "XInput Controller 1"));
    }

    #[test]
    fn adds_under_an_existing_parent() {
        let mut y = Yaml::parse(RPCS3);
        y.set(&KeyPath::new(&["Video", "Anisotropic Filter Override"]), &Value::Int(16)).unwrap();
        assert!(y.render().contains("    Adapter: \"\"\n  Anisotropic Filter Override: 16\nPlayer 1 Input:"));
    }

    #[test]
    fn refuses_a_missing_parent_and_a_map() {
        let mut y = Yaml::parse(RPCS3);
        assert!(matches!(y.set(&KeyPath::new(&["Audio", "x"]), &Value::Int(1)), Err(EditError::MissingParent(_))));
        assert!(matches!(y.set(&KeyPath::new(&["Video"]), &Value::Int(1)), Err(EditError::NotScalar(_))));
    }
}
```

`crates/gu-emu/src/xml.rs`:

```rust
//! Text of an XML element found by its path of element names (Cemu `settings.xml`). Elements
//! are never created: Cemu writes all of its keys.

use crate::doc::{Doc, EditError};
use crate::model::{KeyPath, Value};
use quick_xml::events::Event;
use quick_xml::Reader;

pub struct Xml {
    text: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    const CEMU: &str = "<?xml version=\"1.0\"?>\n<content>\n  <Graphic>\n    <api>0</api>\n    <VSync/>\n  </Graphic>\n</content>\n";

    #[test]
    fn reads_and_replaces_text() {
        let mut x = Xml::parse(CEMU);
        assert_eq!(x.get(&KeyPath::new(&["content", "Graphic", "api"])), Some(Value::str("0")));
        x.set(&KeyPath::new(&["content", "Graphic", "api"]), &Value::Int(1)).unwrap();
        assert_eq!(x.render(), CEMU.replace("<api>0</api>", "<api>1</api>"));
    }

    #[test]
    fn fills_an_empty_element() {
        let mut x = Xml::parse(CEMU);
        assert_eq!(x.get(&KeyPath::new(&["content", "Graphic", "VSync"])), Some(Value::str("")));
        x.set(&KeyPath::new(&["content", "Graphic", "VSync"]), &Value::Int(1)).unwrap();
        assert!(x.render().contains("<VSync>1</VSync>"));
    }

    #[test]
    fn missing_elements_are_errors() {
        let mut x = Xml::parse(CEMU);
        assert!(matches!(x.set(&KeyPath::new(&["content", "Audio"]), &Value::Int(1)), Err(EditError::NotFound(_))));
    }
}
```

`crates/gu-emu/src/whole.rs`:

```rust
//! A file written in one piece (Cemu controller profiles, Dolphin profiles).

use crate::doc::{Doc, EditError};
use crate::model::{KeyPath, Value};

pub struct Whole(String);

impl Whole {
    pub fn parse(text: &str) -> Self {
        Whole(text.to_string())
    }
}

impl Doc for Whole {
    fn get(&self, key: &KeyPath) -> Option<Value> {
        (key.0.is_empty() && !self.0.is_empty()).then(|| Value::str(&self.0))
    }

    fn set(&mut self, key: &KeyPath, value: &Value) -> Result<(), EditError> {
        if !key.0.is_empty() {
            return Err(EditError::BadPath(key.joined()));
        }
        self.0 = value.text().unwrap_or_default();
        Ok(())
    }

    fn render(&self) -> String {
        self.0.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replaces_everything() {
        let mut w = Whole::parse("old");
        assert_eq!(w.get(&KeyPath::whole()), Some(Value::str("old")));
        w.set(&KeyPath::whole(), &Value::str("new")).unwrap();
        assert_eq!(w.render(), "new");
        assert_eq!(Whole::parse("").get(&KeyPath::whole()), None);
    }
}
```

- [ ] **Step 2: Run them to see them fail**

Run: `~/.cargo/bin/cargo test -p gu-emu yaml xml whole`
Expected: FAIL to compile (YAML, XML).

- [ ] **Step 3: Implement YAML**

```rust
/// `(indent, key, rest after the colon)` of a `key:` line.
fn entry(line: &str) -> Option<(usize, &str, &str)> {
    let indent = line.len() - line.trim_start_matches(' ').len();
    let t = &line[indent..];
    if t.is_empty() || t.starts_with('#') || t.starts_with('-') {
        return None;
    }
    let (k, rest) = if let Some(i) = t.find(": ") {
        (&t[..i], &t[i + 2..])
    } else {
        (t.strip_suffix(':')?, "")
    };
    Some((indent, k, rest))
}

fn unquote(s: &str) -> &str {
    s.strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .or_else(|| s.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')))
        .unwrap_or(s)
}

impl Yaml {
    pub fn parse(text: &str) -> Self {
        Self {
            text: Lines::parse(text),
        }
    }

    /// Line of the key at `path`.
    fn find(&self, path: &[String]) -> Option<usize> {
        let mut stack: Vec<(usize, &str)> = Vec::new();
        for (i, line) in self.text.lines.iter().enumerate() {
            let Some((indent, key, _)) = entry(line) else {
                continue;
            };
            while stack.last().is_some_and(|(d, _)| *d >= indent) {
                stack.pop();
            }
            stack.push((indent, key));
            if stack.len() == path.len() && stack.iter().zip(path).all(|((_, k), p)| *k == p) {
                return Some(i);
            }
        }
        None
    }

    /// End of the block of the map at line `i` (first later line indented as much or less).
    fn block_end(&self, i: usize, indent: usize) -> usize {
        (i + 1..self.text.lines.len())
            .find(|&j| entry(&self.text.lines[j]).is_some_and(|(d, _, _)| d <= indent))
            .unwrap_or(self.text.lines.len())
    }
}

impl Doc for Yaml {
    /// A value is present only when text follows the colon (`Adapter: ""` gives `""`).
    fn get(&self, key: &KeyPath) -> Option<Value> {
        let i = self.find(&key.0)?;
        let (_, _, rest) = entry(&self.text.lines[i])?;
        (!rest.trim().is_empty()).then(|| Value::str(unquote(rest.trim())))
    }

    fn set(&mut self, key: &KeyPath, value: &Value) -> Result<(), EditError> {
        let Some((last, parents)) = key.0.split_last() else {
            return Err(EditError::BadPath(key.joined()));
        };
        if let Some(i) = self.find(&key.0) {
            let (indent, k, rest) = entry(&self.text.lines[i]).expect("found an entry");
            if rest.is_empty() && self.block_end(i, indent) > i + 1 {
                return Err(EditError::NotScalar(key.joined()));
            }
            let k = k.to_string();
            match value.text() {
                Some(v) => self.text.lines[i] = format!("{}{k}: {v}", " ".repeat(indent)),
                None => {
                    self.text.lines.remove(i);
                }
            }
            return Ok(());
        }
        let Some(v) = value.text() else {
            return Ok(());
        };
        let (at, indent) = if parents.is_empty() {
            (self.text.lines.len(), 0)
        } else {
            let p = self
                .find(parents)
                .ok_or_else(|| EditError::MissingParent(key.joined()))?;
            let pi = entry(&self.text.lines[p]).expect("found an entry").0;
            let child = self
                .text
                .lines
                .get(p + 1)
                .and_then(|l| entry(l))
                .map(|(d, _, _)| d)
                .filter(|d| *d > pi)
                .unwrap_or(pi + 2);
            (self.block_end(p, pi), child)
        };
        self.text
            .lines
            .insert(at, format!("{}{last}: {v}", " ".repeat(indent)));
        Ok(())
    }

    fn render(&self) -> String {
        self.text.render()
    }
}
```

- [ ] **Step 4: Implement XML**

```rust
/// Byte range of the element's content (`<a>`…`</a>`) or of the empty element (`<a/>`).
enum Spot {
    Content(usize, usize),
    Empty(usize, usize, String),
}

impl Xml {
    pub fn parse(text: &str) -> Self {
        Self {
            text: text.to_string(),
        }
    }

    fn locate(&self, path: &[String]) -> Option<Spot> {
        let mut r = Reader::from_str(&self.text);
        let mut stack: Vec<String> = Vec::new();
        let mut start = None;
        loop {
            let before = r.buffer_position() as usize;
            match r.read_event().ok()? {
                Event::Start(e) => {
                    stack.push(String::from_utf8_lossy(e.name().as_ref()).into_owned());
                    if stack == path {
                        start = Some(r.buffer_position() as usize);
                    }
                }
                Event::End(_) => {
                    if stack == path {
                        return Some(Spot::Content(start?, before));
                    }
                    stack.pop();
                }
                Event::Empty(e) => {
                    let name = String::from_utf8_lossy(e.name().as_ref()).into_owned();
                    stack.push(name.clone());
                    if stack == path {
                        return Some(Spot::Empty(before, r.buffer_position() as usize, name));
                    }
                    stack.pop();
                }
                Event::Eof => return None,
                _ => {}
            }
        }
    }
}

impl Doc for Xml {
    fn get(&self, key: &KeyPath) -> Option<Value> {
        match self.locate(&key.0)? {
            Spot::Content(a, b) => {
                let raw = &self.text[a..b];
                if raw.contains('<') {
                    return None;
                }
                quick_xml::escape::unescape(raw)
                    .ok()
                    .map(|s| Value::str(s.into_owned()))
            }
            Spot::Empty(..) => Some(Value::str("")),
        }
    }

    fn set(&mut self, key: &KeyPath, value: &Value) -> Result<(), EditError> {
        let text = value.text().unwrap_or_default();
        let escaped = quick_xml::escape::escape(text.as_str()).into_owned();
        match self
            .locate(&key.0)
            .ok_or_else(|| EditError::NotFound(key.joined()))?
        {
            Spot::Content(a, b) => {
                if self.text[a..b].contains('<') {
                    return Err(EditError::NotScalar(key.joined()));
                }
                self.text.replace_range(a..b, &escaped);
            }
            Spot::Empty(a, b, name) => {
                self.text
                    .replace_range(a..b, &format!("<{name}>{escaped}</{name}>"));
            }
        }
        Ok(())
    }

    fn render(&self) -> String {
        self.text.clone()
    }
}
```

Add the three arms to `doc.rs::open`.

- [ ] **Step 5: Run all `gu-emu` tests**

Run: `~/.cargo/bin/cargo test -p gu-emu`
Expected: all pass. If `buffer_position()` returns `usize` in the installed quick-xml version, drop the `as usize` casts.

- [ ] **Step 6: Commit**

```bash
git add crates/gu-emu/src
git commit -m "feat(emu): YAML, XML and whole-file editors"
```

---

### Task 8: Known emulators table

**Files:**
- Modify: `crates/gu-emu/src/known.rs`

The table describes each emulator once. Paths are relative to the emulator's **data root**, found by `detect` (Task 9). Before writing the table, check each path against a fresh install of the emulator or its documentation; the values below match Wabfall's installs (Scoop's `current` folder joins `persist`, so a Scoop install is the portable layout).

- [ ] **Step 1: Failing tests**

`crates/gu-emu/src/known.rs`:

```rust
//! The emulators GameUnite knows (spec emulation §4.3).

use crate::model::{Format, Sep};
use std::path::Path;

/// How to tell a portable install, checked in order; the first match gives the data root
/// (relative to the executable's folder).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Marker {
    Always,
    File(&'static str),
    Dir(&'static str),
    /// Portable unless this file exists (PPSSPP's `installed.txt`).
    UnlessFile(&'static str),
}

#[derive(Debug, Clone, Copy)]
pub struct FileDef {
    pub role: &'static str,
    pub format: Format,
    /// Candidates relative to the data root; the first existing wins, else the first.
    pub rel: &'static [&'static str],
}

#[derive(Debug)]
pub struct EmulatorDef {
    pub id: &'static str,
    pub name: &'static str,
    /// Starts of executable names, lower case.
    pub exe_starts: &'static [&'static str],
    /// ES-DE find-rule names (`es_find_rules.xml`) that point to this emulator.
    pub esde_rules: &'static [&'static str],
    /// `(marker, data root relative to the executable's folder)`.
    pub portable: &'static [(Marker, &'static str)],
    /// Data root of a non-portable install: `%APPDATA%`, `%LOCALAPPDATA%`, `%DOCUMENTS%`.
    pub installed: Option<&'static str>,
    pub files: &'static [FileDef],
}

impl EmulatorDef {
    pub fn file(&self, role: &str) -> Option<&FileDef> {
        self.files.iter().find(|f| f.role == role)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn ids_are_unique_and_lower_case() {
        let mut seen = HashSet::new();
        for e in KNOWN {
            assert!(seen.insert(e.id), "{} twice", e.id);
            assert_eq!(e.id, e.id.to_lowercase());
            assert!(e.exe_starts.iter().all(|s| *s == s.to_lowercase()));
        }
    }

    #[test]
    fn identifies_by_the_start_of_the_executable_name() {
        assert_eq!(identify(Path::new(r"C:\x\pcsx2-qt.exe")).unwrap().id, "pcsx2");
        assert_eq!(identify(Path::new(r"C:\x\Dolphin.exe")).unwrap().id, "dolphin");
        assert_eq!(identify(Path::new(r"C:\x\retroarch.exe")).unwrap().id, "retroarch");
        assert_eq!(identify(Path::new(r"C:\x\PPSSPPWindows64.exe")).unwrap().id, "ppsspp");
        assert_eq!(identify(Path::new(r"C:\x\xenia_canary.exe")).unwrap().id, "xenia");
        assert!(identify(Path::new(r"C:\x\notepad.exe")).is_none());
    }

    #[test]
    fn longest_start_wins() {
        // "duckstation-qt" must not be taken for something shorter, and "rpcs3" not for "rpc".
        assert_eq!(identify(Path::new(r"C:\x\duckstation-qt-x64-ReleaseLTCG.exe")).unwrap().id, "duckstation");
    }

    #[test]
    fn roles_are_unique_per_emulator() {
        for e in KNOWN {
            let mut seen = HashSet::new();
            for f in e.files {
                assert!(seen.insert(f.role), "{}: role {} twice", e.id, f.role);
                assert!(!f.rel.is_empty());
            }
        }
    }

    #[test]
    fn lookup_by_id() {
        assert_eq!(by_id("cemu").unwrap().name, "Cemu");
        assert!(by_id("nope").is_none());
    }
}
```

- [ ] **Step 2: Run them to see them fail**

Run: `~/.cargo/bin/cargo test -p gu-emu known`
Expected: FAIL to compile (`KNOWN`, `identify`, `by_id`).

- [ ] **Step 3: Write the table and lookups**

```rust
const SP: Format = Format::Ini(Sep::Spaced);
const QT: Format = Format::Ini(Sep::Tight);

pub static KNOWN: &[EmulatorDef] = &[
    EmulatorDef {
        id: "retroarch",
        name: "RetroArch",
        exe_starts: &["retroarch"],
        esde_rules: &["RETROARCH"],
        portable: &[(Marker::Always, "")],
        installed: None,
        files: &[FileDef { role: "main", format: Format::RetroArchCfg, rel: &["retroarch.cfg"] }],
    },
    EmulatorDef {
        id: "pcsx2",
        name: "PCSX2",
        exe_starts: &["pcsx2"],
        esde_rules: &["PCSX2"],
        portable: &[(Marker::File("portable.ini"), ""), (Marker::File("portable.txt"), "")],
        installed: Some(r"%DOCUMENTS%\PCSX2"),
        files: &[FileDef { role: "main", format: SP, rel: &[r"inis\PCSX2.ini"] }],
    },
    EmulatorDef {
        id: "duckstation",
        name: "DuckStation",
        exe_starts: &["duckstation"],
        esde_rules: &["DUCKSTATION"],
        portable: &[(Marker::File("portable.txt"), "")],
        installed: Some(r"%DOCUMENTS%\DuckStation"),
        files: &[FileDef { role: "main", format: SP, rel: &["settings.ini"] }],
    },
    EmulatorDef {
        id: "dolphin",
        name: "Dolphin",
        exe_starts: &["dolphin"],
        esde_rules: &["DOLPHIN"],
        portable: &[(Marker::File("portable.txt"), "User"), (Marker::Dir("User"), "User")],
        installed: Some(r"%APPDATA%\Dolphin Emulator"),
        files: &[
            FileDef { role: "main", format: SP, rel: &[r"Config\Dolphin.ini"] },
            FileDef { role: "gfx", format: SP, rel: &[r"Config\GFX.ini"] },
            FileDef { role: "gcpad", format: SP, rel: &[r"Config\GCPadNew.ini"] },
            FileDef { role: "wiimote", format: SP, rel: &[r"Config\WiimoteNew.ini"] },
            FileDef { role: "hotkeys", format: SP, rel: &[r"Config\Hotkeys.ini"] },
            FileDef { role: "cheevos", format: SP, rel: &[r"Config\RetroAchievements.ini"] },
        ],
    },
    EmulatorDef {
        id: "ppsspp",
        name: "PPSSPP",
        exe_starts: &["ppsspp"],
        esde_rules: &["PPSSPP"],
        portable: &[(Marker::UnlessFile("installed.txt"), "memstick")],
        installed: Some(r"%DOCUMENTS%\PPSSPP"),
        files: &[
            FileDef { role: "main", format: SP, rel: &[r"PSP\SYSTEM\ppsspp.ini"] },
            FileDef { role: "cheevos-token", format: Format::Whole, rel: &[r"PSP\SYSTEM\ppsspp_retroachievements.dat"] },
        ],
    },
    EmulatorDef {
        id: "azahar",
        name: "Azahar",
        exe_starts: &["azahar", "citra", "lime3ds"],
        esde_rules: &["AZAHAR", "CITRA", "LIME3DS"],
        portable: &[(Marker::Dir("user"), "user")],
        installed: Some(r"%APPDATA%\Azahar"),
        files: &[FileDef { role: "main", format: QT, rel: &[r"config\qt-config.ini"] }],
    },
    EmulatorDef {
        id: "eden",
        name: "Eden",
        exe_starts: &["eden", "yuzu", "suyu", "citron", "sudachi", "torzu"],
        esde_rules: &["EDEN", "YUZU", "SUYU", "CITRON", "SUDACHI", "TORZU"],
        portable: &[(Marker::Dir("user"), "user")],
        installed: Some(r"%APPDATA%\eden"),
        files: &[FileDef { role: "main", format: QT, rel: &[r"config\qt-config.ini"] }],
    },
    EmulatorDef {
        id: "ryujinx",
        name: "Ryujinx",
        exe_starts: &["ryujinx"],
        esde_rules: &["RYUJINX"],
        portable: &[(Marker::Dir("portable"), "portable")],
        installed: Some(r"%APPDATA%\Ryujinx"),
        files: &[FileDef { role: "main", format: Format::Json, rel: &["Config.json"] }],
    },
    EmulatorDef {
        id: "cemu",
        name: "Cemu",
        exe_starts: &["cemu"],
        esde_rules: &["CEMU"],
        portable: &[(Marker::Dir("portable"), "portable"), (Marker::File("settings.xml"), "")],
        installed: Some(r"%APPDATA%\Cemu"),
        files: &[
            FileDef { role: "main", format: Format::Xml, rel: &["settings.xml"] },
            FileDef { role: "controller0", format: Format::Whole, rel: &[r"controllerProfiles\controller0.xml"] },
            FileDef { role: "controller1", format: Format::Whole, rel: &[r"controllerProfiles\controller1.xml"] },
            FileDef { role: "controller2", format: Format::Whole, rel: &[r"controllerProfiles\controller2.xml"] },
            FileDef { role: "controller3", format: Format::Whole, rel: &[r"controllerProfiles\controller3.xml"] },
        ],
    },
    EmulatorDef {
        id: "rpcs3",
        name: "RPCS3",
        exe_starts: &["rpcs3"],
        esde_rules: &["RPCS3"],
        portable: &[(Marker::Always, "")],
        installed: None,
        files: &[
            FileDef { role: "main", format: Format::Yaml, rel: &[r"config\config.yml", "config.yml"] },
            FileDef { role: "input", format: Format::Yaml, rel: &[r"config\input_configs\global\Default.yml", r"input_configs\global\Default.yml"] },
        ],
    },
    EmulatorDef {
        id: "xemu",
        name: "xemu",
        exe_starts: &["xemu"],
        esde_rules: &["XEMU"],
        portable: &[(Marker::File("xemu.toml"), "")],
        installed: Some(r"%APPDATA%\xemu\xemu"),
        files: &[FileDef { role: "main", format: Format::Toml, rel: &["xemu.toml"] }],
    },
    EmulatorDef {
        id: "xenia",
        name: "Xenia Canary",
        exe_starts: &["xenia"],
        esde_rules: &["XENIA"],
        portable: &[(Marker::File("portable.txt"), "")],
        installed: Some(r"%DOCUMENTS%\Xenia"),
        files: &[FileDef { role: "main", format: Format::Toml, rel: &["xenia-canary.config.toml", "xenia.config.toml"] }],
    },
    EmulatorDef { id: "melonds", name: "melonDS", exe_starts: &["melonds"], esde_rules: &["MELONDS"], portable: &[(Marker::Always, "")], installed: None, files: &[] },
    EmulatorDef { id: "flycast", name: "Flycast", exe_starts: &["flycast"], esde_rules: &["FLYCAST"], portable: &[(Marker::Always, "")], installed: None, files: &[] },
    EmulatorDef { id: "mame", name: "MAME", exe_starts: &["mame"], esde_rules: &["MAME"], portable: &[(Marker::Always, "")], installed: None, files: &[] },
    EmulatorDef { id: "vita3k", name: "Vita3K", exe_starts: &["vita3k"], esde_rules: &["VITA3K"], portable: &[(Marker::Always, "")], installed: None, files: &[] },
    EmulatorDef { id: "shadps4", name: "shadPS4", exe_starts: &["shadps4"], esde_rules: &["SHADPS4"], portable: &[(Marker::Always, "")], installed: None, files: &[] },
];

/// The emulator of an executable, from the longest matching start of its name.
pub fn identify(exe: &Path) -> Option<&'static EmulatorDef> {
    let stem = exe.file_stem()?.to_string_lossy().to_lowercase();
    KNOWN
        .iter()
        .flat_map(|e| e.exe_starts.iter().map(move |s| (e, *s)))
        .filter(|(_, s)| stem.starts_with(s))
        .max_by_key(|(_, s)| s.len())
        .map(|(e, _)| e)
}

pub fn by_id(id: &str) -> Option<&'static EmulatorDef> {
    KNOWN.iter().find(|e| e.id == id)
}
```

The ES-DE rule names above must be checked against `resources/systems/windows/es_find_rules.xml` of an ES-DE install (Wabfall: `~/scoop/apps/es-de/current/resources/systems/windows/es_find_rules.xml`): add a test step that greps each name, and fix any that differ.

- [ ] **Step 4: Run the tests**

Run: `~/.cargo/bin/cargo test -p gu-emu known`
Expected: 5 passed.

- [ ] **Step 5: Check the ES-DE rule names**

Run: `for r in RETROARCH PCSX2 DUCKSTATION DOLPHIN PPSSPP AZAHAR EDEN RYUJINX CEMU RPCS3 XEMU XENIA MELONDS FLYCAST MAME VITA3K SHADPS4; do grep -q "name=\"$r\"" ~/scoop/apps/es-de/current/resources/systems/windows/es_find_rules.xml && echo "ok $r" || echo "MISSING $r"; done`
Expected: every name used as the main rule of an emulator prints `ok`. Remove from `esde_rules` the alias names that print `MISSING` (they are harmless but misleading) and fix any main name that differs.

- [ ] **Step 6: Commit**

```bash
git add crates/gu-emu/src/known.rs
git commit -m "feat(emu): table of known emulators"
```

---

### Task 9: Detection of the data root

**Files:**
- Modify: `crates/gu-emu/src/detect.rs`

- [ ] **Step 1: Failing tests**

`crates/gu-emu/src/detect.rs`:

```rust
//! Where an emulator keeps its files, from its executable.

use crate::known::{identify, EmulatorDef, FileDef, Marker};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layout {
    Portable,
    Installed,
}

/// The file system and known folders, behind a trait for tests.
pub trait DirEnv {
    fn exists(&self, p: &Path) -> bool;
    fn is_dir(&self, p: &Path) -> bool;
    /// `APPDATA`, `LOCALAPPDATA`, `DOCUMENTS`.
    fn known(&self, name: &str) -> Option<PathBuf>;
}

pub struct RealDirs;

impl DirEnv for RealDirs {
    fn exists(&self, p: &Path) -> bool {
        p.exists()
    }
    fn is_dir(&self, p: &Path) -> bool {
        p.is_dir()
    }
    fn known(&self, name: &str) -> Option<PathBuf> {
        match name {
            "APPDATA" => dirs::config_dir(),
            "LOCALAPPDATA" => dirs::cache_dir(),
            "DOCUMENTS" => dirs::document_dir(),
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Detected {
    pub def: &'static EmulatorDef,
    pub exe: PathBuf,
    pub layout: Layout,
    pub root: PathBuf,
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{HashMap, HashSet};

    #[derive(Default)]
    struct Fake {
        files: HashSet<PathBuf>,
        dirs: HashSet<PathBuf>,
        known: HashMap<String, PathBuf>,
    }

    impl DirEnv for Fake {
        fn exists(&self, p: &Path) -> bool {
            self.files.contains(p) || self.dirs.contains(p)
        }
        fn is_dir(&self, p: &Path) -> bool {
            self.dirs.contains(p)
        }
        fn known(&self, name: &str) -> Option<PathBuf> {
            self.known.get(name).cloned()
        }
    }

    fn fake() -> Fake {
        let mut f = Fake::default();
        f.known.insert("APPDATA".into(), PathBuf::from(r"C:\U\AppData\Roaming"));
        f.known.insert("DOCUMENTS".into(), PathBuf::from(r"C:\U\Documents"));
        f
    }

    #[test]
    fn portable_dolphin_uses_its_user_folder() {
        let mut f = fake();
        f.files.insert(PathBuf::from(r"C:\Emu\Dolphin\portable.txt"));
        let d = detect(Path::new(r"C:\Emu\Dolphin\Dolphin.exe"), &f).unwrap();
        assert_eq!(d.layout, Layout::Portable);
        assert_eq!(d.file_path_in("gfx", &f).unwrap(), PathBuf::from(r"C:\Emu\Dolphin\User\Config\GFX.ini"));
    }

    #[test]
    fn installed_pcsx2_uses_documents() {
        let f = fake();
        let d = detect(Path::new(r"C:\Program Files\PCSX2\pcsx2-qt.exe"), &f).unwrap();
        assert_eq!(d.layout, Layout::Installed);
        assert_eq!(d.file_path_in("main", &f).unwrap(), PathBuf::from(r"C:\U\Documents\PCSX2\inis\PCSX2.ini"));
    }

    #[test]
    fn ppsspp_is_portable_unless_installed_txt() {
        let f = fake();
        let d = detect(Path::new(r"C:\P\PPSSPPWindows64.exe"), &f).unwrap();
        assert_eq!(d.root, PathBuf::from(r"C:\P\memstick"));
        let mut f = fake();
        f.files.insert(PathBuf::from(r"C:\P\installed.txt"));
        let d = detect(Path::new(r"C:\P\PPSSPPWindows64.exe"), &f).unwrap();
        assert_eq!(d.root, PathBuf::from(r"C:\U\Documents\PPSSPP"));
    }

    #[test]
    fn the_first_existing_candidate_wins() {
        let mut f = fake();
        f.files.insert(PathBuf::from(r"C:\R\config.yml"));
        let d = detect(Path::new(r"C:\R\rpcs3.exe"), &f).unwrap();
        assert_eq!(d.file_path_in("main", &f).unwrap(), PathBuf::from(r"C:\R\config.yml"));
        let f = fake();
        let d = detect(Path::new(r"C:\R\rpcs3.exe"), &f).unwrap();
        assert_eq!(d.file_path_in("main", &f).unwrap(), PathBuf::from(r"C:\R\config\config.yml"));
    }

    #[test]
    fn unknown_executables_and_roles() {
        let f = fake();
        assert!(detect(Path::new(r"C:\x\notepad.exe"), &f).is_none());
        let d = detect(Path::new(r"C:\R\rpcs3.exe"), &f).unwrap();
        assert!(d.file_path_in("nope", &f).is_none());
    }

    #[test]
    fn no_portable_marker_and_no_installed_root_means_portable() {
        let f = fake();
        let d = detect(Path::new(r"C:\M\melonDS.exe"), &f).unwrap();
        assert_eq!(d.layout, Layout::Portable);
        assert_eq!(d.root, PathBuf::from(r"C:\M"));
    }
}
```

- [ ] **Step 2: Run them to see them fail**

Run: `~/.cargo/bin/cargo test -p gu-emu detect`
Expected: FAIL to compile.

- [ ] **Step 3: Implement**

```rust
fn expand(template: &str, env: &dyn DirEnv) -> Option<PathBuf> {
    let mut s = template.to_string();
    for name in ["APPDATA", "LOCALAPPDATA", "DOCUMENTS"] {
        let token = format!("%{name}%");
        if s.contains(&token) {
            s = s.replace(&token, &env.known(name)?.to_string_lossy());
        }
    }
    Some(PathBuf::from(s))
}

pub fn detect(exe: &Path, env: &dyn DirEnv) -> Option<Detected> {
    let def = identify(exe)?;
    let dir = exe.parent()?.to_path_buf();
    let portable = def.portable.iter().find_map(|(m, root)| {
        let hit = match m {
            Marker::Always => true,
            Marker::File(f) => env.exists(&dir.join(f)),
            Marker::Dir(d) => env.is_dir(&dir.join(d)),
            Marker::UnlessFile(f) => !env.exists(&dir.join(f)),
        };
        hit.then(|| dir.join(root))
    });
    let (layout, root) = match (portable, def.installed) {
        (Some(root), _) => (Layout::Portable, root),
        (None, Some(t)) => (Layout::Installed, expand(t, env)?),
        (None, None) => (Layout::Portable, dir.clone()),
    };
    Some(Detected {
        def,
        exe: exe.to_path_buf(),
        layout,
        root,
    })
}

impl Detected {
    pub fn file_def(&self, role: &str) -> Option<&'static FileDef> {
        self.def.file(role)
    }

    /// Path of a file role: the first candidate that exists, else the first.
    pub fn file_path_in(&self, role: &str, env: &dyn DirEnv) -> Option<PathBuf> {
        let f = self.def.file(role)?;
        let all: Vec<PathBuf> = f.rel.iter().map(|r| self.root.join(r)).collect();
        all.iter()
            .find(|p| env.exists(p))
            .cloned()
            .or_else(|| all.first().cloned())
    }

    pub fn file_path(&self, role: &str) -> Option<PathBuf> {
        self.file_path_in(role, &RealDirs)
    }
}
```

Uncomment `pub use detect::…` in `lib.rs`.

- [ ] **Step 4: Run the tests**

Run: `~/.cargo/bin/cargo test -p gu-emu detect`
Expected: 6 passed.

- [ ] **Step 5: Commit**

```bash
git add crates/gu-emu/src
git commit -m "feat(emu): data root detection"
```

---

### Task 10: Registry of owned keys

**Files:**
- Modify: `crates/gu-emu/src/registry.rs`

- [ ] **Step 1: Failing tests**

`crates/gu-emu/src/registry.rs`:

```rust
//! `registre.json` of an emulator: for every key GameUnite wrote, the value before its first
//! write and the last value it wrote (spec emulation §4.2).

use crate::model::{Domain, Value};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Owned {
    pub origin: Value,
    pub written: Value,
    pub domain: Domain,
    pub at: i64,
}

/// File role → joined key path → owned key.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Registry {
    pub files: BTreeMap<String, BTreeMap<String, Owned>>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saves_and_loads() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("pcsx2").join("registre.json");
        let mut r = Registry::default();
        r.files.entry("main".into()).or_default().insert(
            "EmuCore/GS › upscale_multiplier".into(),
            Owned { origin: Value::str("1"), written: Value::Int(6), domain: Domain::Quality, at: 1 },
        );
        r.save(&p).unwrap();
        assert_eq!(Registry::load(&p), r);
    }

    #[test]
    fn a_missing_or_broken_file_is_empty() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(Registry::load(&dir.path().join("none.json")), Registry::default());
        let p = dir.path().join("bad.json");
        std::fs::write(&p, "{").unwrap();
        assert_eq!(Registry::load(&p), Registry::default());
    }
}
```

- [ ] **Step 2: Run them to see them fail**

Run: `~/.cargo/bin/cargo test -p gu-emu registry`
Expected: FAIL to compile.

- [ ] **Step 3: Implement**

```rust
impl Registry {
    /// A broken file is treated as empty: GameUnite then owns nothing and overwrites nothing
    /// it did not write (the safe direction).
    pub fn load(path: &Path) -> Self {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let text = serde_json::to_string_pretty(self).map_err(std::io::Error::other)?;
        crate::apply::write_atomic(path, &text)
    }

    pub fn is_empty(&self) -> bool {
        self.files.values().all(BTreeMap::is_empty)
    }
}
```

`write_atomic` is written in Task 11; until then, put this temporary body in `apply.rs` so the crate builds:

```rust
use std::path::Path;

/// Writes through a temporary file in the same folder, then replaces the target.
pub fn write_atomic(path: &Path, text: &str) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_file_name(format!(
        "{}.gu-tmp",
        path.file_name().map(|n| n.to_string_lossy()).unwrap_or_default()
    ));
    std::fs::write(&tmp, text)?;
    std::fs::rename(&tmp, path)
}
```

- [ ] **Step 4: Run the tests**

Run: `~/.cargo/bin/cargo test -p gu-emu registry`
Expected: 2 passed.

- [ ] **Step 5: Commit**

```bash
git add crates/gu-emu/src
git commit -m "feat(emu): registry of owned keys"
```

---

### Task 11: `apply` and `release`

**Files:**
- Modify: `crates/gu-emu/src/apply.rs`

- [ ] **Step 1: Failing tests**

Replace `crates/gu-emu/src/apply.rs` with the types, the `write_atomic` of Task 10 and these tests:

```rust
//! The only place that writes emulator files (spec emulation §4.2).

use crate::detect::{Detected, DirEnv};
use crate::doc::open;
use crate::model::{text_of, Domain, Intent, Value};
use crate::registry::{Owned, Registry};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Suffix of the copy of a file made before GameUnite's first write to it.
pub const ORIGIN_SUFFIX: &str = ".gameunite-origine";

pub struct ApplyOpts<'a> {
    pub dry_run: bool,
    /// Whether this executable runs now.
    pub is_running: &'a dyn Fn(&Path) -> bool,
    pub env: &'a dyn DirEnv,
    pub now: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Change {
    pub role: String,
    pub key: String,
    pub from: Option<String>,
    pub to: Option<String>,
    pub reason: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Report {
    pub written: Vec<Change>,
    pub unchanged: usize,
    /// Keys GameUnite wrote that the user changed since: left alone.
    pub by_hand: Vec<Change>,
    pub errors: Vec<String>,
    /// Set when nothing was done (the emulator runs).
    pub refused: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::detect::{detect, RealDirs};
    use crate::model::KeyPath;

    fn setup() -> (tempfile::TempDir, Detected, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let exe = dir.path().join("pcsx2-qt.exe");
        std::fs::write(&exe, b"").unwrap();
        std::fs::write(dir.path().join("portable.ini"), b"").unwrap();
        std::fs::create_dir_all(dir.path().join("inis")).unwrap();
        let ini = dir.path().join("inis").join("PCSX2.ini");
        std::fs::write(&ini, "[EmuCore/GS]\r\nupscale_multiplier = 1\r\n").unwrap();
        let d = detect(&exe, &RealDirs).unwrap();
        (dir, d, ini)
    }

    fn scale(v: i64) -> Intent {
        Intent::new("main", KeyPath::new(&["EmuCore/GS", "upscale_multiplier"]), Value::Int(v), Domain::Test, "test")
    }

    fn opts<'a>(dry: bool, running: &'a dyn Fn(&Path) -> bool) -> ApplyOpts<'a> {
        ApplyOpts { dry_run: dry, is_running: running, env: &RealDirs, now: 7 }
    }

    const NOT_RUNNING: &dyn Fn(&Path) -> bool = &|_| false;

    #[test]
    fn writes_owns_and_backs_up_once() {
        let (_t, d, ini) = setup();
        let mut reg = Registry::default();
        let r = apply(&d, &[scale(6)], &mut reg, &opts(false, NOT_RUNNING));
        assert_eq!(r.written.len(), 1, "{r:?}");
        assert_eq!(std::fs::read_to_string(&ini).unwrap(), "[EmuCore/GS]\r\nupscale_multiplier = 6\r\n");
        let backup = PathBuf::from(format!("{}{ORIGIN_SUFFIX}", ini.display()));
        assert_eq!(std::fs::read_to_string(&backup).unwrap(), "[EmuCore/GS]\r\nupscale_multiplier = 1\r\n");
        let owned = &reg.files["main"]["EmuCore/GS › upscale_multiplier"];
        assert_eq!(owned.origin, Value::str("1"));
        assert_eq!(owned.written, Value::Int(6));
        // A second change keeps the first origin and the first backup.
        apply(&d, &[scale(4)], &mut reg, &opts(false, NOT_RUNNING));
        assert_eq!(reg.files["main"]["EmuCore/GS › upscale_multiplier"].origin, Value::str("1"));
        assert!(std::fs::read_to_string(&backup).unwrap().contains("= 1"));
    }

    #[test]
    fn same_value_is_unchanged_and_not_owned() {
        let (_t, d, _ini) = setup();
        let mut reg = Registry::default();
        let r = apply(&d, &[scale(1)], &mut reg, &opts(false, NOT_RUNNING));
        assert_eq!((r.written.len(), r.unchanged), (0, 1));
        assert!(reg.is_empty());
    }

    #[test]
    fn a_hand_change_is_left_alone() {
        let (_t, d, ini) = setup();
        let mut reg = Registry::default();
        apply(&d, &[scale(6)], &mut reg, &opts(false, NOT_RUNNING));
        std::fs::write(&ini, "[EmuCore/GS]\r\nupscale_multiplier = 3\r\n").unwrap();
        let r = apply(&d, &[scale(8)], &mut reg, &opts(false, NOT_RUNNING));
        assert_eq!(r.by_hand.len(), 1);
        assert!(r.written.is_empty());
        assert!(std::fs::read_to_string(&ini).unwrap().contains("= 3"));
    }

    #[test]
    fn dry_run_changes_nothing() {
        let (_t, d, ini) = setup();
        let mut reg = Registry::default();
        let r = apply(&d, &[scale(6)], &mut reg, &opts(true, NOT_RUNNING));
        assert_eq!(r.written[0].to.as_deref(), Some("6"));
        assert!(std::fs::read_to_string(&ini).unwrap().contains("= 1"));
        assert!(reg.is_empty());
    }

    #[test]
    fn refuses_while_the_emulator_runs() {
        let (_t, d, ini) = setup();
        let mut reg = Registry::default();
        let running: &dyn Fn(&Path) -> bool = &|_| true;
        let r = apply(&d, &[scale(6)], &mut reg, &opts(false, running));
        assert!(r.refused.is_some());
        assert!(std::fs::read_to_string(&ini).unwrap().contains("= 1"));
    }

    #[test]
    fn unknown_roles_and_bad_paths_are_errors_not_panics() {
        let (_t, d, _ini) = setup();
        let mut reg = Registry::default();
        let bad = Intent::new("nope", KeyPath::new(&["x"]), Value::Int(1), Domain::Test, "t");
        let worse = Intent::new("main", KeyPath::new(&["a", "b", "c"]), Value::Int(1), Domain::Test, "t");
        let r = apply(&d, &[bad, worse], &mut reg, &opts(false, NOT_RUNNING));
        assert_eq!(r.errors.len(), 2, "{r:?}");
    }

    #[test]
    fn a_missing_file_is_created() {
        let (_t, d, ini) = setup();
        std::fs::remove_file(&ini).unwrap();
        let mut reg = Registry::default();
        apply(&d, &[scale(6)], &mut reg, &opts(false, NOT_RUNNING));
        assert_eq!(std::fs::read_to_string(&ini).unwrap(), "[EmuCore/GS]\nupscale_multiplier = 6\n");
        assert_eq!(reg.files["main"]["EmuCore/GS › upscale_multiplier"].origin, Value::Absent);
    }

    #[test]
    fn release_gives_the_files_back_byte_for_byte() {
        let (_t, d, ini) = setup();
        let before = std::fs::read(&ini).unwrap();
        let mut reg = Registry::default();
        apply(&d, &[scale(6)], &mut reg, &opts(false, NOT_RUNNING));
        let r = release(&d, &mut reg, None, &opts(false, NOT_RUNNING));
        assert_eq!(r.written.len(), 1);
        assert_eq!(std::fs::read(&ini).unwrap(), before);
        assert!(reg.is_empty());
    }

    #[test]
    fn release_of_a_created_key_removes_it_and_keeps_hand_changes() {
        let (_t, d, ini) = setup();
        let mut reg = Registry::default();
        let add = Intent::new("main", KeyPath::new(&["UI", "StartFullscreen"]), Value::Bool(true), Domain::Pads, "t");
        apply(&d, &[scale(6), add], &mut reg, &opts(false, NOT_RUNNING));
        std::fs::write(&ini, std::fs::read_to_string(&ini).unwrap().replace("= 6", "= 2")).unwrap();
        release(&d, &mut reg, Some(Domain::Pads), &opts(false, NOT_RUNNING));
        let text = std::fs::read_to_string(&ini).unwrap();
        assert!(!text.contains("StartFullscreen"));
        assert!(text.contains("= 2"), "quality keys stay owned: domain filter");
        release(&d, &mut reg, None, &opts(false, NOT_RUNNING));
        assert!(std::fs::read_to_string(&ini).unwrap().contains("= 2"), "hand change kept");
        assert!(reg.is_empty());
    }
}
```

- [ ] **Step 2: Run them to see them fail**

Run: `~/.cargo/bin/cargo test -p gu-emu apply`
Expected: FAIL to compile (`apply`, `release`).

- [ ] **Step 3: Implement**

Add below `Report`:

```rust
fn read(path: &Path) -> Option<String> {
    std::fs::read_to_string(path).ok()
}

/// Writes one file's new text, backing up the original the first time.
fn commit(path: &Path, original: Option<&str>, text: &str) -> std::io::Result<()> {
    let backup = PathBuf::from(format!("{}{ORIGIN_SUFFIX}", path.display()));
    if let Some(o) = original {
        if !backup.exists() {
            std::fs::write(&backup, o)?;
        }
    }
    write_atomic(path, text)
}

pub fn apply(det: &Detected, intents: &[Intent], reg: &mut Registry, o: &ApplyOpts) -> Report {
    let mut report = Report::default();
    if (o.is_running)(&det.exe) {
        report.refused = Some(format!("{} is running", det.def.name));
        return report;
    }
    let mut work = reg.clone();
    let mut by_role: BTreeMap<&str, Vec<&Intent>> = BTreeMap::new();
    for i in intents {
        by_role.entry(i.role).or_default().push(i);
    }
    for (role, list) in by_role {
        let (Some(fdef), Some(path)) = (det.file_def(role), det.file_path_in(role, o.env)) else {
            report
                .errors
                .push(format!("{}: no file {role}", det.def.name));
            continue;
        };
        let original = read(&path);
        let mut doc = match open(fdef.format, original.as_deref().unwrap_or("")) {
            Ok(d) => d,
            Err(e) => {
                report.errors.push(format!("{}: {e}", path.display()));
                continue;
            }
        };
        let owned_file = work.files.entry(role.to_string()).or_default();
        let mut changed = false;
        for i in list {
            let key = i.key.joined();
            let current = doc.get(&i.key);
            let change = |from, to| Change {
                role: role.to_string(),
                key: key.clone(),
                from,
                to,
                reason: i.reason.clone(),
            };
            if let Some(owned) = owned_file.get(&key) {
                if text_of(&current) != owned.written.text() {
                    report.by_hand.push(change(text_of(&current), i.value.text()));
                    continue;
                }
            }
            if text_of(&current) == i.value.text() {
                report.unchanged += 1;
                continue;
            }
            if let Err(e) = doc.set(&i.key, &i.value) {
                report.errors.push(format!("{}: {e}", path.display()));
                continue;
            }
            let origin = owned_file
                .get(&key)
                .map(|w| w.origin.clone())
                .unwrap_or_else(|| current.clone().unwrap_or(Value::Absent));
            owned_file.insert(
                key.clone(),
                Owned {
                    origin,
                    written: i.value.clone(),
                    domain: i.domain,
                    at: o.now,
                },
            );
            report.written.push(change(text_of(&current), i.value.text()));
            changed = true;
        }
        if changed && !o.dry_run {
            if let Err(e) = commit(&path, original.as_deref(), &doc.render()) {
                report.errors.push(format!("{}: {e}", path.display()));
                continue;
            }
        }
    }
    work.files.retain(|_, keys| !keys.is_empty());
    if !o.dry_run {
        *reg = work;
    }
    report
}

/// Puts back the origin of every owned key (of `domain`, or all). A key changed by hand keeps
/// its value. Owned keys are forgotten either way.
pub fn release(
    det: &Detected,
    reg: &mut Registry,
    domain: Option<Domain>,
    o: &ApplyOpts,
) -> Report {
    let mut report = Report::default();
    if (o.is_running)(&det.exe) {
        report.refused = Some(format!("{} is running", det.def.name));
        return report;
    }
    let mut work = reg.clone();
    for (role, keys) in work.files.iter_mut() {
        let (Some(fdef), Some(path)) = (det.file_def(role), det.file_path_in(role, o.env)) else {
            continue;
        };
        let original = read(&path);
        let Ok(mut doc) = open(fdef.format, original.as_deref().unwrap_or("")) else {
            continue;
        };
        let mut changed = false;
        keys.retain(|key, owned| {
            if domain.is_some_and(|d| d != owned.domain) {
                return true;
            }
            let path_key = crate::model::KeyPath(key.split(" › ").map(String::from).collect());
            let path_key = if key.is_empty() {
                crate::model::KeyPath::whole()
            } else {
                path_key
            };
            let current = doc.get(&path_key);
            if text_of(&current) == owned.written.text() && doc.set(&path_key, &owned.origin).is_ok() {
                report.written.push(Change {
                    role: role.clone(),
                    key: key.clone(),
                    from: text_of(&current),
                    to: owned.origin.text(),
                    reason: "release".into(),
                });
                changed = true;
            }
            false
        });
        if changed && !o.dry_run {
            if let Err(e) = write_atomic(&path, &doc.render()) {
                report.errors.push(format!("{}: {e}", path.display()));
            }
        }
    }
    work.files.retain(|_, keys| !keys.is_empty());
    if !o.dry_run {
        *reg = work;
    }
    report
}
```

Note: `release_gives_the_files_back_byte_for_byte` passes because the INI editor only rewrites the touched line and keeps CRLF. Uncomment `pub use apply::…` in `lib.rs`.

- [ ] **Step 4: Run all `gu-emu` tests**

Run: `~/.cargo/bin/cargo test -p gu-emu`
Expected: all pass.

- [ ] **Step 5: Commit**

```bash
git add crates/gu-emu/src
git commit -m "feat(emu): apply intents with ownership; release back to the originals"
```

---

### Task 12: Emulator state and the `Preparer` in `gu-app`

**Files:**
- Create: `crates/gu-app/src/prepare.rs`
- Modify: `crates/gu-app/src/lib.rs` (`pub mod prepare;`), `crates/gu-app/Cargo.toml` (`gu-emu.workspace = true`)
- Modify: `crates/gu-core/src/paths.rs` (`emulators_config_dir`)

- [ ] **Step 1: Add the folder to `AppPaths`**

In `crates/gu-core/src/paths.rs`, after `scraper_cache_dir`:

```rust
    /// Per-emulator registries and the domains' state (`emulators\<id>\registre.json`,
    /// `emulators\etat.json`).
    pub fn emulators_config_dir(&self) -> PathBuf {
        self.config_dir.join("emulators")
    }
```

- [ ] **Step 2: Failing tests**

`crates/gu-app/src/prepare.rs`:

```rust
//! Before every launch: the intents of the enabled domains for the emulator about to start,
//! applied by `gu-emu` (spec emulation §4.4). Never blocks a launch.

use gu_core::AppPaths;
use gu_emu::{apply, detect, ApplyOpts, Detected, Domain, Intent, Registry, Report};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Domains GameUnite manages, per emulator id (`etat.json`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EmuState {
    pub emulators: BTreeMap<String, Managed>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Managed {
    pub pads: bool,
    pub quality: bool,
    pub cheevos: bool,
    /// The user was asked once whether GameUnite may manage this emulator.
    pub asked: bool,
}

impl Managed {
    pub fn has(&self, d: Domain) -> bool {
        match d {
            Domain::Pads => self.pads,
            Domain::Quality => self.quality,
            Domain::Cheevos => self.cheevos,
            Domain::Test => true,
        }
    }
}

/// What a domain needs to compute its intents.
pub struct PrepareCtx<'a> {
    pub emulator: &'a Detected,
    /// `<system>` of the game.
    pub system: &'a str,
    /// Absolute path of the game file (empty for a store game).
    pub game_path: &'a Path,
    pub game_id: gu_core::GameId,
}

pub trait IntentSource: Send + Sync {
    fn domain(&self) -> Domain;
    fn intents(&self, ctx: &PrepareCtx) -> anyhow::Result<Vec<Intent>>;
}

#[cfg(test)]
mod tests {
    use super::*;
    use gu_emu::{KeyPath, Value};

    struct Scale;
    impl IntentSource for Scale {
        fn domain(&self) -> Domain {
            Domain::Quality
        }
        fn intents(&self, _: &PrepareCtx) -> anyhow::Result<Vec<Intent>> {
            Ok(vec![Intent::new(
                "main",
                KeyPath::new(&["EmuCore/GS", "upscale_multiplier"]),
                Value::Int(6),
                Domain::Quality,
                "test",
            )])
        }
    }

    fn pcsx2(dir: &Path) -> PathBuf {
        let exe = dir.join("emu").join("pcsx2-qt.exe");
        std::fs::create_dir_all(exe.parent().unwrap().join("inis")).unwrap();
        std::fs::write(&exe, b"").unwrap();
        std::fs::write(exe.parent().unwrap().join("portable.ini"), b"").unwrap();
        std::fs::write(exe.parent().unwrap().join("inis").join("PCSX2.ini"), "[EmuCore/GS]\nupscale_multiplier = 1\n").unwrap();
        exe
    }

    fn preparer(dir: &Path, state: EmuState) -> Preparer {
        let p = Preparer::new(dir.join("cfg"), vec![Arc::new(Scale)], Arc::new(|_| false));
        p.save_state(&state).unwrap();
        p
    }

    #[test]
    fn a_disabled_domain_writes_nothing() {
        let t = tempfile::tempdir().unwrap();
        let exe = pcsx2(t.path());
        let p = preparer(t.path(), EmuState::default());
        let r = p.run(&exe, "ps2", Path::new("g.iso"), 1, false).unwrap();
        assert!(r.written.is_empty());
    }

    #[test]
    fn an_enabled_domain_writes_and_keeps_its_registry() {
        let t = tempfile::tempdir().unwrap();
        let exe = pcsx2(t.path());
        let mut s = EmuState::default();
        s.emulators.insert("pcsx2".into(), Managed { quality: true, ..Managed::default() });
        let p = preparer(t.path(), s);
        let r = p.run(&exe, "ps2", Path::new("g.iso"), 1, false).unwrap();
        assert_eq!(r.written.len(), 1);
        let reg = Registry::load(&t.path().join("cfg").join("pcsx2").join("registre.json"));
        assert!(!reg.is_empty());
    }

    #[test]
    fn unknown_emulators_are_skipped() {
        let t = tempfile::tempdir().unwrap();
        let p = preparer(t.path(), EmuState::default());
        assert!(p.run(Path::new(r"C:\x\snes9x.exe"), "snes", Path::new("g"), 1, false).is_none());
    }
}
```

- [ ] **Step 3: Run them to see them fail**

Run: `~/.cargo/bin/cargo test -p gu-app prepare`
Expected: FAIL to compile (`Preparer`).

- [ ] **Step 4: Implement**

Add above the tests:

```rust
/// Runs the intent sources for one emulator.
pub struct Preparer {
    dir: PathBuf,
    sources: Vec<Arc<dyn IntentSource>>,
    is_running: Arc<dyn Fn(&Path) -> bool + Send + Sync>,
}

impl std::fmt::Debug for Preparer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Preparer({} sources)", self.sources.len())
    }
}

impl Preparer {
    pub fn new(
        dir: PathBuf,
        sources: Vec<Arc<dyn IntentSource>>,
        is_running: Arc<dyn Fn(&Path) -> bool + Send + Sync>,
    ) -> Self {
        Self {
            dir,
            sources,
            is_running,
        }
    }

    /// The real one: sources of the enabled domains (added by later milestones), processes
    /// read from Windows.
    pub fn from_paths(paths: &AppPaths, sources: Vec<Arc<dyn IntentSource>>) -> Self {
        Self::new(
            paths.emulators_config_dir(),
            sources,
            Arc::new(|exe: &Path| {
                gu_launcher::processes()
                    .iter()
                    .any(|(_, p)| p.as_path() == exe)
            }),
        )
    }

    fn state_path(&self) -> PathBuf {
        self.dir.join("etat.json")
    }

    pub fn registry_path(&self, id: &str) -> PathBuf {
        self.dir.join(id).join("registre.json")
    }

    pub fn state(&self) -> EmuState {
        std::fs::read_to_string(self.state_path())
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save_state(&self, s: &EmuState) -> std::io::Result<()> {
        let text = serde_json::to_string_pretty(s).map_err(std::io::Error::other)?;
        gu_emu::apply::write_atomic(&self.state_path(), &text)
    }

    /// `None`: not an emulator GameUnite knows. Errors of a source are reported, not raised.
    pub fn run(
        &self,
        exe: &Path,
        system: &str,
        game_path: &Path,
        game_id: gu_core::GameId,
        dry_run: bool,
    ) -> Option<Report> {
        let det = detect(exe, &gu_emu::RealDirs)?;
        let managed = self
            .state()
            .emulators
            .get(det.def.id)
            .cloned()
            .unwrap_or_default();
        let ctx = PrepareCtx {
            emulator: &det,
            system,
            game_path,
            game_id,
        };
        let mut intents = Vec::new();
        let mut errors = Vec::new();
        for s in self.sources.iter().filter(|s| managed.has(s.domain())) {
            match s.intents(&ctx) {
                Ok(mut i) => intents.append(&mut i),
                Err(e) => errors.push(format!("{:?}: {e:#}", s.domain())),
            }
        }
        let reg_path = self.registry_path(det.def.id);
        let mut reg = Registry::load(&reg_path);
        let running = self.is_running.clone();
        let is_running = move |p: &Path| running(p);
        let mut report = apply(
            &det,
            &intents,
            &mut reg,
            &ApplyOpts {
                dry_run,
                is_running: &is_running,
                env: &gu_emu::RealDirs,
                now: chrono::Utc::now().timestamp(),
            },
        );
        report.errors.extend(errors);
        if !dry_run && !report.written.is_empty() {
            if let Err(e) = reg.save(&reg_path) {
                report.errors.push(format!("{}: {e}", reg_path.display()));
            }
        }
        Some(report)
    }
}
```

Add `pub mod prepare;` to `crates/gu-app/src/lib.rs`, `gu-emu.workspace = true` to `crates/gu-app/Cargo.toml`. `gu_launcher::processes` must be public at the crate root: in `crates/gu-launcher/src/lib.rs` check that `pub use process::{…, processes}` exists; if not, add `pub use process::processes;`.

In the test helper `preparer`, the closure type must be `Arc<dyn Fn(&Path) -> bool + Send + Sync>`: `Arc::new(|_: &Path| false)`.

- [ ] **Step 5: Run the tests**

Run: `~/.cargo/bin/cargo test -p gu-app prepare`
Expected: 3 passed.

- [ ] **Step 6: Commit**

```bash
git add crates/gu-app crates/gu-core crates/gu-launcher
git commit -m "feat(app): preparer runs the enabled domains before a launch"
```

---

### Task 13: Hook the preparer into `play::start`

**Files:**
- Modify: `crates/gu-app/src/play.rs` (`PlayConfig`, `from_settings`, `start`)

- [ ] **Step 1: Failing test**

In the tests module of `play.rs` (create `#[cfg(test)] mod prepare_tests` at the end of the file if no test module fits):

```rust
#[cfg(test)]
mod prepare_tests {
    use super::*;

    #[test]
    fn prepare_messages_are_toasted_and_never_block() {
        // A preparer whose emulator "runs": apply refuses, the launch still goes on.
        let msgs = prepare_messages(&gu_emu::Report {
            refused: Some("PCSX2 is running".into()),
            ..Default::default()
        });
        assert_eq!(msgs, vec!["Réglages de l'émulateur non appliqués : PCSX2 is running".to_string()]);
        let msgs = prepare_messages(&gu_emu::Report {
            by_hand: vec![gu_emu::Change {
                role: "main".into(),
                key: "k".into(),
                from: None,
                to: None,
                reason: String::new(),
            }],
            ..Default::default()
        });
        assert!(msgs.is_empty(), "hand changes are normal: no toast");
    }
}
```

- [ ] **Step 2: Run it to see it fail**

Run: `~/.cargo/bin/cargo test -p gu-app prepare_tests`
Expected: FAIL to compile.

- [ ] **Step 3: Implement**

In `PlayConfig` add the field:

```rust
    /// Emulator settings applied before the launch; `None` in tests and old callers.
    pub prepare: Option<std::sync::Arc<crate::prepare::Preparer>>,
```

In `from_settings` set `prepare: Some(Arc::new(crate::prepare::Preparer::from_paths(paths, crate::prepare::sources(s, paths)))),` and add to `prepare.rs`:

```rust
/// The intent sources of the domains. Empty in E0; E2, E3 and E4 add theirs here.
pub fn sources(_settings: &crate::settings::Settings, _paths: &AppPaths) -> Vec<Arc<dyn IntentSource>> {
    Vec::new()
}
```

Add to `play.rs`:

```rust
/// Toasts for a preparation report: only what the player must know.
pub fn prepare_messages(r: &gu_emu::Report) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(why) = &r.refused {
        out.push(format!("Réglages de l'émulateur non appliqués : {why}"));
    }
    if !r.errors.is_empty() {
        out.push(format!(
            "Réglages de l'émulateur : {} erreur(s), voir le journal",
            r.errors.len()
        ));
    }
    out
}
```

In `start()`, right after `apply_window(cfg, &mut target);`:

```rust
    let mut prep_messages = Vec::new();
    if let (Some(p), Plan::Command(r)) = (&cfg.prepare, &target.plan) {
        if let Some(report) = p.run(
            &r.program,
            &target.system_id,
            std::path::Path::new(&target.script_path),
            target.id,
            false,
        ) {
            for e in &report.errors {
                tracing::warn!("prepare: {e}");
            }
            prep_messages = prepare_messages(&report);
        }
    }
```

and build `Started.messages` as `prep_messages.into_iter().chain(pre.toasts()).collect()`. If `tracing` is not a dependency of `gu-app`, add `tracing.workspace = true` to its `Cargo.toml`. Fix every other constructor of `PlayConfig` (tests, `src-tauri`) by adding `prepare: None` where a literal is built.

- [ ] **Step 4: Run all tests of the workspace**

Run: `~/.cargo/bin/cargo test --workspace`
Expected: all pass (launch tests are unchanged: no domain is enabled, nothing is written).

- [ ] **Step 5: Commit**

```bash
git add -A crates src-tauri
git commit -m "feat(play): apply emulator settings before each launch"
```

---

### Task 14: Command line `--emulators`, `--prepare`, `--release`

**Files:**
- Modify: `crates/gu-app/src/cli.rs`

- [ ] **Step 1: Failing tests**

In the tests module of `cli.rs`:

```rust
    #[test]
    fn parses_the_emulation_flags() {
        let a = |s: &str| s.split(' ').map(String::from).collect::<Vec<_>>();
        assert_eq!(parse_flags(&a("--emulators")).unwrap(), Some(CliCommand::Emulators));
        assert_eq!(
            parse_flags(&a("--prepare ps2/Okami.chd --dry-run")).unwrap(),
            Some(CliCommand::Prepare { game: "ps2/Okami.chd".into(), dry_run: true })
        );
        assert_eq!(
            parse_flags(&a("--release pcsx2 --domain quality")).unwrap(),
            Some(CliCommand::Release { id: "pcsx2".into(), domain: Some("quality".into()) })
        );
    }
```

- [ ] **Step 2: Run it to see it fail**

Run: `~/.cargo/bin/cargo test -p gu-app parses_the_emulation_flags`
Expected: FAIL to compile.

- [ ] **Step 3: Implement parsing**

Add to `CliCommand`:

```rust
    /// Emulators found for the systems of the library, with their data folders.
    Emulators,
    Prepare { game: String, dry_run: bool },
    Release { id: String, domain: Option<String> },
```

In `parse_flags`, declare `let mut dry_run = false; let mut domain = None;` and add arms:

```rust
            "--emulators" => cmd = Some(CliCommand::Emulators),
            "--prepare" => {
                cmd = Some(CliCommand::Prepare {
                    game: value(&mut it, a)?,
                    dry_run: false,
                })
            }
            "--dry-run" => dry_run = true,
            "--release" => {
                cmd = Some(CliCommand::Release {
                    id: value(&mut it, a)?,
                    domain: None,
                })
            }
            "--domain" => domain = Some(value(&mut it, a)?),
```

and in the final `match &mut cmd` add:

```rust
        Some(CliCommand::Prepare { dry_run: d, .. }) => *d = dry_run,
        Some(CliCommand::Release { domain: d, .. }) => *d = domain.clone(),
```

- [ ] **Step 4: Implement the console output**

In `run_console`:

```rust
        CliCommand::Emulators => {
            let src = load_sources(settings, home);
            let mut out = String::new();
            for (system, exe) in crate::resolve::default_programs(&src, &RealEnv) {
                match gu_emu::detect(&exe, &gu_emu::RealDirs) {
                    Some(d) => out.push_str(&format!(
                        "{system}: {} ({:?}) {}\n",
                        d.def.name,
                        d.layout,
                        d.root.display()
                    )),
                    None => out.push_str(&format!("{system}: {} (unknown)\n", exe.display())),
                }
            }
            Ok(out)
        }
        CliCommand::Prepare { game, dry_run } => {
            let lib = Library::open(&paths.db_path())?;
            let src = load_sources(settings, home);
            let id = game_ref(&lib, game)?;
            let target = prepare(&src, &lib, id, None, &RealEnv)?;
            let crate::resolve::Plan::Command(r) = &target.plan else {
                bail!("{game} is a store game: no emulator");
            };
            let p = crate::prepare::Preparer::from_paths(paths, crate::prepare::sources(settings, paths));
            let report = p
                .run(&r.program, &target.system_id, Path::new(&target.script_path), id, *dry_run)
                .ok_or_else(|| anyhow!("{} is not an emulator GameUnite knows", r.program.display()))?;
            Ok(crate::prepare::report_text(&report))
        }
```

(the `Release` arm comes below, once `Preparer::release` exists.)

Add to `prepare.rs`:

```rust
/// Text of a report for the command line.
pub fn report_text(r: &Report) -> String {
    let mut s = String::new();
    if let Some(why) = &r.refused {
        s.push_str(&format!("refused: {why}\n"));
    }
    for c in &r.written {
        s.push_str(&format!(
            "write {} › {}: {} → {}  ({})\n",
            c.role,
            c.key,
            c.from.as_deref().unwrap_or("∅"),
            c.to.as_deref().unwrap_or("∅"),
            c.reason
        ));
    }
    for c in &r.by_hand {
        s.push_str(&format!("by hand {} › {}: kept {}\n", c.role, c.key, c.from.as_deref().unwrap_or("∅")));
    }
    for e in &r.errors {
        s.push_str(&format!("error: {e}\n"));
    }
    s.push_str(&format!("{} unchanged\n", r.unchanged));
    s
}

impl Preparer {
    /// `--release`: finds the emulator's executable among the default programs of the systems.
    pub fn release(
        &self,
        id: &str,
        domain: Option<Domain>,
        exe: &Path,
    ) -> anyhow::Result<Report> {
        let det = detect(exe, &gu_emu::RealDirs)
            .filter(|d| d.def.id == id)
            .ok_or_else(|| anyhow::anyhow!("{id} not found at {}", exe.display()))?;
        let reg_path = self.registry_path(id);
        let mut reg = Registry::load(&reg_path);
        let running = self.is_running.clone();
        let is_running = move |p: &Path| running(p);
        let r = gu_emu::release(
            &det,
            &mut reg,
            domain,
            &ApplyOpts {
                dry_run: false,
                is_running: &is_running,
                env: &gu_emu::RealDirs,
                now: chrono::Utc::now().timestamp(),
            },
        );
        reg.save(&reg_path)?;
        Ok(r)
    }
}
```

The `Release` arm finds the executable with `default_programs` and picks the one whose `gu_emu::identify(..)` id matches:

```rust
        CliCommand::Release { id, domain } => {
            let src = load_sources(settings, home);
            let exe = crate::resolve::default_programs(&src, &RealEnv)
                .into_iter()
                .map(|(_, exe)| exe)
                .find(|exe| gu_emu::identify(exe).is_some_and(|d| d.id == id))
                .ok_or_else(|| anyhow!("no system uses {id}"))?;
            let p = crate::prepare::Preparer::from_paths(paths, Vec::new());
            let report = p.release(id, domain.as_deref().and_then(gu_emu::Domain::parse), &exe)?;
            Ok(crate::prepare::report_text(&report))
        }
```

Add to `resolve.rs`:

```rust
/// Program of the default command of every system, when it resolves (one line per system).
pub fn default_programs(src: &Sources, env: &dyn HostEnv) -> Vec<(String, PathBuf)> {
    src.systems
        .iter()
        .filter_map(|def| {
            let ctx = gu_launcher::LaunchContext {
                rom_root: Path::new(""),
                system_dir: Path::new(""),
                game_path: "",
                entry_dir: None,
                espath: src.espath.as_deref(),
                rules: &src.rules,
            };
            let cmd = def.commands.first()?;
            resolve(cmd, &ctx, env).ok().map(|r| (def.name.clone(), r.program))
        })
        .collect()
}
```

Check the exact field names of `Sources` (`systems`, `espath`, `rules`) and `SystemDef` (`name`, `commands`) in `pipeline.rs` and `gu-esde/src/systems.rs`, and the signature of `gu_launcher::resolve`, and adapt this function to them: it must call the same resolution as `prepare` with an empty game.

Mark `Emulators`, `Prepare` and `Release` as console commands (they are, by `is_console`'s default arm).

- [ ] **Step 5: Build and run the CLI tests**

Run: `~/.cargo/bin/cargo test -p gu-app cli`
Expected: PASS.

- [ ] **Step 6: Try it on the real library (Wabfall's PC)**

Run: `~/.cargo/bin/cargo run -p gameunite-cli -- --emulators` (or the GameUnite binary's console mode, as `--resolve` is run today).
Expected: one line per system, the known emulators with `Portable` and their Scoop `persist` paths.

Run: `~/.cargo/bin/cargo run -p gameunite-cli -- --prepare "ps2/<a game>" --dry-run`
Expected: `0 unchanged` (no domain yet), no error.

- [ ] **Step 7: Commit**

```bash
git add crates/gu-app
git commit -m "feat(cli): --emulators, --prepare and --release"
```

---

### Task 15: Consistency with the launcher's tables, docs, verification list

**Files:**
- Modify: `crates/gu-app/src/prepare.rs` (test)
- Modify: `docs/superpowers/specs/2026-11-12-emulation-unifiee-design.md` (new section « Décisions prises pendant E0 »)
- Create: `docs/manual-tests/emulation-e0.md`

- [ ] **Step 1: Test that every emulator of the window table is known**

In `prepare.rs` tests:

```rust
    #[test]
    fn every_emulator_with_a_window_rule_is_known() {
        for exe in ["retroarch", "dolphin", "pcsx2-qt", "duckstation-qt", "PPSSPPWindows64", "eden",
                    "azahar", "cemu", "rpcs3", "xemu", "xenia_canary", "ryujinx", "vita3k", "mame", "melonDS"] {
            let p = PathBuf::from(format!(r"C:\x\{exe}.exe"));
            assert!(gu_launcher::window::knows(&p), "window table: {exe}");
            assert!(gu_emu::identify(&p).is_some(), "gu-emu: {exe}");
        }
    }
```

Run: `~/.cargo/bin/cargo test -p gu-app every_emulator_with_a_window_rule_is_known`
Expected: PASS (fix `KNOWN` if not).

- [ ] **Step 2: Verification list**

`docs/manual-tests/emulation-e0.md`:

```markdown
# Vérifications manuelles — émulation E0 (socle)

- [ ] `--emulators` : chaque console de la ludothèque affiche son émulateur et le bon dossier de données (Scoop : `scoop\persist\<nom>` atteint par `current`).
- [ ] `--prepare <jeu> --dry-run` sur un jeu de chaque émulateur connu : aucune erreur.
- [ ] Écriture de test : `etat.json` avec `quality: true` pour PCSX2 et une source de test (branche locale), un lancement, puis `--release pcsx2` : `PCSX2.ini` identique à l'octet (`fc /b`).
- [ ] Lancer un jeu PCSX2 pendant que PCSX2 est déjà ouvert : le jeu part, toast « non appliqués ».
- [ ] Modifier à la main une clé écrite par GameUnite, relancer : la valeur à la main reste, `--prepare --dry-run` l'affiche « by hand ».
```

- [ ] **Step 3: Spec decisions**

Append to the spec:

```markdown
## 15. Décisions prises pendant E0

- `window.rs` et `logs.rs` de `gu-launcher` gardent leurs tables ; un test vérifie que tout émulateur qu'ils connaissent est aussi dans `gu-emu::KNOWN` (pas de dépendance de `gu-launcher` vers `gu-emu`).
- Une installation Scoop est une installation portable : le dossier `current` de Scoop relie `persist` par des jonctions.
- JSON réécrit en ordre alphabétique des clés (Ryujinx l'accepte) ; les autres formats ne changent que les lignes touchées.
- Domaines désactivés par défaut pour tout émulateur (`etat.json`) ; E1 les active à l'installation, E2 pose la question pour les émulateurs déjà là.
```

- [ ] **Step 4: Full test run, format, lint**

Run: `~/.cargo/bin/cargo fmt --all && ~/.cargo/bin/cargo clippy --workspace --all-targets -- -D warnings && ~/.cargo/bin/cargo test --workspace`
Expected: no warning, all tests pass.

- [ ] **Step 5: Commit**

```bash
git add -A
git commit -m "docs(emulation): E0 decisions and manual checks"
```
