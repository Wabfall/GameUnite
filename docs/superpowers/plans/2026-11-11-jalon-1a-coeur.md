# Jalon 1a — cœur Rust : plan d'implémentation

> **Status:** done, merged into `main` in November 2026. The checkboxes below were not ticked as the work went: they are not open work.

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** construire le cœur Rust de GameUnite (bibliothèque SQLite, lecture d'ES-DE, jeux PC, vignettes, résolution et lancement simple des jeux) utilisable et vérifiable en ligne de commande, sans interface.

**Architecture:** espace de travail Cargo, une crate par responsabilité (`gu-core`, `gu-esde`, `gu-pcgames`, `gu-library`, `gu-media`, `gu-launcher`), assemblées par `gu-app` (pipeline d'import, réglages, outil `gameunite-cli`). Aucune crate ne dépend de Tauri : le jalon 1b (interface) branchera `gu-app` dans `src-tauri`.

**Tech Stack:** Rust 1.95 stable (MSVC), rusqlite (SQLite embarqué, FTS5), quick-xml 0.37, serde/serde_json, image 0.25 (WebP), blake3, regex, glob, winreg, clap, anyhow, chrono.

---

## Découpage du jalon 1

La spec (section 13) met dans le jalon 1 tout le cœur **et** toute l'interface. On le découpe en deux plans, chacun livrant un logiciel qui marche :

- **1a (ce plan)** : cœur Rust + `gameunite-cli`. Critère : `gameunite-cli import` lit toute la ludothèque de Wabfall (ES-DE + Steam/Epic/Ubisoft) en base, `check-systems` résout un jeu de chaque console sans erreur, `launch` en lance un.
- **1b (plan suivant)** : projet Tauri, protocole `gu://media`, `gu-input` (gilrs), interface Svelte (moteur de focus, vues, thème Salon, i18n, aperçus vidéo), rangées d'accueil de `home.json`.

Écarts assumés par rapport à la spec, à reporter dans la spec à la fin du plan (tâche 23) :
- `games` gagne `is_dir`, `launch_uri`, `alt_emulator`, `folderlink` ; `systems` gagne `alt_emulator`. Sans eux on ne sait pas lancer.
- Le choix d'émulateur alternatif **lu** d'ES-DE (`<alternativeEmulator>`, `<altemulator>`) est pris en compte dès 1a : sans lui, la PS3 de Wabfall (« RPCS3 Directory ») et les jeux PS1 en Beetle PSX HW ne se lancent pas comme dans ES-DE. Le choix fait dans GameUnite (`emulator_override`) et la réécriture restent au jalon 2.
- La règle de cœur d'ES-DE s'appelle `corepath` (et non `core`) et utilise `%EMUPATH%`.
- Variables `%INJECT%`, `%RPCS3_GAMEID%`, `%GAMEENTRYDIR%` : erreur explicite « pas encore prise en charge » (jalon 2).
- Les collections perso d'ES-DE sont la source de vérité en 1a (réimportées à chaque import) ; leur édition et réécriture arrivent au jalon 3.

## Fichiers

```
Cargo.toml                         espace de travail, dépendances communes
rust-toolchain.toml                stable + rustfmt + clippy
.github/workflows/ci.yml           fmt, clippy, tests sous Windows
crates/gu-core/src/
  lib.rs                           réexports
  model.rs                         MediaKind, GameMeta, SystemInfo, GameId
  paths.rs                         AppPaths (APPDATA / LOCALAPPDATA / portable)
crates/gu-esde/src/
  lib.rs                           EsdeError, read_to_string, réexports
  xml.rs                           mini-arbre XML sur quick-xml
  systems.rs                       es_systems.xml : lecture, fusion
  known.rs                         constructeur, année, nom court par système
  find_rules.rs                    es_find_rules.xml : lecture, fusion
  gamelist.rs                      gamelist.xml
  settings.rs                      es_settings.xml
  collections.rs                   custom-*.cfg
  detect.rs                        dossiers de données et d'installation d'ES-DE
  scan.rs                          parcours d'un dossier de ROMs
  media.rs                         index de downloaded_media
crates/gu-pcgames/src/
  lib.rs                           PcGame, Store, detect_all
  vdf.rs                           format KeyValues de Steam
  steam.rs  epic.rs  ubisoft.rs
  platform.rs                      registre Windows (winreg)
crates/gu-library/
  migrations/0001_init.sql
  src/lib.rs                       Library, ouverture, migrations
  src/import.rs                    apply_import
  src/query.rs                     listes, fiche, consoles, collections, favoris
  src/search.rs                    recherche FTS5, « Dans le même esprit »
crates/gu-media/src/lib.rs         ThumbCache (WebP)
crates/gu-launcher/src/
  lib.rs                           LaunchError, Found, réexports
  env.rs                           HostEnv (registre, PATH, fichiers), RealEnv
  find.rs                          recherche d'émulateurs et de cœurs
  command.rs                       choix de commande, substitution des variables
  spawn.rs                         lancement d'un processus ou d'une URI
crates/gu-app/src/
  lib.rs                           réexports
  settings.rs                      settings.json
  pipeline.rs                      Sources, build_batch, run_import
  resolve.rs                       resolve_game
  main.rs                          gameunite-cli
crates/gu-app/tests/pipeline.rs    test d'intégration sur le jeu d'essai
tests/fixtures/esde-basic/         installation ES-DE miniature
```

Commande Cargo dans Git Bash : `~/.cargo/bin` n'est pas dans le `PATH` de Git Bash sur le PC de Wabfall. Avant toute commande : `export PATH="$HOME/.cargo/bin:$PATH"` (toutes les commandes ci-dessous supposent ce `PATH` et le dossier `C:\Users\Wabfall\Documents\Git\GameUnite`).

---

### Task 1: Espace de travail Cargo

**Files:**
- Create: `Cargo.toml`, `rust-toolchain.toml`, `crates/gu-core/Cargo.toml`, `crates/gu-core/src/lib.rs`

- [ ] **Step 1: Vérifier la chaîne**

Run: `cargo --version && rustup show active-toolchain`
Expected: `cargo 1.95.0 …` et `stable-x86_64-pc-windows-msvc`. Si `link.exe` manque à la première compilation : installer les « Outils de génération C++ » de Visual Studio 2022 (charge de travail « Développement Desktop en C++ »).

- [ ] **Step 2: Écrire `Cargo.toml`**

```toml
[workspace]
resolver = "2"
members = ["crates/*"]

[workspace.package]
version = "0.1.0"
edition = "2021"
license = "UNLICENSED"
publish = false

[workspace.dependencies]
gu-core = { path = "crates/gu-core" }
gu-esde = { path = "crates/gu-esde" }
gu-pcgames = { path = "crates/gu-pcgames" }
gu-library = { path = "crates/gu-library" }
gu-media = { path = "crates/gu-media" }
gu-launcher = { path = "crates/gu-launcher" }
anyhow = "1"
blake3 = "1"
chrono = { version = "0.4", default-features = false, features = ["clock", "std"] }
clap = { version = "4", features = ["derive"] }
dirs = "6"
glob = "0.3"
image = { version = "0.25", default-features = false, features = ["png", "jpeg", "webp"] }
quick-xml = "0.37"
regex = "1"
rusqlite = { version = "0.32", features = ["bundled"] }
serde = { version = "1", features = ["derive"] }
serde_json = "1"
tempfile = "3"
thiserror = "2"
winreg = "0.55"
```

- [ ] **Step 3: Écrire `rust-toolchain.toml`**

```toml
[toolchain]
channel = "stable"
components = ["rustfmt", "clippy"]
```

- [ ] **Step 4: Créer `gu-core` vide**

`crates/gu-core/Cargo.toml` :

```toml
[package]
name = "gu-core"
version.workspace = true
edition.workspace = true
license.workspace = true
publish.workspace = true

[dependencies]
dirs.workspace = true
serde.workspace = true

[dev-dependencies]
tempfile.workspace = true
```

`crates/gu-core/src/lib.rs` :

```rust
//! Shared types of GameUnite.
```

- [ ] **Step 5: Compiler**

Run: `cargo build --workspace`
Expected: `Finished` sans erreur ; `Cargo.lock` créé.

- [ ] **Step 6: Commit**

```bash
git add Cargo.toml Cargo.lock rust-toolchain.toml crates/gu-core
git commit -m "build: Cargo workspace with gu-core"
```

---

### Task 2: `gu-core` — modèle

**Files:**
- Create: `crates/gu-core/src/model.rs`
- Modify: `crates/gu-core/src/lib.rs`

- [ ] **Step 1: Écrire les tests (en bas de `model.rs`)**

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn media_kind_names_round_trip() {
        for kind in MediaKind::ALL {
            assert_eq!(MediaKind::parse(kind.as_str()), Some(kind));
        }
        assert_eq!(MediaKind::Box3d.as_str(), "3dbox");
        assert_eq!(MediaKind::Box3d.esde_dir(), "3dboxes");
        assert_eq!(MediaKind::Back.esde_dir(), "backcovers");
        assert_eq!(MediaKind::parse("nope"), None);
    }

    #[test]
    fn game_meta_default_is_empty() {
        let m = GameMeta::named("Zelda");
        assert_eq!(m.name, "Zelda");
        assert!(m.description.is_none());
        assert!(!m.hidden);
    }
}
```

- [ ] **Step 2: Écrire le code (au-dessus des tests)**

```rust
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Row id of a game in the library.
pub type GameId = i64;

/// Kinds of media, named like ES-DE's `downloaded_media` folders.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MediaKind {
    #[serde(rename = "cover")]
    Cover,
    #[serde(rename = "back")]
    Back,
    #[serde(rename = "fanart")]
    Fanart,
    #[serde(rename = "screenshot")]
    Screenshot,
    #[serde(rename = "titlescreen")]
    Titlescreen,
    #[serde(rename = "marquee")]
    Marquee,
    #[serde(rename = "3dbox")]
    Box3d,
    #[serde(rename = "physical")]
    Physical,
    #[serde(rename = "video")]
    Video,
    #[serde(rename = "manual")]
    Manual,
    #[serde(rename = "miximage")]
    Miximage,
}

impl MediaKind {
    pub const ALL: [MediaKind; 11] = [
        MediaKind::Cover,
        MediaKind::Back,
        MediaKind::Fanart,
        MediaKind::Screenshot,
        MediaKind::Titlescreen,
        MediaKind::Marquee,
        MediaKind::Box3d,
        MediaKind::Physical,
        MediaKind::Video,
        MediaKind::Manual,
        MediaKind::Miximage,
    ];

    /// Name stored in the database.
    pub fn as_str(self) -> &'static str {
        match self {
            MediaKind::Cover => "cover",
            MediaKind::Back => "back",
            MediaKind::Fanart => "fanart",
            MediaKind::Screenshot => "screenshot",
            MediaKind::Titlescreen => "titlescreen",
            MediaKind::Marquee => "marquee",
            MediaKind::Box3d => "3dbox",
            MediaKind::Physical => "physical",
            MediaKind::Video => "video",
            MediaKind::Manual => "manual",
            MediaKind::Miximage => "miximage",
        }
    }

    /// Folder name under `downloaded_media/<system>/`.
    pub fn esde_dir(self) -> &'static str {
        match self {
            MediaKind::Cover => "covers",
            MediaKind::Back => "backcovers",
            MediaKind::Fanart => "fanart",
            MediaKind::Screenshot => "screenshots",
            MediaKind::Titlescreen => "titlescreens",
            MediaKind::Marquee => "marquees",
            MediaKind::Box3d => "3dboxes",
            MediaKind::Physical => "physicalmedia",
            MediaKind::Video => "videos",
            MediaKind::Manual => "manuals",
            MediaKind::Miximage => "miximages",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        MediaKind::ALL.into_iter().find(|k| k.as_str() == s)
    }
}

/// Descriptive fields of a game (what an import or the scraper fills).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct GameMeta {
    pub name: String,
    pub description: Option<String>,
    /// `YYYY-MM-DD`
    pub release_date: Option<String>,
    pub developer: Option<String>,
    pub publisher: Option<String>,
    pub genre: Option<String>,
    pub players_min: Option<u8>,
    pub players_max: Option<u8>,
    /// 0.0 to 1.0, like ES-DE.
    pub rating: Option<f32>,
    pub kid_friendly: bool,
    pub hidden: bool,
}

impl GameMeta {
    pub fn named(name: impl Into<String>) -> Self {
        Self { name: name.into(), ..Self::default() }
    }
}

/// A system (console) as shown by GameUnite.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SystemInfo {
    /// ES-DE system name, e.g. `snes`; `pc` for PC games.
    pub id: String,
    pub name: String,
    pub full_name: String,
    pub manufacturer: Option<String>,
    pub year: Option<u16>,
    pub rom_dir: PathBuf,
    /// Lower-case, with the dot: `.zip`.
    pub extensions: Vec<String>,
    pub platform_ids: Vec<String>,
    pub sort_order: i64,
    pub hidden: bool,
}
```

`crates/gu-core/src/lib.rs` :

```rust
//! Shared types of GameUnite.

pub mod model;
pub mod paths;

pub use model::{GameId, GameMeta, MediaKind, SystemInfo};
pub use paths::AppPaths;
```

Créer aussi `crates/gu-core/src/paths.rs` vide (`//! Configuration, cache and log folders.`) pour que la crate compile ; la tâche 3 le remplit.

- [ ] **Step 3: Lancer les tests**

Run: `cargo test -p gu-core`
Expected: 2 tests PASS.

- [ ] **Step 4: Commit**

```bash
git add crates/gu-core
git commit -m "feat(core): media kinds, game metadata and system info"
```

---

### Task 3: `gu-core` — dossiers de l'application

**Files:**
- Modify: `crates/gu-core/src/paths.rs`

- [ ] **Step 1: Écrire les tests**

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn portable_layout_is_next_to_exe() {
        let p = AppPaths::portable(Path::new(r"C:\Apps\GameUnite"));
        assert!(p.portable);
        assert_eq!(p.config_dir, Path::new(r"C:\Apps\GameUnite\data"));
        assert_eq!(p.db_path(), Path::new(r"C:\Apps\GameUnite\data\gameunite.db"));
        assert_eq!(p.thumbs_dir(), Path::new(r"C:\Apps\GameUnite\data\cache\thumbs"));
    }

    #[test]
    fn ensure_dirs_creates_everything() {
        let tmp = tempfile::tempdir().unwrap();
        let p = AppPaths::portable(tmp.path());
        p.ensure_dirs().unwrap();
        assert!(p.config_dir.is_dir() && p.cache_dir.is_dir() && p.log_dir.is_dir());
    }

    #[test]
    fn installed_layout_uses_gameunite_folders() {
        let p = AppPaths::detect();
        if !p.portable {
            assert!(p.config_dir.ends_with("GameUnite"));
            assert!(p.cache_dir.ends_with(Path::new("GameUnite").join("cache")));
        }
    }
}
```

- [ ] **Step 2: Écrire le code**

```rust
//! Configuration, cache and log folders.

use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppPaths {
    pub config_dir: PathBuf,
    pub cache_dir: PathBuf,
    pub log_dir: PathBuf,
    pub portable: bool,
}

impl AppPaths {
    /// Portable when `portable.txt` sits next to the executable,
    /// otherwise `%APPDATA%\GameUnite` and `%LOCALAPPDATA%\GameUnite`.
    pub fn detect() -> Self {
        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(Path::to_path_buf));
        if let Some(dir) = exe_dir.filter(|d| d.join("portable.txt").is_file()) {
            return Self::portable(&dir);
        }
        let config = dirs::config_dir().unwrap_or_else(|| PathBuf::from(".")).join("GameUnite");
        let local = dirs::cache_dir().unwrap_or_else(|| PathBuf::from(".")).join("GameUnite");
        Self {
            config_dir: config,
            cache_dir: local.join("cache"),
            log_dir: local.join("logs"),
            portable: false,
        }
    }

    pub fn portable(exe_dir: &Path) -> Self {
        let data = exe_dir.join("data");
        Self {
            cache_dir: data.join("cache"),
            log_dir: data.join("logs"),
            config_dir: data,
            portable: true,
        }
    }

    pub fn db_path(&self) -> PathBuf {
        self.config_dir.join("gameunite.db")
    }

    pub fn settings_path(&self) -> PathBuf {
        self.config_dir.join("settings.json")
    }

    pub fn thumbs_dir(&self) -> PathBuf {
        self.cache_dir.join("thumbs")
    }

    pub fn ensure_dirs(&self) -> std::io::Result<()> {
        for dir in [&self.config_dir, &self.cache_dir, &self.log_dir] {
            std::fs::create_dir_all(dir)?;
        }
        Ok(())
    }
}
```

- [ ] **Step 3: Tests**

Run: `cargo test -p gu-core`
Expected: 5 tests PASS.

- [ ] **Step 4: Commit**

```bash
git add crates/gu-core
git commit -m "feat(core): application folders, portable mode"
```

---

### Task 4: `gu-esde` — mini-arbre XML

ES-DE écrit des XML simples ; `es_settings.xml` n'a même pas d'élément racine. Un petit arbre en mémoire suffit et sert aux cinq formats.

**Files:**
- Create: `crates/gu-esde/Cargo.toml`, `crates/gu-esde/src/lib.rs`, `crates/gu-esde/src/xml.rs`

- [ ] **Step 1: `Cargo.toml`**

```toml
[package]
name = "gu-esde"
version.workspace = true
edition.workspace = true
license.workspace = true
publish.workspace = true

[dependencies]
gu-core.workspace = true
chrono.workspace = true
quick-xml.workspace = true
thiserror.workspace = true

[dev-dependencies]
tempfile.workspace = true
```

- [ ] **Step 2: `lib.rs`**

```rust
//! Reading ES-DE files (gamelists, systems, find rules, settings, collections, media).

pub mod collections;
pub mod detect;
pub mod find_rules;
pub mod gamelist;
pub mod known;
pub mod media;
pub mod scan;
pub mod settings;
pub mod systems;
pub mod xml;

use std::path::{Path, PathBuf};

#[derive(Debug, thiserror::Error)]
pub enum EsdeError {
    #[error("XML error: {0}")]
    Xml(String),
    #[error("I/O error on {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
}

/// Reads a UTF-8 text file, dropping a byte order mark.
pub fn read_to_string(path: &Path) -> Result<String, EsdeError> {
    let s = std::fs::read_to_string(path).map_err(|source| EsdeError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    Ok(s.strip_prefix('\u{feff}').map(str::to_string).unwrap_or(s))
}
```

Créer chacun des modules listés avec une ligne de doc (`//! …`) pour que la crate compile ; les tâches suivantes les remplissent.

- [ ] **Step 3: Tests de `xml.rs`**

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_nested_elements_text_and_attributes() {
        let doc = parse_document(
            r#"<?xml version="1.0"?>
<gameList>
  <game id="1"><path>./a.zip</path><name>Batman &amp; Robin</name></game>
  <game><path>./b.zip</path><desc>line 1
line 2</desc></game>
</gameList>"#,
        )
        .unwrap();
        assert_eq!(doc.len(), 1);
        let games: Vec<_> = doc[0].children_named("game").collect();
        assert_eq!(games.len(), 2);
        assert_eq!(games[0].attr("id"), Some("1"));
        assert_eq!(games[0].child_text("name").as_deref(), Some("Batman & Robin"));
        assert_eq!(games[1].child_text("desc").as_deref(), Some("line 1\nline 2"));
        assert_eq!(games[1].child_text("name"), None);
    }

    #[test]
    fn accepts_several_top_level_elements() {
        let doc = parse_document(
            r#"<?xml version="1.0"?>
<string name="ROMDirectory" value="D:\Games\roms" />
<bool name="X" value="true" />"#,
        )
        .unwrap();
        assert_eq!(doc.len(), 2);
        assert_eq!(doc[0].attr("value"), Some(r"D:\Games\roms"));
    }

    #[test]
    fn rejects_broken_xml() {
        assert!(parse_document("<a><b></a>").is_err());
        assert!(parse_document("<a>").is_err());
    }
}
```

- [ ] **Step 4: Code de `xml.rs`**

```rust
//! A tiny in-memory XML tree, enough for ES-DE files.

use quick_xml::events::{BytesStart, Event};
use quick_xml::Reader;

#[derive(Debug, Clone, PartialEq)]
pub enum Node {
    Elem(Element),
    Text(String),
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Element {
    pub name: String,
    pub attrs: Vec<(String, String)>,
    pub children: Vec<Node>,
}

impl Element {
    pub fn attr(&self, key: &str) -> Option<&str> {
        self.attrs.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
    }

    pub fn elements(&self) -> impl Iterator<Item = &Element> {
        self.children.iter().filter_map(|n| match n {
            Node::Elem(e) => Some(e),
            Node::Text(_) => None,
        })
    }

    pub fn children_named<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Element> + 'a {
        self.elements().filter(move |e| e.name == name)
    }

    pub fn child(&self, name: &str) -> Option<&Element> {
        self.elements().find(|e| e.name == name)
    }

    /// Concatenated text of the direct text children.
    pub fn text(&self) -> String {
        self.children
            .iter()
            .filter_map(|n| match n {
                Node::Text(t) => Some(t.as_str()),
                Node::Elem(_) => None,
            })
            .collect()
    }

    /// Trimmed text of the first child with that name, `None` if absent or empty.
    pub fn child_text(&self, name: &str) -> Option<String> {
        self.child(name)
            .map(|e| e.text().trim().to_string())
            .filter(|s| !s.is_empty())
    }
}

/// Parses a document and returns its top-level elements.
pub fn parse_document(xml: &str) -> Result<Vec<Element>, String> {
    let mut reader = Reader::from_str(xml);
    let mut stack: Vec<Element> = Vec::new();
    let mut roots: Vec<Element> = Vec::new();
    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => stack.push(start_element(&e)?),
            Ok(Event::Empty(e)) => {
                let el = start_element(&e)?;
                attach(&mut stack, &mut roots, el);
            }
            Ok(Event::End(_)) => {
                let el = stack.pop().ok_or("unexpected end tag")?;
                attach(&mut stack, &mut roots, el);
            }
            Ok(Event::Text(t)) => {
                if let Some(top) = stack.last_mut() {
                    let s = t.unescape().map_err(|e| e.to_string())?.into_owned();
                    top.children.push(Node::Text(s));
                }
            }
            Ok(Event::CData(c)) => {
                if let Some(top) = stack.last_mut() {
                    let s = String::from_utf8_lossy(&c.into_inner()).into_owned();
                    top.children.push(Node::Text(s));
                }
            }
            Ok(Event::Eof) => break,
            Ok(_) => {}
            Err(e) => return Err(format!("at byte {}: {e}", reader.error_position())),
        }
    }
    if !stack.is_empty() {
        return Err("unclosed element".into());
    }
    Ok(roots)
}

fn start_element(e: &BytesStart) -> Result<Element, String> {
    let mut el = Element {
        name: String::from_utf8_lossy(e.name().as_ref()).into_owned(),
        ..Element::default()
    };
    for a in e.attributes() {
        let a = a.map_err(|e| e.to_string())?;
        let key = String::from_utf8_lossy(a.key.as_ref()).into_owned();
        let value = a.unescape_value().map_err(|e| e.to_string())?.into_owned();
        el.attrs.push((key, value));
    }
    Ok(el)
}

fn attach(stack: &mut [Element], roots: &mut Vec<Element>, el: Element) {
    match stack.last_mut() {
        Some(parent) => parent.children.push(Node::Elem(el)),
        None => roots.push(el),
    }
}
```

- [ ] **Step 5: Tests**

Run: `cargo test -p gu-esde xml`
Expected: 3 tests PASS.

- [ ] **Step 6: Commit**

```bash
git add crates/gu-esde Cargo.lock
git commit -m "feat(esde): minimal XML tree"
```

---

### Task 5: `gu-esde` — systèmes et table des consoles

**Files:**
- Modify: `crates/gu-esde/src/systems.rs`, `crates/gu-esde/src/known.rs`

- [ ] **Step 1: Tests de `systems.rs`**

```rust
#[cfg(test)]
mod tests {
    use super::*;

    const XML: &str = r#"<?xml version="1.0"?>
<systemList>
    <system>
        <name>snes</name>
        <fullname>Nintendo SNES (Super Nintendo)</fullname>
        <path>%ROMPATH%\snes</path>
        <extension>.sfc .SFC .zip .ZIP</extension>
        <command label="Snes9x - Current">%EMULATOR_RETROARCH% -L %CORE_RETROARCH%\snes9x_libretro.dll %ROM%</command>
        <command label="Snes9x (Standalone)">%EMULATOR_SNES9X% %ROM%</command>
        <platform>snes, snes_widescreen</platform>
        <theme>snes</theme>
    </system>
    <system><name>broken</name></system>
</systemList>"#;

    #[test]
    fn parses_systems() {
        let systems = parse_systems(XML).unwrap();
        assert_eq!(systems.len(), 1, "a system without <path> is skipped");
        let s = &systems[0];
        assert_eq!(s.name, "snes");
        assert_eq!(s.extensions, vec![".sfc", ".zip"]);
        assert_eq!(s.commands.len(), 2);
        assert_eq!(s.commands[0].label.as_deref(), Some("Snes9x - Current"));
        assert!(s.commands[1].template.starts_with("%EMULATOR_SNES9X%"));
        assert_eq!(s.platforms, vec!["snes", "snes_widescreen"]);
    }

    #[test]
    fn custom_system_replaces_same_name_and_appends_new() {
        let base = parse_systems(XML).unwrap();
        let mut custom = base.clone();
        custom[0].full_name = "Custom SNES".into();
        let mut extra = base[0].clone();
        extra.name = "snesmsu".into();
        custom.push(extra);
        let merged = merge_systems(base, custom);
        assert_eq!(merged.len(), 2);
        assert_eq!(merged[0].full_name, "Custom SNES");
        assert_eq!(merged[1].name, "snesmsu");
    }
}
```

- [ ] **Step 2: Code de `systems.rs`**

```rust
//! `es_systems.xml`: reading and merging.

use crate::xml::{parse_document, Element};
use crate::EsdeError;

#[derive(Debug, Clone, PartialEq)]
pub struct CommandDef {
    pub label: Option<String>,
    pub template: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SystemDef {
    pub name: String,
    pub full_name: String,
    /// Raw `<path>`, usually `%ROMPATH%\<name>`.
    pub path: String,
    /// Lower-case, deduplicated, with the dot.
    pub extensions: Vec<String>,
    pub commands: Vec<CommandDef>,
    pub platforms: Vec<String>,
}

pub fn parse_systems(xml: &str) -> Result<Vec<SystemDef>, EsdeError> {
    let roots = parse_document(xml).map_err(EsdeError::Xml)?;
    let list = roots
        .iter()
        .find(|e| e.name == "systemList")
        .ok_or_else(|| EsdeError::Xml("missing <systemList>".into()))?;
    Ok(list.children_named("system").filter_map(parse_system).collect())
}

fn parse_system(e: &Element) -> Option<SystemDef> {
    let name = e.child_text("name")?;
    let path = e.child_text("path")?;
    let full_name = e.child_text("fullname").unwrap_or_else(|| name.clone());
    let mut extensions: Vec<String> = Vec::new();
    for ext in e.child_text("extension").unwrap_or_default().split_whitespace() {
        let ext = ext.to_lowercase();
        if !extensions.contains(&ext) {
            extensions.push(ext);
        }
    }
    let commands = e
        .children_named("command")
        .map(|c| CommandDef {
            label: c.attr("label").map(str::to_string),
            template: c.text().trim().to_string(),
        })
        .filter(|c| !c.template.is_empty())
        .collect();
    let platforms = e
        .child_text("platform")
        .map(|p| {
            p.split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect()
        })
        .unwrap_or_default();
    Some(SystemDef { name, full_name, path, extensions, commands, platforms })
}

/// Custom systems replace bundled ones with the same name, as in ES-DE.
pub fn merge_systems(base: Vec<SystemDef>, custom: Vec<SystemDef>) -> Vec<SystemDef> {
    let mut out = base;
    for c in custom {
        match out.iter_mut().find(|s| s.name == c.name) {
            Some(slot) => *slot = c,
            None => out.push(c),
        }
    }
    out
}
```

- [ ] **Step 3: Tests de `known.rs`**

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::systems::SystemDef;
    use std::path::PathBuf;

    fn def(name: &str) -> SystemDef {
        SystemDef {
            name: name.into(),
            full_name: format!("Full {name}"),
            path: String::new(),
            extensions: vec![".zip".into()],
            commands: vec![],
            platforms: vec![name.into()],
        }
    }

    #[test]
    fn known_system_gets_manufacturer_year_and_short_name() {
        let info = system_info(&def("snes"), PathBuf::from(r"D:\roms\snes"), 3);
        assert_eq!(info.name, "Super Nintendo");
        assert_eq!(info.manufacturer.as_deref(), Some("Nintendo"));
        assert_eq!(info.year, Some(1990));
        assert_eq!(info.sort_order, 3);
    }

    #[test]
    fn unknown_system_falls_back_to_full_name() {
        let info = system_info(&def("zzz"), PathBuf::new(), 0);
        assert_eq!(info.name, "Full zzz");
        assert_eq!(info.manufacturer, None);
    }
}
```

- [ ] **Step 4: Code de `known.rs`**

```rust
//! Manufacturer, year and short name of common ES-DE systems.

use crate::systems::SystemDef;
use gu_core::SystemInfo;
use std::path::PathBuf;

pub struct KnownSystem {
    pub name: &'static str,
    pub manufacturer: &'static str,
    pub year: Option<u16>,
}

const fn k(name: &'static str, manufacturer: &'static str, year: u16) -> KnownSystem {
    KnownSystem { name, manufacturer, year: Some(year) }
}

pub fn known(id: &str) -> Option<KnownSystem> {
    Some(match id {
        "nes" => k("NES", "Nintendo", 1983),
        "snes" => k("Super Nintendo", "Nintendo", 1990),
        "n64" => k("Nintendo 64", "Nintendo", 1996),
        "gc" => k("GameCube", "Nintendo", 2001),
        "wii" => k("Wii", "Nintendo", 2006),
        "wiiu" => k("Wii U", "Nintendo", 2012),
        "switch" => k("Switch", "Nintendo", 2017),
        "gb" => k("Game Boy", "Nintendo", 1989),
        "gbc" => k("Game Boy Color", "Nintendo", 1998),
        "gba" => k("Game Boy Advance", "Nintendo", 2001),
        "nds" => k("Nintendo DS", "Nintendo", 2004),
        "n3ds" => k("Nintendo 3DS", "Nintendo", 2011),
        "mastersystem" => k("Master System", "Sega", 1985),
        "megadrive" | "genesis" => k("Mega Drive", "Sega", 1988),
        "segacd" => k("Mega-CD", "Sega", 1991),
        "sega32x" => k("32X", "Sega", 1994),
        "saturn" => k("Saturn", "Sega", 1994),
        "dreamcast" => k("Dreamcast", "Sega", 1998),
        "gamegear" => k("Game Gear", "Sega", 1990),
        "psx" => k("PlayStation", "Sony", 1994),
        "ps2" => k("PlayStation 2", "Sony", 2000),
        "ps3" => k("PlayStation 3", "Sony", 2006),
        "ps4" => k("PlayStation 4", "Sony", 2013),
        "psp" => k("PSP", "Sony", 2004),
        "psvita" => k("PS Vita", "Sony", 2011),
        "xbox" => k("Xbox", "Microsoft", 2001),
        "xbox360" => k("Xbox 360", "Microsoft", 2005),
        "atari2600" => k("Atari 2600", "Atari", 1977),
        "atari7800" => k("Atari 7800", "Atari", 1986),
        "pcengine" => k("PC Engine", "NEC", 1987),
        "pcenginecd" => k("PC Engine CD", "NEC", 1988),
        "neogeo" => k("Neo Geo", "SNK", 1990),
        "arcade" | "mame" | "fbneo" => KnownSystem { name: "Arcade", manufacturer: "Arcade", year: None },
        "windows" => KnownSystem { name: "Windows", manufacturer: "PC", year: None },
        _ => return None,
    })
}

pub fn system_info(def: &SystemDef, rom_dir: PathBuf, sort_order: i64) -> SystemInfo {
    let known = known(&def.name);
    SystemInfo {
        id: def.name.clone(),
        name: known.as_ref().map_or_else(|| def.full_name.clone(), |k| k.name.to_string()),
        full_name: def.full_name.clone(),
        manufacturer: known.as_ref().map(|k| k.manufacturer.to_string()),
        year: known.as_ref().and_then(|k| k.year),
        rom_dir,
        extensions: def.extensions.clone(),
        platform_ids: def.platforms.clone(),
        sort_order,
        hidden: false,
    }
}
```

- [ ] **Step 5: Tests**

Run: `cargo test -p gu-esde`
Expected: 7 tests PASS.

- [ ] **Step 6: Commit**

```bash
git add crates/gu-esde
git commit -m "feat(esde): systems file and known consoles table"
```

---

### Task 6: `gu-esde` — règles de recherche des émulateurs

**Files:**
- Modify: `crates/gu-esde/src/find_rules.rs`

- [ ] **Step 1: Tests**

```rust
#[cfg(test)]
mod tests {
    use super::*;

    const BASE: &str = r#"<?xml version="1.0"?>
<ruleList>
    <emulator name="RETROARCH">
        <rule type="winregistrypath"><entry>retroarch.exe</entry></rule>
        <rule type="staticpath">
            <entry>%ESPATH%\Emulators\RetroArch\retroarch.exe</entry>
            <entry>%ESPATH%\..\Emulators\RetroArch\retroarch.exe</entry>
        </rule>
    </emulator>
    <core name="RETROARCH">
        <rule type="corepath"><entry>%EMUPATH%\cores</entry></rule>
    </core>
    <emulator name="os-shell">
        <rule type="systempath"><entry>cmd.exe</entry></rule>
        <rule type="unknownkind"><entry>x</entry></rule>
    </emulator>
</ruleList>"#;

    #[test]
    fn parses_rules_in_order() {
        let r = parse_find_rules(BASE).unwrap();
        let ra = &r.emulators["RETROARCH"];
        assert_eq!(ra.len(), 2);
        assert_eq!(ra[0].kind, RuleKind::WinRegistryPath);
        assert_eq!(ra[1].entries.len(), 2);
        assert_eq!(r.cores["RETROARCH"][0].kind, RuleKind::CorePath);
        assert_eq!(r.emulators["OS-SHELL"].len(), 1, "names are upper-cased, unknown kinds skipped");
    }

    #[test]
    fn custom_rules_replace_same_name() {
        let base = parse_find_rules(BASE).unwrap();
        let custom = parse_find_rules(
            r#"<ruleList><emulator name="RETROARCH"><rule type="staticpath"><entry>C:\RA\retroarch.exe</entry></rule></emulator></ruleList>"#,
        )
        .unwrap();
        let merged = base.merge(custom);
        assert_eq!(merged.emulators["RETROARCH"].len(), 1);
        assert_eq!(merged.emulators["RETROARCH"][0].entries[0], r"C:\RA\retroarch.exe");
        assert!(merged.emulators.contains_key("OS-SHELL"));
        assert!(merged.cores.contains_key("RETROARCH"));
    }
}
```

- [ ] **Step 2: Code**

```rust
//! `es_find_rules.xml`: how to find emulators and cores.

use crate::xml::{parse_document, Element};
use crate::EsdeError;
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuleKind {
    WinRegistryPath,
    WinRegistryValue,
    SystemPath,
    StaticPath,
    CorePath,
}

impl RuleKind {
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "winregistrypath" => RuleKind::WinRegistryPath,
            "winregistryvalue" => RuleKind::WinRegistryValue,
            "systempath" => RuleKind::SystemPath,
            "staticpath" => RuleKind::StaticPath,
            "corepath" => RuleKind::CorePath,
            _ => return None,
        })
    }

    pub fn as_str(self) -> &'static str {
        match self {
            RuleKind::WinRegistryPath => "winregistrypath",
            RuleKind::WinRegistryValue => "winregistryvalue",
            RuleKind::SystemPath => "systempath",
            RuleKind::StaticPath => "staticpath",
            RuleKind::CorePath => "corepath",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Rule {
    pub kind: RuleKind,
    pub entries: Vec<String>,
}

/// Rules by upper-case emulator or core name, in file order.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FindRules {
    pub emulators: HashMap<String, Vec<Rule>>,
    pub cores: HashMap<String, Vec<Rule>>,
}

impl FindRules {
    /// Custom rules replace bundled ones with the same name, as in ES-DE.
    pub fn merge(mut self, custom: FindRules) -> FindRules {
        self.emulators.extend(custom.emulators);
        self.cores.extend(custom.cores);
        self
    }
}

pub fn parse_find_rules(xml: &str) -> Result<FindRules, EsdeError> {
    let roots = parse_document(xml).map_err(EsdeError::Xml)?;
    let list = roots
        .iter()
        .find(|e| e.name == "ruleList")
        .ok_or_else(|| EsdeError::Xml("missing <ruleList>".into()))?;
    let mut out = FindRules::default();
    for e in list.elements() {
        let target = match e.name.as_str() {
            "emulator" => &mut out.emulators,
            "core" => &mut out.cores,
            _ => continue,
        };
        if let Some(name) = e.attr("name") {
            target.insert(name.to_uppercase(), parse_rules(e));
        }
    }
    Ok(out)
}

fn parse_rules(e: &Element) -> Vec<Rule> {
    e.children_named("rule")
        .filter_map(|r| {
            let kind = RuleKind::parse(r.attr("type")?)?;
            let entries = r
                .children_named("entry")
                .map(|x| x.text().trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();
            Some(Rule { kind, entries })
        })
        .collect()
}
```

- [ ] **Step 3: Tests**

Run: `cargo test -p gu-esde find_rules`
Expected: 2 tests PASS.

- [ ] **Step 4: Commit**

```bash
git add crates/gu-esde
git commit -m "feat(esde): emulator and core find rules"
```

---

### Task 7: `gu-esde` — gamelists

**Files:**
- Modify: `crates/gu-esde/src/gamelist.rs`

- [ ] **Step 1: Tests**

```rust
#[cfg(test)]
mod tests {
    use super::*;

    const XML: &str = r#"<?xml version="1.0"?>
<alternativeEmulator><label>Beetle PSX HW</label></alternativeEmulator>
<gameList>
    <folder><path>./_hidden</path><hidden>true</hidden></folder>
    <game>
        <path>./ActRaiser (France).zip</path>
        <name>ActRaiser</name>
        <desc>Un jeu.</desc>
        <releasedate>19901216T000000</releasedate>
        <developer>Quintet</developer>
        <genre>Action / Plates-formes</genre>
        <players>1-2</players>
        <rating>0.82</rating>
        <favorite>true</favorite>
        <playcount>3</playcount>
        <lastplayed>20261108T213000</lastplayed>
        <playtime>3600</playtime>
        <altemulator>Snes9x 2010</altemulator>
        <sortname>unknown fields are ignored</sortname>
    </game>
    <game><path>sub\Other.zip</path><rating>0</rating><players>4</players></game>
    <game><name>no path</name></game>
</gameList>"#;

    #[test]
    fn parses_entries() {
        let gl = parse_gamelist(XML).unwrap();
        assert_eq!(gl.alternative_emulator.as_deref(), Some("Beetle PSX HW"));
        assert_eq!(gl.entries.len(), 3, "entry without <path> skipped");

        let folder = &gl.entries[0];
        assert!(folder.is_folder && folder.hidden);
        assert_eq!(folder.path, "_hidden");

        let a = &gl.entries[1];
        assert_eq!(a.path, "ActRaiser (France).zip");
        assert_eq!(a.name.as_deref(), Some("ActRaiser"));
        assert_eq!(a.release_date.as_deref(), Some("1990-12-16"));
        assert_eq!(a.players, Some((1, 2)));
        assert_eq!(a.rating, Some(0.82));
        assert!(a.favorite && !a.hidden);
        assert_eq!(a.playcount, 3);
        assert!(a.lastplayed.is_some());
        assert_eq!(a.playtime_s, 3600);
        assert_eq!(a.altemulator.as_deref(), Some("Snes9x 2010"));

        let b = &gl.entries[2];
        assert_eq!(b.path, "sub/Other.zip");
        assert_eq!(b.rating, None, "a zero rating means unrated");
        assert_eq!(b.players, Some((1, 4)));
    }

    #[test]
    fn helpers() {
        assert_eq!(normalize_rel_path(r".\a\b.zip"), "a/b.zip");
        assert_eq!(esde_date("2001"), None);
        assert_eq!(parse_players("2+"), Some((1, 2)));
        assert_eq!(parse_players("?"), None);
        assert_eq!(parse_players("0"), None);
    }
}
```

- [ ] **Step 2: Code**

```rust
//! `gamelists/<system>/gamelist.xml`.

use crate::xml::{parse_document, Element};
use crate::EsdeError;
use chrono::{Local, NaiveDateTime};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct GamelistEntry {
    /// Relative to the system folder, `/` separators, no leading `./`.
    pub path: String,
    pub is_folder: bool,
    pub name: Option<String>,
    pub description: Option<String>,
    /// `YYYY-MM-DD`
    pub release_date: Option<String>,
    pub developer: Option<String>,
    pub publisher: Option<String>,
    pub genre: Option<String>,
    pub players: Option<(u8, u8)>,
    pub rating: Option<f32>,
    pub favorite: bool,
    pub hidden: bool,
    pub kidgame: bool,
    pub playcount: u32,
    /// Unix seconds (ES-DE stores local time).
    pub lastplayed: Option<i64>,
    pub playtime_s: u64,
    pub altemulator: Option<String>,
    pub folderlink: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Gamelist {
    pub alternative_emulator: Option<String>,
    pub entries: Vec<GamelistEntry>,
}

pub fn parse_gamelist(xml: &str) -> Result<Gamelist, EsdeError> {
    let roots = parse_document(xml).map_err(EsdeError::Xml)?;
    let root = roots
        .iter()
        .find(|e| e.name == "gameList")
        .ok_or_else(|| EsdeError::Xml("missing <gameList>".into()))?;
    // ES-DE writes <alternativeEmulator> before <gameList>, at the top level.
    let alternative_emulator = roots
        .iter()
        .find(|e| e.name == "alternativeEmulator")
        .or_else(|| root.child("alternativeEmulator"))
        .and_then(|a| a.child_text("label"));
    let mut entries = Vec::new();
    for e in root.elements() {
        let is_folder = match e.name.as_str() {
            "game" => false,
            "folder" => true,
            _ => continue,
        };
        let Some(path) = e.child_text("path") else { continue };
        entries.push(GamelistEntry {
            path: normalize_rel_path(&path),
            is_folder,
            name: e.child_text("name"),
            description: e.child_text("desc"),
            release_date: e.child_text("releasedate").and_then(|d| esde_date(&d)),
            developer: e.child_text("developer"),
            publisher: e.child_text("publisher"),
            genre: e.child_text("genre"),
            players: e.child_text("players").and_then(|p| parse_players(&p)),
            rating: e
                .child_text("rating")
                .and_then(|r| r.parse::<f32>().ok())
                .filter(|r| *r > 0.0),
            favorite: flag(e, "favorite"),
            hidden: flag(e, "hidden"),
            kidgame: flag(e, "kidgame"),
            playcount: number(e, "playcount").unwrap_or(0) as u32,
            lastplayed: e.child_text("lastplayed").and_then(|d| esde_datetime(&d)),
            playtime_s: number(e, "playtime").unwrap_or(0),
            altemulator: e.child_text("altemulator"),
            folderlink: e.child_text("folderlink"),
        });
    }
    Ok(Gamelist { alternative_emulator, entries })
}

fn flag(e: &Element, name: &str) -> bool {
    e.child_text(name).is_some_and(|v| v == "true")
}

fn number(e: &Element, name: &str) -> Option<u64> {
    e.child_text(name).and_then(|v| v.parse().ok())
}

pub fn normalize_rel_path(p: &str) -> String {
    let p = p.replace('\\', "/");
    p.strip_prefix("./").unwrap_or(&p).to_string()
}

/// `19901216T000000` → `1990-12-16`.
pub fn esde_date(s: &str) -> Option<String> {
    let d = s.get(0..8)?;
    if !d.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    Some(format!("{}-{}-{}", &d[0..4], &d[4..6], &d[6..8]))
}

/// `20261108T213000` (local time) → Unix seconds.
pub fn esde_datetime(s: &str) -> Option<i64> {
    let dt = NaiveDateTime::parse_from_str(s, "%Y%m%dT%H%M%S").ok()?;
    Some(dt.and_local_timezone(Local).earliest()?.timestamp())
}

/// `1` → (1,1), `1-4` → (1,4), `4` → (1,4), `2+` → (1,2).
pub fn parse_players(s: &str) -> Option<(u8, u8)> {
    let nums: Vec<u8> = s
        .split(|c: char| !c.is_ascii_digit())
        .filter_map(|n| n.parse().ok())
        .collect();
    let (min, max) = match nums.as_slice() {
        [] => return None,
        [n] => (1, *n),
        [a, b, ..] => (*a.min(b), *a.max(b)),
    };
    (max > 0).then_some((min.max(1), max))
}
```

- [ ] **Step 3: Tests**

Run: `cargo test -p gu-esde gamelist`
Expected: 2 tests PASS.

- [ ] **Step 4: Commit**

```bash
git add crates/gu-esde
git commit -m "feat(esde): gamelist reading"
```

---

### Task 8: `gu-esde` — réglages, collections, détection

**Files:**
- Modify: `crates/gu-esde/src/settings.rs`, `crates/gu-esde/src/collections.rs`, `crates/gu-esde/src/detect.rs`

- [ ] **Step 1: Tests de `settings.rs`**

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_three_settings() {
        let s = parse_settings(
            r#"<?xml version="1.0"?>
<bool name="ShowHiddenGames" value="false" />
<string name="CollectionSystemsCustom" value="En cours,Canapé,Pokémon" />
<string name="MediaDirectory" value="" />
<string name="ROMDirectory" value="D:\Games\roms" />"#,
        )
        .unwrap();
        assert_eq!(s.rom_directory.as_deref(), Some(r"D:\Games\roms"));
        assert_eq!(s.media_directory, None, "empty value means default");
        assert_eq!(s.custom_collections, vec!["En cours", "Canapé", "Pokémon"]);
    }
}
```

- [ ] **Step 2: Code de `settings.rs`**

```rust
//! `settings/es_settings.xml` (no root element).

use crate::xml::parse_document;
use crate::EsdeError;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct EsdeSettings {
    pub rom_directory: Option<String>,
    pub media_directory: Option<String>,
    /// Display order of custom collections.
    pub custom_collections: Vec<String>,
}

pub fn parse_settings(xml: &str) -> Result<EsdeSettings, EsdeError> {
    let mut out = EsdeSettings::default();
    for e in parse_document(xml).map_err(EsdeError::Xml)? {
        let (Some(name), Some(value)) = (e.attr("name"), e.attr("value")) else { continue };
        let value = value.trim();
        if value.is_empty() {
            continue;
        }
        match name {
            "ROMDirectory" => out.rom_directory = Some(value.to_string()),
            "MediaDirectory" => out.media_directory = Some(value.to_string()),
            "CollectionSystemsCustom" => {
                out.custom_collections = value
                    .split(',')
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .collect()
            }
            _ => {}
        }
    }
    Ok(out)
}
```

- [ ] **Step 3: Tests de `collections.rs`**

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_rompath_lines() {
        let c = parse_collection(
            "Canapé",
            "%ROMPATH%/switch/Mario Kart 8 Deluxe.nsp\r\n%ROMPATH%\\snes\\sub\\A.zip\n\nbroken\n",
        );
        assert_eq!(c.name, "Canapé");
        assert_eq!(
            c.games,
            vec![
                ("switch".to_string(), "Mario Kart 8 Deluxe.nsp".to_string()),
                ("snes".to_string(), "sub/A.zip".to_string()),
            ]
        );
    }

    #[test]
    fn reads_custom_cfg_files() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("custom-RPG.cfg"), "%ROMPATH%/snes/A.zip\n").unwrap();
        std::fs::write(dir.path().join("other.txt"), "x").unwrap();
        let (cols, warnings) = read_collections(dir.path());
        assert!(warnings.is_empty());
        assert_eq!(cols.len(), 1);
        assert_eq!(cols[0].name, "RPG");
    }
}
```

- [ ] **Step 4: Code de `collections.rs`**

```rust
//! `collections/custom-<name>.cfg`: one `%ROMPATH%/<system>/<file>` per line.

use std::path::Path;

#[derive(Debug, Clone, PartialEq)]
pub struct CustomCollection {
    pub name: String,
    /// `(system, path relative to the system folder)`
    pub games: Vec<(String, String)>,
}

pub fn parse_collection(name: &str, text: &str) -> CustomCollection {
    let games = text
        .lines()
        .filter_map(|line| {
            let line = line.trim().replace('\\', "/");
            let rest = line.strip_prefix("%ROMPATH%")?.trim_start_matches('/');
            let (system, path) = rest.split_once('/')?;
            (!system.is_empty() && !path.is_empty()).then(|| (system.to_string(), path.to_string()))
        })
        .collect();
    CustomCollection { name: name.to_string(), games }
}

/// All custom collections of a `collections` folder, plus warnings for unreadable files.
pub fn read_collections(dir: &Path) -> (Vec<CustomCollection>, Vec<String>) {
    let mut cols = Vec::new();
    let mut warnings = Vec::new();
    let Ok(rd) = std::fs::read_dir(dir) else { return (cols, warnings) };
    for entry in rd.flatten() {
        let file = entry.file_name().to_string_lossy().into_owned();
        let Some(name) = file.strip_prefix("custom-").and_then(|n| n.strip_suffix(".cfg")) else {
            continue;
        };
        match crate::read_to_string(&entry.path()) {
            Ok(text) => cols.push(parse_collection(name, &text)),
            Err(e) => warnings.push(e.to_string()),
        }
    }
    cols.sort_by(|a, b| a.name.cmp(&b.name));
    (cols, warnings)
}
```

- [ ] **Step 5: Tests de `detect.rs`**

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn finds_data_and_install_dirs() {
        let tmp = tempfile::tempdir().unwrap();
        let data = tmp.path().join("persist/ES-DE");
        fs::create_dir_all(data.join("gamelists")).unwrap();
        let app = tmp.path().join("apps/es-de/current");
        fs::create_dir_all(&app).unwrap();
        fs::write(app.join("ES-DE.exe"), "").unwrap();

        let missing = tmp.path().join("nope");
        let loc = detect(&[missing.clone(), data.clone()], &[missing, app.clone()]).unwrap();
        assert_eq!(loc.data_dir, data);
        assert_eq!(loc.install_dir, Some(app.clone()));
        assert_eq!(loc.systems_dir(), Some(app.join("resources/systems/windows")));
    }

    #[test]
    fn portable_install_is_parent_of_data() {
        let tmp = tempfile::tempdir().unwrap();
        let data = tmp.path().join("ES-DE");
        fs::create_dir_all(data.join("settings")).unwrap();
        fs::write(data.join("settings/es_settings.xml"), "").unwrap();
        fs::write(tmp.path().join("ES-DE.exe"), "").unwrap();
        let loc = detect(&[data], &[]).unwrap();
        assert_eq!(loc.install_dir.as_deref(), Some(tmp.path()));
    }

    #[test]
    fn nothing_found() {
        assert_eq!(detect(&[PathBuf::from("Z:/none")], &[]), None);
    }
}
```

- [ ] **Step 6: Code de `detect.rs`**

```rust
//! Locating ES-DE: its data folder (gamelists, settings…) and its install folder (`%ESPATH%`).

use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq)]
pub struct EsdeLocation {
    pub data_dir: PathBuf,
    /// Folder of `ES-DE.exe`, i.e. `%ESPATH%`.
    pub install_dir: Option<PathBuf>,
}

impl EsdeLocation {
    /// Bundled `es_systems.xml` and `es_find_rules.xml`.
    pub fn systems_dir(&self) -> Option<PathBuf> {
        self.install_dir
            .as_ref()
            .map(|d| d.join("resources").join("systems").join("windows"))
    }
}

/// Default places, in ES-DE's own order, then Scoop and the installers.
pub fn default_candidates(home: &Path) -> (Vec<PathBuf>, Vec<PathBuf>) {
    let data = vec![home.join("ES-DE"), home.join("scoop/persist/es-de/ES-DE")];
    let mut install = vec![home.join("scoop/apps/es-de/current")];
    if let Some(pf) = std::env::var_os("ProgramFiles") {
        install.push(PathBuf::from(pf).join("ES-DE"));
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        install.push(PathBuf::from(local).join("Programs").join("ES-DE"));
    }
    (data, install)
}

pub fn detect(data_candidates: &[PathBuf], install_candidates: &[PathBuf]) -> Option<EsdeLocation> {
    let data_dir = data_candidates
        .iter()
        .find(|d| d.join("settings").join("es_settings.xml").is_file() || d.join("gamelists").is_dir())?
        .clone();
    let has_exe = |d: &Path| d.join("ES-DE.exe").is_file();
    let install_dir = data_dir
        .parent()
        .filter(|p| has_exe(p))
        .map(Path::to_path_buf)
        .or_else(|| install_candidates.iter().find(|d| has_exe(d)).cloned());
    Some(EsdeLocation { data_dir, install_dir })
}
```

- [ ] **Step 7: Tests**

Run: `cargo test -p gu-esde`
Expected: tous PASS (17 tests).

- [ ] **Step 8: Commit**

```bash
git add crates/gu-esde
git commit -m "feat(esde): settings, custom collections and install detection"
```

---

### Task 9: `gu-esde` — parcours des ROMs et index des médias

**Files:**
- Modify: `crates/gu-esde/src/scan.rs`, `crates/gu-esde/src/media.rs`

- [ ] **Step 1: Tests de `scan.rs`**

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn scans_matching_files_folder_games_and_skips_hidden() {
        let tmp = tempfile::tempdir().unwrap();
        let d = tmp.path();
        fs::write(d.join("B.ZIP"), "").unwrap();
        fs::write(d.join("readme.txt"), "").unwrap();
        fs::write(d.join(".hidden.zip"), "").unwrap();
        fs::create_dir_all(d.join("sub")).unwrap();
        fs::write(d.join("sub/A.zip"), "").unwrap();
        fs::create_dir_all(d.join("_hidden")).unwrap();
        fs::write(d.join("_hidden/Old.zip"), "").unwrap();
        fs::create_dir_all(d.join("Game.ps3/PS3_GAME")).unwrap();
        fs::write(d.join("Game.ps3/PS3_GAME/inner.zip"), "").unwrap();

        let exts = vec![".zip".to_string(), ".ps3".to_string()];
        let skip: HashSet<String> = ["_hidden".to_string()].into();
        let roms = scan_system(d, &exts, &skip);
        let paths: Vec<_> = roms.iter().map(|r| (r.rel_path.as_str(), r.is_dir)).collect();
        assert_eq!(paths, vec![("B.ZIP", false), ("Game.ps3", true), ("sub/A.zip", false)]);
    }
}
```

- [ ] **Step 2: Code de `scan.rs`**

> Réalisé avec un quatrième paramètre `folder_games: &HashSet<String>` (dossiers `<folder>` du gamelist ayant un `<folderlink>`, émis comme jeux en dossier sans y descendre) : voir le commit `fix(esde): emit gamelist folder games that have a folderlink`. Le code ci-dessous est la version de départ.

```rust
//! Walking a system's ROM folder like ES-DE.

use std::collections::HashSet;
use std::path::Path;

#[derive(Debug, Clone, PartialEq)]
pub struct RomFile {
    /// Relative to the system folder, `/` separators.
    pub rel_path: String,
    /// A folder whose name has a system extension (`Game.ps3`).
    pub is_dir: bool,
}

/// `skip_folders`: lower-case relative paths of folders marked hidden in the gamelist.
pub fn scan_system(dir: &Path, extensions: &[String], skip_folders: &HashSet<String>) -> Vec<RomFile> {
    let mut out = Vec::new();
    walk(dir, "", extensions, skip_folders, &mut out);
    out.sort_by(|a, b| a.rel_path.cmp(&b.rel_path));
    out
}

fn walk(dir: &Path, prefix: &str, exts: &[String], skip: &HashSet<String>, out: &mut Vec<RomFile>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for entry in rd.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        let rel = if prefix.is_empty() { name.clone() } else { format!("{prefix}/{name}") };
        let path = entry.path();
        let matches = has_extension(&name, exts);
        if path.is_dir() {
            if matches {
                out.push(RomFile { rel_path: rel, is_dir: true });
            } else if !skip.contains(&rel.to_lowercase()) {
                walk(&path, &rel, exts, skip, out);
            }
        } else if matches {
            out.push(RomFile { rel_path: rel, is_dir: false });
        }
    }
}

fn has_extension(name: &str, exts: &[String]) -> bool {
    match name.rfind('.') {
        Some(i) if i > 0 => exts.iter().any(|e| e.eq_ignore_ascii_case(&name[i..])),
        _ => false,
    }
}
```

- [ ] **Step 3: Tests de `media.rs`**

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn finds_media_by_relative_stem() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        for f in [
            "snes/covers/ActRaiser (France).png",
            "snes/videos/ActRaiser (France).mp4",
            "snes/screenshots/sub/A.jpg",
            "ps3/covers/Demon's Souls.ps3.jpg",
        ] {
            let p = root.join(f);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, "").unwrap();
        }
        let snes = MediaIndex::build(root, "snes");
        let m = snes.lookup("ActRaiser (France).zip", false);
        assert_eq!(m.iter().map(|(k, _)| *k).collect::<Vec<_>>(), vec![MediaKind::Cover, MediaKind::Video]);
        assert_eq!(snes.lookup("sub/a.zip", false).len(), 1, "case-insensitive");
        let ps3 = MediaIndex::build(root, "ps3");
        assert_eq!(ps3.lookup("Demon's Souls.ps3", true).len(), 1, "folder games keep their extension");
        assert!(ps3.lookup("Demon's Souls.ps3", false).is_empty());
    }
}
```

- [ ] **Step 4: Code de `media.rs`**

```rust
//! Index of `downloaded_media/<system>/<kind>/…` built once per system.

use gu_core::MediaKind;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Default)]
pub struct MediaIndex {
    map: HashMap<(MediaKind, String), PathBuf>,
}

impl MediaIndex {
    pub fn build(media_root: &Path, system: &str) -> Self {
        let mut map = HashMap::new();
        for kind in MediaKind::ALL {
            let base = media_root.join(system).join(kind.esde_dir());
            index_dir(&base, "", kind, &mut map);
        }
        Self { map }
    }

    pub fn lookup(&self, rel_path: &str, is_dir: bool) -> Vec<(MediaKind, PathBuf)> {
        let key = media_key(rel_path, is_dir);
        MediaKind::ALL
            .into_iter()
            .filter_map(|k| self.map.get(&(k, key.clone())).map(|p| (k, p.clone())))
            .collect()
    }
}

fn index_dir(dir: &Path, prefix: &str, kind: MediaKind, map: &mut HashMap<(MediaKind, String), PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for entry in rd.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let rel = if prefix.is_empty() { name } else { format!("{prefix}/{name}") };
        let path = entry.path();
        if path.is_dir() {
            index_dir(&path, &rel, kind, map);
        } else {
            map.entry((kind, media_key(&rel, false))).or_insert(path);
        }
    }
}

/// Media name of a game: its relative path without the last extension, lower-case.
/// Folder games keep their extension (`Demon's Souls.ps3.jpg`).
pub fn media_key(rel_path: &str, is_dir: bool) -> String {
    let name_start = rel_path.rfind('/').map_or(0, |i| i + 1);
    let key = match rel_path.rfind('.') {
        Some(i) if !is_dir && i > name_start => &rel_path[..i],
        _ => rel_path,
    };
    key.to_lowercase()
}
```

- [ ] **Step 5: Tests**

Run: `cargo test -p gu-esde`
Expected: tous PASS (19 tests).

- [ ] **Step 6: Commit**

```bash
git add crates/gu-esde
git commit -m "feat(esde): ROM folder scan and media index"
```

---

### Task 10: `gu-pcgames` — format VDF de Steam

**Files:**
- Create: `crates/gu-pcgames/Cargo.toml`, `crates/gu-pcgames/src/lib.rs`, `crates/gu-pcgames/src/vdf.rs`

- [ ] **Step 1: `Cargo.toml`**

```toml
[package]
name = "gu-pcgames"
version.workspace = true
edition.workspace = true
license.workspace = true
publish.workspace = true

[dependencies]
serde.workspace = true
serde_json.workspace = true

[target.'cfg(windows)'.dependencies]
winreg.workspace = true

[dev-dependencies]
tempfile.workspace = true
```

- [ ] **Step 2: `lib.rs` (complété aux tâches 11 et 12)**

```rust
//! Installed PC games: Steam, Epic Games, Ubisoft Connect.

pub mod epic;
pub mod platform;
pub mod steam;
pub mod ubisoft;
pub mod vdf;

use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Store {
    Steam,
    Epic,
    Ubisoft,
}

impl Store {
    pub fn prefix(self) -> &'static str {
        match self {
            Store::Steam => "steam",
            Store::Epic => "epic",
            Store::Ubisoft => "ubisoft",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PcGame {
    pub store: Store,
    pub id: String,
    pub name: String,
    pub install_dir: Option<PathBuf>,
    pub launch_uri: String,
}

impl PcGame {
    /// Identity in the library: `steam:<appid>`, `epic:<app>`, `ubisoft:<id>`.
    pub fn key(&self) -> String {
        format!("{}:{}", self.store.prefix(), self.id)
    }
}
```

Créer `epic.rs`, `platform.rs`, `steam.rs`, `ubisoft.rs` avec une ligne de doc.

- [ ] **Step 3: Tests de `vdf.rs`**

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_libraryfolders() {
        let v = parse(
            r#"// comment
"libraryfolders"
{
	"0"
	{
		"path"		"C:\\Program Files (x86)\\Steam"
		"apps" { "228980" "1" }
	}
	"1" { "path" "D:\\SteamLibrary" }
}"#,
        )
        .unwrap();
        let lf = v.get("LibraryFolders").expect("keys are case-insensitive");
        assert_eq!(lf.entries().len(), 2);
        assert_eq!(lf.get("0").unwrap().get("path").unwrap().str(), Some(r"C:\Program Files (x86)\Steam"));
        assert_eq!(lf.get("1").unwrap().get("path").unwrap().str(), Some(r"D:\SteamLibrary"));
    }

    #[test]
    fn rejects_unbalanced_braces() {
        assert!(parse(r#""a" { "b" "c" "#).is_err());
        assert!(parse(r#""a" "b" }"#).is_err());
        assert!(parse(r#""a" "unterminated"#).is_err());
    }
}
```

- [ ] **Step 4: Code de `vdf.rs`**

```rust
//! Valve KeyValues text format (`.vdf`, `.acf`).

#[derive(Debug, Clone, PartialEq)]
pub enum Vdf {
    Str(String),
    Map(Vec<(String, Vdf)>),
}

impl Vdf {
    /// Case-insensitive child lookup, like Steam.
    pub fn get(&self, key: &str) -> Option<&Vdf> {
        match self {
            Vdf::Map(m) => m.iter().find(|(k, _)| k.eq_ignore_ascii_case(key)).map(|(_, v)| v),
            Vdf::Str(_) => None,
        }
    }

    pub fn str(&self) -> Option<&str> {
        match self {
            Vdf::Str(s) => Some(s),
            Vdf::Map(_) => None,
        }
    }

    pub fn entries(&self) -> &[(String, Vdf)] {
        match self {
            Vdf::Map(m) => m,
            Vdf::Str(_) => &[],
        }
    }
}

enum Tok {
    Str(String),
    Open,
    Close,
}

pub fn parse(s: &str) -> Result<Vdf, String> {
    let toks = tokenize(s)?;
    let mut i = 0;
    Ok(Vdf::Map(parse_map(&toks, &mut i, false)?))
}

fn tokenize(s: &str) -> Result<Vec<Tok>, String> {
    let mut out = Vec::new();
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '{' => out.push(Tok::Open),
            '}' => out.push(Tok::Close),
            '"' => {
                let mut v = String::new();
                loop {
                    match chars.next() {
                        None => return Err("unterminated string".into()),
                        Some('"') => break,
                        Some('\\') => match chars.next() {
                            Some('n') => v.push('\n'),
                            Some('t') => v.push('\t'),
                            Some(o) => v.push(o),
                            None => return Err("unterminated string".into()),
                        },
                        Some(o) => v.push(o),
                    }
                }
                out.push(Tok::Str(v));
            }
            '/' if chars.peek() == Some(&'/') => {
                for c in chars.by_ref() {
                    if c == '\n' {
                        break;
                    }
                }
            }
            c if c.is_whitespace() => {}
            c => {
                let mut v = String::from(c);
                while let Some(&n) = chars.peek() {
                    if n.is_whitespace() || n == '{' || n == '}' || n == '"' {
                        break;
                    }
                    v.push(n);
                    chars.next();
                }
                out.push(Tok::Str(v));
            }
        }
    }
    Ok(out)
}

fn parse_map(t: &[Tok], i: &mut usize, nested: bool) -> Result<Vec<(String, Vdf)>, String> {
    let mut m = Vec::new();
    loop {
        match t.get(*i) {
            None if nested => return Err("missing }".into()),
            None => return Ok(m),
            Some(Tok::Close) if nested => {
                *i += 1;
                return Ok(m);
            }
            Some(Tok::Close) => return Err("unexpected }".into()),
            Some(Tok::Open) => return Err("unexpected {".into()),
            Some(Tok::Str(k)) => {
                let key = k.clone();
                *i += 1;
                match t.get(*i) {
                    Some(Tok::Str(v)) => {
                        m.push((key, Vdf::Str(v.clone())));
                        *i += 1;
                    }
                    Some(Tok::Open) => {
                        *i += 1;
                        let sub = parse_map(t, i, true)?;
                        m.push((key, Vdf::Map(sub)));
                    }
                    _ => return Err(format!("missing value for {key}")),
                }
            }
        }
    }
}
```

- [ ] **Step 5: Tests**

Run: `cargo test -p gu-pcgames`
Expected: 2 tests PASS.

- [ ] **Step 6: Commit**

```bash
git add crates/gu-pcgames Cargo.lock
git commit -m "feat(pcgames): Valve KeyValues parser"
```

---

### Task 11: `gu-pcgames` — Steam

**Files:**
- Modify: `crates/gu-pcgames/src/steam.rs`

- [ ] **Step 1: Tests**

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn manifest(dir: &Path, appid: &str, name: &str, flags: u32) {
        fs::write(
            dir.join(format!("appmanifest_{appid}.acf")),
            format!(
                "\"AppState\"\n{{\n\t\"appid\"\t\t\"{appid}\"\n\t\"name\"\t\t\"{name}\"\n\t\"StateFlags\"\t\t\"{flags}\"\n\t\"installdir\"\t\t\"{name}\"\n}}\n"
            ),
        )
        .unwrap();
    }

    #[test]
    fn lists_installed_games_of_every_library() {
        let tmp = tempfile::tempdir().unwrap();
        let steam = tmp.path().join("Steam");
        let lib2 = tmp.path().join("SteamLibrary");
        fs::create_dir_all(steam.join("steamapps")).unwrap();
        fs::create_dir_all(lib2.join("steamapps")).unwrap();
        let lib2_vdf = lib2.to_string_lossy().replace('\\', "\\\\");
        fs::write(
            steam.join("steamapps/libraryfolders.vdf"),
            format!("\"libraryfolders\" {{ \"0\" {{ \"path\" \"{}\" }} \"1\" {{ \"path\" \"{lib2_vdf}\" }} }}",
                steam.to_string_lossy().replace('\\', "\\\\")),
        )
        .unwrap();
        manifest(&steam.join("steamapps"), "1145360", "Hades", 4);
        manifest(&lib2.join("steamapps"), "397540", "Borderlands 3", 1030);
        manifest(&lib2.join("steamapps"), "999", "Not finished", 1026 & !4);
        manifest(&steam.join("steamapps"), "228980", "Steamworks Common Redistributables", 4);
        manifest(&steam.join("steamapps"), "1493710", "Proton Experimental", 4);

        let mut games = steam_games(&steam);
        games.sort_by(|a, b| a.name.cmp(&b.name));
        let names: Vec<_> = games.iter().map(|g| g.name.as_str()).collect();
        assert_eq!(names, vec!["Borderlands 3", "Hades"]);
        assert_eq!(games[1].launch_uri, "steam://rungameid/1145360");
        assert_eq!(games[1].install_dir, Some(steam.join("steamapps/common/Hades")));
        assert_eq!(games[1].key(), "steam:1145360");
    }
}
```

- [ ] **Step 2: Code**

```rust
//! Steam: `libraryfolders.vdf` and `appmanifest_<appid>.acf`.

use crate::vdf::{self, Vdf};
use crate::{PcGame, Store};
use std::path::{Path, PathBuf};

/// Runtimes, redistributables and tools that are not games.
const EXCLUDED_APPIDS: &[&str] = &[
    "228980", "1070560", "1391110", "1628350", "1493710", "2180100", "2348590", "250820", "1826330",
];
const EXCLUDED_PREFIXES: &[&str] = &["Proton", "Steam Linux Runtime", "Steamworks"];
const STATE_FULLY_INSTALLED: u32 = 4;

pub fn library_dirs(steam_dir: &Path) -> Vec<PathBuf> {
    let mut dirs = vec![steam_dir.to_path_buf()];
    let file = steam_dir.join("steamapps").join("libraryfolders.vdf");
    if let Some(root) = std::fs::read_to_string(file).ok().and_then(|s| vdf::parse(&s).ok()) {
        if let Some(lf) = root.get("libraryfolders") {
            for (_, lib) in lf.entries() {
                if let Some(p) = lib.get("path").and_then(Vdf::str) {
                    let p = PathBuf::from(p);
                    if !dirs.iter().any(|d| same_dir(d, &p)) {
                        dirs.push(p);
                    }
                }
            }
        }
    }
    dirs
}

fn same_dir(a: &Path, b: &Path) -> bool {
    let norm = |p: &Path| p.to_string_lossy().replace('/', "\\").trim_end_matches('\\').to_lowercase();
    norm(a) == norm(b)
}

pub fn steam_games(steam_dir: &Path) -> Vec<PcGame> {
    let mut out: Vec<PcGame> = Vec::new();
    for lib in library_dirs(steam_dir) {
        let apps = lib.join("steamapps");
        let Ok(rd) = std::fs::read_dir(&apps) else { continue };
        for entry in rd.flatten() {
            let file = entry.file_name().to_string_lossy().into_owned();
            if !(file.starts_with("appmanifest_") && file.ends_with(".acf")) {
                continue;
            }
            let Some(game) = read_manifest(&entry.path(), &apps) else { continue };
            if !out.iter().any(|g| g.id == game.id) {
                out.push(game);
            }
        }
    }
    out
}

fn read_manifest(path: &Path, apps: &Path) -> Option<PcGame> {
    let root = vdf::parse(&std::fs::read_to_string(path).ok()?).ok()?;
    let app = root.get("AppState")?;
    let appid = app.get("appid")?.str()?.to_string();
    let name = app.get("name")?.str()?.to_string();
    let flags: u32 = app.get("StateFlags").and_then(Vdf::str).and_then(|f| f.parse().ok()).unwrap_or(0);
    if flags & STATE_FULLY_INSTALLED == 0
        || EXCLUDED_APPIDS.contains(&appid.as_str())
        || EXCLUDED_PREFIXES.iter().any(|p| name.starts_with(p))
    {
        return None;
    }
    let install_dir = app.get("installdir").and_then(Vdf::str).map(|d| apps.join("common").join(d));
    Some(PcGame {
        store: Store::Steam,
        launch_uri: format!("steam://rungameid/{appid}"),
        id: appid,
        name,
        install_dir,
    })
}
```

- [ ] **Step 3: Tests**

Run: `cargo test -p gu-pcgames steam`
Expected: 1 test PASS.

- [ ] **Step 4: Commit**

```bash
git add crates/gu-pcgames
git commit -m "feat(pcgames): Steam libraries and manifests"
```

---

### Task 12: `gu-pcgames` — Epic, Ubisoft, registre, détection globale

**Files:**
- Modify: `crates/gu-pcgames/src/epic.rs`, `crates/gu-pcgames/src/ubisoft.rs`, `crates/gu-pcgames/src/platform.rs`, `crates/gu-pcgames/src/lib.rs`

- [ ] **Step 1: Tests d'`epic.rs`**

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn reads_complete_game_manifests_only() {
        let tmp = tempfile::tempdir().unwrap();
        let d = tmp.path();
        fs::write(d.join("a.item"), r#"{"DisplayName":"Hades","AppName":"Min","InstallLocation":"D:\\Games\\Hades","AppCategories":["public","games","applications"],"MainGameAppName":"Min"}"#).unwrap();
        fs::write(d.join("b.item"), r#"{"DisplayName":"DLC","AppName":"Dlc1","AppCategories":["addons"],"MainGameAppName":"Min"}"#).unwrap();
        fs::write(d.join("c.item"), r#"{"DisplayName":"Half","AppName":"Half","bIsIncompleteInstall":true}"#).unwrap();
        fs::write(d.join("d.item"), "not json").unwrap();
        let games = epic_games(d);
        assert_eq!(games.len(), 1);
        assert_eq!(games[0].key(), "epic:Min");
        assert_eq!(games[0].launch_uri, "com.epicgames.launcher://apps/Min?action=launch&silent=true");
    }
}
```

- [ ] **Step 2: Code d'`epic.rs`**

```rust
//! Epic Games Launcher manifests (`*.item`, JSON).

use crate::{PcGame, Store};
use serde::Deserialize;
use std::path::{Path, PathBuf};

#[derive(Deserialize)]
struct EpicItem {
    #[serde(rename = "DisplayName")]
    display_name: String,
    #[serde(rename = "AppName")]
    app_name: String,
    #[serde(rename = "InstallLocation")]
    install_location: Option<String>,
    #[serde(rename = "AppCategories", default)]
    app_categories: Vec<String>,
    #[serde(rename = "bIsIncompleteInstall", default)]
    incomplete: bool,
    #[serde(rename = "MainGameAppName")]
    main_game_app_name: Option<String>,
}

pub fn epic_games(manifests_dir: &Path) -> Vec<PcGame> {
    let Ok(rd) = std::fs::read_dir(manifests_dir) else { return Vec::new() };
    let mut out = Vec::new();
    for entry in rd.flatten() {
        if entry.path().extension().and_then(|e| e.to_str()) != Some("item") {
            continue;
        }
        let Some(item) = std::fs::read_to_string(entry.path())
            .ok()
            .and_then(|s| serde_json::from_str::<EpicItem>(&s).ok())
        else {
            continue;
        };
        let is_game = item.app_categories.is_empty() || item.app_categories.iter().any(|c| c == "games");
        let is_main = item.main_game_app_name.as_deref().is_none_or(|m| m == item.app_name);
        if item.incomplete || !is_game || !is_main {
            continue;
        }
        out.push(PcGame {
            store: Store::Epic,
            launch_uri: format!("com.epicgames.launcher://apps/{}?action=launch&silent=true", item.app_name),
            install_dir: item.install_location.map(PathBuf::from),
            name: item.display_name,
            id: item.app_name,
        });
    }
    out
}
```

- [ ] **Step 3: Tests d'`ubisoft.rs`**

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_games_after_their_folder() {
        let tmp = tempfile::tempdir().unwrap();
        let anno = tmp.path().join("Anno 1800");
        std::fs::create_dir_all(&anno).unwrap();
        let with_slash = PathBuf::from(format!("{}/", anno.display()));
        let games = ubisoft_games(&[("4553".into(), with_slash), ("1".into(), tmp.path().join("gone"))]);
        assert_eq!(games.len(), 1, "missing folders are skipped");
        assert_eq!(games[0].name, "Anno 1800");
        assert_eq!(games[0].launch_uri, "uplay://launch/4553/0");
    }
}
```

- [ ] **Step 4: Code d'`ubisoft.rs`**

```rust
//! Ubisoft Connect installs (`HKLM\SOFTWARE\WOW6432Node\Ubisoft\Launcher\Installs`).

use crate::{PcGame, Store};
use std::path::PathBuf;

pub fn ubisoft_games(installs: &[(String, PathBuf)]) -> Vec<PcGame> {
    installs
        .iter()
        .filter(|(_, dir)| dir.is_dir())
        .filter_map(|(id, dir)| {
            let name = dir.components().next_back()?.as_os_str().to_string_lossy().into_owned();
            Some(PcGame {
                store: Store::Ubisoft,
                id: id.clone(),
                name,
                install_dir: Some(dir.clone()),
                launch_uri: format!("uplay://launch/{id}/0"),
            })
        })
        .collect()
}
```

- [ ] **Step 5: Code de `platform.rs`** (pas de test unitaire : lit le vrai registre ; vérifié à la tâche 23)

```rust
//! Windows registry and well-known folders.

use std::path::PathBuf;

#[cfg(windows)]
pub fn steam_dir() -> Option<PathBuf> {
    use winreg::{enums::HKEY_CURRENT_USER, RegKey};
    let key = RegKey::predef(HKEY_CURRENT_USER).open_subkey(r"Software\Valve\Steam").ok()?;
    let path: String = key.get_value("SteamPath").ok()?;
    Some(PathBuf::from(path))
}

#[cfg(windows)]
pub fn ubisoft_installs() -> Vec<(String, PathBuf)> {
    use winreg::{enums::HKEY_LOCAL_MACHINE, RegKey};
    let Ok(key) = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(r"SOFTWARE\WOW6432Node\Ubisoft\Launcher\Installs")
    else {
        return Vec::new();
    };
    key.enum_keys()
        .flatten()
        .filter_map(|id| {
            let dir: String = key.open_subkey(&id).ok()?.get_value("InstallDir").ok()?;
            Some((id, PathBuf::from(dir)))
        })
        .collect()
}

#[cfg(not(windows))]
pub fn steam_dir() -> Option<PathBuf> {
    None
}

#[cfg(not(windows))]
pub fn ubisoft_installs() -> Vec<(String, PathBuf)> {
    Vec::new()
}

pub fn epic_manifests_dir() -> PathBuf {
    let program_data = std::env::var_os("ProgramData").map_or_else(|| PathBuf::from(r"C:\ProgramData"), PathBuf::from);
    program_data.join(r"Epic\EpicGamesLauncher\Data\Manifests")
}
```

- [ ] **Step 6: Ajouter `detect_all` à `lib.rs`**

```rust
/// Which stores to read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PcSources {
    pub steam: bool,
    pub epic: bool,
    pub ubisoft: bool,
}

pub fn detect_all(sources: PcSources) -> Vec<PcGame> {
    let mut out = Vec::new();
    if sources.steam {
        if let Some(dir) = platform::steam_dir() {
            out.extend(steam::steam_games(&dir));
        }
    }
    if sources.epic {
        out.extend(epic::epic_games(&platform::epic_manifests_dir()));
    }
    if sources.ubisoft {
        out.extend(ubisoft::ubisoft_games(&platform::ubisoft_installs()));
    }
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out
}
```

- [ ] **Step 7: Tests et clippy**

Run: `cargo test -p gu-pcgames && cargo clippy -p gu-pcgames --all-targets -- -D warnings`
Expected: 4 tests PASS, aucun avertissement.

- [ ] **Step 8: Commit**

```bash
git add crates/gu-pcgames
git commit -m "feat(pcgames): Epic and Ubisoft detection, registry access"
```

---

### Task 13: `gu-library` — schéma et migrations

**Files:**
- Create: `crates/gu-library/Cargo.toml`, `crates/gu-library/migrations/0001_init.sql`, `crates/gu-library/src/lib.rs`

- [ ] **Step 1: `Cargo.toml`**

```toml
[package]
name = "gu-library"
version.workspace = true
edition.workspace = true
license.workspace = true
publish.workspace = true

[dependencies]
gu-core.workspace = true
chrono.workspace = true
rusqlite.workspace = true
serde.workspace = true
thiserror.workspace = true

[dev-dependencies]
tempfile.workspace = true
```

- [ ] **Step 2: `migrations/0001_init.sql`**

```sql
CREATE TABLE systems (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    full_name TEXT NOT NULL,
    manufacturer TEXT,
    year INTEGER,
    rom_dir TEXT NOT NULL,
    extensions TEXT NOT NULL,
    platform_ids TEXT NOT NULL,
    alt_emulator TEXT,
    sort_order INTEGER NOT NULL DEFAULT 0,
    hidden INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE games (
    id INTEGER PRIMARY KEY,
    system_id TEXT NOT NULL REFERENCES systems(id) ON DELETE CASCADE,
    path TEXT NOT NULL,
    is_dir INTEGER NOT NULL DEFAULT 0,
    name TEXT NOT NULL,
    sort_name TEXT NOT NULL,
    description TEXT,
    release_date TEXT,
    developer TEXT,
    publisher TEXT,
    genre TEXT,
    players_min INTEGER,
    players_max INTEGER,
    rating REAL,
    age_rating INTEGER,
    kid_friendly INTEGER NOT NULL DEFAULT 0,
    hidden INTEGER NOT NULL DEFAULT 0,
    source TEXT NOT NULL,
    launch_uri TEXT,
    alt_emulator TEXT,
    folderlink TEXT,
    added_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    UNIQUE (system_id, path)
);
CREATE INDEX games_system ON games(system_id);
CREATE INDEX games_sort_name ON games(sort_name);
CREATE INDEX games_rating ON games(rating);

CREATE TABLE game_user (
    game_id INTEGER PRIMARY KEY REFERENCES games(id) ON DELETE CASCADE,
    favorite INTEGER NOT NULL DEFAULT 0,
    play_count INTEGER NOT NULL DEFAULT 0,
    playtime_s INTEGER NOT NULL DEFAULT 0,
    last_played INTEGER,
    emulator_override TEXT,
    disc_choice TEXT
);

CREATE TABLE game_locks (
    game_id INTEGER NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    field TEXT NOT NULL,
    PRIMARY KEY (game_id, field)
);

CREATE TABLE media (
    game_id INTEGER NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    kind TEXT NOT NULL,
    path TEXT NOT NULL,
    width INTEGER,
    height INTEGER,
    mtime INTEGER,
    PRIMARY KEY (game_id, kind)
);

CREATE TABLE collections (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL UNIQUE,
    kind TEXT NOT NULL CHECK (kind IN ('custom', 'auto', 'filter')),
    rules_json TEXT,
    sort_order INTEGER NOT NULL DEFAULT 0,
    group_name TEXT
);

CREATE TABLE collection_games (
    collection_id INTEGER NOT NULL REFERENCES collections(id) ON DELETE CASCADE,
    game_id INTEGER NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    position INTEGER NOT NULL,
    PRIMARY KEY (collection_id, game_id)
);

CREATE TABLE play_sessions (
    id INTEGER PRIMARY KEY,
    game_id INTEGER NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    started_at INTEGER NOT NULL,
    ended_at INTEGER,
    exit_code INTEGER,
    emulator TEXT
);

CREATE TABLE scrape_state (
    game_id INTEGER NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    source TEXT NOT NULL,
    status TEXT NOT NULL,
    matched_by TEXT,
    last_try INTEGER,
    retry_after INTEGER,
    PRIMARY KEY (game_id, source)
);

CREATE VIRTUAL TABLE games_fts USING fts5(
    name, developer, publisher, genre, system,
    tokenize = 'unicode61 remove_diacritics 2'
);
```

- [ ] **Step 3: Tests de `lib.rs`**

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_schema_and_reopens() {
        let tmp = tempfile::tempdir().unwrap();
        let db = tmp.path().join("gameunite.db");
        {
            let lib = Library::open(&db).unwrap();
            assert_eq!(lib.schema_version().unwrap(), 1);
        }
        let lib = Library::open(&db).unwrap();
        assert_eq!(lib.schema_version().unwrap(), 1);
        let backups = std::fs::read_dir(tmp.path())
            .unwrap()
            .filter(|e| e.as_ref().unwrap().file_name().to_string_lossy().contains(".bak-"))
            .count();
        assert_eq!(backups, 0, "no backup when nothing migrates");
    }

    #[test]
    fn refuses_newer_database() {
        let tmp = tempfile::tempdir().unwrap();
        let db = tmp.path().join("gameunite.db");
        drop(Library::open(&db).unwrap());
        let conn = rusqlite::Connection::open(&db).unwrap();
        conn.pragma_update(None, "user_version", 99).unwrap();
        drop(conn);
        assert!(matches!(Library::open(&db), Err(LibraryError::TooNew(99))));
    }

    #[test]
    fn fts5_is_available() {
        let lib = Library::open_in_memory().unwrap();
        lib.conn.execute("INSERT INTO games_fts(rowid, name) VALUES (1, 'Pokémon Émeraude')", []).unwrap();
        let n: i64 = lib
            .conn
            .query_row("SELECT count(*) FROM games_fts WHERE games_fts MATCH 'emer*'", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 1, "diacritics are folded");
    }
}
```

- [ ] **Step 4: Code de `lib.rs`**

```rust
//! The GameUnite library: SQLite database, import and queries.

pub mod import;
pub mod query;
pub mod search;

pub use import::{ImportBatch, ImportCollection, ImportGame, ImportReport, ImportSystem, SeedUser};
pub use query::{CollectionRow, GameDetail, GameQuery, GameSummary, SortBy, SystemRow};

use rusqlite::Connection;
use std::path::{Path, PathBuf};

#[derive(Debug, thiserror::Error)]
pub enum LibraryError {
    #[error(transparent)]
    Sqlite(#[from] rusqlite::Error),
    #[error("the database was made by a newer GameUnite (schema {0})")]
    TooNew(i64),
}

pub type Result<T> = std::result::Result<T, LibraryError>;

const MIGRATIONS: &[&str] = &[include_str!("../migrations/0001_init.sql")];

pub struct Library {
    pub(crate) conn: Connection,
}

impl Library {
    pub fn open(path: &Path) -> Result<Self> {
        let existed = path.exists();
        let conn = Connection::open(path)?;
        Self::init(conn, existed.then(|| path.to_path_buf()))
    }

    pub fn open_in_memory() -> Result<Self> {
        Self::init(Connection::open_in_memory()?, None)
    }

    fn init(conn: Connection, backup_base: Option<PathBuf>) -> Result<Self> {
        conn.pragma_update_and_check(None, "journal_mode", "WAL", |r| r.get::<_, String>(0))?;
        conn.pragma_update(None, "foreign_keys", true)?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        let mut lib = Self { conn };
        lib.migrate(backup_base.as_deref())?;
        Ok(lib)
    }

    fn migrate(&mut self, backup_base: Option<&Path>) -> Result<()> {
        let current = self.schema_version()?;
        let target = MIGRATIONS.len() as i64;
        if current > target {
            return Err(LibraryError::TooNew(current));
        }
        if current == target {
            return Ok(());
        }
        if let (Some(base), true) = (backup_base, current > 0) {
            let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
            let bak = base.with_extension(format!("db.bak-{stamp}"));
            self.conn.execute("VACUUM INTO ?1", [bak.to_string_lossy().into_owned()])?;
        }
        for (i, sql) in MIGRATIONS.iter().enumerate().skip(current as usize) {
            let tx = self.conn.transaction()?;
            tx.execute_batch(sql)?;
            tx.pragma_update(None, "user_version", (i + 1) as i64)?;
            tx.commit()?;
        }
        Ok(())
    }

    pub fn schema_version(&self) -> Result<i64> {
        Ok(self.conn.pragma_query_value(None, "user_version", |r| r.get(0))?)
    }
}

/// Lower-case name used for sorting and letter jumps.
pub fn sort_name(name: &str) -> String {
    name.trim().to_lowercase()
}
```

Créer `import.rs`, `query.rs`, `search.rs` avec une ligne de doc, et dans `query.rs` des types vides provisoires pour que les réexports compilent :

```rust
//! Library queries.
pub struct CollectionRow;
pub struct GameDetail;
pub struct GameQuery;
pub struct GameSummary;
pub struct SortBy;
pub struct SystemRow;
```

et dans `import.rs` :

```rust
//! Import into the library.
pub struct ImportBatch;
pub struct ImportCollection;
pub struct ImportGame;
pub struct ImportReport;
pub struct ImportSystem;
pub struct SeedUser;
```

(remplacés aux tâches 14 et 15).

- [ ] **Step 5: Tests**

Run: `cargo test -p gu-library`
Expected: 3 tests PASS (la première compilation de SQLite prend une à deux minutes).

- [ ] **Step 6: Commit**

```bash
git add crates/gu-library Cargo.lock
git commit -m "feat(library): SQLite schema, migrations and backups"
```

---

### Task 14: `gu-library` — import

**Files:**
- Modify: `crates/gu-library/src/import.rs`

- [ ] **Step 1: Tests**

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::Library;

    fn system(id: &str, games: Vec<ImportGame>) -> ImportSystem {
        ImportSystem {
            info: SystemInfo {
                id: id.into(),
                name: id.into(),
                full_name: id.into(),
                manufacturer: None,
                year: None,
                rom_dir: PathBuf::from(format!("D:/roms/{id}")),
                extensions: vec![".zip".into()],
                platform_ids: vec![],
                sort_order: 0,
                hidden: false,
            },
            alt_emulator: None,
            games,
        }
    }

    fn game(path: &str, name: &str) -> ImportGame {
        ImportGame::new(path, name, "esde")
    }

    fn count(lib: &Library, sql: &str) -> i64 {
        lib.conn.query_row(sql, [], |r| r.get(0)).unwrap()
    }

    #[test]
    fn adds_updates_and_removes() {
        let mut lib = Library::open_in_memory().unwrap();
        let batch = ImportBatch {
            systems: vec![system("snes", vec![game("A.zip", "A"), game("B.zip", "B")])],
            collections: vec![],
        };
        let r = lib.apply_import(&batch, 100).unwrap();
        assert_eq!((r.added, r.updated, r.removed), (2, 0, 0));

        let mut a = game("A.zip", "A renamed");
        a.media = vec![(MediaKind::Cover, PathBuf::from("D:/m/A.png"))];
        let batch = ImportBatch { systems: vec![system("snes", vec![a])], collections: vec![] };
        let r = lib.apply_import(&batch, 200).unwrap();
        assert_eq!((r.added, r.updated, r.removed), (0, 1, 1));
        assert_eq!(count(&lib, "SELECT count(*) FROM games"), 1);
        assert_eq!(count(&lib, "SELECT count(*) FROM media"), 1);
        assert_eq!(count(&lib, "SELECT count(*) FROM games_fts WHERE games_fts MATCH 'renamed'"), 1);
    }

    #[test]
    fn seed_user_data_never_overwrites() {
        let mut lib = Library::open_in_memory().unwrap();
        let mut a = game("A.zip", "A");
        a.seed_user = Some(SeedUser { favorite: true, play_count: 2, ..SeedUser::default() });
        let batch = ImportBatch { systems: vec![system("snes", vec![a.clone()])], collections: vec![] };
        lib.apply_import(&batch, 1).unwrap();
        lib.conn.execute("UPDATE game_user SET favorite = 0", []).unwrap();
        lib.apply_import(&batch, 2).unwrap();
        assert_eq!(count(&lib, "SELECT favorite FROM game_user"), 0, "user choice kept");
    }

    #[test]
    fn locked_fields_are_kept() {
        let mut lib = Library::open_in_memory().unwrap();
        let batch = ImportBatch { systems: vec![system("snes", vec![game("A.zip", "A")])], collections: vec![] };
        lib.apply_import(&batch, 1).unwrap();
        lib.conn.execute("UPDATE games SET name = 'Mine', sort_name = 'mine'", []).unwrap();
        lib.conn.execute("INSERT INTO game_locks SELECT id, 'name' FROM games", []).unwrap();
        let mut g = game("A.zip", "From ES-DE");
        g.meta.genre = Some("RPG".into());
        lib.apply_import(&ImportBatch { systems: vec![system("snes", vec![g])], collections: vec![] }, 2).unwrap();
        let (name, genre): (String, String) = lib
            .conn
            .query_row("SELECT name, genre FROM games", [], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap();
        assert_eq!((name.as_str(), genre.as_str()), ("Mine", "RPG"));
    }

    #[test]
    fn renamed_file_keeps_user_data() {
        let mut lib = Library::open_in_memory().unwrap();
        let batch = ImportBatch { systems: vec![system("ps2", vec![game("GoW.iso", "GoW")])], collections: vec![] };
        lib.apply_import(&batch, 1).unwrap();
        lib.conn
            .execute("INSERT INTO game_user(game_id, favorite, playtime_s) SELECT id, 1, 500 FROM games", [])
            .unwrap();
        let batch = ImportBatch { systems: vec![system("ps2", vec![game("GoW.chd", "GoW")])], collections: vec![] };
        let r = lib.apply_import(&batch, 2).unwrap();
        assert_eq!((r.added, r.removed, r.reattached), (1, 1, 1));
        let (path, fav, time): (String, bool, i64) = lib
            .conn
            .query_row(
                "SELECT g.path, u.favorite, u.playtime_s FROM games g JOIN game_user u ON u.game_id = g.id",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .unwrap();
        assert_eq!((path.as_str(), fav, time), ("GoW.chd", true, 500));
    }

    #[test]
    fn collections_follow_the_batch() {
        let mut lib = Library::open_in_memory().unwrap();
        let col = |name: &str, games: &[(&str, &str)]| ImportCollection {
            name: name.into(),
            games: games.iter().map(|(s, p)| (s.to_string(), p.to_string())).collect(),
        };
        let batch = ImportBatch {
            systems: vec![system("snes", vec![game("A.zip", "A"), game("B.zip", "B")])],
            collections: vec![col("RPG", &[("snes", "B.zip"), ("snes", "Missing.zip"), ("snes", "A.zip")]), col("Old", &[])],
        };
        lib.apply_import(&batch, 1).unwrap();
        assert_eq!(count(&lib, "SELECT count(*) FROM collection_games"), 2, "missing games are skipped");
        let first: String = lib
            .conn
            .query_row(
                "SELECT g.path FROM collection_games cg JOIN games g ON g.id = cg.game_id ORDER BY cg.position LIMIT 1",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(first, "B.zip");

        let batch = ImportBatch { collections: vec![col("RPG", &[])], ..batch };
        lib.apply_import(&batch, 2).unwrap();
        assert_eq!(count(&lib, "SELECT count(*) FROM collections"), 1, "absent custom collections are removed");
    }

    #[test]
    fn systems_absent_from_batch_are_hidden() {
        let mut lib = Library::open_in_memory().unwrap();
        lib.apply_import(&ImportBatch { systems: vec![system("snes", vec![game("A.zip", "A")]), system("nes", vec![game("B.zip", "B")])], collections: vec![] }, 1).unwrap();
        lib.apply_import(&ImportBatch { systems: vec![system("snes", vec![game("A.zip", "A")])], collections: vec![] }, 2).unwrap();
        assert_eq!(count(&lib, "SELECT hidden FROM systems WHERE id = 'nes'"), 1);
    }
}
```

- [ ] **Step 2: Code (remplace le contenu provisoire, tests en bas)**

```rust
//! Import into the library. Never touches `game_user` rows that exist, nor locked fields.

use crate::{sort_name, Library, Result};
use gu_core::{GameMeta, MediaKind, SystemInfo};
use rusqlite::{params, OptionalExtension, Transaction};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

/// User data read from ES-DE, used only for games without GameUnite user data.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SeedUser {
    pub favorite: bool,
    pub play_count: u32,
    pub playtime_s: u64,
    pub last_played: Option<i64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ImportGame {
    /// Relative to the system folder (`/` separators), or `steam:<appid>`… for PC games.
    pub path: String,
    pub is_dir: bool,
    pub meta: GameMeta,
    /// `esde`, `steam`, `epic`, `ubisoft`
    pub source: String,
    pub launch_uri: Option<String>,
    pub alt_emulator: Option<String>,
    pub folderlink: Option<String>,
    pub media: Vec<(MediaKind, PathBuf)>,
    pub seed_user: Option<SeedUser>,
}

impl ImportGame {
    pub fn new(path: impl Into<String>, name: impl Into<String>, source: &str) -> Self {
        Self {
            path: path.into(),
            is_dir: false,
            meta: GameMeta::named(name),
            source: source.to_string(),
            launch_uri: None,
            alt_emulator: None,
            folderlink: None,
            media: Vec::new(),
            seed_user: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ImportSystem {
    pub info: SystemInfo,
    /// `<alternativeEmulator>` of the system's gamelist.
    pub alt_emulator: Option<String>,
    pub games: Vec<ImportGame>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ImportCollection {
    pub name: String,
    /// `(system, path)`, in display order.
    pub games: Vec<(String, String)>,
}

/// A full picture of the sources: systems absent from it are hidden, games absent from
/// an imported system are removed, custom collections absent from it are deleted.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ImportBatch {
    pub systems: Vec<ImportSystem>,
    pub collections: Vec<ImportCollection>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ImportReport {
    pub added: usize,
    pub updated: usize,
    pub removed: usize,
    pub reattached: usize,
}

const META_FIELDS: [&str; 11] = [
    "name", "description", "release_date", "developer", "publisher", "genre",
    "players_min", "players_max", "rating", "kid_friendly", "hidden",
];

fn update_sql() -> String {
    let locked = |f: &str| format!("EXISTS (SELECT 1 FROM game_locks WHERE game_id = ?1 AND field = '{f}')");
    let sets: Vec<String> = META_FIELDS
        .iter()
        .enumerate()
        .map(|(i, f)| format!("{f} = CASE WHEN {} THEN {f} ELSE ?{} END", locked(f), i + 2))
        .collect();
    format!(
        "UPDATE games SET {}, sort_name = CASE WHEN {} THEN sort_name ELSE ?13 END, \
         is_dir = ?14, source = ?15, launch_uri = ?16, alt_emulator = ?17, folderlink = ?18, updated_at = ?19 \
         WHERE id = ?1",
        sets.join(", "),
        locked("name")
    )
}

const INSERT_SQL: &str = "INSERT INTO games (system_id, path, name, description, release_date, developer, publisher, \
    genre, players_min, players_max, rating, kid_friendly, hidden, sort_name, is_dir, source, launch_uri, \
    alt_emulator, folderlink, added_at, updated_at) \
    VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?20)";

impl Library {
    pub fn apply_import(&mut self, batch: &ImportBatch, now: i64) -> Result<ImportReport> {
        let update = update_sql();
        let tx = self.conn.transaction()?;
        let mut report = ImportReport::default();
        let ids: HashSet<&str> = batch.systems.iter().map(|s| s.info.id.as_str()).collect();
        hide_absent_systems(&tx, &ids)?;
        for (order, sys) in batch.systems.iter().enumerate() {
            upsert_system(&tx, &sys.info, sys.alt_emulator.as_deref(), order as i64)?;
            let existing = existing_games(&tx, &sys.info.id)?;
            let mut seen = HashSet::new();
            let mut new_games: Vec<(i64, String)> = Vec::new();
            for g in &sys.games {
                let id = match existing.get(&g.path) {
                    Some(&id) => {
                        update_game(&tx, &update, id, g, now)?;
                        report.updated += 1;
                        id
                    }
                    None => {
                        let id = insert_game(&tx, &sys.info.id, g, now)?;
                        report.added += 1;
                        new_games.push((id, stem_key(&g.path)));
                        id
                    }
                };
                seen.insert(id);
                if let Some(seed) = &g.seed_user {
                    tx.execute(
                        "INSERT OR IGNORE INTO game_user (game_id, favorite, play_count, playtime_s, last_played) \
                         VALUES (?1, ?2, ?3, ?4, ?5)",
                        params![id, seed.favorite, seed.play_count, seed.playtime_s as i64, seed.last_played],
                    )?;
                }
                replace_media(&tx, id, &g.media)?;
            }
            for (path, &old_id) in &existing {
                if seen.contains(&old_id) {
                    continue;
                }
                let stem = stem_key(path);
                if let Some(pos) = new_games.iter().position(|(_, s)| *s == stem) {
                    let (new_id, _) = new_games.remove(pos);
                    reattach(&tx, old_id, new_id)?;
                    report.reattached += 1;
                }
                tx.execute("DELETE FROM games WHERE id = ?1", [old_id])?;
                report.removed += 1;
            }
        }
        sync_collections(&tx, &batch.collections)?;
        rebuild_fts(&tx)?;
        tx.commit()?;
        Ok(report)
    }
}

fn hide_absent_systems(tx: &Transaction, keep: &HashSet<&str>) -> Result<()> {
    let all: Vec<String> = tx
        .prepare("SELECT id FROM systems")?
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for id in all.iter().filter(|id| !keep.contains(id.as_str())) {
        tx.execute("UPDATE systems SET hidden = 1 WHERE id = ?1", [id])?;
    }
    Ok(())
}

fn upsert_system(tx: &Transaction, s: &SystemInfo, alt: Option<&str>, order: i64) -> Result<()> {
    tx.execute(
        "INSERT INTO systems (id, name, full_name, manufacturer, year, rom_dir, extensions, platform_ids, \
         alt_emulator, sort_order, hidden) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, 0) \
         ON CONFLICT(id) DO UPDATE SET name = excluded.name, full_name = excluded.full_name, \
         manufacturer = excluded.manufacturer, year = excluded.year, rom_dir = excluded.rom_dir, \
         extensions = excluded.extensions, platform_ids = excluded.platform_ids, \
         alt_emulator = excluded.alt_emulator, sort_order = excluded.sort_order, hidden = 0",
        params![
            s.id,
            s.name,
            s.full_name,
            s.manufacturer,
            s.year,
            s.rom_dir.to_string_lossy().into_owned(),
            s.extensions.join(" "),
            s.platform_ids.join(","),
            alt,
            order
        ],
    )?;
    Ok(())
}

fn existing_games(tx: &Transaction, system: &str) -> Result<HashMap<String, i64>> {
    let mut stmt = tx.prepare("SELECT path, id FROM games WHERE system_id = ?1")?;
    let rows = stmt.query_map([system], |r| Ok((r.get(0)?, r.get(1)?)))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

fn insert_game(tx: &Transaction, system: &str, g: &ImportGame, now: i64) -> Result<i64> {
    let m = &g.meta;
    tx.execute(
        INSERT_SQL,
        params![
            system, g.path, m.name, m.description, m.release_date, m.developer, m.publisher, m.genre,
            m.players_min, m.players_max, m.rating, m.kid_friendly, m.hidden, sort_name(&m.name),
            g.is_dir, g.source, g.launch_uri, g.alt_emulator, g.folderlink, now
        ],
    )?;
    Ok(tx.last_insert_rowid())
}

fn update_game(tx: &Transaction, sql: &str, id: i64, g: &ImportGame, now: i64) -> Result<()> {
    let m = &g.meta;
    tx.execute(
        sql,
        params![
            id, m.name, m.description, m.release_date, m.developer, m.publisher, m.genre,
            m.players_min, m.players_max, m.rating, m.kid_friendly, m.hidden, sort_name(&m.name),
            g.is_dir, g.source, g.launch_uri, g.alt_emulator, g.folderlink, now
        ],
    )?;
    Ok(())
}

fn replace_media(tx: &Transaction, id: i64, media: &[(MediaKind, PathBuf)]) -> Result<()> {
    tx.execute("DELETE FROM media WHERE game_id = ?1", [id])?;
    let mut stmt = tx.prepare_cached("INSERT OR REPLACE INTO media (game_id, kind, path) VALUES (?1, ?2, ?3)")?;
    for (kind, path) in media {
        stmt.execute(params![id, kind.as_str(), path.to_string_lossy().into_owned()])?;
    }
    Ok(())
}

/// Moves GameUnite's own data from a vanished game to its renamed file.
fn reattach(tx: &Transaction, old: i64, new: i64) -> Result<()> {
    tx.execute("DELETE FROM game_user WHERE game_id = ?1", [new])?;
    tx.execute("UPDATE game_user SET game_id = ?2 WHERE game_id = ?1", [old, new])?;
    tx.execute("UPDATE OR IGNORE collection_games SET game_id = ?2 WHERE game_id = ?1", [old, new])?;
    tx.execute("UPDATE play_sessions SET game_id = ?2 WHERE game_id = ?1", [old, new])?;
    tx.execute("UPDATE OR IGNORE game_locks SET game_id = ?2 WHERE game_id = ?1", [old, new])?;
    Ok(())
}

fn stem_key(path: &str) -> String {
    Path::new(path)
        .file_stem()
        .map(|s| s.to_string_lossy().to_lowercase())
        .unwrap_or_default()
}

fn sync_collections(tx: &Transaction, cols: &[ImportCollection]) -> Result<()> {
    let names: HashSet<&str> = cols.iter().map(|c| c.name.as_str()).collect();
    let existing: Vec<(i64, String)> = tx
        .prepare("SELECT id, name FROM collections WHERE kind = 'custom'")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (id, name) in existing {
        if !names.contains(name.as_str()) {
            tx.execute("DELETE FROM collections WHERE id = ?1", [id])?;
        }
    }
    let mut find = tx.prepare_cached("SELECT id FROM games WHERE system_id = ?1 AND path = ?2")?;
    let mut add = tx.prepare_cached(
        "INSERT OR IGNORE INTO collection_games (collection_id, game_id, position) VALUES (?1, ?2, ?3)",
    )?;
    for (order, c) in cols.iter().enumerate() {
        let id: i64 = tx.query_row(
            "INSERT INTO collections (name, kind, sort_order) VALUES (?1, 'custom', ?2) \
             ON CONFLICT(name) DO UPDATE SET sort_order = excluded.sort_order RETURNING id",
            params![c.name, order as i64],
            |r| r.get(0),
        )?;
        tx.execute("DELETE FROM collection_games WHERE collection_id = ?1", [id])?;
        for (pos, (system, path)) in c.games.iter().enumerate() {
            if let Some(game) = find.query_row(params![system, path], |r| r.get::<_, i64>(0)).optional()? {
                add.execute(params![id, game, pos as i64])?;
            }
        }
    }
    Ok(())
}

fn rebuild_fts(tx: &Transaction) -> Result<()> {
    tx.execute_batch(
        "DELETE FROM games_fts;
         INSERT INTO games_fts (rowid, name, developer, publisher, genre, system)
         SELECT g.id, g.name, COALESCE(g.developer, ''), COALESCE(g.publisher, ''), COALESCE(g.genre, ''),
                s.name || ' ' || s.full_name
         FROM games g JOIN systems s ON s.id = g.system_id;",
    )?;
    Ok(())
}
```

Note : `prepare_cached` renvoie un `CachedStatement` qui emprunte `tx` ; c'est compatible avec les `tx.execute` / `tx.query_row` suivants (emprunts partagés).

- [ ] **Step 3: Tests**

Run: `cargo test -p gu-library`
Expected: 9 tests PASS.

- [ ] **Step 4: Commit**

```bash
git add crates/gu-library
git commit -m "feat(library): import with user data preservation, locks, renames and collections"
```

---

### Task 15: `gu-library` — requêtes

**Files:**
- Modify: `crates/gu-library/src/query.rs`

- [ ] **Step 1: Tests**

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ImportBatch, ImportCollection, ImportGame, ImportSystem, Library, SeedUser};
    use gu_core::{MediaKind, SystemInfo};

    fn lib() -> Library {
        let mut lib = Library::open_in_memory().unwrap();
        let info = |id: &str, order| SystemInfo {
            id: id.into(),
            name: id.to_uppercase(),
            full_name: id.into(),
            manufacturer: Some("Nintendo".into()),
            year: Some(1990),
            rom_dir: PathBuf::from("D:/roms"),
            extensions: vec![".zip".into()],
            platform_ids: vec![],
            sort_order: order,
            hidden: false,
        };
        let mut a = ImportGame::new("Zelda.zip", "Zelda", "esde");
        a.meta.rating = Some(0.9);
        a.meta.release_date = Some("1992-11-21".into());
        a.meta.players_max = Some(1);
        a.meta.genre = Some("Action / Aventure".into());
        a.media = vec![(MediaKind::Cover, PathBuf::from("D:/m/zelda.png"))];
        a.seed_user = Some(SeedUser { favorite: true, play_count: 4, playtime_s: 7200, last_played: Some(50) });
        let mut b = ImportGame::new("Bomberman.zip", "Bomberman", "esde");
        b.meta.rating = Some(0.7);
        b.meta.players_max = Some(4);
        let mut c = ImportGame::new("Hidden.zip", "Hidden", "esde");
        c.meta.hidden = true;
        let d = ImportGame::new("Mario.zip", "Mario 64", "esde");
        lib.apply_import(
            &ImportBatch {
                systems: vec![
                    ImportSystem { info: info("snes", 0), alt_emulator: Some("Snes9x 2010".into()), games: vec![a, b, c] },
                    ImportSystem { info: info("n64", 1), alt_emulator: None, games: vec![d] },
                ],
                collections: vec![ImportCollection {
                    name: "Canapé".into(),
                    games: vec![("snes".into(), "Bomberman.zip".into()), ("n64".into(), "Mario.zip".into())],
                }],
            },
            1,
        )
        .unwrap();
        lib
    }

    fn names(v: &[GameSummary]) -> Vec<&str> {
        v.iter().map(|g| g.name.as_str()).collect()
    }

    #[test]
    fn lists_with_filters_and_sorts() {
        let lib = lib();
        let all = lib.list_games(&GameQuery::default()).unwrap();
        assert_eq!(names(&all), vec!["Bomberman", "Mario 64", "Zelda"], "hidden excluded, by name");
        let snes = lib.list_games(&GameQuery { system: Some("snes".into()), sort: SortBy::RatingDesc, ..GameQuery::default() }).unwrap();
        assert_eq!(names(&snes), vec!["Zelda", "Bomberman"]);
        let fav = lib.list_games(&GameQuery { favorites_only: true, ..GameQuery::default() }).unwrap();
        assert_eq!(names(&fav), vec!["Zelda"]);
        assert_eq!(fav[0].year, Some(1992));
        assert_eq!(fav[0].cover, Some(PathBuf::from("D:/m/zelda.png")));
        assert_eq!(fav[0].playtime_s, 7200);
        let multi = lib.list_games(&GameQuery { min_players: Some(3), ..GameQuery::default() }).unwrap();
        assert_eq!(names(&multi), vec!["Bomberman"]);
        let never = lib.list_games(&GameQuery { never_played: true, ..GameQuery::default() }).unwrap();
        assert_eq!(names(&never), vec!["Bomberman", "Mario 64"]);
        let recent = lib.list_games(&GameQuery { played_only: true, sort: SortBy::LastPlayedDesc, ..GameQuery::default() }).unwrap();
        assert_eq!(names(&recent), vec!["Zelda"]);
        let paged = lib.list_games(&GameQuery { offset: 1, limit: 1, ..GameQuery::default() }).unwrap();
        assert_eq!(names(&paged), vec!["Mario 64"]);
        assert_eq!(lib.count_games(&GameQuery::default()).unwrap(), 3);
    }

    #[test]
    fn collection_keeps_its_order() {
        let lib = lib();
        let cols = lib.collections().unwrap();
        assert_eq!(cols.len(), 1);
        assert_eq!(cols[0].game_count, 2);
        let q = GameQuery { collection: Some(cols[0].id), sort: SortBy::Position, ..GameQuery::default() };
        assert_eq!(names(&lib.list_games(&q).unwrap()), vec!["Bomberman", "Mario 64"]);
    }

    #[test]
    fn detail_systems_alt_and_favorite() {
        let mut lib = lib();
        let id = lib.game_id("snes", "Zelda.zip").unwrap().unwrap();
        let d = lib.game(id).unwrap().unwrap();
        assert_eq!(d.path, "Zelda.zip");
        assert_eq!(d.release_date.as_deref(), Some("1992-11-21"));
        assert_eq!(d.media.len(), 1);
        assert_eq!(lib.alt_emulators("snes", "Zelda.zip").unwrap(), (Some("Snes9x 2010".into()), None));

        let systems = lib.systems().unwrap();
        assert_eq!(systems.iter().map(|s| (s.info.id.as_str(), s.game_count)).collect::<Vec<_>>(), vec![("snes", 2), ("n64", 1)]);

        assert!(!lib.toggle_favorite(id).unwrap());
        assert!(lib.toggle_favorite(id).unwrap());
        let bomber = lib.game_id("snes", "Bomberman.zip").unwrap().unwrap();
        assert!(lib.toggle_favorite(bomber).unwrap(), "a game without user row becomes favorite");
        assert!(lib.game(999).unwrap().is_none());
    }
}
```

- [ ] **Step 2: Code (remplace les types provisoires, tests en bas)**

```rust
//! Library queries.

use crate::{Library, Result};
use gu_core::{GameId, MediaKind, SystemInfo};
use rusqlite::types::Value;
use rusqlite::{params, params_from_iter, OptionalExtension, Row};
use serde::Serialize;
use std::path::PathBuf;

/// What a list or a row needs to show a game.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct GameSummary {
    pub id: GameId,
    pub system_id: String,
    pub name: String,
    pub year: Option<i32>,
    pub genre: Option<String>,
    pub rating: Option<f64>,
    pub players_max: Option<i64>,
    pub favorite: bool,
    pub last_played: Option<i64>,
    pub playtime_s: i64,
    pub play_count: i64,
    pub cover: Option<PathBuf>,
    pub fanart: Option<PathBuf>,
    pub screenshot: Option<PathBuf>,
    pub marquee: Option<PathBuf>,
    pub video: Option<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct GameDetail {
    pub summary: GameSummary,
    pub path: String,
    pub is_dir: bool,
    pub description: Option<String>,
    pub release_date: Option<String>,
    pub developer: Option<String>,
    pub publisher: Option<String>,
    pub players_min: Option<i64>,
    pub launch_uri: Option<String>,
    pub alt_emulator: Option<String>,
    pub folderlink: Option<String>,
    pub media: Vec<(MediaKind, PathBuf)>,
    pub collections: Vec<(i64, String)>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub enum SortBy {
    #[default]
    Name,
    RatingDesc,
    ReleaseDesc,
    LastPlayedDesc,
    PlaytimeDesc,
    PlayCountDesc,
    AddedDesc,
    /// Order inside a collection (falls back to name without a collection).
    Position,
    Random,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GameQuery {
    pub system: Option<String>,
    pub collection: Option<i64>,
    pub favorites_only: bool,
    pub never_played: bool,
    pub played_only: bool,
    pub min_rating: Option<f32>,
    pub min_players: Option<u8>,
    pub genre: Option<String>,
    pub include_hidden: bool,
    pub sort: SortBy,
    pub offset: u32,
    pub limit: u32,
}

impl Default for GameQuery {
    fn default() -> Self {
        Self {
            system: None,
            collection: None,
            favorites_only: false,
            never_played: false,
            played_only: false,
            min_rating: None,
            min_players: None,
            genre: None,
            include_hidden: false,
            sort: SortBy::Name,
            offset: 0,
            limit: 100,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SystemRow {
    pub info: SystemInfo,
    pub alt_emulator: Option<String>,
    pub game_count: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CollectionRow {
    pub id: i64,
    pub name: String,
    pub kind: String,
    pub group_name: Option<String>,
    pub game_count: i64,
}

pub(crate) const SUMMARY_SELECT: &str = "SELECT g.id, g.system_id, g.name, \
    CAST(substr(g.release_date, 1, 4) AS INTEGER), g.genre, g.rating, g.players_max, \
    COALESCE(u.favorite, 0), u.last_played, COALESCE(u.playtime_s, 0), COALESCE(u.play_count, 0), \
    (SELECT path FROM media m WHERE m.game_id = g.id AND m.kind = 'cover'), \
    (SELECT path FROM media m WHERE m.game_id = g.id AND m.kind = 'fanart'), \
    (SELECT path FROM media m WHERE m.game_id = g.id AND m.kind = 'screenshot'), \
    (SELECT path FROM media m WHERE m.game_id = g.id AND m.kind = 'marquee'), \
    (SELECT path FROM media m WHERE m.game_id = g.id AND m.kind = 'video') \
    FROM games g LEFT JOIN game_user u ON u.game_id = g.id";

pub(crate) fn summary_from_row(r: &Row) -> rusqlite::Result<GameSummary> {
    let path = |i: usize| -> rusqlite::Result<Option<PathBuf>> { Ok(r.get::<_, Option<String>>(i)?.map(PathBuf::from)) };
    Ok(GameSummary {
        id: r.get(0)?,
        system_id: r.get(1)?,
        name: r.get(2)?,
        year: r.get::<_, Option<i32>>(3)?.filter(|y| *y > 0),
        genre: r.get(4)?,
        rating: r.get(5)?,
        players_max: r.get(6)?,
        favorite: r.get(7)?,
        last_played: r.get(8)?,
        playtime_s: r.get(9)?,
        play_count: r.get(10)?,
        cover: path(11)?,
        fanart: path(12)?,
        screenshot: path(13)?,
        marquee: path(14)?,
        video: path(15)?,
    })
}

impl SortBy {
    fn order_sql(self, has_collection: bool) -> &'static str {
        match self {
            SortBy::Name => "g.sort_name",
            SortBy::RatingDesc => "g.rating IS NULL, g.rating DESC, g.sort_name",
            SortBy::ReleaseDesc => "g.release_date IS NULL, g.release_date DESC, g.sort_name",
            SortBy::LastPlayedDesc => "u.last_played IS NULL, u.last_played DESC, g.sort_name",
            SortBy::PlaytimeDesc => "COALESCE(u.playtime_s, 0) DESC, g.sort_name",
            SortBy::PlayCountDesc => "COALESCE(u.play_count, 0) DESC, g.sort_name",
            SortBy::AddedDesc => "g.added_at DESC, g.sort_name",
            SortBy::Position if has_collection => "cg.position",
            SortBy::Position => "g.sort_name",
            SortBy::Random => "random()",
        }
    }
}

impl GameQuery {
    /// `(join, where, params)` in placeholder order.
    fn filter_sql(&self) -> (String, String, Vec<Value>) {
        let mut join = String::new();
        let mut conds: Vec<&str> = vec!["1 = 1"];
        let mut params = Vec::new();
        if let Some(c) = self.collection {
            join.push_str(" JOIN collection_games cg ON cg.game_id = g.id AND cg.collection_id = ?");
            params.push(Value::Integer(c));
        }
        if !self.include_hidden {
            conds.push("g.hidden = 0");
            conds.push("g.system_id IN (SELECT id FROM systems WHERE hidden = 0)");
        }
        if let Some(s) = &self.system {
            conds.push("g.system_id = ?");
            params.push(Value::Text(s.clone()));
        }
        if self.favorites_only {
            conds.push("COALESCE(u.favorite, 0) = 1");
        }
        if self.never_played {
            conds.push("COALESCE(u.play_count, 0) = 0");
        }
        if self.played_only {
            conds.push("u.last_played IS NOT NULL");
        }
        if let Some(r) = self.min_rating {
            conds.push("g.rating >= ?");
            params.push(Value::Real(r as f64));
        }
        if let Some(p) = self.min_players {
            conds.push("g.players_max >= ?");
            params.push(Value::Integer(p as i64));
        }
        if let Some(g) = &self.genre {
            conds.push("g.genre LIKE ?");
            params.push(Value::Text(format!("%{g}%")));
        }
        (join, conds.join(" AND "), params)
    }
}

impl Library {
    pub fn list_games(&self, q: &GameQuery) -> Result<Vec<GameSummary>> {
        let (join, cond, mut params) = q.filter_sql();
        let sql = format!(
            "{SUMMARY_SELECT}{join} WHERE {cond} ORDER BY {} LIMIT ? OFFSET ?",
            q.sort.order_sql(q.collection.is_some())
        );
        params.push(Value::Integer(q.limit as i64));
        params.push(Value::Integer(q.offset as i64));
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map(params_from_iter(params), summary_from_row)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn count_games(&self, q: &GameQuery) -> Result<i64> {
        let (join, cond, params) = q.filter_sql();
        let sql = format!("SELECT COUNT(*) FROM games g LEFT JOIN game_user u ON u.game_id = g.id{join} WHERE {cond}");
        Ok(self.conn.query_row(&sql, params_from_iter(params), |r| r.get(0))?)
    }

    pub fn summary(&self, id: GameId) -> Result<Option<GameSummary>> {
        let sql = format!("{SUMMARY_SELECT} WHERE g.id = ?1");
        Ok(self.conn.query_row(&sql, [id], summary_from_row).optional()?)
    }

    pub fn game_id(&self, system: &str, path: &str) -> Result<Option<GameId>> {
        Ok(self
            .conn
            .query_row("SELECT id FROM games WHERE system_id = ?1 AND path = ?2", [system, path], |r| r.get(0))
            .optional()?)
    }

    pub fn game(&self, id: GameId) -> Result<Option<GameDetail>> {
        let Some(summary) = self.summary(id)? else { return Ok(None) };
        let mut detail = self.conn.query_row(
            "SELECT path, is_dir, description, release_date, developer, publisher, players_min, launch_uri, \
             alt_emulator, folderlink FROM games WHERE id = ?1",
            [id],
            |r| {
                Ok(GameDetail {
                    summary: summary.clone(),
                    path: r.get(0)?,
                    is_dir: r.get(1)?,
                    description: r.get(2)?,
                    release_date: r.get(3)?,
                    developer: r.get(4)?,
                    publisher: r.get(5)?,
                    players_min: r.get(6)?,
                    launch_uri: r.get(7)?,
                    alt_emulator: r.get(8)?,
                    folderlink: r.get(9)?,
                    media: Vec::new(),
                    collections: Vec::new(),
                })
            },
        )?;
        let mut stmt = self.conn.prepare("SELECT kind, path FROM media WHERE game_id = ?1")?;
        detail.media = stmt
            .query_map([id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
            .filter_map(|row| row.ok())
            .filter_map(|(k, p)| Some((MediaKind::parse(&k)?, PathBuf::from(p))))
            .collect();
        let mut stmt = self.conn.prepare(
            "SELECT c.id, c.name FROM collection_games cg JOIN collections c ON c.id = cg.collection_id \
             WHERE cg.game_id = ?1 ORDER BY c.sort_order",
        )?;
        detail.collections = stmt
            .query_map([id], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(Some(detail))
    }

    /// `(system <alternativeEmulator>, game <altemulator>)` as read from ES-DE.
    pub fn alt_emulators(&self, system: &str, path: &str) -> Result<(Option<String>, Option<String>)> {
        let sys: Option<String> = self
            .conn
            .query_row("SELECT alt_emulator FROM systems WHERE id = ?1", [system], |r| r.get(0))
            .optional()?
            .flatten();
        let game: Option<String> = self
            .conn
            .query_row(
                "SELECT alt_emulator FROM games WHERE system_id = ?1 AND path = ?2",
                [system, path],
                |r| r.get(0),
            )
            .optional()?
            .flatten();
        Ok((sys, game))
    }

    pub fn systems(&self) -> Result<Vec<SystemRow>> {
        let mut stmt = self.conn.prepare(
            "SELECT s.id, s.name, s.full_name, s.manufacturer, s.year, s.rom_dir, s.extensions, s.platform_ids, \
             s.sort_order, s.alt_emulator, \
             (SELECT COUNT(*) FROM games g WHERE g.system_id = s.id AND g.hidden = 0) \
             FROM systems s WHERE s.hidden = 0 ORDER BY s.sort_order",
        )?;
        let rows = stmt.query_map([], |r| {
            let split = |s: String, sep: char| -> Vec<String> {
                s.split(sep).filter(|x| !x.is_empty()).map(str::to_string).collect()
            };
            Ok(SystemRow {
                info: SystemInfo {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    full_name: r.get(2)?,
                    manufacturer: r.get(3)?,
                    year: r.get(4)?,
                    rom_dir: PathBuf::from(r.get::<_, String>(5)?),
                    extensions: split(r.get(6)?, ' '),
                    platform_ids: split(r.get(7)?, ','),
                    sort_order: r.get(8)?,
                    hidden: false,
                },
                alt_emulator: r.get(9)?,
                game_count: r.get(10)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn collections(&self) -> Result<Vec<CollectionRow>> {
        let mut stmt = self.conn.prepare(
            "SELECT c.id, c.name, c.kind, c.group_name, \
             (SELECT COUNT(*) FROM collection_games cg JOIN games g ON g.id = cg.game_id \
              WHERE cg.collection_id = c.id AND g.hidden = 0) \
             FROM collections c ORDER BY c.sort_order, c.name",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(CollectionRow { id: r.get(0)?, name: r.get(1)?, kind: r.get(2)?, group_name: r.get(3)?, game_count: r.get(4)? })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Returns the new favorite state.
    pub fn toggle_favorite(&mut self, id: GameId) -> Result<bool> {
        Ok(self.conn.query_row(
            "INSERT INTO game_user (game_id, favorite) VALUES (?1, 1) \
             ON CONFLICT(game_id) DO UPDATE SET favorite = 1 - favorite RETURNING favorite",
            params![id],
            |r| r.get(0),
        )?)
    }
}
```

- [ ] **Step 3: Tests**

Run: `cargo test -p gu-library`
Expected: 12 tests PASS.

- [ ] **Step 4: Commit**

```bash
git add crates/gu-library
git commit -m "feat(library): game lists, details, systems, collections, favorites"
```

---

### Task 16: `gu-library` — recherche et « Dans le même esprit »

**Files:**
- Modify: `crates/gu-library/src/search.rs`

- [ ] **Step 1: Tests**

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ImportBatch, ImportCollection, ImportGame, ImportSystem, Library};
    use gu_core::SystemInfo;
    use std::path::PathBuf;

    fn lib() -> Library {
        let mut lib = Library::open_in_memory().unwrap();
        let g = |p: &str, n: &str, genre: &str, dev: &str, rating: f32| {
            let mut g = ImportGame::new(p, n, "esde");
            g.meta.genre = Some(genre.into());
            g.meta.developer = Some(dev.into());
            g.meta.rating = Some(rating);
            g
        };
        lib.apply_import(
            &ImportBatch {
                systems: vec![ImportSystem {
                    info: SystemInfo {
                        id: "gba".into(),
                        name: "Game Boy Advance".into(),
                        full_name: "Nintendo Game Boy Advance".into(),
                        manufacturer: None,
                        year: None,
                        rom_dir: PathBuf::new(),
                        extensions: vec![],
                        platform_ids: vec![],
                        sort_order: 0,
                        hidden: false,
                    },
                    alt_emulator: None,
                    games: vec![
                        g("E.zip", "Pokémon Émeraude", "RPG", "Game Freak", 0.9),
                        g("R.zip", "Pokémon Rubis", "RPG", "Game Freak", 0.8),
                        g("G.zip", "Golden Sun", "RPG / Aventure", "Camelot", 0.85),
                        g("M.zip", "Mario Kart", "Course", "Nintendo", 0.95),
                    ],
                }],
                collections: vec![ImportCollection {
                    name: "Pokémon".into(),
                    games: vec![("gba".into(), "E.zip".into()), ("gba".into(), "R.zip".into())],
                }],
            },
            1,
        )
        .unwrap();
        lib
    }

    #[test]
    fn search_prefix_diacritics_and_fields() {
        let lib = lib();
        let names = |q: &str| lib.search(q, 10).unwrap().into_iter().map(|g| g.name).collect::<Vec<_>>();
        assert_eq!(names("emer"), vec!["Pokémon Émeraude"]);
        let mut pok = names("pok");
        pok.sort();
        assert_eq!(pok, vec!["Pokémon Rubis", "Pokémon Émeraude"]);
        assert_eq!(names("camelot"), vec!["Golden Sun"], "developer is searchable");
        assert_eq!(names("advance mario"), vec!["Mario Kart"], "system name is searchable, words are ANDed");
        assert!(names("  \"* ").is_empty());
    }

    #[test]
    fn similar_prefers_shared_collections_then_genres() {
        let lib = lib();
        let e = lib.game_id("gba", "E.zip").unwrap().unwrap();
        let sim: Vec<String> = lib.similar(e, 10).unwrap().into_iter().map(|g| g.name).collect();
        assert_eq!(sim, vec!["Pokémon Rubis", "Golden Sun"], "Mario Kart shares nothing");
    }

    #[test]
    fn fts_query_building() {
        assert_eq!(fts_query("Zelda  oot").as_deref(), Some("\"zelda\"* \"oot\"*"));
        assert_eq!(fts_query("--"), None);
    }
}
```

- [ ] **Step 2: Code (tests en bas)**

```rust
//! Full-text search and "in the same spirit" recommendations.

use crate::query::{summary_from_row, GameSummary, SUMMARY_SELECT};
use crate::{Library, Result};
use gu_core::GameId;
use std::collections::{HashMap, HashSet};

/// Every word becomes a prefix term; words are ANDed.
pub fn fts_query(text: &str) -> Option<String> {
    let terms: Vec<String> = text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| !t.is_empty())
        .map(|t| format!("\"{}\"*", t.to_lowercase()))
        .collect();
    (!terms.is_empty()).then(|| terms.join(" "))
}

pub fn genres(genre: &str) -> HashSet<String> {
    genre
        .split(['/', ',', ';'])
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty())
        .collect()
}

struct Candidate {
    id: i64,
    system: String,
    genres: HashSet<String>,
    rating: f64,
    favorite: bool,
}

impl Library {
    pub fn search(&self, text: &str, limit: u32) -> Result<Vec<GameSummary>> {
        let Some(query) = fts_query(text) else { return Ok(Vec::new()) };
        let sql = format!(
            "{SUMMARY_SELECT} JOIN games_fts ON games_fts.rowid = g.id \
             WHERE games_fts MATCH ?1 AND g.hidden = 0 \
             ORDER BY bm25(games_fts, 10.0, 2.0, 2.0, 1.0, 1.0) LIMIT ?2"
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map(rusqlite::params![query, limit], summary_from_row)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Score: shared collections × 3, shared genres × 2, rating × 2,
    /// same system + 0.5, favorite + 0.5. Needs at least one shared collection or genre.
    pub fn similar(&self, id: GameId, limit: usize) -> Result<Vec<GameSummary>> {
        let mut stmt = self.conn.prepare(
            "SELECT g.id, g.system_id, COALESCE(g.genre, ''), COALESCE(g.rating, 0), COALESCE(u.favorite, 0) \
             FROM games g LEFT JOIN game_user u ON u.game_id = g.id WHERE g.hidden = 0",
        )?;
        let cands: Vec<Candidate> = stmt
            .query_map([], |r| {
                Ok(Candidate {
                    id: r.get(0)?,
                    system: r.get(1)?,
                    genres: genres(&r.get::<_, String>(2)?),
                    rating: r.get(3)?,
                    favorite: r.get(4)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        let mut member: HashMap<i64, HashSet<i64>> = HashMap::new();
        let mut stmt = self.conn.prepare("SELECT game_id, collection_id FROM collection_games")?;
        for row in stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))? {
            let (g, c) = row?;
            member.entry(g).or_default().insert(c);
        }
        let Some(target) = cands.iter().find(|c| c.id == id) else { return Ok(Vec::new()) };
        let empty = HashSet::new();
        let target_cols = member.get(&id).unwrap_or(&empty);
        let mut scored: Vec<(f64, i64)> = cands
            .iter()
            .filter(|c| c.id != id)
            .filter_map(|c| {
                let cols = member.get(&c.id).unwrap_or(&empty).intersection(target_cols).count() as f64;
                let gen = c.genres.intersection(&target.genres).count() as f64;
                if cols + gen == 0.0 {
                    return None;
                }
                let mut score = cols * 3.0 + gen * 2.0 + c.rating * 2.0;
                if c.system == target.system {
                    score += 0.5;
                }
                if c.favorite {
                    score += 0.5;
                }
                Some((score, c.id))
            })
            .collect();
        scored.sort_by(|a, b| b.0.total_cmp(&a.0));
        scored
            .into_iter()
            .take(limit)
            .filter_map(|(_, gid)| self.summary(gid).transpose())
            .collect()
    }
}
```

- [ ] **Step 3: Tests**

Run: `cargo test -p gu-library`
Expected: 15 tests PASS.

- [ ] **Step 4: Commit**

```bash
git add crates/gu-library
git commit -m "feat(library): FTS5 search and similar games"
```

---

### Task 17: `gu-media` — vignettes

**Files:**
- Create: `crates/gu-media/Cargo.toml`, `crates/gu-media/src/lib.rs`

- [ ] **Step 1: `Cargo.toml`**

```toml
[package]
name = "gu-media"
version.workspace = true
edition.workspace = true
license.workspace = true
publish.workspace = true

[dependencies]
blake3.workspace = true
image.workspace = true
thiserror.workspace = true

[dev-dependencies]
tempfile.workspace = true
```

- [ ] **Step 2: Tests (en bas de `lib.rs`)**

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageBuffer, Rgb};

    fn png(dir: &Path, name: &str, w: u32, h: u32) -> PathBuf {
        let p = dir.join(name);
        ImageBuffer::from_pixel(w, h, Rgb([200u8, 30, 30])).save(&p).unwrap();
        p
    }

    #[test]
    fn shrinks_once_and_reuses_the_cache() {
        let tmp = tempfile::tempdir().unwrap();
        let src = png(tmp.path(), "big.png", 1000, 500);
        let cache = ThumbCache::new(tmp.path().join("thumbs"));
        let out = cache.thumbnail(&src, ThumbSize::Poster).unwrap();
        assert_eq!(image::image_dimensions(&out).unwrap(), (240, 120));
        let modified = std::fs::metadata(&out).unwrap().modified().unwrap();
        let again = cache.thumbnail(&src, ThumbSize::Poster).unwrap();
        assert_eq!(again, out);
        assert_eq!(std::fs::metadata(&again).unwrap().modified().unwrap(), modified);
        assert_ne!(cache.thumbnail(&src, ThumbSize::Wide).unwrap(), out);
    }

    #[test]
    fn never_upscales() {
        let tmp = tempfile::tempdir().unwrap();
        let src = png(tmp.path(), "small.png", 100, 50);
        let out = ThumbCache::new(tmp.path().join("t")).thumbnail(&src, ThumbSize::Backdrop).unwrap();
        assert_eq!(image::image_dimensions(&out).unwrap(), (100, 50));
    }

    #[test]
    fn corrupt_and_missing_images_are_errors() {
        let tmp = tempfile::tempdir().unwrap();
        let bad = tmp.path().join("bad.png");
        std::fs::write(&bad, b"not an image").unwrap();
        let cache = ThumbCache::new(tmp.path().join("t"));
        assert!(matches!(cache.thumbnail(&bad, ThumbSize::Poster), Err(MediaError::Image { .. })));
        assert!(matches!(cache.thumbnail(&tmp.path().join("none.png"), ThumbSize::Poster), Err(MediaError::Io { .. })));
    }
}
```

- [ ] **Step 3: Code**

```rust
//! Reduced images (WebP) cached on disk.

use image::imageops::FilterType;
use image::{DynamicImage, ImageFormat};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThumbSize {
    /// Covers in rows and grids.
    Poster,
    /// Wide tiles.
    Wide,
    /// Full-screen backgrounds.
    Backdrop,
}

impl ThumbSize {
    pub fn width(self) -> u32 {
        match self {
            ThumbSize::Poster => 240,
            ThumbSize::Wide => 560,
            ThumbSize::Backdrop => 1280,
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum MediaError {
    #[error("I/O error on {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("cannot read image {path}: {source}")]
    Image {
        path: PathBuf,
        #[source]
        source: image::ImageError,
    },
}

fn io(path: &Path) -> impl FnOnce(std::io::Error) -> MediaError + '_ {
    move |source| MediaError::Io { path: path.to_path_buf(), source }
}

pub struct ThumbCache {
    dir: PathBuf,
}

impl ThumbCache {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    /// Cache file for a source: changes when the source's size or date changes.
    pub fn cache_path(&self, src: &Path, size: ThumbSize) -> Result<PathBuf, MediaError> {
        let meta = std::fs::metadata(src).map_err(io(src))?;
        let mtime = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_secs());
        let mut h = blake3::Hasher::new();
        h.update(src.to_string_lossy().as_bytes());
        h.update(&meta.len().to_le_bytes());
        h.update(&mtime.to_le_bytes());
        h.update(&size.width().to_le_bytes());
        let hex = h.finalize().to_hex();
        let hex = hex.as_str();
        Ok(self.dir.join(&hex[..2]).join(format!("{}.webp", &hex[..32])))
    }

    pub fn thumbnail(&self, src: &Path, size: ThumbSize) -> Result<PathBuf, MediaError> {
        let out = self.cache_path(src, size)?;
        if out.is_file() {
            return Ok(out);
        }
        let img = image::open(src).map_err(|source| MediaError::Image { path: src.to_path_buf(), source })?;
        let w = size.width();
        let img = if img.width() > w { img.resize(w, u32::MAX, FilterType::Triangle) } else { img };
        let parent = out.parent().expect("cache path has a parent");
        std::fs::create_dir_all(parent).map_err(io(parent))?;
        let tmp = out.with_extension("tmp");
        DynamicImage::ImageRgba8(img.to_rgba8())
            .save_with_format(&tmp, ImageFormat::WebP)
            .map_err(|source| MediaError::Image { path: src.to_path_buf(), source })?;
        std::fs::rename(&tmp, &out).map_err(io(&out))?;
        Ok(out)
    }
}
```

- [ ] **Step 4: Tests**

Run: `cargo test -p gu-media`
Expected: 3 tests PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/gu-media Cargo.lock
git commit -m "feat(media): WebP thumbnail cache"
```

---

### Task 18: `gu-launcher` — environnement hôte et recherche des émulateurs

**Files:**
- Create: `crates/gu-launcher/Cargo.toml`, `crates/gu-launcher/src/lib.rs`, `crates/gu-launcher/src/env.rs`, `crates/gu-launcher/src/find.rs`

- [ ] **Step 1: `Cargo.toml`**

```toml
[package]
name = "gu-launcher"
version.workspace = true
edition.workspace = true
license.workspace = true
publish.workspace = true

[dependencies]
gu-esde.workspace = true
glob.workspace = true
regex.workspace = true
serde.workspace = true
thiserror.workspace = true

[target.'cfg(windows)'.dependencies]
winreg.workspace = true
```

- [ ] **Step 2: `lib.rs`**

```rust
//! Launching games like ES-DE: command choice, emulator search, variables, processes.

pub mod command;
pub mod env;
pub mod find;
pub mod spawn;

pub use command::{choose_command, resolve, LaunchContext, Resolved};
pub use env::{HostEnv, RealEnv};
pub use find::{find_core, find_emulator, Found};
pub use spawn::{open_uri, spawn};

#[derive(Debug, thiserror::Error)]
pub enum LaunchError {
    #[error("system {0} has no launch command")]
    NoCommand(String),
    #[error("no find rule for emulator {0}")]
    NoRuleForEmulator(String),
    #[error("no find rule for core {0}")]
    NoRuleForCore(String),
    #[error("emulator {name} not found; tried: {}", tried.join(" | "))]
    EmulatorNotFound { name: String, tried: Vec<String> },
    #[error("core {file} ({name}) not found; tried: {}", tried.join(" | "))]
    CoreNotFound { name: String, file: String, tried: Vec<String> },
    #[error("{0} used without an emulator")]
    NeedsEmulator(&'static str),
    #[error("unknown variable {0} in launch command")]
    UnknownVariable(String),
    #[error("variable {0} is not supported yet (milestone 2)")]
    Unsupported(String),
    #[error("%ESPATH% is needed but the ES-DE install folder is unknown")]
    MissingEsPath,
    #[error("empty launch command")]
    EmptyCommand,
}
```

- [ ] **Step 3: `env.rs`**

```rust
//! What the launcher needs from the machine, behind a trait so tests can fake it.

use std::path::{Path, PathBuf};

pub trait HostEnv {
    /// `HKCU`/`HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\<exe>` default value.
    fn registry_app_path(&self, exe: &str) -> Option<PathBuf>;
    /// `<key>\<value name>` in `HKCU` then `HKLM`.
    fn registry_value(&self, entry: &str) -> Option<String>;
    /// First match in `PATH`.
    fn which(&self, exe: &str) -> Option<PathBuf>;
    fn exists(&self, path: &Path) -> bool;
    /// Matches of a pattern with `*`, sorted.
    fn glob(&self, pattern: &str) -> Vec<PathBuf>;
}

pub struct RealEnv;

impl HostEnv for RealEnv {
    fn registry_app_path(&self, exe: &str) -> Option<PathBuf> {
        registry::app_path(exe)
    }

    fn registry_value(&self, entry: &str) -> Option<String> {
        registry::value(entry)
    }

    fn which(&self, exe: &str) -> Option<PathBuf> {
        let path = std::env::var_os("PATH")?;
        std::env::split_paths(&path).map(|d| d.join(exe)).find(|p| p.is_file())
    }

    fn exists(&self, path: &Path) -> bool {
        path.is_file()
    }

    fn glob(&self, pattern: &str) -> Vec<PathBuf> {
        let mut v: Vec<PathBuf> = glob::glob(pattern)
            .map(|it| it.flatten().filter(|p| p.is_file()).collect())
            .unwrap_or_default();
        v.sort();
        v
    }
}

#[cfg(windows)]
mod registry {
    use std::path::PathBuf;
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
    use winreg::RegKey;

    const ROOTS: [winreg::HKEY; 2] = [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE];

    pub fn app_path(exe: &str) -> Option<PathBuf> {
        let sub = format!(r"SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\{exe}");
        ROOTS.into_iter().find_map(|root| {
            let v: String = RegKey::predef(root).open_subkey(&sub).ok()?.get_value("").ok()?;
            Some(PathBuf::from(v.trim_matches('"')))
        })
    }

    pub fn value(entry: &str) -> Option<String> {
        let entry = entry
            .trim_start_matches(r"HKEY_CURRENT_USER\")
            .trim_start_matches(r"HKEY_LOCAL_MACHINE\");
        let (key, name) = entry.rsplit_once('\\')?;
        ROOTS
            .into_iter()
            .find_map(|root| RegKey::predef(root).open_subkey(key).ok()?.get_value::<String, _>(name).ok())
    }
}

#[cfg(not(windows))]
mod registry {
    use std::path::PathBuf;

    pub fn app_path(_exe: &str) -> Option<PathBuf> {
        None
    }

    pub fn value(_entry: &str) -> Option<String> {
        None
    }
}
```

- [ ] **Step 4: Tests de `find.rs`** (avec un faux environnement réutilisé à la tâche 19)

```rust
#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use gu_esde::find_rules::parse_find_rules;
    use std::collections::{HashMap, HashSet};

    #[derive(Default)]
    pub struct FakeEnv {
        pub files: HashSet<PathBuf>,
        pub app_paths: HashMap<String, PathBuf>,
        pub values: HashMap<String, String>,
        pub path_dirs: Vec<PathBuf>,
    }

    impl FakeEnv {
        pub fn with_files(files: &[&str]) -> Self {
            Self { files: files.iter().map(PathBuf::from).collect(), ..Self::default() }
        }
    }

    impl HostEnv for FakeEnv {
        fn registry_app_path(&self, exe: &str) -> Option<PathBuf> {
            self.app_paths.get(exe).cloned()
        }
        fn registry_value(&self, entry: &str) -> Option<String> {
            self.values.get(entry).cloned()
        }
        fn which(&self, exe: &str) -> Option<PathBuf> {
            self.path_dirs.iter().map(|d| d.join(exe)).find(|p| self.files.contains(p))
        }
        fn exists(&self, path: &Path) -> bool {
            self.files.contains(path)
        }
        fn glob(&self, pattern: &str) -> Vec<PathBuf> {
            let pat = glob::Pattern::new(pattern).unwrap();
            let mut v: Vec<_> = self.files.iter().filter(|f| pat.matches_path(f)).cloned().collect();
            v.sort();
            v
        }
    }

    pub const RULES: &str = r#"<ruleList>
    <emulator name="RETROARCH">
        <rule type="winregistrypath"><entry>retroarch.exe</entry></rule>
        <rule type="staticpath"><entry>%ESPATH%\Emulators\RetroArch\retroarch.exe</entry></rule>
    </emulator>
    <core name="RETROARCH"><rule type="corepath"><entry>%EMUPATH%\cores</entry></rule></core>
    <emulator name="PCSX2"><rule type="staticpath"><entry>%ESPATH%\Emulators\PCSX2\pcsx2-qt*.exe</entry></rule></emulator>
    <emulator name="STEAM"><rule type="winregistryvalue"><entry>SOFTWARE\Valve\Steam\SteamExe</entry></rule></emulator>
    <emulator name="OS-SHELL"><rule type="systempath"><entry>cmd.exe</entry></rule></emulator>
</ruleList>"#;

    #[test]
    fn rules_are_tried_in_order() {
        let rules = parse_find_rules(RULES).unwrap();
        let es = Path::new(r"C:\ES");
        let mut env = FakeEnv::with_files(&[r"C:\ES\Emulators\RetroArch\retroarch.exe", r"C:\RA\retroarch.exe"]);
        let f = find_emulator(&rules, "retroarch", Some(es), &env).unwrap();
        assert_eq!(f.path, Path::new(r"C:\ES\Emulators\RetroArch\retroarch.exe"));
        assert!(f.rule.starts_with("staticpath"));

        env.app_paths.insert("retroarch.exe".into(), PathBuf::from(r"C:\RA\retroarch.exe"));
        let f = find_emulator(&rules, "RETROARCH", Some(es), &env).unwrap();
        assert_eq!(f.path, Path::new(r"C:\RA\retroarch.exe"), "registry rule comes first");
    }

    #[test]
    fn glob_registry_value_and_path() {
        let rules = parse_find_rules(RULES).unwrap();
        let mut env = FakeEnv::with_files(&[
            r"C:\ES\Emulators\PCSX2\pcsx2-qt-avx2.exe",
            r"C:\Steam\steam.exe",
            r"C:\Windows\System32\cmd.exe",
        ]);
        env.values.insert(r"SOFTWARE\Valve\Steam\SteamExe".into(), r"C:\Steam\steam.exe".into());
        env.path_dirs.push(PathBuf::from(r"C:\Windows\System32"));
        let es = Some(Path::new(r"C:\ES"));
        assert_eq!(find_emulator(&rules, "PCSX2", es, &env).unwrap().path, Path::new(r"C:\ES\Emulators\PCSX2\pcsx2-qt-avx2.exe"));
        assert_eq!(find_emulator(&rules, "STEAM", es, &env).unwrap().path, Path::new(r"C:\Steam\steam.exe"));
        assert_eq!(find_emulator(&rules, "OS-SHELL", es, &env).unwrap().path, Path::new(r"C:\Windows\System32\cmd.exe"));
    }

    #[test]
    fn not_found_lists_what_was_tried() {
        let rules = parse_find_rules(RULES).unwrap();
        let env = FakeEnv::default();
        match find_emulator(&rules, "RETROARCH", Some(Path::new(r"C:\ES")), &env) {
            Err(LaunchError::EmulatorNotFound { tried, .. }) => {
                assert_eq!(tried, vec![
                    "registry App Paths retroarch.exe".to_string(),
                    r"C:\ES\Emulators\RetroArch\retroarch.exe".to_string(),
                ]);
            }
            other => panic!("unexpected {other:?}"),
        }
        assert!(matches!(find_emulator(&rules, "NOPE", None, &env), Err(LaunchError::NoRuleForEmulator(_))));
    }

    #[test]
    fn finds_core_next_to_emulator() {
        let rules = parse_find_rules(RULES).unwrap();
        let env = FakeEnv::with_files(&[r"C:\RA\cores\snes9x_libretro.dll"]);
        let core = find_core(&rules, "RETROARCH", Path::new(r"C:\RA\retroarch.exe"), "snes9x_libretro.dll", None, &env).unwrap();
        assert_eq!(core, Path::new(r"C:\RA\cores\snes9x_libretro.dll"));
        assert!(matches!(
            find_core(&rules, "RETROARCH", Path::new(r"C:\RA\retroarch.exe"), "missing.dll", None, &env),
            Err(LaunchError::CoreNotFound { .. })
        ));
    }
}
```

- [ ] **Step 5: Code de `find.rs` (au-dessus des tests)**

```rust
//! Emulator and core search with ES-DE's find rules.

use crate::{HostEnv, LaunchError};
use gu_esde::find_rules::{FindRules, RuleKind};
use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Found {
    pub path: PathBuf,
    /// Rule that matched, e.g. `staticpath: %ESPATH%\…\retroarch.exe`.
    pub rule: String,
}

fn expand(entry: &str, espath: Option<&Path>) -> Option<String> {
    if entry.contains("%ESPATH%") {
        Some(entry.replace("%ESPATH%", &espath?.to_string_lossy()))
    } else {
        Some(entry.to_string())
    }
}

pub fn find_emulator(rules: &FindRules, name: &str, espath: Option<&Path>, env: &dyn HostEnv) -> Result<Found, LaunchError> {
    let key = name.to_uppercase();
    let list = rules.emulators.get(&key).ok_or_else(|| LaunchError::NoRuleForEmulator(key.clone()))?;
    let mut tried = Vec::new();
    for rule in list {
        for entry in &rule.entries {
            let hit = match rule.kind {
                RuleKind::WinRegistryPath => {
                    tried.push(format!("registry App Paths {entry}"));
                    env.registry_app_path(entry).filter(|p| env.exists(p))
                }
                RuleKind::WinRegistryValue => {
                    tried.push(format!("registry value {entry}"));
                    env.registry_value(entry).map(PathBuf::from).filter(|p| env.exists(p))
                }
                RuleKind::SystemPath => {
                    tried.push(format!("PATH {entry}"));
                    env.which(entry)
                }
                RuleKind::StaticPath => {
                    let Some(p) = expand(entry, espath) else {
                        tried.push(format!("{entry} (ES-DE folder unknown)"));
                        continue;
                    };
                    tried.push(p.clone());
                    if p.contains('*') {
                        env.glob(&p).into_iter().next()
                    } else {
                        Some(PathBuf::from(&p)).filter(|p| env.exists(p))
                    }
                }
                RuleKind::CorePath => None,
            };
            if let Some(path) = hit {
                return Ok(Found { path, rule: format!("{}: {entry}", rule.kind.as_str()) });
            }
        }
    }
    Err(LaunchError::EmulatorNotFound { name: key, tried })
}

/// Full path of `file` in the first `corepath` folder that has it.
pub fn find_core(
    rules: &FindRules,
    name: &str,
    emulator: &Path,
    file: &str,
    espath: Option<&Path>,
    env: &dyn HostEnv,
) -> Result<PathBuf, LaunchError> {
    let key = name.to_uppercase();
    let list = rules.cores.get(&key).ok_or_else(|| LaunchError::NoRuleForCore(key.clone()))?;
    let emudir = emulator.parent().unwrap_or(Path::new("")).to_string_lossy().into_owned();
    let mut tried = Vec::new();
    for rule in list.iter().filter(|r| r.kind == RuleKind::CorePath) {
        for entry in &rule.entries {
            let Some(dir) = expand(&entry.replace("%EMUPATH%", &emudir), espath) else { continue };
            let candidate = Path::new(&dir).join(file);
            tried.push(candidate.to_string_lossy().into_owned());
            if env.exists(&candidate) {
                return Ok(candidate);
            }
        }
    }
    Err(LaunchError::CoreNotFound { name: key, file: file.to_string(), tried })
}
```

Créer `command.rs` et `spawn.rs` avec, pour compiler, les éléments réexportés (`pub struct LaunchContext; pub struct Resolved; pub fn choose_command() {} pub fn resolve() {}` dans `command.rs`, `pub fn spawn() {} pub fn open_uri() {}` dans `spawn.rs`) ; ils sont remplacés aux tâches 19 et 20.

- [ ] **Step 6: Tests**

Run: `cargo test -p gu-launcher`
Expected: 4 tests PASS.

- [ ] **Step 7: Commit**

```bash
git add crates/gu-launcher Cargo.lock
git commit -m "feat(launcher): host environment and emulator/core search"
```

---

### Task 19: `gu-launcher` — commande et variables

**Files:**
- Modify: `crates/gu-launcher/src/command.rs`

Comportement repris d'ES-DE sous Windows : `%ROM%`, `%EMULATOR_…%`, `%CORE_…%\fichier`, `%EMUDIR%`, `%GAMEDIR%` sont remplacés par des chemins **entre guillemets** avec des `\` ; `%ROMRAW%`, `%GAMEDIRRAW%`, `%ROMPATH%`, `%ESPATH%`, `%BASENAME%`, `%FILENAME%` sans guillemets. `%HIDEWINDOW%`, `%RUNINBACKGROUND%`, `%ESCAPESPECIALS%` sont des drapeaux retirés de la commande ; `%ESCAPESPECIALS%` préfixe de `^` les caractères `&()^=;,` du chemin de la ROM (pour `cmd /C`). `%STARTDIR%=<valeur>` fixe le dossier de travail.

- [ ] **Step 1: Tests**

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::find::tests::{FakeEnv, RULES};
    use gu_esde::find_rules::parse_find_rules;
    use gu_esde::systems::{CommandDef, SystemDef};

    fn ctx<'a>(rules: &'a FindRules, game: &'a str) -> LaunchContext<'a> {
        LaunchContext {
            rom_root: Path::new(r"D:\roms"),
            system_dir: Path::new(r"D:\roms\snes"),
            game_path: game,
            espath: Some(Path::new(r"C:\ES")),
            rules,
        }
    }

    fn env() -> FakeEnv {
        let mut e = FakeEnv::with_files(&[
            r"C:\ES\Emulators\RetroArch\retroarch.exe",
            r"C:\ES\Emulators\RetroArch\cores\snes9x_libretro.dll",
            r"C:\Windows\System32\cmd.exe",
        ]);
        e.path_dirs.push(PathBuf::from(r"C:\Windows\System32"));
        e
    }

    #[test]
    fn retroarch_command() {
        let rules = parse_find_rules(RULES).unwrap();
        let r = resolve(
            r"%EMULATOR_RETROARCH% -L %CORE_RETROARCH%\snes9x_libretro.dll %ROM%",
            &ctx(&rules, "sub/Super Metroid (Europe).zip"),
            &env(),
        )
        .unwrap();
        assert_eq!(r.program, Path::new(r"C:\ES\Emulators\RetroArch\retroarch.exe"));
        assert_eq!(
            r.args,
            r#"-L "C:\ES\Emulators\RetroArch\cores\snes9x_libretro.dll" "D:\roms\snes\sub\Super Metroid (Europe).zip""#
        );
        assert!(!r.hide_window);
        assert!(r.emulator.unwrap().rule.starts_with("staticpath"));
    }

    #[test]
    fn flags_startdir_and_escaping() {
        let rules = parse_find_rules(RULES).unwrap();
        let r = resolve(
            "%HIDEWINDOW% %ESCAPESPECIALS% %STARTDIR%=%GAMEDIR% %EMULATOR_OS-SHELL% /C %ROM% %BASENAME% %FILENAME% %ROMRAW%",
            &ctx(&rules, "Tom & Jerry.lnk"),
            &env(),
        )
        .unwrap();
        assert!(r.hide_window);
        assert_eq!(r.program, Path::new(r"C:\Windows\System32\cmd.exe"));
        assert_eq!(r.args, r#"/C "D:\roms\snes\Tom ^& Jerry.lnk" Tom & Jerry Tom & Jerry.lnk D:\roms\snes\Tom & Jerry.lnk"#);
        assert_eq!(r.start_dir, Some(PathBuf::from(r"D:\roms\snes")));
    }

    #[test]
    fn unknown_and_unsupported_variables_fail() {
        let rules = parse_find_rules(RULES).unwrap();
        let e = env();
        assert!(matches!(resolve("%EMULATOR_RETROARCH% %FOO%", &ctx(&rules, "a.zip"), &e), Err(LaunchError::UnknownVariable(v)) if v == "%FOO%"));
        assert!(matches!(resolve("%EMULATOR_RETROARCH% %INJECT%=x", &ctx(&rules, "a.zip"), &e), Err(LaunchError::Unsupported(_))));
        assert!(matches!(resolve("%EMULATOR_NOPE% %ROM%", &ctx(&rules, "a.zip"), &e), Err(LaunchError::NoRuleForEmulator(_))));
        assert!(matches!(resolve(r"x.exe %CORE_RETROARCH%\a.dll", &ctx(&rules, "a.zip"), &e), Err(LaunchError::NeedsEmulator(_))));
    }

    #[test]
    fn double_spaces_inside_quotes_are_kept() {
        let rules = parse_find_rules(RULES).unwrap();
        let r = resolve("%HIDEWINDOW%  %EMULATOR_RETROARCH%   %ROM%", &ctx(&rules, "A  B.zip"), &env()).unwrap();
        assert_eq!(r.args, r#""D:\roms\snes\A  B.zip""#);
    }

    #[test]
    fn rom_path_with_percent_is_not_a_variable() {
        let rules = parse_find_rules(RULES).unwrap();
        let r = resolve("%EMULATOR_RETROARCH% %ROM%", &ctx(&rules, "100%Fun%.zip"), &env()).unwrap();
        assert_eq!(r.args, r#""D:\roms\snes\100%Fun%.zip""#);
    }

    #[test]
    fn choose_command_prefers_game_then_system_alternative() {
        let cmd = |l: &str| CommandDef { label: Some(l.into()), template: l.into() };
        let sys = SystemDef {
            name: "psx".into(),
            full_name: "PlayStation".into(),
            path: String::new(),
            extensions: vec![],
            commands: vec![cmd("Beetle PSX"), cmd("Beetle PSX HW"), cmd("DuckStation")],
            platforms: vec![],
        };
        assert_eq!(choose_command(&sys, None, None).unwrap().template, "Beetle PSX");
        assert_eq!(choose_command(&sys, Some("Beetle PSX HW"), None).unwrap().template, "Beetle PSX HW");
        assert_eq!(choose_command(&sys, Some("Beetle PSX HW"), Some("DuckStation")).unwrap().template, "DuckStation");
        assert_eq!(choose_command(&sys, Some("Gone"), None).unwrap().template, "Beetle PSX", "unknown label falls back");
        let empty = SystemDef { commands: vec![], ..sys };
        assert!(matches!(choose_command(&empty, None, None), Err(LaunchError::NoCommand(_))));
    }
}
```

- [ ] **Step 2: Code (remplace le contenu provisoire, tests en bas)**

```rust
//! Choosing the launch command and replacing ES-DE variables.

use crate::find::{find_core, find_emulator, Found};
use crate::{HostEnv, LaunchError};
use gu_esde::find_rules::FindRules;
use gu_esde::systems::{CommandDef, SystemDef};
use regex::Regex;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

static RE_EMU: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"%EMULATOR_([A-Za-z0-9_\-]+)%").unwrap());
static RE_CORE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"%CORE_([A-Za-z0-9_\-]+)%[\\/]([^\s"]+)"#).unwrap());
static RE_START: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"%STARTDIR%=("[^"]*"|\S+)"#).unwrap());
static RE_VAR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"%[A-Za-z0-9_\-]+%").unwrap());

const KNOWN: [&str; 9] = [
    "%ROM%", "%ROMRAW%", "%ROMPATH%", "%BASENAME%", "%FILENAME%", "%GAMEDIR%", "%GAMEDIRRAW%", "%EMUDIR%", "%ESPATH%",
];
const UNSUPPORTED: [&str; 3] = ["%INJECT%", "%RPCS3_GAMEID%", "%GAMEENTRYDIR%"];

pub struct LaunchContext<'a> {
    /// `%ROMPATH%`
    pub rom_root: &'a Path,
    /// The system's ROM folder.
    pub system_dir: &'a Path,
    /// Game path relative to `system_dir`, `/` separators.
    pub game_path: &'a str,
    /// `%ESPATH%`, the ES-DE install folder.
    pub espath: Option<&'a Path>,
    pub rules: &'a FindRules,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Resolved {
    pub label: Option<String>,
    pub program: PathBuf,
    /// Raw Windows command line after the program.
    pub args: String,
    pub start_dir: Option<PathBuf>,
    pub hide_window: bool,
    pub run_in_background: bool,
    pub emulator: Option<Found>,
    pub core: Option<PathBuf>,
    /// The full command, for display.
    pub command_line: String,
}

/// GameUnite choice (milestone 2) > game `<altemulator>` > system `<alternativeEmulator>` > first command.
pub fn choose_command<'s>(
    sys: &'s SystemDef,
    system_alt: Option<&str>,
    game_alt: Option<&str>,
) -> Result<&'s CommandDef, LaunchError> {
    let first = sys.commands.first().ok_or_else(|| LaunchError::NoCommand(sys.name.clone()))?;
    for label in [game_alt, system_alt].into_iter().flatten() {
        if let Some(c) = sys.commands.iter().find(|c| c.label.as_deref() == Some(label)) {
            return Ok(c);
        }
    }
    Ok(first)
}

fn win(p: &Path) -> String {
    p.to_string_lossy().replace('/', "\\")
}

fn quote(s: &str) -> String {
    format!("\"{s}\"")
}

fn escape_specials(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if "&()^=;,".contains(c) {
            out.push('^');
        }
        out.push(c);
    }
    out
}

fn take_flag(t: &mut String, flag: &str) -> bool {
    let found = t.contains(flag);
    if found {
        *t = t.replace(flag, "");
    }
    found
}

/// Collapses runs of spaces outside double quotes (left by removed flags) and trims.
/// Spaces inside quoted paths are kept: some ROM names have two in a row.
fn collapse_spaces(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_quotes = false;
    let mut prev_space = false;
    for c in s.trim().chars() {
        if c == '"' {
            in_quotes = !in_quotes;
        }
        let space = c == ' ' && !in_quotes;
        if !(space && prev_space) {
            out.push(c);
        }
        prev_space = space;
    }
    out
}

fn split_program(cmd: &str) -> Result<(String, String), LaunchError> {
    let s = cmd.trim_start();
    if let Some(rest) = s.strip_prefix('"') {
        let end = rest.find('"').ok_or(LaunchError::EmptyCommand)?;
        return Ok((rest[..end].to_string(), rest[end + 1..].trim().to_string()));
    }
    let end = s.find(char::is_whitespace).unwrap_or(s.len());
    if end == 0 {
        return Err(LaunchError::EmptyCommand);
    }
    Ok((s[..end].to_string(), s[end..].trim().to_string()))
}

pub fn resolve(template: &str, ctx: &LaunchContext, env: &dyn HostEnv) -> Result<Resolved, LaunchError> {
    let mut t = template.to_string();
    let hide_window = take_flag(&mut t, "%HIDEWINDOW%");
    let run_in_background = take_flag(&mut t, "%RUNINBACKGROUND%");
    let escape = take_flag(&mut t, "%ESCAPESPECIALS%");
    if let Some(u) = UNSUPPORTED.iter().find(|u| t.contains(**u)) {
        return Err(LaunchError::Unsupported(u.to_string()));
    }

    let mut start_raw = None;
    if let Some(c) = RE_START.captures(&t) {
        let whole = c[0].to_string();
        start_raw = Some(c[1].to_string());
        t = t.replacen(&whole, "", 1);
    }

    let mut emulator = None;
    if let Some(c) = RE_EMU.captures(&t) {
        let whole = c[0].to_string();
        let found = find_emulator(ctx.rules, &c[1], ctx.espath, env)?;
        t = t.replacen(&whole, &quote(&win(&found.path)), 1);
        emulator = Some(found);
    }

    let mut core = None;
    if let Some(c) = RE_CORE.captures(&t) {
        let whole = c[0].to_string();
        let emu = emulator.as_ref().ok_or(LaunchError::NeedsEmulator("%CORE_…%"))?;
        let path = find_core(ctx.rules, &c[1], &emu.path, &c[2], ctx.espath, env)?;
        t = t.replacen(&whole, &quote(&win(&path)), 1);
        core = Some(path);
    }

    // Check variables before inserting paths, which may contain `%`.
    for m in RE_VAR.find_iter(&t) {
        if !KNOWN.contains(&m.as_str()) {
            return Err(LaunchError::UnknownVariable(m.as_str().to_string()));
        }
    }
    if let Some(raw) = &start_raw {
        if let Some(m) = RE_VAR.find_iter(raw).find(|m| !KNOWN.contains(&m.as_str())) {
            return Err(LaunchError::UnknownVariable(m.as_str().to_string()));
        }
    }

    let rom = ctx.system_dir.join(ctx.game_path);
    let rom_s = win(&rom);
    let rom_cmd = if escape { escape_specials(&rom_s) } else { rom_s.clone() };
    let game_dir = rom.parent().map(win).unwrap_or_default();
    let base = rom.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let file = rom.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let emu_dir = emulator.as_ref().and_then(|f| f.path.parent()).map(win);

    let subst = |s: &str| -> Result<String, LaunchError> {
        let mut out = s.to_string();
        if out.contains("%EMUDIR%") {
            let d = emu_dir.as_ref().ok_or(LaunchError::NeedsEmulator("%EMUDIR%"))?;
            out = out.replace("%EMUDIR%", &quote(d));
        }
        if out.contains("%ESPATH%") {
            let p = ctx.espath.ok_or(LaunchError::MissingEsPath)?;
            out = out.replace("%ESPATH%", &win(p));
        }
        Ok(out
            .replace("%ROMPATH%", &win(ctx.rom_root))
            .replace("%GAMEDIRRAW%", &game_dir)
            .replace("%GAMEDIR%", &quote(&game_dir))
            .replace("%BASENAME%", &base)
            .replace("%FILENAME%", &file)
            .replace("%ROMRAW%", &rom_s)
            .replace("%ROM%", &quote(&rom_cmd)))
    };

    let command_line = collapse_spaces(&subst(&t)?);
    let (program, args) = split_program(&command_line)?;
    let start_dir = match start_raw {
        Some(raw) => Some(PathBuf::from(subst(&raw)?.trim_matches('"'))),
        None => None,
    };
    Ok(Resolved {
        label: None,
        program: PathBuf::from(program),
        args,
        start_dir,
        hide_window,
        run_in_background,
        emulator,
        core,
        command_line,
    })
}
```

- [ ] **Step 3: Tests**

Run: `cargo test -p gu-launcher`
Expected: 10 tests PASS.

- [ ] **Step 4: Commit**

```bash
git add crates/gu-launcher
git commit -m "feat(launcher): ES-DE command choice and variable substitution"
```

---

### Task 20: `gu-launcher` — lancement

**Files:**
- Modify: `crates/gu-launcher/src/spawn.rs`

- [ ] **Step 1: Tests**

```rust
#[cfg(all(test, windows))]
mod tests {
    use super::*;

    fn cmd(args: &str) -> Resolved {
        Resolved {
            label: None,
            program: PathBuf::from(r"C:\Windows\System32\cmd.exe"),
            args: args.into(),
            start_dir: None,
            hide_window: true,
            run_in_background: false,
            emulator: None,
            core: None,
            command_line: String::new(),
        }
    }

    #[test]
    fn passes_the_raw_command_line_and_start_dir() {
        let tmp = tempfile::tempdir().unwrap();
        let mut r = cmd(r#"/C echo ok> "out file.txt""#);
        r.start_dir = Some(tmp.path().to_path_buf());
        let status = spawn(&r).unwrap().wait().unwrap();
        assert!(status.success());
        let text = std::fs::read_to_string(tmp.path().join("out file.txt")).unwrap();
        assert_eq!(text.trim(), "ok");
    }

    #[test]
    fn exit_code_is_visible() {
        let code = spawn(&cmd("/C exit 7")).unwrap().wait().unwrap().code();
        assert_eq!(code, Some(7));
    }
}
```

Ajouter `tempfile.workspace = true` en `[dev-dependencies]` de `crates/gu-launcher/Cargo.toml`.

- [ ] **Step 2: Code (remplace le contenu provisoire, tests en bas)**

```rust
//! Starting processes. Monitoring, play time and exit combo come with milestone 2.

use crate::command::Resolved;
use std::io;
use std::process::{Child, Command};

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Starts a resolved command. The arguments are passed as a raw Windows command line,
/// exactly as ES-DE builds it.
pub fn spawn(r: &Resolved) -> io::Result<Child> {
    let mut cmd = Command::new(&r.program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        if !r.args.is_empty() {
            cmd.raw_arg(&r.args);
        }
        if r.hide_window {
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
    }
    #[cfg(not(windows))]
    cmd.args(r.args.split_whitespace());
    if let Some(dir) = &r.start_dir {
        cmd.current_dir(dir);
    }
    cmd.spawn()
}

/// Opens `steam://…`, `com.epicgames.launcher://…`, `uplay://…` with the registered handler.
pub fn open_uri(uri: &str) -> io::Result<Child> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        Command::new("cmd")
            .raw_arg(format!("/C start \"\" \"{uri}\""))
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
    }
    #[cfg(not(windows))]
    {
        Command::new("xdg-open").arg(uri).spawn()
    }
}
```

Ajouter `use std::path::PathBuf;` dans le module de tests.

- [ ] **Step 3: Tests et clippy**

Run: `cargo test -p gu-launcher && cargo clippy -p gu-launcher --all-targets -- -D warnings`
Expected: 12 tests PASS, aucun avertissement.

- [ ] **Step 4: Commit**

```bash
git add crates/gu-launcher Cargo.lock
git commit -m "feat(launcher): process and URI launch"
```

---

### Task 21: Jeu d'essai ES-DE

**Files:**
- Create: `tests/fixtures/esde-basic/**`

- [ ] **Step 1: Créer l'arborescence**

```bash
F=tests/fixtures/esde-basic
mkdir -p "$F/app/resources/systems/windows" "$F/app/Emulators/RetroArch/cores" "$F/custom-emus" \
  "$F/data/settings" "$F/data/gamelists/snes" "$F/data/gamelists/ps3" "$F/data/custom_systems" \
  "$F/data/collections" "$F/data/downloaded_media/snes/covers" \
  "$F/roms/snes/_hidden" "$F/roms/ps3/Demon's Souls.ps3/PS3_GAME" "$F/roms/n64"
touch "$F/app/ES-DE.exe" "$F/app/Emulators/RetroArch/retroarch.exe" \
  "$F/app/Emulators/RetroArch/cores/snes9x_libretro.dll" "$F/custom-emus/rpcs3.exe" \
  "$F/roms/snes/ActRaiser (France).zip" "$F/roms/snes/Super Metroid (Europe).zip" \
  "$F/roms/snes/readme.txt" "$F/roms/snes/_hidden/Old.zip" \
  "$F/roms/ps3/Demon's Souls.ps3/PS3_GAME/PARAM.SFO" "$F/roms/n64/.gitkeep" \
  "$F/data/downloaded_media/snes/covers/ActRaiser (France).png"
```

- [ ] **Step 2: `app/resources/systems/windows/es_systems.xml`**

```xml
<?xml version="1.0"?>
<systemList>
    <system>
        <name>snes</name>
        <fullname>Nintendo SNES (Super Nintendo)</fullname>
        <path>%ROMPATH%\snes</path>
        <extension>.sfc .SFC .zip .ZIP</extension>
        <command label="Snes9x - Current">%EMULATOR_RETROARCH% -L %CORE_RETROARCH%\snes9x_libretro.dll %ROM%</command>
        <command label="Snes9x (Standalone)">%EMULATOR_SNES9X% %ROM%</command>
        <platform>snes</platform>
        <theme>snes</theme>
    </system>
    <system>
        <name>ps3</name>
        <fullname>Sony PlayStation 3</fullname>
        <path>%ROMPATH%\ps3</path>
        <extension>.iso .ISO .ps3 .PS3</extension>
        <command label="RPCS3 Shortcut (Standalone)">%HIDEWINDOW% %ESCAPESPECIALS% %EMULATOR_OS-SHELL% /C %ROM%</command>
        <command label="RPCS3 Directory (Standalone)">%EMULATOR_RPCS3% --no-gui %ROM%</command>
        <platform>ps3</platform>
        <theme>ps3</theme>
    </system>
    <system>
        <name>n64</name>
        <fullname>Nintendo 64</fullname>
        <path>%ROMPATH%\n64</path>
        <extension>.z64 .Z64</extension>
        <command label="Mupen64Plus-Next">%EMULATOR_RETROARCH% -L %CORE_RETROARCH%\mupen64plus_next_libretro.dll %ROM%</command>
        <platform>n64</platform>
        <theme>n64</theme>
    </system>
</systemList>
```

- [ ] **Step 3: `app/resources/systems/windows/es_find_rules.xml`**

```xml
<?xml version="1.0"?>
<ruleList>
    <emulator name="OS-SHELL">
        <rule type="systempath"><entry>cmd.exe</entry></rule>
    </emulator>
    <emulator name="RETROARCH">
        <rule type="staticpath">
            <entry>%ESPATH%\Emulators\RetroArch\retroarch.exe</entry>
        </rule>
    </emulator>
    <core name="RETROARCH">
        <rule type="corepath"><entry>%EMUPATH%\cores</entry></rule>
    </core>
    <emulator name="RPCS3">
        <rule type="staticpath"><entry>%ESPATH%\Emulators\RPCS3\rpcs3.exe</entry></rule>
    </emulator>
</ruleList>
```

- [ ] **Step 4: `data/custom_systems/es_find_rules.xml`**

```xml
<?xml version="1.0"?>
<ruleList>
    <emulator name="RPCS3">
        <rule type="staticpath"><entry>%ESPATH%\..\custom-emus\rpcs3.exe</entry></rule>
    </emulator>
</ruleList>
```

- [ ] **Step 5: `data/settings/es_settings.xml`**

```xml
<?xml version="1.0"?>
<string name="CollectionSystemsCustom" value="Canapé" />
<string name="MediaDirectory" value="" />
<string name="ROMDirectory" value="%ESPATH%\..\roms" />
```

- [ ] **Step 6: `data/gamelists/snes/gamelist.xml`**

```xml
<?xml version="1.0"?>
<gameList>
	<folder>
		<path>./_hidden</path>
		<hidden>true</hidden>
	</folder>
	<game>
		<path>./ActRaiser (France).zip</path>
		<name>ActRaiser</name>
		<desc>ActRaiser est un jeu de gestion et de plates-formes.</desc>
		<releasedate>19901216T000000</releasedate>
		<developer>Quintet</developer>
		<publisher>Enix</publisher>
		<genre>Action / Plates-formes</genre>
		<players>1</players>
		<rating>0.82</rating>
		<favorite>true</favorite>
		<playcount>3</playcount>
		<lastplayed>20261108T213000</lastplayed>
	</game>
</gameList>
```

- [ ] **Step 7: `data/gamelists/ps3/gamelist.xml`**

```xml
<?xml version="1.0"?>
<alternativeEmulator>
	<label>RPCS3 Directory (Standalone)</label>
</alternativeEmulator>
<gameList>
	<game>
		<path>./Demon's Souls.ps3</path>
		<name>Demon's Souls</name>
	</game>
</gameList>
```

(Comme dans les vraies gamelists d'ES-DE : `<alternativeEmulator>` au premier niveau, avant `<gameList>` ; vérifié sur `gamelists/arcade/gamelist.xml` de Wabfall.)

- [ ] **Step 8: `data/collections/custom-Canapé.cfg`**

```
%ROMPATH%/snes/ActRaiser (France).zip
%ROMPATH%/snes/Missing.zip
```

- [ ] **Step 9: Commit**

```bash
git add tests/fixtures
git commit -m "test: miniature ES-DE install fixture"
```

---

### Task 22: `gu-app` — réglages, pipeline d'import, résolution

**Files:**
- Create: `crates/gu-app/Cargo.toml`, `crates/gu-app/src/lib.rs`, `crates/gu-app/src/settings.rs`, `crates/gu-app/src/pipeline.rs`, `crates/gu-app/src/resolve.rs`, `crates/gu-app/tests/pipeline.rs`

- [ ] **Step 1: `Cargo.toml`**

```toml
[package]
name = "gu-app"
version.workspace = true
edition.workspace = true
license.workspace = true
publish.workspace = true

[[bin]]
name = "gameunite-cli"
path = "src/main.rs"

[dependencies]
gu-core.workspace = true
gu-esde.workspace = true
gu-pcgames.workspace = true
gu-library.workspace = true
gu-media.workspace = true
gu-launcher.workspace = true
anyhow.workspace = true
chrono.workspace = true
clap.workspace = true
dirs.workspace = true
serde.workspace = true
serde_json.workspace = true

[dev-dependencies]
tempfile.workspace = true
```

- [ ] **Step 2: `settings.rs`**

```rust
//! `settings.json` (milestone 1a subset).

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub esde_data_dir: Option<PathBuf>,
    pub esde_install_dir: Option<PathBuf>,
    pub rom_dir: Option<PathBuf>,
    pub pc_games: PcGamesSettings,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PcGamesSettings {
    pub steam: bool,
    pub epic: bool,
    pub ubisoft: bool,
    /// Keys like `steam:1145360`.
    pub exclude: Vec<String>,
}

impl Default for PcGamesSettings {
    fn default() -> Self {
        Self { steam: true, epic: true, ubisoft: true, exclude: Vec::new() }
    }
}

pub fn load_settings(path: &Path) -> anyhow::Result<Settings> {
    match std::fs::read_to_string(path) {
        Ok(s) => Ok(serde_json::from_str(&s)?),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Settings::default()),
        Err(e) => Err(e.into()),
    }
}

pub fn save_settings(path: &Path, settings: &Settings) -> anyhow::Result<()> {
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_string_pretty(settings)?)?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_file_gives_defaults_and_round_trips() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("settings.json");
        let s = load_settings(&p).unwrap();
        assert!(s.pc_games.steam);
        let s = Settings { rom_dir: Some(PathBuf::from(r"D:\Games\roms")), ..s };
        save_settings(&p, &s).unwrap();
        assert_eq!(load_settings(&p).unwrap(), s);
        assert!(std::fs::read_to_string(&p).unwrap().contains("\"romDir\""));
    }

    #[test]
    fn partial_file_keeps_defaults() {
        let s: Settings = serde_json::from_str(r#"{"pcGames":{"epic":false}}"#).unwrap();
        assert!(s.pc_games.steam && !s.pc_games.epic);
    }
}
```

- [ ] **Step 3: Test d'intégration `tests/pipeline.rs`**

```rust
use gu_app::pipeline::{build_batch, load_sources};
use gu_app::resolve::resolve_game;
use gu_app::settings::Settings;
use gu_core::MediaKind;
use gu_launcher::RealEnv;
use gu_library::{GameQuery, Library};
use gu_pcgames::{PcGame, Store};
use std::path::PathBuf;

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/esde-basic")
}

fn settings() -> Settings {
    Settings {
        esde_data_dir: Some(fixture().join("data")),
        esde_install_dir: Some(fixture().join("app")),
        ..Settings::default()
    }
}

#[test]
fn imports_the_fixture_and_resolves_commands() {
    let home = tempfile::tempdir().unwrap();
    let src = load_sources(&settings(), home.path());
    assert!(src.warnings.is_empty(), "{:?}", src.warnings);
    assert_eq!(src.systems.len(), 3);

    let pc = vec![PcGame {
        store: Store::Steam,
        id: "1145360".into(),
        name: "Hades".into(),
        install_dir: None,
        launch_uri: "steam://rungameid/1145360".into(),
    }];
    let (batch, warnings) = build_batch(&src, &pc);
    assert!(warnings.is_empty(), "{warnings:?}");
    let ids: Vec<_> = batch.systems.iter().map(|s| s.info.id.as_str()).collect();
    assert_eq!(ids, vec!["snes", "ps3", "pc"], "n64 has no game");

    let mut lib = Library::open_in_memory().unwrap();
    let report = lib.apply_import(&batch, 1).unwrap();
    assert_eq!(report.added, 4);

    let snes = lib.list_games(&GameQuery { system: Some("snes".into()), ..GameQuery::default() }).unwrap();
    let names: Vec<_> = snes.iter().map(|g| g.name.as_str()).collect();
    assert_eq!(names, vec!["ActRaiser", "Super Metroid (Europe)"], "txt and _hidden skipped");
    assert!(snes[0].favorite);
    assert_eq!(snes[0].year, Some(1990));
    let act = lib.game(snes[0].id).unwrap().unwrap();
    assert_eq!(act.media.iter().map(|(k, _)| *k).collect::<Vec<_>>(), vec![MediaKind::Cover]);
    assert_eq!(act.collections.iter().map(|(_, n)| n.as_str()).collect::<Vec<_>>(), vec!["Canapé"]);

    let r = resolve_game(&src, &lib, "snes", "ActRaiser (France).zip", &RealEnv).unwrap();
    assert!(r.program.ends_with(r"Emulators\RetroArch\retroarch.exe"), "{:?}", r.program);
    assert!(r.args.contains(r#"cores\snes9x_libretro.dll" "#), "{}", r.args);
    assert!(r.args.ends_with(r#"\snes\ActRaiser (France).zip""#), "{}", r.args);
    assert_eq!(r.label.as_deref(), Some("Snes9x - Current"));

    let r = resolve_game(&src, &lib, "ps3", "Demon's Souls.ps3", &RealEnv).unwrap();
    assert_eq!(r.label.as_deref(), Some("RPCS3 Directory (Standalone)"), "system alternative emulator");
    assert!(r.program.ends_with(r"custom-emus\rpcs3.exe"), "custom rule wins: {:?}", r.program);
    assert!(r.args.starts_with("--no-gui \""), "{}", r.args);

    let hades = lib.game_id("pc", "steam:1145360").unwrap().unwrap();
    assert_eq!(lib.game(hades).unwrap().unwrap().launch_uri.as_deref(), Some("steam://rungameid/1145360"));
}
```

- [ ] **Step 4: Vérifier que le test échoue**

Run: `cargo test -p gu-app --test pipeline`
Expected: échec de compilation (`gu_app::pipeline` n'existe pas).

- [ ] **Step 5: `lib.rs`**

```rust
//! GameUnite application layer: settings, import pipeline, game resolution.

pub mod pipeline;
pub mod resolve;
pub mod settings;
```

- [ ] **Step 6: `pipeline.rs`**

```rust
//! From ES-DE and PC stores to an import batch.

use crate::settings::Settings;
use gu_core::{AppPaths, GameMeta, SystemInfo};
use gu_esde::collections::read_collections;
use gu_esde::detect::{default_candidates, detect, EsdeLocation};
use gu_esde::find_rules::{parse_find_rules, FindRules};
use gu_esde::gamelist::{parse_gamelist, GamelistEntry};
use gu_esde::known::system_info;
use gu_esde::media::MediaIndex;
use gu_esde::scan::{scan_system, RomFile};
use gu_esde::settings::{parse_settings, EsdeSettings};
use gu_esde::systems::{merge_systems, parse_systems, SystemDef};
use gu_esde::{read_to_string, EsdeError};
use gu_library::{ImportBatch, ImportCollection, ImportGame, ImportReport, ImportSystem, Library, SeedUser};
use gu_pcgames::{PcGame, PcSources};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

/// Everything read from ES-DE before scanning ROM folders.
pub struct Sources {
    pub location: Option<EsdeLocation>,
    pub esde_settings: EsdeSettings,
    pub rom_root: PathBuf,
    pub media_root: PathBuf,
    pub systems: Vec<SystemDef>,
    pub rules: FindRules,
    pub warnings: Vec<String>,
}

impl Sources {
    pub fn espath(&self) -> Option<&Path> {
        self.location.as_ref().and_then(|l| l.install_dir.as_deref())
    }
}

fn read_xml<T>(path: &Path, parse: fn(&str) -> Result<T, EsdeError>, warnings: &mut Vec<String>) -> Option<T> {
    if !path.is_file() {
        return None;
    }
    match read_to_string(path).and_then(|s| parse(&s)) {
        Ok(v) => Some(v),
        Err(e) => {
            warnings.push(format!("{}: {e}", path.display()));
            None
        }
    }
}

/// `%ESPATH%`, `%HOME%` and a leading `~`, as in ES-DE settings.
pub fn expand_path(raw: &str, espath: Option<&Path>, home: &Path) -> PathBuf {
    let mut s = raw.to_string();
    if let Some(e) = espath {
        s = s.replace("%ESPATH%", &e.to_string_lossy());
    }
    s = s.replace("%HOME%", &home.to_string_lossy());
    if let Some(rest) = s.strip_prefix('~') {
        return home.join(rest.trim_start_matches(['/', '\\']));
    }
    PathBuf::from(s)
}

pub fn system_dir(def: &SystemDef, rom_root: &Path) -> PathBuf {
    PathBuf::from(def.path.replace("%ROMPATH%", &rom_root.to_string_lossy()))
}

pub fn load_sources(settings: &Settings, home: &Path) -> Sources {
    let (mut data_c, mut inst_c) = default_candidates(home);
    if let Some(d) = &settings.esde_data_dir {
        data_c.insert(0, d.clone());
    }
    if let Some(d) = &settings.esde_install_dir {
        inst_c.insert(0, d.clone());
    }
    let location = detect(&data_c, &inst_c);
    let mut warnings = Vec::new();
    let espath = location.as_ref().and_then(|l| l.install_dir.clone());
    let data_dir = location.as_ref().map(|l| l.data_dir.clone());

    let esde_settings = data_dir
        .as_ref()
        .and_then(|d| read_xml(&d.join("settings/es_settings.xml"), parse_settings, &mut warnings))
        .unwrap_or_default();
    let rom_root = settings
        .rom_dir
        .clone()
        .or_else(|| esde_settings.rom_directory.as_deref().map(|r| expand_path(r, espath.as_deref(), home)))
        .unwrap_or_else(|| home.join("ROMs"));
    let media_root = esde_settings
        .media_directory
        .as_deref()
        .map(|m| expand_path(m, espath.as_deref(), home))
        .or_else(|| data_dir.as_ref().map(|d| d.join("downloaded_media")))
        .unwrap_or_else(|| home.join("ES-DE/downloaded_media"));

    let bundled = location.as_ref().and_then(EsdeLocation::systems_dir);
    if location.is_some() && bundled.is_none() {
        warnings.push("ES-DE install folder not found: only custom systems are used".into());
    }
    let base_systems = bundled
        .as_ref()
        .and_then(|d| read_xml(&d.join("es_systems.xml"), parse_systems, &mut warnings))
        .unwrap_or_default();
    let custom_systems = data_dir
        .as_ref()
        .and_then(|d| read_xml(&d.join("custom_systems/es_systems.xml"), parse_systems, &mut warnings))
        .unwrap_or_default();
    let base_rules = bundled
        .as_ref()
        .and_then(|d| read_xml(&d.join("es_find_rules.xml"), parse_find_rules, &mut warnings))
        .unwrap_or_default();
    let custom_rules = data_dir
        .as_ref()
        .and_then(|d| read_xml(&d.join("custom_systems/es_find_rules.xml"), parse_find_rules, &mut warnings))
        .unwrap_or_default();

    Sources {
        location,
        esde_settings,
        rom_root,
        media_root,
        systems: merge_systems(base_systems, custom_systems),
        rules: base_rules.merge(custom_rules),
        warnings,
    }
}

/// File name without its extension; a folder game keeps its full name unless its
/// extension is one of the system's (`Demon's Souls.ps3` → `Demon's Souls`,
/// `Super Mario Bros. U` stays whole).
fn default_name(rel_path: &str, is_dir: bool, extensions: &[String]) -> String {
    let file = rel_path.rsplit('/').next().unwrap_or(rel_path);
    if is_dir {
        let ext = file.rfind('.').map(|i| file[i..].to_lowercase());
        if !ext.is_some_and(|e| extensions.contains(&e)) {
            return file.to_string();
        }
    }
    Path::new(rel_path)
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| rel_path.to_string())
}

fn esde_game(rom: &RomFile, entry: Option<&GamelistEntry>, media: &MediaIndex, extensions: &[String]) -> ImportGame {
    let mut g = ImportGame::new(&rom.rel_path, default_name(&rom.rel_path, rom.is_dir, extensions), "esde");
    g.is_dir = rom.is_dir;
    g.media = media.lookup(&rom.rel_path, rom.is_dir);
    if let Some(e) = entry {
        g.meta = GameMeta {
            name: e.name.clone().unwrap_or(g.meta.name),
            description: e.description.clone(),
            release_date: e.release_date.clone(),
            developer: e.developer.clone(),
            publisher: e.publisher.clone(),
            genre: e.genre.clone(),
            players_min: e.players.map(|p| p.0),
            players_max: e.players.map(|p| p.1),
            rating: e.rating,
            kid_friendly: e.kidgame,
            hidden: e.hidden,
        };
        g.alt_emulator = e.altemulator.clone();
        g.folderlink = e.folderlink.clone();
        g.seed_user = Some(SeedUser {
            favorite: e.favorite,
            play_count: e.playcount,
            playtime_s: e.playtime_s,
            last_played: e.lastplayed,
        });
    }
    g
}

fn pc_system(games: &[PcGame], order: usize) -> ImportSystem {
    ImportSystem {
        info: SystemInfo {
            id: "pc".into(),
            name: "PC".into(),
            full_name: "PC (Windows)".into(),
            manufacturer: Some("PC".into()),
            year: None,
            rom_dir: PathBuf::new(),
            extensions: Vec::new(),
            platform_ids: vec!["pc".into()],
            sort_order: order as i64,
            hidden: false,
        },
        alt_emulator: None,
        games: games
            .iter()
            .map(|p| {
                let mut g = ImportGame::new(p.key(), p.name.clone(), p.store.prefix());
                g.launch_uri = Some(p.launch_uri.clone());
                g
            })
            .collect(),
    }
}

pub fn build_batch(src: &Sources, pc_games: &[PcGame]) -> (ImportBatch, Vec<String>) {
    let mut warnings = Vec::new();
    let mut systems = Vec::new();
    for (order, def) in src.systems.iter().enumerate() {
        let dir = system_dir(def, &src.rom_root);
        if !dir.is_dir() {
            continue;
        }
        let gamelist = src
            .location
            .as_ref()
            .and_then(|l| read_xml(&l.data_dir.join("gamelists").join(&def.name).join("gamelist.xml"), parse_gamelist, &mut warnings))
            .unwrap_or_default();
        let skip: HashSet<String> = gamelist
            .entries
            .iter()
            .filter(|e| e.is_folder && e.hidden)
            .map(|e| e.path.to_lowercase())
            .collect();
        // Folder games without a system extension (Wii U `code/*.rpx`, Xbox 360 GOD):
        // ES-DE keeps them as <folder> entries with a <folderlink>.
        let folder_games: HashSet<String> = gamelist
            .entries
            .iter()
            .filter(|e| e.is_folder && !e.hidden && e.folderlink.is_some())
            .map(|e| e.path.to_lowercase())
            .collect();
        let by_path: HashMap<&str, &GamelistEntry> = gamelist
            .entries
            .iter()
            .filter(|e| !e.is_folder || e.folderlink.is_some())
            .map(|e| (e.path.as_str(), e))
            .collect();
        let media = MediaIndex::build(&src.media_root, &def.name);
        let games: Vec<ImportGame> = scan_system(&dir, &def.extensions, &skip, &folder_games)
            .iter()
            .map(|rom| esde_game(rom, by_path.get(rom.rel_path.as_str()).copied(), &media, &def.extensions))
            .collect();
        if games.is_empty() {
            continue;
        }
        systems.push(ImportSystem {
            info: system_info(def, dir, order as i64),
            alt_emulator: gamelist.alternative_emulator.clone(),
            games,
        });
    }
    if !pc_games.is_empty() {
        systems.push(pc_system(pc_games, src.systems.len()));
    }

    let mut collections = Vec::new();
    if let Some(l) = &src.location {
        let (mut cols, w) = read_collections(&l.data_dir.join("collections"));
        warnings.extend(w);
        let order = &src.esde_settings.custom_collections;
        cols.sort_by_key(|c| (order.iter().position(|n| *n == c.name).unwrap_or(usize::MAX), c.name.clone()));
        collections = cols
            .into_iter()
            .map(|c| ImportCollection { name: c.name, games: c.games })
            .collect();
    }
    (ImportBatch { systems, collections }, warnings)
}

/// Full import: ES-DE + PC stores into the database at `paths`.
pub fn run_import(paths: &AppPaths, settings: &Settings, home: &Path) -> anyhow::Result<(ImportReport, Vec<String>)> {
    let src = load_sources(settings, home);
    let pc_settings = &settings.pc_games;
    let pc: Vec<PcGame> = gu_pcgames::detect_all(PcSources {
        steam: pc_settings.steam,
        epic: pc_settings.epic,
        ubisoft: pc_settings.ubisoft,
    })
    .into_iter()
    .filter(|g| !pc_settings.exclude.contains(&g.key()))
    .collect();
    let (batch, more) = build_batch(&src, &pc);
    let mut warnings = src.warnings.clone();
    warnings.extend(more);
    paths.ensure_dirs()?;
    let mut lib = Library::open(&paths.db_path())?;
    let report = lib.apply_import(&batch, chrono::Utc::now().timestamp())?;
    Ok((report, warnings))
}
```

- [ ] **Step 7: `resolve.rs`**

```rust
//! Resolving a library game to a launch command.

use crate::pipeline::{system_dir, Sources};
use anyhow::{anyhow, Context};
use gu_launcher::{choose_command, resolve, HostEnv, LaunchContext, Resolved};
use gu_library::Library;

pub fn resolve_game(src: &Sources, lib: &Library, system: &str, path: &str, env: &dyn HostEnv) -> anyhow::Result<Resolved> {
    let def = src
        .systems
        .iter()
        .find(|s| s.name == system)
        .ok_or_else(|| anyhow!("unknown system {system}"))?;
    let (sys_alt, game_alt) = lib.alt_emulators(system, path)?;
    let cmd = choose_command(def, sys_alt.as_deref(), game_alt.as_deref())?;
    let dir = system_dir(def, &src.rom_root);
    let ctx = LaunchContext {
        rom_root: &src.rom_root,
        system_dir: &dir,
        game_path: path,
        espath: src.espath(),
        rules: &src.rules,
    };
    let mut r = resolve(&cmd.template, &ctx, env)
        .with_context(|| format!("{system}/{path} with \"{}\"", cmd.label.as_deref().unwrap_or("default")))?;
    r.label = cmd.label.clone();
    Ok(r)
}
```

Créer `src/main.rs` minimal pour que le binaire compile (remplacé à la tâche 23) :

```rust
fn main() {}
```

- [ ] **Step 8: Tests**

Run: `cargo test -p gu-app`
Expected: 2 tests unitaires + 1 test d'intégration PASS.

- [ ] **Step 9: Commit**

```bash
git add crates/gu-app Cargo.lock
git commit -m "feat(app): settings, ES-DE import pipeline and game resolution"
```

---

### Task 23: `gameunite-cli`, CI, vérification sur la vraie ludothèque

**Files:**
- Modify: `crates/gu-app/src/main.rs`, `docs/superpowers/specs/2026-11-11-gameunite-design.md`, `README.md`
- Create: `.github/workflows/ci.yml`

- [ ] **Step 1: `main.rs`**

```rust
//! `gameunite-cli`: milestone 1a tools. The `gameunite` executable (milestone 1b)
//! will offer the same commands.

use anyhow::{anyhow, bail, Context};
use clap::{Parser, Subcommand};
use gu_app::pipeline::{load_sources, run_import, PC_SYSTEM};
use gu_app::resolve::resolve_game;
use gu_app::settings::load_settings;
use gu_core::AppPaths;
use gu_launcher::{open_uri, spawn, RealEnv};
use gu_library::{GameQuery, Library, SortBy};

#[derive(Parser)]
#[command(name = "gameunite-cli", about = "GameUnite core tools")]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Import ES-DE and PC games into the library.
    Import,
    /// Show the command that would launch <system>/<file>.
    Resolve { game: String },
    /// Resolve the first game of every system.
    CheckSystems,
    /// Launch <system>/<file>, or steam:<appid> / epic:<app> / ubisoft:<id>.
    Launch { game: String },
    /// List games as JSON: favorites, recent, collection:<name>, search:<text>.
    List {
        what: String,
        #[arg(long, default_value_t = 50)]
        limit: u32,
    },
    /// Library counts per system and collection.
    Stats,
}

fn split_game(arg: &str) -> anyhow::Result<(&str, &str)> {
    if let Some((store, _)) = arg.split_once(':') {
        if ["steam", "epic", "ubisoft"].contains(&store) {
            return Ok((PC_SYSTEM, arg));
        }
    }
    arg.split_once('/').ok_or_else(|| anyhow!("expected <system>/<file>, got {arg}"))
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    let paths = AppPaths::detect();
    let settings = load_settings(&paths.settings_path())?;
    let home = dirs::home_dir().context("no home folder")?;
    match cli.cmd {
        Cmd::Import => {
            let started = std::time::Instant::now();
            let (r, warnings) = run_import(&paths, &settings, &home)?;
            for w in &warnings {
                eprintln!("warning: {w}");
            }
            println!(
                "added {} · updated {} · removed {} · reattached {} · {:.1} s · {}",
                r.added, r.updated, r.removed, r.reattached, started.elapsed().as_secs_f32(), paths.db_path().display()
            );
        }
        Cmd::Resolve { game } => {
            let (system, path) = split_game(&game)?;
            let lib = Library::open(&paths.db_path())?;
            let src = load_sources(&settings, &home);
            let r = resolve_game(&src, &lib, system, path, &RealEnv)?;
            println!("{}", serde_json::to_string_pretty(&r)?);
        }
        Cmd::CheckSystems => {
            let lib = Library::open(&paths.db_path())?;
            let src = load_sources(&settings, &home);
            let mut failures = 0;
            for s in lib.systems()?.iter().filter(|s| s.info.id != PC_SYSTEM) {
                let q = GameQuery { system: Some(s.info.id.clone()), limit: 1, ..GameQuery::default() };
                let Some(first) = lib.list_games(&q)?.into_iter().next() else { continue };
                let detail = lib.game(first.id)?.context("game vanished")?;
                match resolve_game(&src, &lib, &s.info.id, &detail.path, &RealEnv) {
                    Ok(r) => println!(
                        "OK   {:<12} {:<34} {}",
                        s.info.id,
                        r.label.unwrap_or_default(),
                        r.program.display()
                    ),
                    Err(e) => {
                        failures += 1;
                        println!("ERR  {:<12} {:#}", s.info.id, e);
                    }
                }
            }
            if failures > 0 {
                bail!("{failures} system(s) cannot launch");
            }
        }
        Cmd::Launch { game } => {
            let (system, path) = split_game(&game)?;
            let lib = Library::open(&paths.db_path())?;
            if system == PC_SYSTEM {
                let id = lib.game_id(PC_SYSTEM, path)?.ok_or_else(|| anyhow!("{path} is not in the library"))?;
                let uri = lib.game(id)?.and_then(|d| d.launch_uri).context("no launch URI")?;
                open_uri(&uri)?;
                println!("opened {uri}");
            } else {
                let src = load_sources(&settings, &home);
                let r = resolve_game(&src, &lib, system, path, &RealEnv)?;
                let child = spawn(&r).with_context(|| format!("starting {}", r.program.display()))?;
                println!("started pid {} · {}", child.id(), r.command_line);
            }
        }
        Cmd::List { what, limit } => {
            let lib = Library::open(&paths.db_path())?;
            let games = match what.split_once(':') {
                Some(("collection", name)) => {
                    let col = lib.collections()?.into_iter().find(|c| c.name == name).ok_or_else(|| anyhow!("no collection {name}"))?;
                    lib.list_games(&GameQuery { collection: Some(col.id), sort: SortBy::Position, limit, ..GameQuery::default() })?
                }
                Some(("search", text)) => lib.search(text, limit)?,
                _ => match what.as_str() {
                    "favorites" => lib.list_games(&GameQuery { favorites_only: true, limit, ..GameQuery::default() })?,
                    "recent" => lib.list_games(&GameQuery { played_only: true, sort: SortBy::LastPlayedDesc, limit, ..GameQuery::default() })?,
                    other => bail!("unknown list {other}"),
                },
            };
            println!("{}", serde_json::to_string_pretty(&games)?);
        }
        Cmd::Stats => {
            let lib = Library::open(&paths.db_path())?;
            let systems = lib.systems()?;
            let total: i64 = systems.iter().map(|s| s.game_count).sum();
            for s in &systems {
                println!("{:<12} {:>5}  {}", s.info.id, s.game_count, s.info.name);
            }
            println!("{} systems · {total} games · {} collections", systems.len(), lib.collections()?.len());
        }
    }
    Ok(())
}
```

- [ ] **Step 2: Compiler et clippy**

Run: `cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --all && cargo test --workspace`
Expected: aucun avertissement, tous les tests PASS. Corriger ce que clippy signale (souvent `needless_borrow`, `too_many_arguments` : ajouter `#[allow(clippy::too_many_arguments)]` seulement si la fonction suit la forme imposée par ES-DE).

- [ ] **Step 3: CI `.github/workflows/ci.yml`**

```yaml
name: CI
on:
  push:
    branches: [main]
  pull_request:

jobs:
  rust:
    runs-on: windows-latest
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@stable
        with:
          components: rustfmt, clippy
      - uses: Swatinem/rust-cache@v2
      - run: cargo fmt --all --check
      - run: cargo clippy --workspace --all-targets -- -D warnings
      - run: cargo test --workspace
```

- [ ] **Step 4: Import réel (ES-DE fermé n'est pas nécessaire : lecture seule)**

Run: `cargo run --release -p gu-app --bin gameunite-cli -- import`
Expected : ligne `added ~2700 · … · < 10 s · C:\Users\Wabfall\AppData\Roaming\GameUnite\gameunite.db`. Les avertissements éventuels désignent des gamelists illisibles : en ouvrir une, comprendre la cause (caractère non échappé, encodage), corriger le **parseur** si ES-DE l'accepte, sinon noter le fichier.

Run: `cargo run --release -p gu-app --bin gameunite-cli -- stats`
Expected : les ~35 systèmes de Wabfall (snes, gba, ps2, switch, wiiu, windows, pc…) avec des nombres proches de ceux d'ES-DE (2 625 jeux visibles le 08/11/2026, plus les jeux PC). Écart de plus de 2 % sur un système : comparer `ls D:/Games/roms/<système>` et la liste importée.

- [ ] **Step 5: Lancement de chaque console**

Run: `cargo run --release -p gu-app --bin gameunite-cli -- check-systems`
Expected : une ligne `OK` par système (RetroArch de Scoop trouvé par la règle personnalisée `%ESPATH%\..\..\retroarch\current\retroarch.exe`, PCSX2, Dolphin, Eden, Cemu, RPCS3 « Directory », Xenia, xemu, Azahar…). Pour chaque `ERR` : lire le message (règles essayées), comparer avec ce que fait ES-DE pour ce système, corriger le code s'il s'écarte d'ES-DE.

Run: `cargo run --release -p gu-app --bin gameunite-cli -- list search:emeraude --limit 3`
Expected : Pokémon Émeraude en tête.

Run (un jeu SNES, un PS2, un Switch, un jeu Steam) :
```bash
cargo run --release -p gu-app --bin gameunite-cli -- launch "snes/<fichier vu dans stats ou list>"
cargo run --release -p gu-app --bin gameunite-cli -- launch steam:<appid>
```
Expected : l'émulateur s'ouvre sur le jeu avec les mêmes réglages qu'en le lançant depuis ES-DE ; Steam lance le jeu.

- [ ] **Step 6: Reporter les écarts dans la spec**

Dans `docs/superpowers/specs/2026-11-11-gameunite-design.md` :
- 5.2 : ajouter à `systems` la colonne `alt_emulator`, à `games` les colonnes `is_dir`, `launch_uri`, `alt_emulator`, `folderlink` ;
- 6.1 : remplacer « `%CORE_<NOM>%` par la règle `core` » par « `%CORE_<NOM>%\<fichier>` par la règle `corepath` (`%EMUPATH%` = dossier de l'émulateur) » ;
- 13 : jalon 1 découpé en 1a (cœur + `gameunite-cli`) et 1b (interface), plans `2026-11-11-jalon-1a-coeur.md` et le suivant ; lecture des émulateurs alternatifs d'ES-DE avancée en 1a.

Dans `README.md`, remplacer la ligne « Statut » par :

```markdown
Statut : jalon 1a (cœur Rust) en cours. Outil de test : `cargo run -p gu-app --bin gameunite-cli -- import | stats | check-systems | resolve <système>/<fichier> | launch <jeu> | list favorites`.
```

- [ ] **Step 7: Commit**

```bash
git add crates/gu-app .github docs README.md
git commit -m "feat(app): gameunite-cli (import, resolve, check-systems, launch, list, stats) and CI"
```

---

## Vérifications manuelles de fin du jalon 1a

- [ ] `cargo test --workspace` vert, `cargo clippy -- -D warnings` propre.
- [ ] Import de la vraie ludothèque en moins de 10 s, réimport sans changement : `added 0 · removed 0`.
- [ ] Un favori basculé en base (`toggle_favorite` via un test ou SQLite) survit à un réimport.
- [ ] `check-systems` : aucune ligne `ERR`.
- [ ] Un jeu lancé par console majeure (SNES, PS1, PS2, GameCube, Wii, Switch, PS3, 3DS) et un jeu Steam démarrent comme depuis ES-DE.
- [ ] Rien n'a été écrit dans le dossier d'ES-DE (`git status` du dépôt ref-configs inchangé pour `pc/es-de/`, dates des `gamelist.xml` inchangées).
