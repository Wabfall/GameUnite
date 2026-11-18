# Jalon 1b — application Tauri et interface : plan d'implémentation

> **Status:** done, merged into `main` in November 2026. The checkboxes below were not ticked as the work went: they are not open work.

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** livrer `GameUnite.exe` : l'interface de salon du prototype validé, branchée sur le cœur Rust du 1a (bibliothèque réelle, images et vidéos servies par `gu://`, manettes lues par le cœur, lancement simple), en français et en anglais.

**Architecture:** une crate Tauri 2 `gameunite` (`src-tauri/`) assemble les crates du 1a (via `gu-app`) et une nouvelle crate `gu-input` (gilrs). L'interface (`ui/`, Svelte 5 + TypeScript + Vite) reprend le DOM, le CSS et le moteur de focus du prototype (`docs/maquettes/prototype/salon.template.html`) ; elle ne touche jamais le disque : données par commandes Tauri typées (types générés par `ts-rs`), images et vidéos par le protocole `gu://`.

**Tech Stack:** Rust 1.95 (MSVC), Tauri 2, ts-rs 10, gilrs 0.11, tracing ; Node 24, Svelte 5, Vite, TypeScript, Vitest + jsdom, @fontsource (Inter, Inter Tight).

---

## Critère de fin (spec §13, jalon 1)

La ludothèque de Wabfall (2 826 jeux) s'affiche entière et fluide (Accueil, Consoles, Collections, Favoris, Recherche, pages console/collection, fiche, aperçus vidéo), à la manette comme au clavier et à la souris, et un jeu de chaque console se lance depuis la fiche.

## Décisions prises pour ce plan (points de la spec §17 « à trancher avant le 1b »)

- **Génération des types TypeScript : `ts-rs` au lieu de `specta`/`tauri-specta`** (ces derniers étaient encore en release candidate). Les types échangés dérivent `ts_rs::TS` ; `cargo test` écrit `ui/src/lib/bindings/*.ts` (versionnés ; la CI vérifie qu'ils sont à jour). Les appels (`invoke`) sont écrits à la main dans `ui/src/lib/api.ts`, un par commande. Les `i64` sont annotés `#[ts(type = "number")]` (sinon `bigint`).
- **Doublons `windows` ↔ `pcgames`** : réglage `pcGames.hideEsdeDuplicates` (vrai par défaut). Une entrée du système ES-DE `windows` n'est pas importée quand son fichier (`.bat`, `.cmd`, `.url`) contient `steam://rungameid/<appid>` d'un jeu Steam détecté, ou quand son nom normalisé (lettres et chiffres en minuscules) est celui d'un jeu PC détecté (couvre les raccourcis Epic/Ubisoft lancés par Steam, dont l'identifiant 64 bits ne correspond à aucun appid). Les autres entrées `windows` (Minecraft, PokeMMO…) restent.
- **Jeux de boutiques** : `games.install_dir` (migration 0002) et images Steam importées depuis `appcache/librarycache/<appid>/` (jaquette `library_600x900`, illustration `library_hero`, logo `logo.png`, aussi dans un sous-dossier).
- **Types échangés** (§17) : petites structures au lieu de tuples (`CollectionRef`), plus aucun chemin de fichier dans les résumés : `GameSummary.media` liste les types de médias présents, l'interface demande `gu://…/<id>/<kind>`. Ajout du nom de la console (`systemName`) et d'un extrait de description (`excerpt`, 280 caractères) dans les résumés ; recherche paginée (`offset`, `limit`) ; une « illustration » par console et par collection (`artGame` : le jeu le mieux noté qui a une illustration ou une capture).
- **Protocole** : `gu://localhost/<id>/<kind>[?s=poster|wide|backdrop]` (sous Windows, WebView2 l'expose en `http://gu.localhost/…`). `<kind>` est un `MediaKind` ou `art` (première image présente parmi illustration, capture, écran titre, jaquette). Sans `s`, le fichier d'origine est servi, avec requêtes partielles (`Range`) pour les vidéos. Le protocole lit la base par une seconde connexion en lecture seule (`Library::open_read_only`).
- **Accès concurrent** : `Mutex<Library>` (lecture-écriture) pour les commandes, `Mutex<Library>` en lecture seule pour le protocole ; l'import tourne dans un fil à part avec sa propre connexion (WAL).
- **Import** : à chaque démarrage, en arrière-plan (1 s chez Wabfall) ; l'interface s'affiche aussitôt avec la base existante puis se recharge sur l'événement `library_changed`.
- **Groupes de collections** : `collections.group_name` (vide après un import ES-DE) ; l'écran Collections regroupe par groupe, sans groupe → « Collections ». L'édition des groupes arrive au jalon 3.
- **Hors 1b** (inchangé) : suppression douce des jeux absents, `emulator_override`, surveillance et temps de jeu (jalon 2) ; Surprends-moi, saut par lettre, menu rapide (jalon 3). Le bouton Select émet déjà `select` et LT/RT `page_prev`/`page_next`, sans action.
- **Grilles longues** : au lieu d'une virtualisation complète, rendu par tranches de 120 vignettes (la suivante quand le focus ou le défilement approche de la fin) + `content-visibility: auto` sur les vignettes ; images chargées en `loading="lazy"`.
- **Thème** : en 1b, le thème Salon est la feuille `ui/src/styles/salon.css` (variables CSS du prototype) ; le format `themes/<nom>/theme.json` arrive au jalon 5. Polices embarquées par `@fontsource`, jamais téléchargées.
- **Son des aperçus** : WebView2 lancé avec `--autoplay-policy=no-user-gesture-required` (sinon une action de manette, lue par le cœur, ne compte pas comme geste de l'utilisateur) ; le son reste coupé jusqu'à la première action, comme dans la spec.

## Fichiers

```
Cargo.toml                          + membre src-tauri, + ts-rs, gilrs, tauri, tracing
.cargo/config.toml                  TS_RS_EXPORT_DIR = ui/src/lib/bindings
package.json                        CLI Tauri (npm run tauri dev|build) à la racine
crates/gu-core/src/model.rs         MediaKind : TS
crates/gu-library/migrations/0002_install_dir.sql
crates/gu-library/src/
  import.rs                         install_dir
  query.rs                          types échangés remaniés, media_path, art_game, added_since
  search.rs                         recherche paginée
  home.rs                           (nouveau) rangées d'accueil de home.json
  lib.rs                            open_read_only, excerpt
crates/gu-pcgames/src/{lib,steam,epic,ubisoft}.rs   images Steam
crates/gu-app/src/
  pipeline.rs                       doublons windows/pcgames, install_dir, images
  settings.rs                       language, input, hideEsdeDuplicates
  home.rs + home_default.json       (nouveau) chargement de home.json
crates/gu-media/src/range.rs        (nouveau) Range HTTP, types MIME
crates/gu-input/                    (nouvelle crate) manettes : commandes, répétition, glyphes
src-tauri/
  Cargo.toml build.rs tauri.conf.json capabilities/default.json icons/
  src/main.rs                       assemblage, journal, fenêtre
  src/state.rs                      AppState (bibliothèque, réglages, import, lancement)
  src/commands.rs                   commandes Tauri
  src/protocol.rs                   protocole gu://
  src/input.rs                      fil des manettes → événements
scripts/make-icon.mjs               icône source (PNG 1024) générée sans dépendance
ui/
  package.json vite.config.ts svelte.config.js tsconfig.json index.html
  src/main.ts src/App.svelte
  src/styles/salon.css              CSS du prototype
  src/lib/bindings/                 types générés (ts-rs)
  src/lib/api.ts media.ts format.ts glyphs.ts ui.svelte.ts
  src/lib/i18n/{index.ts,fr.json,en.json}
  src/lib/focus/{spatial.ts,engine.ts}
  src/components/{Stage,TopBar,Hints,Toast,Poster,Wide,SystemTile,CollectionTile,MoreTile,ListPage}.svelte
  src/views/{Home,Systems,Collections,Favorites,Search,SystemPage,CollectionPage,Game}.svelte
.github/workflows/ci.yml            + Node, svelte-check, Vitest, build Tauri, bindings à jour
```

## Rappels d'environnement

- `cargo` est dans `~/.cargo/bin`, absent du PATH de Git Bash : préfixer `export PATH="$HOME/.cargo/bin:$PATH";` aux commandes Bash.
- Code, identifiants et messages de commit en anglais ; textes de l'interface en français et en anglais.
- Avant chaque commit Rust : `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`.
- Branche de travail : `jalon-1b` (créée à la tâche 1).

---

# Partie A — cœur Rust

### Task 1: Branche, migration 0002 et dossier d'installation des jeux PC

**Files:**
- Create: `crates/gu-library/migrations/0002_install_dir.sql`
- Modify: `crates/gu-library/src/lib.rs` (MIGRATIONS, tests)
- Modify: `crates/gu-library/src/import.rs` (ImportGame, INSERT_SQL, update_sql, insert_game, update_game)
- Modify: `crates/gu-library/src/query.rs` (GameDetail.install_dir)

- [ ] **Step 1: Se placer sur la branche** (créée avec le commit de ce plan)

```bash
cd /c/Users/Wabfall/Documents/Git/GameUnite && git checkout jalon-1b && git status --short
```

Expected: branche `jalon-1b`, arbre propre.

- [ ] **Step 2: Écrire le test qui échoue** — dans `crates/gu-library/src/import.rs`, module `tests` (en créer un à la fin du fichier s'il n'existe pas, avec `use super::*;`) :

```rust
#[test]
fn stores_install_dir() {
    let mut lib = Library::open_in_memory().unwrap();
    let mut g = ImportGame::new("steam:42", "Hades", "steam");
    g.install_dir = Some(PathBuf::from(r"D:\SteamLibrary\steamapps\common\Hades"));
    let sys = ImportSystem {
        info: SystemInfo {
            id: "pcgames".into(),
            name: "PC".into(),
            full_name: "PC".into(),
            manufacturer: None,
            year: None,
            rom_dir: PathBuf::new(),
            extensions: vec![],
            platform_ids: vec![],
            sort_order: 0,
            hidden: false,
        },
        alt_emulator: None,
        games: vec![g.clone()],
    };
    lib.apply_import(&ImportBatch { systems: vec![sys.clone()], collections: vec![] }, 1)
        .unwrap();
    let id = lib.game_id("pcgames", "steam:42").unwrap().unwrap();
    assert_eq!(
        lib.game(id).unwrap().unwrap().install_dir.as_deref(),
        Some(r"D:\SteamLibrary\steamapps\common\Hades")
    );
    // An update rewrites it.
    let mut sys2 = sys;
    sys2.games[0].install_dir = Some(PathBuf::from(r"E:\Hades"));
    lib.apply_import(&ImportBatch { systems: vec![sys2], collections: vec![] }, 2)
        .unwrap();
    assert_eq!(
        lib.game(id).unwrap().unwrap().install_dir.as_deref(),
        Some(r"E:\Hades")
    );
}
```

- [ ] **Step 3: Lancer le test, il doit échouer à la compilation**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-library stores_install_dir`
Expected: FAIL — `no field install_dir on type ImportGame`.

- [ ] **Step 4: Migration** — créer `crates/gu-library/migrations/0002_install_dir.sql` :

```sql
ALTER TABLE games ADD COLUMN install_dir TEXT;
```

et dans `crates/gu-library/src/lib.rs` :

```rust
const MIGRATIONS: &[&str] = &[
    include_str!("../migrations/0001_init.sql"),
    include_str!("../migrations/0002_install_dir.sql"),
];
```

Dans le test `creates_schema_and_reopens`, remplacer les deux `assert_eq!(lib.schema_version().unwrap(), 1);` par `assert_eq!(lib.schema_version().unwrap(), MIGRATIONS.len() as i64);`.

Ajouter ce test dans le module `tests` de `lib.rs` :

```rust
#[test]
fn migrating_an_old_database_makes_a_backup() {
    let tmp = tempfile::tempdir().unwrap();
    let db = tmp.path().join("gameunite.db");
    {
        let conn = rusqlite::Connection::open(&db).unwrap();
        conn.execute_batch(MIGRATIONS[0]).unwrap();
        conn.pragma_update(None, "user_version", 1).unwrap();
    }
    let lib = Library::open(&db).unwrap();
    assert_eq!(lib.schema_version().unwrap(), 2);
    let backups = std::fs::read_dir(tmp.path())
        .unwrap()
        .filter(|e| e.as_ref().unwrap().file_name().to_string_lossy().contains(".bak-"))
        .count();
    assert_eq!(backups, 1);
}
```

- [ ] **Step 5: `ImportGame.install_dir`** — dans `import.rs` :

ajouter le champ à la structure (après `folderlink`) :

```rust
    /// Install folder of a PC store game (process monitoring, milestone 2).
    pub install_dir: Option<PathBuf>,
```

et `install_dir: None,` dans `ImportGame::new`.

Remplacer `INSERT_SQL` par :

```rust
const INSERT_SQL: &str = "INSERT INTO games (system_id, path, name, description, release_date, developer, publisher, \
    genre, players_min, players_max, rating, kid_friendly, hidden, sort_name, is_dir, source, launch_uri, \
    alt_emulator, folderlink, install_dir, added_at, updated_at) \
    VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?21, ?20, ?20)";
```

Dans `update_sql()`, remplacer `folderlink = ?18, updated_at = ?19` par `folderlink = ?18, install_dir = ?20, updated_at = ?19`.

Ajouter une fonction :

```rust
fn dir_text(p: &Option<PathBuf>) -> Option<String> {
    p.as_ref().map(|p| p.to_string_lossy().into_owned())
}
```

Dans `insert_game`, après `now` dans `params![…]`, ajouter `dir_text(&g.install_dir)` (21ᵉ paramètre). Dans `update_game`, après `now`, ajouter `dir_text(&g.install_dir)` (20ᵉ paramètre).

- [ ] **Step 6: `GameDetail.install_dir`** — dans `query.rs`, ajouter `pub install_dir: Option<String>,` à `GameDetail` (après `folderlink`), ajouter `install_dir` à la fin de la liste de colonnes du `SELECT path, is_dir, …, folderlink FROM games WHERE id = ?1` de `Library::game`, et `install_dir: r.get(10)?,` dans la construction.

- [ ] **Step 7: Lancer les tests**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-library`
Expected: PASS (dont `stores_install_dir`, `migrating_an_old_database_makes_a_backup`).

- [ ] **Step 8: Commit**

```bash
cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
git add crates/gu-library
git commit -m "feat(library): migration 0002, install_dir of PC games"
```

### Task 2: Images Steam et dossier d'installation à l'import

**Files:**
- Modify: `crates/gu-pcgames/Cargo.toml` (+ gu-core)
- Modify: `crates/gu-pcgames/src/lib.rs` (PcGame.images)
- Modify: `crates/gu-pcgames/src/steam.rs` (library_images)
- Modify: `crates/gu-pcgames/src/epic.rs`, `crates/gu-pcgames/src/ubisoft.rs` (images: Vec::new())
- Modify: `crates/gu-app/src/pipeline.rs` (pc_system)
- Modify: `crates/gu-app/tests/pipeline.rs` (constructeur PcGame)

- [ ] **Step 1: Écrire le test qui échoue** — dans le module `tests` de `crates/gu-pcgames/src/steam.rs` :

```rust
#[test]
fn finds_library_images_also_in_subfolders() {
    let tmp = tempfile::tempdir().unwrap();
    let cache = tmp.path().join("appcache/librarycache/42");
    fs::create_dir_all(cache.join("4b6cf07")).unwrap();
    fs::write(cache.join("library_600x900.jpg"), b"x").unwrap();
    fs::write(cache.join("4b6cf07/logo.png"), b"x").unwrap();
    fs::write(cache.join("header.jpg"), b"x").unwrap();
    let imgs = library_images(tmp.path(), "42");
    assert_eq!(
        imgs,
        vec![
            (MediaKind::Cover, cache.join("library_600x900.jpg")),
            (MediaKind::Marquee, cache.join("4b6cf07/logo.png")),
        ]
    );
    assert!(library_images(tmp.path(), "43").is_empty());
}
```

- [ ] **Step 2: Lancer, il doit échouer**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-pcgames finds_library_images`
Expected: FAIL — `cannot find function library_images`.

- [ ] **Step 3: Implémenter**

`crates/gu-pcgames/Cargo.toml`, sous `[dependencies]` : `gu-core.workspace = true`.

`crates/gu-pcgames/src/lib.rs` : `use gu_core::MediaKind;` et, dans `PcGame`, après `launch_uri` :

```rust
    /// Local images (Steam's library cache); empty for Epic and Ubisoft.
    pub images: Vec<(MediaKind, PathBuf)>,
```

Ajouter `images: Vec::new(),` dans chaque `PcGame { … }` de `epic.rs`, `ubisoft.rs`, `steam.rs` (`read_manifest`) et dans `crates/gu-app/tests/pipeline.rs`.

`crates/gu-pcgames/src/steam.rs` : `use gu_core::MediaKind;` en tête, puis :

```rust
/// Images Steam keeps for its library view: `appcache/librarycache/<appid>/<file>`,
/// sometimes one folder deeper (`<appid>/<hash>/<file>`).
pub fn library_images(steam_dir: &Path, appid: &str) -> Vec<(MediaKind, PathBuf)> {
    const FILES: [(&str, MediaKind); 3] = [
        ("library_600x900.jpg", MediaKind::Cover),
        ("library_hero.jpg", MediaKind::Fanart),
        ("logo.png", MediaKind::Marquee),
    ];
    let dir = steam_dir.join("appcache/librarycache").join(appid);
    if !dir.is_dir() {
        return Vec::new();
    }
    let mut subdirs: Vec<PathBuf> = std::fs::read_dir(&dir)
        .map(|rd| {
            rd.flatten()
                .map(|e| e.path())
                .filter(|p| p.is_dir())
                .collect()
        })
        .unwrap_or_default();
    subdirs.sort();
    FILES
        .iter()
        .filter_map(|(file, kind)| {
            std::iter::once(dir.clone())
                .chain(subdirs.iter().cloned())
                .map(|d| d.join(file))
                .find(|p| p.is_file())
                .map(|p| (*kind, p))
        })
        .collect()
}
```

Dans `steam_games`, remplacer `if !out.iter().any(|g| g.id == game.id) { out.push(game); }` par :

```rust
            if !out.iter().any(|g| g.id == game.id) {
                let mut game = game;
                game.images = library_images(steam_dir, &game.id);
                out.push(game);
            }
```

`crates/gu-app/src/pipeline.rs`, dans `pc_system`, la fermeture `.map(|p| { … })` devient :

```rust
            .map(|p| {
                let mut g = ImportGame::new(p.key(), p.name.clone(), p.store.prefix());
                g.launch_uri = Some(p.launch_uri.clone());
                g.install_dir = p.install_dir.clone();
                g.media = p.images.clone();
                g
            })
```

- [ ] **Step 4: Test d'import** — dans `crates/gu-app/tests/pipeline.rs`, dans `imports_the_fixture_and_resolves_commands`, donner au jeu Hades `install_dir: Some(PathBuf::from(r"D:\Steam\common\Hades"))` et `images: vec![(MediaKind::Cover, PathBuf::from(r"D:\Steam\cache\1145360\library_600x900.jpg"))]`, et à la fin du test :

```rust
    let hades_detail = lib.game(hades).unwrap().unwrap();
    assert_eq!(hades_detail.install_dir.as_deref(), Some(r"D:\Steam\common\Hades"));
    assert_eq!(
        lib.media_path(hades, MediaKind::Cover).unwrap(),
        Some(PathBuf::from(r"D:\Steam\cache\1145360\library_600x900.jpg"))
    );
```

(`media_path` arrive à la tâche 4 : ajouter ces deux dernières lignes `assert_eq!(lib.media_path…)` seulement à la tâche 4, étape 6. Ici, garder l'assertion sur `install_dir`.)

- [ ] **Step 5: Lancer les tests**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test --workspace`
Expected: PASS.

- [ ] **Step 6: Commit**

```bash
cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings
git add crates
git commit -m "feat(pcgames): Steam library images and install folder imported"
```

### Task 3: Doublons entre le système ES-DE `windows` et les jeux PC

**Files:**
- Modify: `crates/gu-app/src/settings.rs` (PcGamesSettings.hide_esde_duplicates)
- Modify: `crates/gu-app/src/pipeline.rs` (is_store_duplicate, build_batch)
- Modify: `crates/gu-app/src/main.rs`, `crates/gu-app/tests/pipeline.rs` (appels de build_batch)

- [ ] **Step 1: Écrire les tests qui échouent** — dans le module `tests` de `pipeline.rs` :

```rust
    fn pc(store: gu_pcgames::Store, id: &str, name: &str) -> PcGame {
        PcGame {
            store,
            id: id.into(),
            name: name.into(),
            install_dir: None,
            launch_uri: String::new(),
            images: Vec::new(),
        }
    }

    #[test]
    fn store_duplicates_by_appid_or_name() {
        use gu_pcgames::Store;
        let tmp = tempfile::tempdir().unwrap();
        let bat = tmp.path().join("Assassin's Creed Odyssey.bat");
        std::fs::write(&bat, "@echo off\r\nstart \"\" \"steam://rungameid/812140\"\r\n").unwrap();
        let shortcut = tmp.path().join("Assassin's Creed Unity.bat");
        std::fs::write(&shortcut, "start \"\" \"steam://rungameid/9247129777335173120\"").unwrap();
        let other = tmp.path().join("Minecraft.bat");
        std::fs::write(&other, "start prismlauncher.exe").unwrap();
        let pcs = vec![
            pc(Store::Steam, "812140", "Assassin's Creed® Odyssey"),
            pc(Store::Ubisoft, "720", "Assassin’s Creed Unity"),
        ];
        assert!(is_store_duplicate(&bat, "AC Odyssey", &pcs), "by appid");
        assert!(is_store_duplicate(&shortcut, "Assassin's Creed Unity", &pcs), "by name");
        assert!(!is_store_duplicate(&other, "Minecraft", &pcs));
        assert!(!is_store_duplicate(&tmp.path().join("absent.bat"), "Nothing", &pcs));
    }

    #[test]
    fn name_key_keeps_letters_and_digits() {
        assert_eq!(name_key("Assassin's Creed® Odyssey"), "assassinscreedodyssey");
        assert_eq!(name_key("Astérix & Obélix XXL 2"), "astérixobélixxxl2");
    }
```

- [ ] **Step 2: Lancer, il doit échouer**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-app store_duplicates`
Expected: FAIL — `cannot find function is_store_duplicate`.

- [ ] **Step 3: Implémenter** — dans `pipeline.rs` :

```rust
/// ES-DE system that lists PC games through `.bat` shortcuts.
pub const ESDE_WINDOWS_SYSTEM: &str = "windows";

/// Letters and digits only, lower case: `Assassin's Creed® Odyssey` → `assassinscreedodyssey`.
pub fn name_key(name: &str) -> String {
    name.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// `steam://rungameid/<digits>` in a small text file.
fn steam_appid_in(file: &Path) -> Option<String> {
    let meta = std::fs::metadata(file).ok()?;
    if !meta.is_file() || meta.len() > 64 * 1024 {
        return None;
    }
    let text = String::from_utf8_lossy(&std::fs::read(file).ok()?).into_owned();
    let start = text.find("steam://rungameid/")? + "steam://rungameid/".len();
    let digits: String = text[start..].chars().take_while(char::is_ascii_digit).collect();
    (!digits.is_empty()).then_some(digits)
}

/// An ES-DE `windows` entry that launches a store game GameUnite already lists.
pub fn is_store_duplicate(file: &Path, name: &str, pc: &[PcGame]) -> bool {
    if let Some(appid) = steam_appid_in(file) {
        if pc
            .iter()
            .any(|g| g.store == gu_pcgames::Store::Steam && g.id == appid)
        {
            return true;
        }
    }
    let key = name_key(name);
    !key.is_empty() && pc.iter().any(|g| name_key(&g.name) == key)
}
```

Changer la signature de `build_batch` :

```rust
pub fn build_batch(
    src: &Sources,
    pc_games: &[PcGame],
    hide_store_duplicates: bool,
) -> (ImportBatch, Vec<String>) {
```

et, dans la boucle, remplacer la construction `let games: Vec<ImportGame> = scan_system(…)…collect();` par :

```rust
        let dedupe = hide_store_duplicates && def.name == ESDE_WINDOWS_SYSTEM && !pc_games.is_empty();
        let games: Vec<ImportGame> = scan_system(&dir, &def.extensions, &skip, &folder_games)
            .iter()
            .map(|rom| {
                esde_game(
                    rom,
                    by_path.get(&rom.rel_path.to_lowercase()).copied(),
                    &media,
                    &def.extensions,
                )
            })
            .filter(|g| !(dedupe && is_store_duplicate(&dir.join(&g.path), &g.meta.name, pc_games)))
            .collect();
```

Dans `run_import` : `let (batch, more) = build_batch(&src, &pc, pc_settings.hide_esde_duplicates);`. Dans les tests (`pipeline.rs` et `tests/pipeline.rs`), remplacer chaque `build_batch(&src, X)` par `build_batch(&src, X, true)`.

`settings.rs`, dans `PcGamesSettings` (après `exclude`) :

```rust
    /// Skip ES-DE `windows` entries that launch a detected store game.
    pub hide_esde_duplicates: bool,
```

et `hide_esde_duplicates: true,` dans son `Default`. Ajouter au test `partial_file_keeps_defaults` : `assert!(s.pc_games.hide_esde_duplicates);`.

- [ ] **Step 4: Lancer les tests**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test --workspace`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings
git add crates
git commit -m "feat(app): skip ES-DE windows entries that duplicate detected PC games"
```

### Task 4: Types échangés avec l'interface (ts-rs), résumés sans chemins

**Files:**
- Modify: `Cargo.toml` (ts-rs), Create: `.cargo/config.toml`
- Modify: `crates/gu-core/Cargo.toml`, `crates/gu-core/src/model.rs` (MediaKind : TS)
- Modify: `crates/gu-library/Cargo.toml`, `crates/gu-library/src/{lib,query,search}.rs`
- Modify: `crates/gu-app/src/main.rs`, `crates/gu-app/tests/pipeline.rs`

- [ ] **Step 1: Dépendances et dossier d'export**

`Cargo.toml`, `[workspace.dependencies]` : `ts-rs = "10"`.

Créer `.cargo/config.toml` :

```toml
[env]
# ts-rs writes the TypeScript bindings of exchanged types here when `cargo test` runs.
TS_RS_EXPORT_DIR = { value = "ui/src/lib/bindings", relative = true }
```

`crates/gu-core/Cargo.toml` et `crates/gu-library/Cargo.toml`, `[dependencies]` : `ts-rs.workspace = true`. `crates/gu-library/Cargo.toml`, `[dependencies]` aussi : `serde_json.workspace = true` (tests de cette tâche, puis lecture de `home.json` à la tâche 5).

- [ ] **Step 2: `MediaKind`** — dans `model.rs`, remplacer la ligne de dérivation de `MediaKind` par :

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub enum MediaKind {
```

- [ ] **Step 3: Écrire les tests qui échouent** — dans `crates/gu-library/src/lib.rs`, module `tests` :

```rust
#[test]
fn excerpt_cuts_at_a_word() {
    assert_eq!(excerpt("Court.", 280), "Court.");
    assert_eq!(excerpt("  deux\n\nlignes  ", 280), "deux lignes");
    let long = "mot ".repeat(100);
    let e = excerpt(&long, 30);
    assert!(e.ends_with('…'), "{e}");
    assert!(e.chars().count() <= 31, "{e}");
    assert!(!e.contains("  "));
}

#[test]
fn read_only_connection_reads_but_cannot_write() {
    let tmp = tempfile::tempdir().unwrap();
    let db = tmp.path().join("gameunite.db");
    let _rw = Library::open(&db).unwrap();
    let ro = Library::open_read_only(&db).unwrap();
    assert_eq!(ro.schema_version().unwrap(), MIGRATIONS.len() as i64);
    assert!(ro
        .conn
        .execute("INSERT INTO collections (name, kind) VALUES ('x', 'custom')", [])
        .is_err());
}
```

et, dans `query.rs`, module `tests`, ajouter :

```rust
    #[test]
    fn summaries_carry_media_kinds_system_name_and_excerpt() {
        let lib = lib();
        let id = lib.game_id("snes", "Zelda.zip").unwrap().unwrap();
        let s = lib.summary(id).unwrap().unwrap();
        assert_eq!(s.system_name, "SNES");
        assert_eq!(s.media, vec![MediaKind::Cover]);
        assert_eq!(s.excerpt, None);
        assert_eq!(
            lib.media_path(id, MediaKind::Cover).unwrap(),
            Some(PathBuf::from("D:/m/zelda.png"))
        );
        assert_eq!(lib.media_path(id, MediaKind::Video).unwrap(), None);
        let systems = lib.systems().unwrap();
        assert_eq!(systems[0].id, "snes");
        assert_eq!(systems[0].art_game, None, "no fanart nor screenshot");
        let json = serde_json::to_value(&s).unwrap();
        assert!(json.get("systemName").is_some(), "camelCase: {json}");
    }

    #[test]
    fn art_game_is_the_best_rated_with_an_illustration() {
        let mut lib = lib();
        let mut batch_game = ImportGame::new("Zelda.zip", "Zelda", "esde");
        batch_game.meta.rating = Some(0.9);
        batch_game.media = vec![(MediaKind::Fanart, PathBuf::from("D:/m/zelda-fan.jpg"))];
        let mut other = ImportGame::new("Bomberman.zip", "Bomberman", "esde");
        other.meta.rating = Some(0.7);
        other.media = vec![(MediaKind::Screenshot, PathBuf::from("D:/m/bomb.png"))];
        lib.apply_import(
            &ImportBatch {
                systems: vec![ImportSystem {
                    info: SystemInfo {
                        id: "snes".into(),
                        name: "SNES".into(),
                        full_name: "snes".into(),
                        manufacturer: Some("Nintendo".into()),
                        year: None,
                        rom_dir: PathBuf::from("D:/roms"),
                        extensions: vec![".zip".into()],
                        platform_ids: vec![],
                        sort_order: 0,
                        hidden: false,
                    },
                    alt_emulator: None,
                    games: vec![batch_game, other],
                }],
                collections: vec![ImportCollection {
                    name: "Canapé".into(),
                    games: vec![("snes".into(), "Bomberman.zip".into())],
                }],
            },
            2,
        )
        .unwrap();
        let zelda = lib.game_id("snes", "Zelda.zip").unwrap();
        let bomber = lib.game_id("snes", "Bomberman.zip").unwrap();
        assert_eq!(lib.systems().unwrap()[0].art_game, zelda);
        assert_eq!(lib.collections().unwrap()[0].art_game, bomber);
    }

    #[test]
    fn added_since_filters_new_games() {
        let lib = lib();
        let q = GameQuery {
            added_since: Some(2),
            ..GameQuery::default()
        };
        assert_eq!(lib.count_games(&q).unwrap(), 0, "all were added at 1");
        let q = GameQuery {
            added_since: Some(1),
            ..GameQuery::default()
        };
        assert_eq!(lib.count_games(&q).unwrap(), 3);
    }

    #[test]
    fn game_query_deserializes_partially_from_camel_case() {
        let q: GameQuery =
            serde_json::from_str(r#"{"system":"snes","sort":"ratingDesc","favoritesOnly":true}"#)
                .unwrap();
        assert_eq!(q.system.as_deref(), Some("snes"));
        assert_eq!(q.sort, SortBy::RatingDesc);
        assert!(q.favorites_only);
        assert_eq!(q.limit, 100);
    }
```

Dans le test `detail_systems_alt_and_favorite`, remplacer `assert_eq!(d.media.len(), 1);` par `assert_eq!(d.summary.media, vec![MediaKind::Cover]);` et `.map(|s| (s.info.id.as_str(), s.game_count))` par `.map(|s| (s.id.as_str(), s.game_count))`.

Dans `search.rs`, tests : remplacer chaque `lib.search(q, 10)` / `lib.search(X, N)` par `lib.search(X, 0, N)`, et ajouter :

```rust
    #[test]
    fn search_is_paged() {
        let lib = lib();
        let all = lib.search("pok", 0, 10).unwrap();
        assert_eq!(all.len(), 2);
        let second = lib.search("pok", 1, 10).unwrap();
        assert_eq!(second.len(), 1);
        assert_eq!(second[0].id, all[1].id);
    }
```

- [ ] **Step 4: Lancer, ils doivent échouer**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-library`
Expected: FAIL à la compilation (`excerpt`, `open_read_only`, `media_path`, `system_name`… introuvables).

- [ ] **Step 5: Implémenter**

`crates/gu-library/src/lib.rs` :

```rust
    /// Second connection for readers that must not wait for writers (the media protocol).
    /// Never migrates: open the read-write library first.
    pub fn open_read_only(path: &Path) -> Result<Self> {
        use rusqlite::OpenFlags;
        let conn = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX | OpenFlags::SQLITE_OPEN_URI,
        )?;
        let lib = Self { conn };
        let v = lib.schema_version()?;
        if v > MIGRATIONS.len() as i64 {
            return Err(LibraryError::TooNew(v));
        }
        Ok(lib)
    }
```

(dans `impl Library`), et la fonction libre :

```rust
/// Whitespace collapsed, cut at a word before `max` characters, with `…`.
pub fn excerpt(text: &str, max: usize) -> String {
    let t = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if t.chars().count() <= max {
        return t;
    }
    let cut: String = t.chars().take(max).collect();
    let cut = match cut.rfind(' ') {
        Some(i) if i > cut.len() / 2 => &cut[..i],
        _ => cut.as_str(),
    };
    format!("{}…", cut.trim_end_matches([',', ';', ':', '.', ' ']))
}
```

Mettre à jour `pub use query::{…}` : `pub use query::{CollectionRef, CollectionRow, GameDetail, GameQuery, GameSummary, SortBy, SystemRow};`.

`crates/gu-library/src/query.rs` — remplacer les types et la sélection des résumés :

```rust
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// What a list or a row needs to show a game. Images are asked by kind to the media protocol.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct GameSummary {
    #[ts(type = "number")]
    pub id: GameId,
    pub system_id: String,
    pub system_name: String,
    pub name: String,
    pub year: Option<i32>,
    pub genre: Option<String>,
    pub rating: Option<f64>,
    #[ts(type = "number | null")]
    pub players_max: Option<i64>,
    pub favorite: bool,
    /// Unix seconds.
    #[ts(type = "number | null")]
    pub last_played: Option<i64>,
    #[ts(type = "number")]
    pub playtime_s: i64,
    #[ts(type = "number")]
    pub play_count: i64,
    /// Media kinds present for this game.
    pub media: Vec<MediaKind>,
    /// Start of the description (280 characters, cut at a word).
    pub excerpt: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CollectionRef {
    #[ts(type = "number")]
    pub id: i64,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct GameDetail {
    pub summary: GameSummary,
    pub path: String,
    pub is_dir: bool,
    pub description: Option<String>,
    pub release_date: Option<String>,
    pub developer: Option<String>,
    pub publisher: Option<String>,
    #[ts(type = "number | null")]
    pub players_min: Option<i64>,
    pub launch_uri: Option<String>,
    pub alt_emulator: Option<String>,
    pub folderlink: Option<String>,
    pub install_dir: Option<String>,
    pub collections: Vec<CollectionRef>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(default, rename_all = "camelCase")]
#[ts(export)]
pub struct GameQuery {
    pub system: Option<String>,
    #[ts(type = "number | null")]
    pub collection: Option<i64>,
    pub favorites_only: bool,
    pub never_played: bool,
    pub played_only: bool,
    pub min_rating: Option<f32>,
    pub min_players: Option<u8>,
    pub genre: Option<String>,
    /// Unix seconds: games added at or after.
    #[ts(type = "number | null")]
    pub added_since: Option<i64>,
    pub include_hidden: bool,
    pub sort: SortBy,
    pub offset: u32,
    pub limit: u32,
}
```

Ajouter `added_since: None,` au `Default` de `GameQuery`, et dans `filter_sql`, avant `(join, conds.join(" AND "), params)` :

```rust
        if let Some(t) = self.added_since {
            conds.push("g.added_at >= ?");
            params.push(Value::Integer(t));
        }
```

`SystemRow` et `CollectionRow` :

```rust
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SystemRow {
    pub id: String,
    pub name: String,
    pub full_name: String,
    pub manufacturer: Option<String>,
    pub year: Option<u16>,
    #[ts(type = "number")]
    pub sort_order: i64,
    pub alt_emulator: Option<String>,
    #[ts(type = "number")]
    pub game_count: i64,
    /// Best-rated game with a fanart or a screenshot, for the tile and the background.
    #[ts(type = "number | null")]
    pub art_game: Option<GameId>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CollectionRow {
    #[ts(type = "number")]
    pub id: i64,
    pub name: String,
    pub kind: String,
    pub group_name: Option<String>,
    #[ts(type = "number")]
    pub game_count: i64,
    #[ts(type = "number | null")]
    pub art_game: Option<GameId>,
}
```

(`SystemInfo` n'est plus utilisé dans `query.rs` hors tests : retirer son import s'il devient inutilisé, `cargo clippy` le signale.)

Sélection des résumés :

```rust
pub(crate) const SUMMARY_SELECT: &str = "SELECT g.id, g.system_id, s.name, g.name, \
    CAST(substr(g.release_date, 1, 4) AS INTEGER), g.genre, g.rating, g.players_max, \
    COALESCE(u.favorite, 0), u.last_played, COALESCE(u.playtime_s, 0), COALESCE(u.play_count, 0), \
    (SELECT group_concat(kind, ',') FROM media m WHERE m.game_id = g.id), \
    substr(g.description, 1, 400) \
    FROM games g JOIN systems s ON s.id = g.system_id LEFT JOIN game_user u ON u.game_id = g.id";

pub(crate) fn summary_from_row(r: &Row) -> rusqlite::Result<GameSummary> {
    let media: Option<String> = r.get(12)?;
    let mut media: Vec<MediaKind> = media
        .unwrap_or_default()
        .split(',')
        .filter_map(MediaKind::parse)
        .collect();
    media.sort_by_key(|k| MediaKind::ALL.iter().position(|x| x == k));
    let desc: Option<String> = r.get(13)?;
    Ok(GameSummary {
        id: r.get(0)?,
        system_id: r.get(1)?,
        system_name: r.get(2)?,
        name: r.get(3)?,
        year: r.get::<_, Option<i32>>(4)?.filter(|y| *y > 0),
        genre: r.get(5)?,
        rating: r.get(6)?,
        players_max: r.get(7)?,
        favorite: r.get(8)?,
        last_played: r.get(9)?,
        playtime_s: r.get(10)?,
        play_count: r.get(11)?,
        media,
        excerpt: desc
            .map(|d| crate::excerpt(&d, 280))
            .filter(|d| !d.is_empty()),
    })
}
```

Dans `Library::game` : retirer `media: Vec::new(),` et le bloc qui remplit `detail.media` ; le bloc des collections devient :

```rust
        detail.collections = stmt
            .query_map([id], |r| {
                Ok(CollectionRef {
                    id: r.get(0)?,
                    name: r.get(1)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
```

Nouvelle méthode :

```rust
    pub fn media_path(&self, id: GameId, kind: MediaKind) -> Result<Option<PathBuf>> {
        Ok(self
            .conn
            .query_row(
                "SELECT path FROM media WHERE game_id = ?1 AND kind = ?2",
                params![id, kind.as_str()],
                |r| r.get::<_, String>(0),
            )
            .optional()?
            .map(PathBuf::from))
    }
```

`systems()` : requête et construction :

```rust
        let mut stmt = self.conn.prepare(
            "SELECT s.id, s.name, s.full_name, s.manufacturer, s.year, s.sort_order, s.alt_emulator, \
             (SELECT COUNT(*) FROM games g WHERE g.system_id = s.id AND g.hidden = 0), \
             (SELECT g.id FROM games g WHERE g.system_id = s.id AND g.hidden = 0 \
              AND EXISTS (SELECT 1 FROM media m WHERE m.game_id = g.id AND m.kind IN ('fanart', 'screenshot')) \
              ORDER BY g.rating IS NULL, g.rating DESC, g.sort_name LIMIT 1) \
             FROM systems s WHERE s.hidden = 0 ORDER BY s.sort_order",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(SystemRow {
                id: r.get(0)?,
                name: r.get(1)?,
                full_name: r.get(2)?,
                manufacturer: r.get(3)?,
                year: r.get(4)?,
                sort_order: r.get(5)?,
                alt_emulator: r.get(6)?,
                game_count: r.get(7)?,
                art_game: r.get(8)?,
            })
        })?;
```

`collections()` : ajouter la colonne et le champ :

```rust
            "SELECT c.id, c.name, c.kind, c.group_name, \
             (SELECT COUNT(*) FROM collection_games cg JOIN games g ON g.id = cg.game_id \
              WHERE cg.collection_id = c.id AND g.hidden = 0 \
              AND g.system_id IN (SELECT id FROM systems WHERE hidden = 0)), \
             (SELECT g.id FROM collection_games cg JOIN games g ON g.id = cg.game_id \
              WHERE cg.collection_id = c.id AND g.hidden = 0 \
              AND g.system_id IN (SELECT id FROM systems WHERE hidden = 0) \
              AND EXISTS (SELECT 1 FROM media m WHERE m.game_id = g.id AND m.kind IN ('fanart', 'screenshot')) \
              ORDER BY g.rating IS NULL, g.rating DESC, g.sort_name LIMIT 1) \
             FROM collections c ORDER BY c.sort_order, c.name",
```

et `art_game: r.get(5)?,` dans `CollectionRow { … }`.

`search.rs` : `pub fn search(&self, text: &str, offset: u32, limit: u32) -> Result<Vec<GameSummary>>`, `LIMIT ?2 OFFSET ?3` à la fin de la requête et `rusqlite::params![query, limit, offset]`.

`crates/gu-app/src/main.rs` : `s.info.id` → `s.id`, `s.info.name` → `s.name`, `lib.search(text, limit)?` → `lib.search(text, 0, limit)?`, `.filter(|s| s.info.id != PC_SYSTEM)` → `.filter(|s| s.id != PC_SYSTEM)`, `system: Some(s.info.id.clone())` → `system: Some(s.id.clone())`, `resolve_game(&src, &lib, &s.info.id, …)` → `&s.id`, `s.info.id` dans le `println!` → `s.id`.

`crates/gu-app/tests/pipeline.rs` :

```rust
    let act = lib.game(snes[0].id).unwrap().unwrap();
    assert_eq!(act.summary.media, vec![MediaKind::Cover]);
    assert_eq!(
        act.collections.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(),
        vec!["Canapé"]
    );
```

Ajouter maintenant l'assertion `media_path` de Hades prévue à la tâche 2 (étape 4).

- [ ] **Step 6: Lancer les tests et générer les liaisons**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test --workspace && ls ui/src/lib/bindings`
Expected: PASS ; le dossier contient `CollectionRef.ts CollectionRow.ts GameDetail.ts GameQuery.ts GameSummary.ts MediaKind.ts SortBy.ts SystemRow.ts`.

Vérifier une liaison : `cat ui/src/lib/bindings/GameSummary.ts` montre `id: number`, `systemName: string`, `media: Array<MediaKind>`, `excerpt: string | null`.

- [ ] **Step 7: Commit**

```bash
cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings
git add .cargo Cargo.toml Cargo.lock crates ui/src/lib/bindings
git commit -m "feat(library): exchanged types for the UI (ts-rs), media kinds instead of paths, art game, paged search"
```

### Task 5: Rangées d'accueil (`home.json`)

**Files:**
- Create: `crates/gu-library/src/home.rs`
- Modify: `crates/gu-library/src/lib.rs` (`pub mod home;`, réexports)

Types de rangées pris en charge (spec §10.1) : `continue`, `favorites`, `because_you_played`, `systems`, `top_rated`, `collection`, `collections`, `never_played`, `random`, `filter`, `system`, `recently_added`. Un type inconnu et une rangée vide sont omis. `visibleInKidMode` est lu mais sans effet avant le jalon 3.

- [ ] **Step 1: Écrire les tests qui échouent** — créer `crates/gu-library/src/home.rs` avec seulement le module de tests :

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ImportBatch, ImportCollection, ImportGame, ImportSystem, Library, SeedUser};
    use gu_core::SystemInfo;
    use std::path::PathBuf;

    fn sys(id: &str, maker: &str, order: i64, games: Vec<ImportGame>) -> ImportSystem {
        ImportSystem {
            info: SystemInfo {
                id: id.into(),
                name: id.to_uppercase(),
                full_name: id.into(),
                manufacturer: Some(maker.into()),
                year: None,
                rom_dir: PathBuf::new(),
                extensions: vec![],
                platform_ids: vec![],
                sort_order: order,
                hidden: false,
            },
            alt_emulator: None,
            games,
        }
    }

    fn game(path: &str, rating: f32, genre: &str) -> ImportGame {
        let mut g = ImportGame::new(path, path.trim_end_matches(".zip"), "esde");
        g.meta.rating = Some(rating);
        g.meta.genre = Some(genre.into());
        g
    }

    fn lib() -> Library {
        let mut lib = Library::open_in_memory().unwrap();
        let mut played = game("Zelda.zip", 0.9, "Aventure");
        played.seed_user = Some(SeedUser {
            favorite: true,
            play_count: 3,
            playtime_s: 600,
            last_played: Some(100),
        });
        lib.apply_import(
            &ImportBatch {
                systems: vec![
                    sys(
                        "snes",
                        "Nintendo",
                        0,
                        vec![
                            played,
                            game("Mana.zip", 0.95, "RPG / Aventure"),
                            game("Mario.zip", 0.85, "Plateforme"),
                            game("Bad.zip", 0.2, "Plateforme"),
                        ],
                    ),
                    sys("md", "Sega", 1, vec![game("Sonic.zip", 0.8, "Plateforme")]),
                ],
                collections: vec![ImportCollection {
                    name: "Canapé".into(),
                    games: vec![("snes".into(), "Mario.zip".into())],
                }],
            },
            1000,
        )
        .unwrap();
        lib
    }

    fn spec(json: &str) -> HomeSpec {
        serde_json::from_str(json).unwrap()
    }

    fn names(r: &HomeRow) -> Vec<&str> {
        r.games.iter().map(|g| g.name.as_str()).collect()
    }

    #[test]
    fn default_shapes_titles_and_skips() {
        let lib = lib();
        let rows = lib
            .home_rows(
                &spec(
                    r#"{"rows":[
                    {"type":"continue"},
                    {"type":"favorites","title":"Mes favoris"},
                    {"type":"nope"},
                    {"type":"collection","collection":"Absente"},
                    {"type":"systems"},
                    {"type":"collections"}]}"#,
                ),
                2000,
            )
            .unwrap();
        let kinds: Vec<&str> = rows.iter().map(|r| r.kind.as_str()).collect();
        assert_eq!(kinds, vec!["continue", "favorites", "systems", "collections"]);
        assert_eq!(rows[0].shape, Shape::Wide);
        assert_eq!(names(&rows[0]), vec!["Zelda"]);
        assert_eq!(rows[1].title.as_deref(), Some("Mes favoris"));
        assert_eq!(rows[1].shape, Shape::Poster);
        assert_eq!(rows[1].total, Some(1));
        assert_eq!(rows[2].systems.len(), 2);
        assert_eq!(rows[3].collections.len(), 1);
    }

    #[test]
    fn top_rated_caps_games_per_system() {
        let lib = lib();
        let rows = lib
            .home_rows(&spec(r#"{"rows":[{"type":"top_rated","perSystemMax":2,"limit":10}]}"#), 2000)
            .unwrap();
        assert_eq!(names(&rows[0]), vec!["Mana", "Zelda", "Sonic"]);
    }

    #[test]
    fn because_you_played_excludes_played_games() {
        let lib = lib();
        let rows = lib
            .home_rows(
                &spec(r#"{"rows":[{"type":"because_you_played","basedOn":1,"excludePlayed":true}]}"#),
                2000,
            )
            .unwrap();
        assert_eq!(rows[0].subject.as_deref(), Some("Zelda"));
        assert_eq!(names(&rows[0]), vec!["Mana"], "shares the Aventure genre");
    }

    #[test]
    fn collection_system_filter_and_never_played() {
        let lib = lib();
        let rows = lib
            .home_rows(
                &spec(
                    r#"{"rows":[
                    {"type":"collection","collection":"Canapé"},
                    {"type":"system","system":"md"},
                    {"type":"filter","title":"Plateformes Nintendo","filter":{"genre":["plateforme"],"manufacturer":["Nintendo"],"minRating":0.5}},
                    {"type":"never_played","minRating":0.9}]}"#,
                ),
                2000,
            )
            .unwrap();
        assert_eq!(names(&rows[0]), vec!["Mario"]);
        assert_eq!(rows[0].subject.as_deref(), Some("Canapé"));
        assert!(rows[0].collection_id.is_some());
        assert_eq!(rows[0].total, Some(1));
        assert_eq!(names(&rows[1]), vec!["Sonic"]);
        assert_eq!(rows[1].subject.as_deref(), Some("MD"));
        assert_eq!(names(&rows[2]), vec!["Mario"]);
        assert_eq!(names(&rows[3]), vec!["Mana"]);
    }

    #[test]
    fn recently_added_is_skipped_when_everything_is_new() {
        let lib = lib();
        let spec = spec(r#"{"rows":[{"type":"recently_added","days":14}]}"#);
        assert!(lib.home_rows(&spec, 2000).unwrap().is_empty(), "first import");
    }

    #[test]
    fn random_respects_the_limit() {
        let lib = lib();
        let rows = lib
            .home_rows(&spec(r#"{"rows":[{"type":"random","limit":2}]}"#), 2000)
            .unwrap();
        assert_eq!(rows[0].games.len(), 2);
    }
}
```

Dans `lib.rs` : `pub mod home;` et `pub use home::{HomeRow, HomeSpec, RowFilter, RowSpec, Shape};`.

- [ ] **Step 2: Lancer, il doit échouer**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-library home`
Expected: FAIL — `cannot find type HomeSpec`.

- [ ] **Step 3: Implémenter** — en tête de `home.rs`, avant les tests :

```rust
//! Home rows described by `home.json` (spec §10.1).

use crate::query::{CollectionRow, GameQuery, GameSummary, SortBy, SystemRow};
use crate::{Library, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Shape {
    Poster,
    Wide,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct RowFilter {
    /// Any of these, matched inside the genre text, case-insensitive.
    pub genre: Vec<String>,
    pub manufacturer: Vec<String>,
    pub system: Vec<String>,
    pub min_rating: Option<f32>,
    pub min_players: Option<u8>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct RowSpec {
    #[serde(rename = "type")]
    pub kind: String,
    pub title: Option<String>,
    pub shape: Option<Shape>,
    pub limit: Option<u32>,
    /// `because_you_played`: 1 = the last game played, 2 = the one before…
    pub based_on: Option<u32>,
    pub exclude_played: bool,
    pub per_system_max: Option<u32>,
    pub collection: Option<String>,
    pub min_rating: Option<f32>,
    pub filter: Option<RowFilter>,
    pub system: Option<String>,
    /// `system` rows: `rating` (default), `recent`, `name`, `added`.
    pub sort: Option<String>,
    pub days: Option<u32>,
    pub visible_in_kid_mode: bool,
    pub reshuffle: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct HomeSpec {
    pub rows: Vec<RowSpec>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct HomeRow {
    pub kind: String,
    /// Title from `home.json`; when absent the interface shows `home.row.<kind>`.
    pub title: Option<String>,
    /// Name to put in a default title: game played, collection, system.
    pub subject: Option<String>,
    pub shape: Shape,
    pub games: Vec<GameSummary>,
    pub systems: Vec<SystemRow>,
    pub collections: Vec<CollectionRow>,
    /// Number of games behind a "see all" tile.
    #[ts(type = "number | null")]
    pub total: Option<i64>,
    #[ts(type = "number | null")]
    pub collection_id: Option<i64>,
    pub system_id: Option<String>,
}

impl HomeRow {
    fn new(spec: &RowSpec, default_shape: Shape) -> Self {
        Self {
            kind: spec.kind.clone(),
            title: spec.title.clone(),
            subject: None,
            shape: spec.shape.unwrap_or(default_shape),
            games: Vec::new(),
            systems: Vec::new(),
            collections: Vec::new(),
            total: None,
            collection_id: None,
            system_id: None,
        }
    }

    fn is_empty(&self) -> bool {
        self.games.is_empty() && self.systems.is_empty() && self.collections.is_empty()
    }
}

impl Library {
    /// Evaluates every row; unknown types and empty rows are left out.
    pub fn home_rows(&self, spec: &HomeSpec, now: i64) -> Result<Vec<HomeRow>> {
        let mut out = Vec::new();
        for row in &spec.rows {
            if let Some(r) = self.home_row(row, now)? {
                if !r.is_empty() {
                    out.push(r);
                }
            }
        }
        Ok(out)
    }

    fn home_row(&self, spec: &RowSpec, now: i64) -> Result<Option<HomeRow>> {
        let limit = |default: u32| spec.limit.unwrap_or(default);
        let q = |f: &dyn Fn(&mut GameQuery)| {
            let mut q = GameQuery::default();
            f(&mut q);
            q
        };
        let row = match spec.kind.as_str() {
            "continue" => {
                let mut r = HomeRow::new(spec, Shape::Wide);
                r.games = self.list_games(&q(&|q| {
                    q.played_only = true;
                    q.sort = SortBy::LastPlayedDesc;
                    q.limit = limit(12);
                }))?;
                r
            }
            "favorites" => {
                let mut r = HomeRow::new(spec, Shape::Poster);
                let query = q(&|q| {
                    q.favorites_only = true;
                    q.sort = SortBy::RatingDesc;
                    q.limit = limit(18);
                });
                r.games = self.list_games(&query)?;
                r.total = Some(self.count_games(&query)?);
                r
            }
            "because_you_played" => {
                let nth = spec.based_on.unwrap_or(1).max(1);
                let recent = self.list_games(&q(&|q| {
                    q.played_only = true;
                    q.sort = SortBy::LastPlayedDesc;
                    q.limit = nth;
                }))?;
                let Some(base) = recent.into_iter().nth(nth as usize - 1) else {
                    return Ok(None);
                };
                let mut r = HomeRow::new(spec, Shape::Poster);
                r.subject = Some(base.name.clone());
                r.games = self
                    .similar(base.id, 200)?
                    .into_iter()
                    .filter(|g| !spec.exclude_played || (g.play_count == 0 && g.last_played.is_none()))
                    .take(limit(16) as usize)
                    .collect();
                r
            }
            "systems" => {
                let mut r = HomeRow::new(spec, Shape::Poster);
                r.systems = self.systems()?.into_iter().filter(|s| s.game_count > 0).collect();
                r
            }
            "collections" => {
                let mut r = HomeRow::new(spec, Shape::Wide);
                r.collections = self
                    .collections()?
                    .into_iter()
                    .filter(|c| c.game_count > 0)
                    .collect();
                r
            }
            "top_rated" => {
                let mut r = HomeRow::new(spec, Shape::Wide);
                let per = spec.per_system_max.map(|n| n as usize);
                let mut count: HashMap<String, usize> = HashMap::new();
                r.games = self
                    .list_games(&q(&|q| {
                        q.sort = SortBy::RatingDesc;
                        q.min_rating = Some(0.01);
                        q.limit = 2000;
                    }))?
                    .into_iter()
                    .filter(|g| {
                        let n = count.entry(g.system_id.clone()).or_default();
                        *n += 1;
                        per.is_none_or(|max| *n <= max)
                    })
                    .take(limit(16) as usize)
                    .collect();
                r
            }
            "collection" => {
                let Some(name) = &spec.collection else {
                    return Ok(None);
                };
                let Some(col) = self.collections()?.into_iter().find(|c| &c.name == name) else {
                    return Ok(None);
                };
                let mut r = HomeRow::new(spec, Shape::Poster);
                r.subject = Some(col.name.clone());
                r.collection_id = Some(col.id);
                r.total = Some(col.game_count);
                r.games = self.list_games(&q(&|q| {
                    q.collection = Some(col.id);
                    q.sort = SortBy::Position;
                    q.limit = limit(18);
                }))?;
                r
            }
            "system" => {
                let Some(id) = &spec.system else {
                    return Ok(None);
                };
                let Some(sys) = self.systems()?.into_iter().find(|s| &s.id == id) else {
                    return Ok(None);
                };
                let sort = match spec.sort.as_deref() {
                    Some("recent") => SortBy::ReleaseDesc,
                    Some("name") => SortBy::Name,
                    Some("added") => SortBy::AddedDesc,
                    _ => SortBy::RatingDesc,
                };
                let mut r = HomeRow::new(spec, Shape::Poster);
                r.subject = Some(sys.name.clone());
                r.system_id = Some(sys.id.clone());
                r.total = Some(sys.game_count);
                r.games = self.list_games(&q(&|q| {
                    q.system = Some(sys.id.clone());
                    q.sort = sort;
                    q.limit = limit(18);
                }))?;
                r
            }
            "never_played" => {
                let mut r = HomeRow::new(spec, Shape::Wide);
                r.games = self.list_games(&q(&|q| {
                    q.never_played = true;
                    q.min_rating = spec.min_rating;
                    q.sort = SortBy::RatingDesc;
                    q.limit = limit(16);
                }))?;
                r
            }
            "random" => {
                let mut r = HomeRow::new(spec, Shape::Poster);
                r.games = self.list_games(&q(&|q| {
                    q.sort = SortBy::Random;
                    q.limit = limit(12);
                }))?;
                r
            }
            "recently_added" => {
                let since = now - i64::from(spec.days.unwrap_or(14)) * 86_400;
                let recent = q(&|q| {
                    q.added_since = Some(since);
                    q.sort = SortBy::AddedDesc;
                    q.limit = limit(30);
                });
                // Right after the first import every game looks new: nothing to show.
                if self.count_games(&recent)? >= self.count_games(&GameQuery::default())? {
                    return Ok(None);
                }
                let mut r = HomeRow::new(spec, Shape::Poster);
                r.games = self.list_games(&recent)?;
                r
            }
            "filter" => {
                let f = spec.filter.clone().unwrap_or_default();
                let makers: HashMap<String, String> = self
                    .systems()?
                    .into_iter()
                    .map(|s| (s.id, s.manufacturer.unwrap_or_default().to_lowercase()))
                    .collect();
                let genres: Vec<String> = f.genre.iter().map(|g| g.to_lowercase()).collect();
                let wanted_makers: Vec<String> =
                    f.manufacturer.iter().map(|m| m.to_lowercase()).collect();
                let mut r = HomeRow::new(spec, Shape::Poster);
                r.games = self
                    .list_games(&q(&|q| {
                        q.min_rating = f.min_rating;
                        q.min_players = f.min_players;
                        q.sort = SortBy::RatingDesc;
                        q.limit = 5000;
                    }))?
                    .into_iter()
                    .filter(|g| f.system.is_empty() || f.system.contains(&g.system_id))
                    .filter(|g| {
                        wanted_makers.is_empty()
                            || makers
                                .get(&g.system_id)
                                .is_some_and(|m| wanted_makers.contains(m))
                    })
                    .filter(|g| {
                        let genre = g.genre.clone().unwrap_or_default().to_lowercase();
                        genres.is_empty() || genres.iter().any(|w| genre.contains(w.as_str()))
                    })
                    .take(limit(18) as usize)
                    .collect();
                r
            }
            _ => return Ok(None),
        };
        Ok(Some(row))
    }
}
```

- [ ] **Step 4: Lancer les tests**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-library`
Expected: PASS. `ui/src/lib/bindings/` gagne `HomeRow.ts` et `Shape.ts`.

- [ ] **Step 5: Commit**

```bash
cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings
git add crates ui/src/lib/bindings
git commit -m "feat(library): home rows from home.json"
```

### Task 6: Réglages de l'interface et chargement de `home.json` (gu-app)

**Files:**
- Modify: `crates/gu-core/src/paths.rs` (home_path)
- Modify: `crates/gu-app/src/settings.rs` (language, input)
- Create: `crates/gu-app/src/home.rs`, `crates/gu-app/src/home_default.json`
- Modify: `crates/gu-app/src/lib.rs`

- [ ] **Step 1: Écrire les tests qui échouent**

`crates/gu-app/src/home.rs` :

```rust
//! `home.json`: the user's file, or the built-in default.

use gu_library::HomeSpec;
use std::path::Path;

pub const DEFAULT_HOME: &str = include_str!("home_default.json");

pub fn default_home() -> HomeSpec {
    serde_json::from_str(DEFAULT_HOME).expect("built-in home.json is valid")
}

/// The user's `home.json` when it exists and is valid; otherwise the default,
/// with a warning when the file exists but cannot be read.
pub fn load_home(path: &Path) -> (HomeSpec, Option<String>) {
    match std::fs::read_to_string(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (default_home(), None),
        Err(e) => (default_home(), Some(format!("{}: {e}", path.display()))),
        Ok(text) => match serde_json::from_str::<HomeSpec>(&text) {
            Ok(spec) => (spec, None),
            Err(e) => (default_home(), Some(format!("{}: {e}", path.display()))),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_valid_and_generic() {
        let spec = default_home();
        let kinds: Vec<&str> = spec.rows.iter().map(|r| r.kind.as_str()).collect();
        assert_eq!(kinds[0], "continue");
        assert!(kinds.contains(&"systems") && kinds.contains(&"collections"));
        assert!(spec.rows.iter().all(|r| r.collection.is_none()), "no user collection by default");
    }

    #[test]
    fn user_file_wins_and_broken_file_falls_back() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("home.json");
        assert_eq!(load_home(&p), (default_home(), None));
        std::fs::write(&p, r#"{"rows":[{"type":"favorites"}]}"#).unwrap();
        let (spec, w) = load_home(&p);
        assert_eq!(spec.rows.len(), 1);
        assert!(w.is_none());
        std::fs::write(&p, "{ broken").unwrap();
        let (spec, w) = load_home(&p);
        assert_eq!(spec, default_home());
        assert!(w.unwrap().contains("home.json"));
    }
}
```

Dans `settings.rs`, module `tests` :

```rust
    #[test]
    fn interface_settings_defaults() {
        let s: Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(s.language, None);
        assert!(s.input.nintendo_confirm_east);
        let s: Settings =
            serde_json::from_str(r#"{"language":"en","input":{"nintendoConfirmEast":false}}"#).unwrap();
        assert_eq!(s.language.as_deref(), Some("en"));
        assert!(!s.input.nintendo_confirm_east);
    }
```

Dans `crates/gu-core/src/paths.rs`, test `portable_layout_is_next_to_exe`, ajouter : `assert_eq!(p.home_path(), Path::new(r"C:\Apps\GameUnite\data\home.json"));`.

- [ ] **Step 2: Lancer, ils doivent échouer**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-app -p gu-core`
Expected: FAIL (fichier `home_default.json` absent, champs inconnus).

- [ ] **Step 3: Implémenter**

`crates/gu-app/src/home_default.json` :

```json
{
  "rows": [
    { "type": "continue", "shape": "wide", "limit": 12 },
    { "type": "favorites", "shape": "poster", "limit": 18 },
    { "type": "because_you_played", "basedOn": 1, "shape": "poster", "excludePlayed": true },
    { "type": "systems" },
    { "type": "top_rated", "shape": "wide", "perSystemMax": 2, "limit": 16 },
    { "type": "collections" },
    { "type": "never_played", "minRating": 0.8, "shape": "wide", "limit": 16 },
    { "type": "recently_added", "days": 14, "limit": 30 },
    { "type": "random", "limit": 12, "reshuffle": "startup" }
  ]
}
```

`crates/gu-app/src/lib.rs` : ajouter `pub mod home;`. `crates/gu-app/Cargo.toml` : `gu-library` y est déjà ; ajouter `tempfile.workspace = true` en dev-dependencies s'il n'y est pas (il y est).

`crates/gu-core/src/paths.rs`, dans `impl AppPaths` :

```rust
    pub fn home_path(&self) -> PathBuf {
        self.config_dir.join("home.json")
    }
```

`settings.rs` — dans `Settings`, après `pc_games` :

```rust
    /// `fr` or `en`; `None` follows the system language.
    pub language: Option<String>,
    pub input: InputSettings,
```

et :

```rust
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct InputSettings {
    /// Nintendo pads: the right button (A) confirms and the bottom one (B) goes back.
    pub nintendo_confirm_east: bool,
}

impl Default for InputSettings {
    fn default() -> Self {
        Self {
            nintendo_confirm_east: true,
        }
    }
}
```

- [ ] **Step 4: Lancer les tests**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test --workspace`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings
git add crates
git commit -m "feat(app): home.json loading with built-in default, interface settings"
```

### Task 7: Requêtes partielles et types MIME (gu-media)

**Files:**
- Create: `crates/gu-media/src/range.rs`
- Modify: `crates/gu-media/src/lib.rs` (`pub mod range;`)

- [ ] **Step 1: Écrire le module avec ses tests (les tests d'abord)** — créer `crates/gu-media/src/range.rs` avec seulement :

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn parses_ranges() {
        assert_eq!(parse_range(None, 1000), ByteRange::Full);
        assert_eq!(parse_range(Some("bytes=0-99"), 1000), ByteRange::Partial(0, 99));
        assert_eq!(parse_range(Some("bytes=900-"), 1000), ByteRange::Partial(900, 999));
        assert_eq!(parse_range(Some("bytes=-100"), 1000), ByteRange::Partial(900, 999));
        assert_eq!(parse_range(Some("bytes=0-5000"), 1000), ByteRange::Partial(0, 999));
        assert_eq!(parse_range(Some("bytes=1000-"), 1000), ByteRange::Unsatisfiable);
        assert_eq!(parse_range(Some("items=0-1"), 1000), ByteRange::Full);
        assert_eq!(parse_range(Some("bytes=5-2"), 1000), ByteRange::Unsatisfiable);
    }

    #[test]
    fn open_ended_ranges_are_capped() {
        let len = 100 * 1024 * 1024;
        assert_eq!(
            parse_range(Some("bytes=0-"), len),
            ByteRange::Partial(0, MAX_CHUNK - 1)
        );
    }

    #[test]
    fn mime_types() {
        assert_eq!(mime_for(Path::new("a/b.MP4")), "video/mp4");
        assert_eq!(mime_for(Path::new("x.jpeg")), "image/jpeg");
        assert_eq!(mime_for(Path::new("x.webp")), "image/webp");
        assert_eq!(mime_for(Path::new("x.png")), "image/png");
        assert_eq!(mime_for(Path::new("x.pdf")), "application/pdf");
        assert_eq!(mime_for(Path::new("x")), "application/octet-stream");
    }
}
```

et `pub mod range;` dans `lib.rs`.

- [ ] **Step 2: Lancer, il doit échouer**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-media range`
Expected: FAIL — `cannot find function parse_range`.

- [ ] **Step 3: Implémenter** — en tête de `range.rs` :

```rust
//! HTTP byte ranges for video playback, and media types.

use std::path::Path;

/// Largest answer to an open-ended range (`bytes=0-`): the player asks for the rest later.
pub const MAX_CHUNK: u64 = 4 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ByteRange {
    Full,
    /// Inclusive bounds.
    Partial(u64, u64),
    Unsatisfiable,
}

/// One range of a `Range` header (`bytes=a-b`, `bytes=a-`, `bytes=-n`); anything else is `Full`.
pub fn parse_range(header: Option<&str>, len: u64) -> ByteRange {
    let Some(spec) = header.and_then(|h| h.trim().strip_prefix("bytes=")) else {
        return ByteRange::Full;
    };
    let spec = spec.split(',').next().unwrap_or("").trim();
    let Some((a, b)) = spec.split_once('-') else {
        return ByteRange::Full;
    };
    let (a, b) = (a.trim(), b.trim());
    if len == 0 {
        return ByteRange::Unsatisfiable;
    }
    let last = len - 1;
    let (start, end) = match (a.parse::<u64>().ok(), b.parse::<u64>().ok()) {
        (Some(s), Some(e)) => (s, e.min(last)),
        (Some(s), None) if b.is_empty() => (s, last.min(s.saturating_add(MAX_CHUNK - 1))),
        (None, Some(n)) if a.is_empty() => (len.saturating_sub(n), last),
        _ => return ByteRange::Full,
    };
    if start > last || start > end {
        ByteRange::Unsatisfiable
    } else {
        ByteRange::Partial(start, end)
    }
}

pub fn mime_for(path: &Path) -> &'static str {
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "svg" => "image/svg+xml",
        "mp4" | "m4v" => "video/mp4",
        "webm" => "video/webm",
        "mkv" => "video/x-matroska",
        "pdf" => "application/pdf",
        _ => "application/octet-stream",
    }
}
```

- [ ] **Step 4: Lancer les tests**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-media`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings
git add crates/gu-media
git commit -m "feat(media): byte ranges and media types for the media protocol"
```

### Task 8: Crate `gu-input` (manettes)

**Files:**
- Create: `crates/gu-input/Cargo.toml`, `crates/gu-input/src/lib.rs`, `crates/gu-input/src/map.rs`, `crates/gu-input/src/repeat.rs`, `crates/gu-input/src/thread.rs`
- Modify: `Cargo.toml` (`gilrs = "0.11"`, `gu-input = { path = "crates/gu-input" }`)

Le cœur lit les manettes et envoie des commandes de navigation ; l'interface ne lit jamais l'API Gamepad (spec §3). Positions de gilrs : `South` = bouton du bas (A Xbox, ✕ PlayStation, B Nintendo), `East` = droite, `North` = haut, `West` = gauche.

- [ ] **Step 1: Manifeste** — `crates/gu-input/Cargo.toml` :

```toml
[package]
name = "gu-input"
version.workspace = true
edition.workspace = true
license.workspace = true
publish.workspace = true

[dependencies]
gilrs.workspace = true
serde.workspace = true
ts-rs.workspace = true
```

`Cargo.toml` (racine), `[workspace.dependencies]` : `gilrs = "0.11"` et `gu-input = { path = "crates/gu-input" }`.

- [ ] **Step 2: Écrire les tests qui échouent** — `crates/gu-input/src/lib.rs` :

```rust
//! Gamepads read by the core: navigation commands with repeat, pad kind for glyphs.

pub mod map;
pub mod repeat;
pub mod thread;

pub use map::{nav_for, pad_kind, Btn, Nav, PadKind};
pub use repeat::Repeater;
pub use thread::{spawn, InputEvent};
```

`crates/gu-input/src/map.rs` (tests seulement pour l'instant) :

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pad_kinds() {
        assert_eq!(pad_kind(Some(0x045e), "Xbox Wireless Controller"), PadKind::Xbox);
        assert_eq!(pad_kind(Some(0x054c), "Wireless Controller"), PadKind::PlayStation);
        assert_eq!(pad_kind(Some(0x057e), "Pro Controller"), PadKind::Nintendo);
        assert_eq!(pad_kind(None, "Xbox 360 Controller"), PadKind::Xbox);
        assert_eq!(pad_kind(None, "PS4 Controller"), PadKind::PlayStation);
        assert_eq!(pad_kind(None, "DualSense Wireless Controller"), PadKind::PlayStation);
        assert_eq!(pad_kind(Some(0x1234), "Generic USB"), PadKind::Generic);
    }

    #[test]
    fn nintendo_swaps_confirm_and_back() {
        assert_eq!(nav_for(Btn::South, PadKind::Xbox, true), Nav::Accept);
        assert_eq!(nav_for(Btn::East, PadKind::Xbox, true), Nav::Back);
        assert_eq!(nav_for(Btn::East, PadKind::Nintendo, true), Nav::Accept);
        assert_eq!(nav_for(Btn::South, PadKind::Nintendo, true), Nav::Back);
        assert_eq!(nav_for(Btn::South, PadKind::Nintendo, false), Nav::Accept);
        assert_eq!(nav_for(Btn::North, PadKind::Nintendo, true), Nav::Favorite);
        assert_eq!(nav_for(Btn::West, PadKind::PlayStation, true), Nav::Sound);
        assert_eq!(nav_for(Btn::Lb, PadKind::Xbox, true), Nav::TabPrev);
        assert_eq!(nav_for(Btn::Rt, PadKind::Xbox, true), Nav::PageNext);
        assert_eq!(nav_for(Btn::Start, PadKind::Xbox, true), Nav::Menu);
        assert_eq!(nav_for(Btn::Up, PadKind::Xbox, true), Nav::Up);
    }

    #[test]
    fn nav_serializes_in_snake_case() {
        assert_eq!(serde_json::to_string(&Nav::TabPrev).unwrap(), "\"tab_prev\"");
        assert_eq!(serde_json::to_string(&PadKind::PlayStation).unwrap(), "\"playstation\"");
    }

    #[test]
    fn only_directions_repeat() {
        assert!(Nav::Up.repeats() && Nav::Right.repeats());
        assert!(!Nav::Accept.repeats() && !Nav::TabNext.repeats());
    }
}
```

`crates/gu-input/src/repeat.rs` (tests seulement) :

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::Nav;
    use std::time::{Duration, Instant};

    #[test]
    fn first_press_then_repeat_after_360_then_every_105() {
        let mut r = Repeater::new();
        let t0 = Instant::now();
        let ms = |n| t0 + Duration::from_millis(n);
        assert_eq!(r.update(0, &[Nav::Down], ms(0)), vec![Nav::Down]);
        assert!(r.update(0, &[Nav::Down], ms(200)).is_empty());
        assert_eq!(r.update(0, &[Nav::Down], ms(360)), vec![Nav::Down]);
        assert!(r.update(0, &[Nav::Down], ms(400)).is_empty());
        assert_eq!(r.update(0, &[Nav::Down], ms(465)), vec![Nav::Down]);
        assert!(r.update(0, &[], ms(470)).is_empty(), "release");
        assert_eq!(r.update(0, &[Nav::Down], ms(480)), vec![Nav::Down], "new press");
    }

    #[test]
    fn buttons_fire_once_and_pads_are_independent() {
        let mut r = Repeater::new();
        let t0 = Instant::now();
        assert_eq!(r.update(0, &[Nav::Accept], t0), vec![Nav::Accept]);
        assert!(r.update(0, &[Nav::Accept], t0 + Duration::from_secs(2)).is_empty());
        assert_eq!(r.update(1, &[Nav::Accept], t0), vec![Nav::Accept]);
        r.forget(0);
        assert_eq!(r.update(0, &[Nav::Accept], t0 + Duration::from_secs(3)), vec![Nav::Accept]);
    }
}
```

`crates/gu-input/Cargo.toml`, ajouter `[dev-dependencies]` : `serde_json.workspace = true`.

- [ ] **Step 3: Lancer, ils doivent échouer**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-input`
Expected: FAIL à la compilation (types absents ; `thread.rs` absent).

- [ ] **Step 4: Implémenter** — en tête de `map.rs` :

```rust
//! From physical buttons (by position) to navigation commands.

use serde::Serialize;
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Nav {
    Up,
    Down,
    Left,
    Right,
    Accept,
    Back,
    Favorite,
    Sound,
    TabPrev,
    TabNext,
    PagePrev,
    PageNext,
    Menu,
    Select,
}

impl Nav {
    pub fn repeats(self) -> bool {
        matches!(self, Nav::Up | Nav::Down | Nav::Left | Nav::Right)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum PadKind {
    Xbox,
    PlayStation,
    Nintendo,
    Generic,
}

/// Buttons by position, whatever is printed on them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Btn {
    South,
    East,
    West,
    North,
    Lb,
    Rb,
    Lt,
    Rt,
    Start,
    Select,
    Up,
    Down,
    Left,
    Right,
}

pub fn pad_kind(vendor: Option<u16>, name: &str) -> PadKind {
    match vendor {
        Some(0x045e) => return PadKind::Xbox,
        Some(0x054c) => return PadKind::PlayStation,
        Some(0x057e) => return PadKind::Nintendo,
        _ => {}
    }
    let n = name.to_lowercase();
    if n.contains("xbox") || n.contains("xinput") {
        PadKind::Xbox
    } else if n.contains("ps3") || n.contains("ps4") || n.contains("ps5") || n.contains("dualsense") || n.contains("dualshock") || n.contains("playstation") {
        PadKind::PlayStation
    } else if n.contains("nintendo") || n.contains("pro controller") || n.contains("joy-con") {
        PadKind::Nintendo
    } else {
        PadKind::Generic
    }
}

pub fn nav_for(btn: Btn, kind: PadKind, nintendo_confirm_east: bool) -> Nav {
    let swap = kind == PadKind::Nintendo && nintendo_confirm_east;
    match btn {
        Btn::South if swap => Nav::Back,
        Btn::East if swap => Nav::Accept,
        Btn::South => Nav::Accept,
        Btn::East => Nav::Back,
        Btn::North => Nav::Favorite,
        Btn::West => Nav::Sound,
        Btn::Lb => Nav::TabPrev,
        Btn::Rb => Nav::TabNext,
        Btn::Lt => Nav::PagePrev,
        Btn::Rt => Nav::PageNext,
        Btn::Start => Nav::Menu,
        Btn::Select => Nav::Select,
        Btn::Up => Nav::Up,
        Btn::Down => Nav::Down,
        Btn::Left => Nav::Left,
        Btn::Right => Nav::Right,
    }
}
```

En tête de `repeat.rs` :

```rust
//! Held directions repeat: first after 360 ms, then every 105 ms (spec §7.2).

use crate::Nav;
use std::collections::HashMap;
use std::time::{Duration, Instant};

pub struct Repeater {
    first: Duration,
    next: Duration,
    held: HashMap<(usize, Nav), (Instant, u32)>,
}

impl Default for Repeater {
    fn default() -> Self {
        Self::new()
    }
}

impl Repeater {
    pub fn new() -> Self {
        Self {
            first: Duration::from_millis(360),
            next: Duration::from_millis(105),
            held: HashMap::new(),
        }
    }

    /// `pressed`: what pad `pad` holds now. Returns the commands to send.
    pub fn update(&mut self, pad: usize, pressed: &[Nav], now: Instant) -> Vec<Nav> {
        let mut out = Vec::new();
        self.held
            .retain(|(p, nav), _| *p != pad || pressed.contains(nav));
        for &nav in pressed {
            match self.held.get_mut(&(pad, nav)) {
                None => {
                    self.held.insert((pad, nav), (now, 0));
                    out.push(nav);
                }
                Some((since, n)) if nav.repeats() => {
                    let wait = if *n == 0 { self.first } else { self.next };
                    if now.duration_since(*since) >= wait {
                        *since = now;
                        *n += 1;
                        out.push(nav);
                    }
                }
                Some(_) => {}
            }
        }
        out
    }

    /// A pad was disconnected.
    pub fn forget(&mut self, pad: usize) {
        self.held.retain(|(p, _), _| *p != pad);
    }
}
```

`crates/gu-input/src/thread.rs` :

```rust
//! The gamepad thread: polls gilrs at 60 Hz and reports commands.

use crate::{nav_for, pad_kind, Btn, Nav, PadKind, Repeater};
use gilrs::{Axis, Button, EventType, Gilrs};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, PartialEq)]
pub enum InputEvent {
    Nav(Nav),
    PadChanged {
        kind: PadKind,
        name: String,
        connected: bool,
    },
}

const BUTTONS: [(Button, Btn); 14] = [
    (Button::South, Btn::South),
    (Button::East, Btn::East),
    (Button::West, Btn::West),
    (Button::North, Btn::North),
    (Button::LeftTrigger, Btn::Lb),
    (Button::RightTrigger, Btn::Rb),
    (Button::LeftTrigger2, Btn::Lt),
    (Button::RightTrigger2, Btn::Rt),
    (Button::Start, Btn::Start),
    (Button::Select, Btn::Select),
    (Button::DPadUp, Btn::Up),
    (Button::DPadDown, Btn::Down),
    (Button::DPadLeft, Btn::Left),
    (Button::DPadRight, Btn::Right),
];

const STICK: f32 = 0.6;

/// Starts the thread. Without gamepad support (gilrs fails to start), the thread ends at once.
pub fn spawn(
    nintendo_confirm_east: bool,
    on_event: impl Fn(InputEvent) + Send + 'static,
) -> std::io::Result<std::thread::JoinHandle<()>> {
    std::thread::Builder::new()
        .name("gamepads".into())
        .spawn(move || {
            let Ok(mut gilrs) = Gilrs::new() else {
                return;
            };
            for (_, gp) in gilrs.gamepads() {
                on_event(InputEvent::PadChanged {
                    kind: pad_kind(gp.vendor_id(), gp.name()),
                    name: gp.name().to_string(),
                    connected: true,
                });
            }
            let mut repeater = Repeater::new();
            loop {
                while let Some(ev) = gilrs.next_event() {
                    let connected = match ev.event {
                        EventType::Connected => true,
                        EventType::Disconnected => false,
                        _ => continue,
                    };
                    let gp = gilrs.gamepad(ev.id);
                    if !connected {
                        repeater.forget(usize::from(ev.id));
                    }
                    on_event(InputEvent::PadChanged {
                        kind: pad_kind(gp.vendor_id(), gp.name()),
                        name: gp.name().to_string(),
                        connected,
                    });
                }
                let now = Instant::now();
                for (id, gp) in gilrs.gamepads() {
                    let kind = pad_kind(gp.vendor_id(), gp.name());
                    let mut pressed: Vec<Nav> = BUTTONS
                        .iter()
                        .filter(|(b, _)| gp.is_pressed(*b))
                        .map(|(_, btn)| nav_for(*btn, kind, nintendo_confirm_east))
                        .collect();
                    let x = gp.value(Axis::LeftStickX);
                    let y = gp.value(Axis::LeftStickY);
                    for (on, nav) in [
                        (x < -STICK, Nav::Left),
                        (x > STICK, Nav::Right),
                        (y > STICK, Nav::Up),
                        (y < -STICK, Nav::Down),
                    ] {
                        if on && !pressed.contains(&nav) {
                            pressed.push(nav);
                        }
                    }
                    for nav in repeater.update(usize::from(id), &pressed, now) {
                        on_event(InputEvent::Nav(nav));
                    }
                }
                std::thread::sleep(Duration::from_millis(16));
            }
        })
}
```

- [ ] **Step 5: Lancer les tests**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-input`
Expected: PASS ; `ui/src/lib/bindings/` gagne `Nav.ts` et `PadKind.ts`.

- [ ] **Step 6: Commit**

```bash
cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings
git add Cargo.toml Cargo.lock crates/gu-input ui/src/lib/bindings
git commit -m "feat(input): gu-input crate, gamepad navigation with repeat and pad kinds"
```

# Partie B — application Tauri

À partir de la tâche 10, `cargo test --workspace` compile `src-tauri`, dont la macro `generate_context!` exige `ui/dist` et les icônes : lancer `npm --prefix ui run build` avant les commandes cargo si `ui/dist` n'existe pas.

### Task 9: Squelette de l'interface (Vite + Svelte 5 + TypeScript + Vitest)

**Files:**
- Create: `ui/package.json`, `ui/index.html`, `ui/vite.config.ts`, `ui/svelte.config.js`, `ui/tsconfig.json`, `ui/src/main.ts`, `ui/src/App.svelte`, `ui/src/vite-env.d.ts`

- [ ] **Step 1: `ui/package.json`**

```json
{
  "name": "gameunite-ui",
  "private": true,
  "version": "0.1.0",
  "type": "module",
  "scripts": {
    "dev": "vite",
    "build": "vite build",
    "check": "svelte-check --tsconfig ./tsconfig.json --fail-on-warnings",
    "test": "vitest run --passWithNoTests"
  }
}
```

- [ ] **Step 2: Installer les dépendances** (dernières versions compatibles, verrouillées par `package-lock.json`)

```bash
cd /c/Users/Wabfall/Documents/Git/GameUnite/ui
npm install -D svelte@^5 @sveltejs/vite-plugin-svelte vite typescript svelte-check @tsconfig/svelte vitest jsdom
npm install @tauri-apps/api@^2 @fontsource/inter @fontsource/inter-tight
```

Expected: `ui/node_modules` et `ui/package-lock.json` créés, aucune erreur `ERESOLVE`. En cas de conflit entre `vite` et `@sveltejs/vite-plugin-svelte`, installer la version majeure de `vite` qu'exige le plugin (`npm view @sveltejs/vite-plugin-svelte peerDependencies`).

- [ ] **Step 3: Fichiers de configuration**

`ui/vite.config.ts` :

```ts
/// <reference types="vitest/config" />
import { defineConfig } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";

export default defineConfig({
  plugins: [svelte()],
  clearScreen: false,
  server: { port: 5173, strictPort: true },
  build: { target: "chrome120", outDir: "dist", emptyOutDir: true },
  test: { environment: "jsdom", include: ["src/**/*.test.ts"] },
});
```

`ui/svelte.config.js` :

```js
import { vitePreprocess } from "@sveltejs/vite-plugin-svelte";

export default { preprocess: vitePreprocess() };
```

`ui/tsconfig.json` :

```json
{
  "extends": "@tsconfig/svelte/tsconfig.json",
  "compilerOptions": {
    "target": "ES2022",
    "module": "ESNext",
    "moduleResolution": "bundler",
    "lib": ["ES2022", "DOM", "DOM.Iterable"],
    "strict": true,
    "resolveJsonModule": true,
    "verbatimModuleSyntax": true,
    "isolatedModules": true,
    "skipLibCheck": true,
    "types": ["vite/client"]
  },
  "include": ["src/**/*.ts", "src/**/*.svelte"]
}
```

`ui/src/vite-env.d.ts` :

```ts
/// <reference types="svelte" />
/// <reference types="vite/client" />
```

`ui/index.html` :

```html
<!doctype html>
<html lang="fr">
  <head>
    <meta charset="UTF-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1.0" />
    <title>GameUnite</title>
  </head>
  <body>
    <div id="app"></div>
    <script type="module" src="/src/main.ts"></script>
  </body>
</html>
```

`ui/src/main.ts` (provisoire, remplacé à la tâche 17) :

```ts
import { mount } from "svelte";
import App from "./App.svelte";

mount(App, { target: document.getElementById("app")! });
```

`ui/src/App.svelte` (provisoire) :

```svelte
<h1>GameUnite</h1>
```

- [ ] **Step 4: Vérifier**

Run: `cd /c/Users/Wabfall/Documents/Git/GameUnite/ui && npm run check && npm test && npm run build`
Expected: `svelte-check found 0 errors and 0 warnings`, Vitest sort en code 0 sans fichier de test, `dist/index.html` produit.

- [ ] **Step 5: Commit**

```bash
cd /c/Users/Wabfall/Documents/Git/GameUnite
git add ui/package.json ui/package-lock.json ui/index.html ui/vite.config.ts ui/svelte.config.js ui/tsconfig.json ui/src
git commit -m "chore(ui): Svelte 5 + TypeScript + Vite + Vitest scaffold"
```

### Task 10: Squelette Tauri (`src-tauri`), icône, fenêtre

**Files:**
- Create: `package.json` (racine), `scripts/make-icon.mjs`
- Create: `src-tauri/Cargo.toml`, `src-tauri/build.rs`, `src-tauri/tauri.conf.json`, `src-tauri/capabilities/default.json`, `src-tauri/src/main.rs`, `src-tauri/icons/*`
- Modify: `Cargo.toml` (membre `src-tauri`, dépendances)

- [ ] **Step 1: CLI Tauri à la racine** — `package.json` :

```json
{
  "name": "gameunite",
  "private": true,
  "scripts": {
    "tauri": "tauri"
  }
}
```

```bash
cd /c/Users/Wabfall/Documents/Git/GameUnite && npm install -D @tauri-apps/cli@^2
```

- [ ] **Step 2: Icône source** — `scripts/make-icon.mjs` (aucune dépendance, PNG écrit à la main) :

```js
// Writes src-tauri/icons/source.png (1024×1024): rounded dark square, violet gradient, white "play" triangle.
import { deflateSync, crc32 } from "node:zlib";
import { mkdirSync, writeFileSync } from "node:fs";

const N = 1024;
const R = 200;
const rowLen = N * 4 + 1;
const px = Buffer.alloc(rowLen * N);

const side = (x, y, ax, ay, bx, by) => (x - bx) * (ay - by) - (ax - bx) * (y - by);
function inTriangle(x, y) {
  const [ax, ay, bx, by, cx, cy] = [390, 300, 390, 724, 760, 512];
  const d1 = side(x, y, ax, ay, bx, by);
  const d2 = side(x, y, bx, by, cx, cy);
  const d3 = side(x, y, cx, cy, ax, ay);
  const neg = d1 < 0 || d2 < 0 || d3 < 0;
  const pos = d1 > 0 || d2 > 0 || d3 > 0;
  return !(neg && pos);
}

for (let y = 0; y < N; y++) {
  const row = y * rowLen;
  px[row] = 0; // filter: none
  for (let x = 0; x < N; x++) {
    const o = row + 1 + x * 4;
    const dx = Math.max(R - x, 0, x - (N - 1 - R));
    const dy = Math.max(R - y, 0, y - (N - 1 - R));
    if (dx * dx + dy * dy > R * R) continue; // transparent corner
    const t = (x + y) / (2 * N);
    let [r, g, b] = [Math.round(22 + 70 * t), Math.round(18 + 24 * t), Math.round(42 + 120 * t)];
    if (inTriangle(x, y)) [r, g, b] = [245, 245, 247];
    px[o] = r;
    px[o + 1] = g;
    px[o + 2] = b;
    px[o + 3] = 255;
  }
}

function chunk(type, data) {
  const len = Buffer.alloc(4);
  len.writeUInt32BE(data.length);
  const body = Buffer.concat([Buffer.from(type, "ascii"), data]);
  const crc = Buffer.alloc(4);
  crc.writeUInt32BE(crc32(body) >>> 0);
  return Buffer.concat([len, body, crc]);
}

const ihdr = Buffer.alloc(13);
ihdr.writeUInt32BE(N, 0);
ihdr.writeUInt32BE(N, 4);
ihdr[8] = 8; // bit depth
ihdr[9] = 6; // RGBA
mkdirSync("src-tauri/icons", { recursive: true });
writeFileSync(
  "src-tauri/icons/source.png",
  Buffer.concat([
    Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]),
    chunk("IHDR", ihdr),
    chunk("IDAT", deflateSync(px)),
    chunk("IEND", Buffer.alloc(0)),
  ]),
);
console.log("src-tauri/icons/source.png");
```

```bash
cd /c/Users/Wabfall/Documents/Git/GameUnite
node scripts/make-icon.mjs && npm run tauri icon src-tauri/icons/source.png
```

Expected: `src-tauri/icons/` contient `32x32.png`, `128x128.png`, `128x128@2x.png`, `icon.ico`, `icon.icns`, `icon.png` (garder aussi les fichiers `Square*`/`StoreLogo`, petits).

- [ ] **Step 3: Crate `gameunite`** — `Cargo.toml` (racine) : `members = ["crates/*", "src-tauri"]`, et dans `[workspace.dependencies]` :

```toml
gu-app = { path = "crates/gu-app" }
tauri = { version = "2", features = [] }
tauri-build = { version = "2", features = [] }
tracing = "0.1"
tracing-subscriber = "0.3"
tracing-appender = "0.2"
```

`src-tauri/Cargo.toml` :

```toml
[package]
name = "gameunite"
version.workspace = true
edition.workspace = true
license.workspace = true
publish.workspace = true

[build-dependencies]
tauri-build.workspace = true

[dependencies]
gu-app.workspace = true
gu-core.workspace = true
gu-input.workspace = true
gu-launcher.workspace = true
gu-library.workspace = true
gu-media.workspace = true
anyhow.workspace = true
chrono.workspace = true
dirs.workspace = true
serde.workspace = true
serde_json.workspace = true
tauri.workspace = true
tracing.workspace = true
tracing-appender.workspace = true
tracing-subscriber.workspace = true
ts-rs.workspace = true

[dev-dependencies]
tempfile.workspace = true
```

`src-tauri/build.rs` :

```rust
fn main() {
    tauri_build::build()
}
```

`src-tauri/tauri.conf.json` :

```json
{
  "$schema": "https://schema.tauri.app/config/2",
  "productName": "GameUnite",
  "version": "0.1.0",
  "identifier": "app.gameunite.desktop",
  "build": {
    "frontendDist": "../ui/dist",
    "devUrl": "http://localhost:5173",
    "beforeDevCommand": "npm --prefix ui run dev",
    "beforeBuildCommand": "npm --prefix ui run build"
  },
  "app": {
    "windows": [
      {
        "label": "main",
        "title": "GameUnite",
        "width": 1600,
        "height": 900,
        "maximized": true,
        "visible": false,
        "backgroundColor": "#0b0c10",
        "additionalBrowserArgs": "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --autoplay-policy=no-user-gesture-required"
      }
    ],
    "security": {
      "csp": "default-src 'self'; img-src 'self' data: http://gu.localhost gu:; media-src http://gu.localhost gu:; style-src 'self' 'unsafe-inline'; font-src 'self' data:; connect-src ipc: http://ipc.localhost"
    }
  },
  "bundle": {
    "active": true,
    "targets": ["nsis"],
    "icon": ["icons/32x32.png", "icons/128x128.png", "icons/128x128@2x.png", "icons/icon.ico"]
  }
}
```

`src-tauri/capabilities/default.json` :

```json
{
  "$schema": "../gen/schemas/desktop-schema.json",
  "identifier": "default",
  "description": "Main window: core events, showing and fullscreen of the window.",
  "windows": ["main"],
  "permissions": [
    "core:default",
    "core:window:allow-show",
    "core:window:allow-set-fullscreen",
    "core:window:allow-is-fullscreen"
  ]
}
```

`src-tauri/src/main.rs` (provisoire, complété à la tâche 11) :

```rust
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    tauri::Builder::default()
        .run(tauri::generate_context!())
        .expect("error while running GameUnite");
}
```

L'interface provisoire n'appelle pas encore `show()` : mettre temporairement `"visible": true` pour l'essai de l'étape 4, puis le remettre à `false`.

- [ ] **Step 4: Construire et essayer**

```bash
cd /c/Users/Wabfall/Documents/Git/GameUnite
export PATH="$HOME/.cargo/bin:$PATH"
npm --prefix ui run build && cargo build -p gameunite
```

Expected: compilation sans erreur. Puis `npm run tauri dev` : une fenêtre « GameUnite » s'ouvre, agrandie, sur fond sombre, avec le titre de l'interface provisoire. Fermer la fenêtre, remettre `"visible": false`.

- [ ] **Step 5: Commit**

```bash
cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings
git add package.json package-lock.json scripts/make-icon.mjs Cargo.toml Cargo.lock src-tauri
git commit -m "chore(app): Tauri 2 application crate, window and icon"
```

(`src-tauri/gen/schemas/` est ignoré par `.gitignore`.)

### Task 11: État de l'application, commandes et import en arrière-plan

**Files:**
- Create: `src-tauri/src/state.rs`, `src-tauri/src/events.rs`, `src-tauri/src/commands.rs`
- Modify: `src-tauri/src/main.rs`

- [ ] **Step 1: Écrire les tests qui échouent** — `src-tauri/src/state.rs` avec seulement le module de tests :

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use gu_app::settings::PcGamesSettings;

    fn fixture() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../tests/fixtures/esde-basic")
    }

    pub(crate) fn state() -> (tempfile::TempDir, AppState) {
        let tmp = tempfile::tempdir().unwrap();
        let settings = Settings {
            esde_data_dir: Some(fixture().join("data")),
            esde_install_dir: Some(fixture().join("app")),
            pc_games: PcGamesSettings {
                steam: false,
                epic: false,
                ubisoft: false,
                ..PcGamesSettings::default()
            },
            ..Settings::default()
        };
        let home = tmp.path().join("home");
        std::fs::create_dir_all(&home).unwrap();
        let s = AppState::new(AppPaths::portable(tmp.path()), home, settings).unwrap();
        assert!(s.import_now().unwrap().is_some());
        (tmp, s)
    }

    pub(crate) fn actraiser(s: &AppState) -> GameId {
        s.search("actraiser", 0, 5).unwrap()[0].id
    }

    #[test]
    fn imports_and_answers_the_interface() {
        let (_tmp, s) = state();
        let systems: Vec<String> = s.systems().unwrap().into_iter().map(|r| r.id).collect();
        assert!(systems.contains(&"snes".to_string()), "{systems:?}");
        let rows = s.home_rows().unwrap();
        assert!(rows.iter().any(|r| r.kind == "systems"));
        assert!(rows.iter().any(|r| r.kind == "continue"), "ActRaiser was played");
        let id = actraiser(&s);
        let d = s.game(id).unwrap().unwrap();
        assert_eq!(d.developer.as_deref(), Some("Quintet"));
        assert_eq!(
            s.count_games(&GameQuery::default()).unwrap() as usize,
            s.list_games(&GameQuery::default()).unwrap().len()
        );
        assert_eq!(s.collections().unwrap()[0].name, "Canapé");
    }

    #[test]
    fn favorites_survive_a_reimport() {
        let (_tmp, s) = state();
        let id = actraiser(&s);
        assert!(!s.toggle_favorite(id).unwrap(), "was a favorite in ES-DE");
        s.import_now().unwrap();
        assert!(!s.game(id).unwrap().unwrap().summary.favorite);
    }

    #[test]
    fn one_import_at_a_time() {
        let (_tmp, s) = state();
        s.importing.store(true, Ordering::SeqCst);
        assert!(s.import_now().unwrap().is_none());
    }

    #[test]
    fn media_files_and_art_fallback() {
        let (_tmp, s) = state();
        let id = actraiser(&s);
        let cover = s.media_file(id, Want::Kind(MediaKind::Cover)).unwrap().unwrap();
        assert!(cover.ends_with("ActRaiser (France).png"));
        assert_eq!(s.media_file(id, Want::Art).unwrap(), Some(cover), "art falls back to the cover");
        assert_eq!(s.media_file(id, Want::Kind(MediaKind::Video)).unwrap(), None);
    }

    #[test]
    fn launch_plan_resolves_like_es_de() {
        let (_tmp, s) = state();
        let (name, plan) = s.launch_plan(actraiser(&s)).unwrap();
        assert_eq!(name, "ActRaiser");
        match plan {
            LaunchPlan::Command(r) => assert!(
                r.program.ends_with(r"Emulators\RetroArch\retroarch.exe"),
                "{:?}",
                r.program
            ),
            LaunchPlan::Uri(u) => panic!("unexpected URI {u}"),
        }
        assert!(s.launch_plan(99_999).is_err());
    }

    #[test]
    fn ui_settings_follow_settings_json() {
        let (_tmp, s) = state();
        let u = s.ui_settings();
        assert_eq!(u.language, None);
        assert!(u.nintendo_confirm_east);
    }
}
```

`src-tauri/src/main.rs` : ajouter `mod events;` et `mod state;` en tête.

- [ ] **Step 2: Lancer, il doit échouer**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gameunite`
Expected: FAIL à la compilation (`AppState` introuvable).

- [ ] **Step 3: Implémenter** — `src-tauri/src/events.rs` :

```rust
//! Payloads sent to the interface, exported to TypeScript.

use gu_input::PadKind;
use serde::Serialize;
use ts_rs::TS;

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LibraryChanged {
    pub ok: bool,
    pub added: usize,
    pub updated: usize,
    pub removed: usize,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct GameStarted {
    #[ts(type = "number")]
    pub id: i64,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PadChanged {
    pub kind: PadKind,
    pub name: String,
    pub connected: bool,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct UiSettings {
    /// `fr`, `en`, or `null` to follow the system.
    pub language: Option<String>,
    pub nintendo_confirm_east: bool,
}
```

En tête de `src-tauri/src/state.rs` (avant le module de tests) :

```rust
//! Everything the commands and the media protocol share.

use crate::events::UiSettings;
use anyhow::{anyhow, Context};
use gu_app::home::load_home;
use gu_app::pipeline::{load_sources, run_import, Sources, PC_SYSTEM};
use gu_app::resolve::resolve_game;
use gu_app::settings::{load_settings, Settings};
use gu_core::{AppPaths, GameId, MediaKind};
use gu_launcher::{open_uri, spawn, RealEnv, Resolved};
use gu_library::{
    CollectionRow, GameDetail, GameQuery, GameSummary, HomeRow, ImportReport, Library, SystemRow,
};
use gu_media::ThumbCache;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, RwLock};

/// What the media protocol asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Want {
    Kind(MediaKind),
    /// First present of fanart, screenshot, title screen, cover.
    Art,
}

pub enum LaunchPlan {
    Uri(String),
    Command(Resolved),
}

pub struct AppState {
    pub paths: AppPaths,
    home: PathBuf,
    settings: RwLock<Settings>,
    lib: Mutex<Library>,
    media_lib: Mutex<Library>,
    pub thumbs: ThumbCache,
    sources: Mutex<Option<Arc<Sources>>>,
    pub(crate) importing: AtomicBool,
}

fn locked<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl AppState {
    pub fn new(paths: AppPaths, home: PathBuf, settings: Settings) -> anyhow::Result<Self> {
        paths.ensure_dirs()?;
        let lib = Library::open(&paths.db_path()).context("opening the library")?;
        let media_lib = Library::open_read_only(&paths.db_path())
            .context("opening the library for media")?;
        Ok(Self {
            thumbs: ThumbCache::new(paths.thumbs_dir()),
            paths,
            home,
            settings: RwLock::new(settings),
            lib: Mutex::new(lib),
            media_lib: Mutex::new(media_lib),
            sources: Mutex::new(None),
            importing: AtomicBool::new(false),
        })
    }

    /// Real paths and `settings.json` (defaults when it is unreadable, with a warning).
    pub fn load(paths: AppPaths) -> anyhow::Result<Self> {
        let settings = load_settings(&paths.settings_path()).unwrap_or_else(|e| {
            tracing::warn!("settings.json ignored: {e:#}");
            Settings::default()
        });
        let home = dirs::home_dir().context("no home folder")?;
        Self::new(paths, home, settings)
    }

    fn settings(&self) -> Settings {
        self.settings
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// Full import (ES-DE + PC stores). `None` when another import is running.
    pub fn import_now(&self) -> anyhow::Result<Option<ImportReport>> {
        if self.importing.swap(true, Ordering::SeqCst) {
            return Ok(None);
        }
        let result = run_import(&self.paths, &self.settings(), &self.home);
        self.importing.store(false, Ordering::SeqCst);
        let (report, warnings) = result?;
        for w in warnings {
            tracing::warn!("import: {w}");
        }
        *locked(&self.sources) = None;
        Ok(Some(report))
    }

    pub fn ui_settings(&self) -> UiSettings {
        let s = self.settings();
        UiSettings {
            language: s.language,
            nintendo_confirm_east: s.input.nintendo_confirm_east,
        }
    }

    pub fn home_rows(&self) -> anyhow::Result<Vec<HomeRow>> {
        let (spec, warning) = load_home(&self.paths.home_path());
        if let Some(w) = warning {
            tracing::warn!("home.json ignored: {w}");
        }
        Ok(locked(&self.lib).home_rows(&spec, chrono::Utc::now().timestamp())?)
    }

    pub fn list_games(&self, q: &GameQuery) -> anyhow::Result<Vec<GameSummary>> {
        Ok(locked(&self.lib).list_games(q)?)
    }

    pub fn count_games(&self, q: &GameQuery) -> anyhow::Result<i64> {
        Ok(locked(&self.lib).count_games(q)?)
    }

    pub fn game(&self, id: GameId) -> anyhow::Result<Option<GameDetail>> {
        Ok(locked(&self.lib).game(id)?)
    }

    pub fn similar(&self, id: GameId) -> anyhow::Result<Vec<GameSummary>> {
        Ok(locked(&self.lib).similar(id, 16)?)
    }

    pub fn systems(&self) -> anyhow::Result<Vec<SystemRow>> {
        Ok(locked(&self.lib).systems()?)
    }

    pub fn collections(&self) -> anyhow::Result<Vec<CollectionRow>> {
        Ok(locked(&self.lib).collections()?)
    }

    pub fn search(&self, text: &str, offset: u32, limit: u32) -> anyhow::Result<Vec<GameSummary>> {
        Ok(locked(&self.lib).search(text, offset, limit.min(500))?)
    }

    pub fn toggle_favorite(&self, id: GameId) -> anyhow::Result<bool> {
        Ok(locked(&self.lib).toggle_favorite(id)?)
    }

    /// File behind a media request, read through the read-only connection.
    pub fn media_file(&self, id: GameId, want: Want) -> anyhow::Result<Option<PathBuf>> {
        let lib = locked(&self.media_lib);
        let kinds: &[MediaKind] = match want {
            Want::Kind(ref k) => std::slice::from_ref(k),
            Want::Art => &[
                MediaKind::Fanart,
                MediaKind::Screenshot,
                MediaKind::Titlescreen,
                MediaKind::Cover,
            ],
        };
        for kind in kinds {
            if let Some(p) = lib.media_path(id, *kind)? {
                return Ok(Some(p));
            }
        }
        Ok(None)
    }

    fn sources(&self) -> Arc<Sources> {
        let mut cached = locked(&self.sources);
        cached
            .get_or_insert_with(|| Arc::new(load_sources(&self.settings(), &self.home)))
            .clone()
    }

    /// Game name and how to start it, without starting anything.
    pub fn launch_plan(&self, id: GameId) -> anyhow::Result<(String, LaunchPlan)> {
        let d = self
            .game(id)?
            .ok_or_else(|| anyhow!("game {id} is not in the library"))?;
        let name = d.summary.name.clone();
        if d.summary.system_id == PC_SYSTEM {
            let uri = d.launch_uri.context("no launch URI")?;
            return Ok((name, LaunchPlan::Uri(uri)));
        }
        let src = self.sources();
        let lib = locked(&self.lib);
        let r = resolve_game(&src, &lib, &d.summary.system_id, &d.path, &RealEnv)?;
        Ok((name, LaunchPlan::Command(r)))
    }

    /// Starts the game; returns its name.
    pub fn launch(&self, id: GameId) -> anyhow::Result<String> {
        let (name, plan) = self.launch_plan(id)?;
        match plan {
            LaunchPlan::Uri(uri) => {
                open_uri(&uri).with_context(|| format!("opening {uri}"))?;
                tracing::info!("launch {name}: {uri}");
            }
            LaunchPlan::Command(r) => {
                spawn(&r).with_context(|| format!("starting {}", r.program.display()))?;
                tracing::info!("launch {name}: {}", r.command_line);
            }
        }
        Ok(name)
    }
}
```

- [ ] **Step 4: Commandes et assemblage** — `src-tauri/src/commands.rs` :

```rust
//! Tauri commands: thin wrappers over `AppState`, run off the main thread.

use crate::events::{GameStarted, LibraryChanged, UiSettings};
use crate::state::AppState;
use gu_library::{CollectionRow, GameDetail, GameQuery, GameSummary, HomeRow, SystemRow};
use tauri::{AppHandle, Emitter, Manager};

type CmdResult<T> = Result<T, String>;

fn err(e: anyhow::Error) -> String {
    tracing::warn!("{e:#}");
    format!("{e:#}")
}

#[tauri::command(async)]
pub fn ui_settings(app: AppHandle) -> UiSettings {
    app.state::<AppState>().ui_settings()
}

#[tauri::command(async)]
pub fn home_rows(app: AppHandle) -> CmdResult<Vec<HomeRow>> {
    app.state::<AppState>().home_rows().map_err(err)
}

#[tauri::command(async)]
pub fn list_games(app: AppHandle, query: GameQuery) -> CmdResult<Vec<GameSummary>> {
    app.state::<AppState>().list_games(&query).map_err(err)
}

#[tauri::command(async)]
pub fn count_games(app: AppHandle, query: GameQuery) -> CmdResult<i64> {
    app.state::<AppState>().count_games(&query).map_err(err)
}

#[tauri::command(async)]
pub fn game(app: AppHandle, id: i64) -> CmdResult<Option<GameDetail>> {
    app.state::<AppState>().game(id).map_err(err)
}

#[tauri::command(async)]
pub fn similar(app: AppHandle, id: i64) -> CmdResult<Vec<GameSummary>> {
    app.state::<AppState>().similar(id).map_err(err)
}

#[tauri::command(async)]
pub fn systems(app: AppHandle) -> CmdResult<Vec<SystemRow>> {
    app.state::<AppState>().systems().map_err(err)
}

#[tauri::command(async)]
pub fn collections(app: AppHandle) -> CmdResult<Vec<CollectionRow>> {
    app.state::<AppState>().collections().map_err(err)
}

#[tauri::command(async)]
pub fn search(app: AppHandle, text: String, offset: u32, limit: u32) -> CmdResult<Vec<GameSummary>> {
    app.state::<AppState>()
        .search(&text, offset, limit)
        .map_err(err)
}

#[tauri::command(async)]
pub fn toggle_favorite(app: AppHandle, id: i64) -> CmdResult<bool> {
    app.state::<AppState>().toggle_favorite(id).map_err(err)
}

#[tauri::command(async)]
pub fn launch(app: AppHandle, id: i64) -> CmdResult<()> {
    let name = app.state::<AppState>().launch(id).map_err(err)?;
    let _ = app.emit("game_started", GameStarted { id, name });
    Ok(())
}

#[tauri::command(async)]
pub fn reimport(app: AppHandle) {
    start_import(app);
}

/// Imports in a background thread, then tells the interface.
pub fn start_import(app: AppHandle) {
    std::thread::spawn(move || {
        let started = std::time::Instant::now();
        let payload = match app.state::<AppState>().import_now() {
            Ok(None) => return,
            Ok(Some(r)) => {
                tracing::info!(
                    "import: +{} ~{} -{} in {:.1} s",
                    r.added,
                    r.updated,
                    r.removed,
                    started.elapsed().as_secs_f32()
                );
                LibraryChanged {
                    ok: true,
                    added: r.added,
                    updated: r.updated,
                    removed: r.removed,
                    error: None,
                }
            }
            Err(e) => {
                tracing::error!("import failed: {e:#}");
                LibraryChanged {
                    ok: false,
                    added: 0,
                    updated: 0,
                    removed: 0,
                    error: Some(format!("{e:#}")),
                }
            }
        };
        let _ = app.emit("library_changed", payload);
    });
}
```

`src-tauri/src/main.rs` (remplace le provisoire) :

```rust
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod events;
mod state;

use gu_core::AppPaths;
use tracing_appender::rolling::{RollingFileAppender, Rotation};

/// Daily log in the log folder, 14 days kept (spec §4.3).
fn init_logging(dir: &std::path::Path) -> Option<tracing_appender::non_blocking::WorkerGuard> {
    let appender = RollingFileAppender::builder()
        .rotation(Rotation::DAILY)
        .filename_prefix("gameunite")
        .filename_suffix("log")
        .max_log_files(14)
        .build(dir)
        .ok()?;
    let (writer, guard) = tracing_appender::non_blocking(appender);
    tracing_subscriber::fmt()
        .with_writer(writer)
        .with_ansi(false)
        .with_max_level(tracing::Level::INFO)
        .init();
    Some(guard)
}

fn main() {
    let paths = AppPaths::detect();
    let _ = paths.ensure_dirs();
    let _log = init_logging(&paths.log_dir);
    tracing::info!("GameUnite {} starting", env!("CARGO_PKG_VERSION"));
    let state = match state::AppState::load(paths) {
        Ok(s) => s,
        Err(e) => {
            tracing::error!("cannot start: {e:#}");
            eprintln!("GameUnite cannot start: {e:#}");
            std::process::exit(1);
        }
    };
    tauri::Builder::default()
        .manage(state)
        .invoke_handler(tauri::generate_handler![
            commands::ui_settings,
            commands::home_rows,
            commands::list_games,
            commands::count_games,
            commands::game,
            commands::similar,
            commands::systems,
            commands::collections,
            commands::search,
            commands::toggle_favorite,
            commands::launch,
            commands::reimport,
        ])
        .setup(|app| {
            commands::start_import(app.handle().clone());
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running GameUnite");
}
```

- [ ] **Step 5: Lancer les tests**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; npm --prefix ui run build && cargo test -p gameunite`
Expected: PASS (6 tests) ; `ui/src/lib/bindings/` gagne `LibraryChanged.ts`, `GameStarted.ts`, `PadChanged.ts`, `UiSettings.ts`.

- [ ] **Step 6: Commit**

```bash
cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
git add src-tauri ui/src/lib/bindings
git commit -m "feat(app): application state, Tauri commands, background import, daily log"
```

### Task 12: Protocole `gu://` (vignettes, images, vidéos)

**Files:**
- Create: `src-tauri/src/protocol.rs`
- Modify: `src-tauri/src/main.rs`, `src-tauri/src/state.rs` (test de bout en bout)

- [ ] **Step 1: Écrire les tests qui échouent** — `src-tauri/src/protocol.rs`, tests seulement :

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_media_paths() {
        assert_eq!(
            parse_media_path("/12/cover", None),
            Some(MediaRequest { id: 12, want: Want::Kind(MediaKind::Cover), size: None })
        );
        assert_eq!(
            parse_media_path("/7/art", Some("s=backdrop")),
            Some(MediaRequest { id: 7, want: Want::Art, size: Some(ThumbSize::Backdrop) })
        );
        assert_eq!(
            parse_media_path("/7/3dbox", Some("s=poster&v=2")).unwrap().size,
            Some(ThumbSize::Poster)
        );
        assert_eq!(parse_media_path("/7/video", Some("s=huge")).unwrap().size, None);
        assert_eq!(parse_media_path("/x/cover", None), None);
        assert_eq!(parse_media_path("/7/nope", None), None);
        assert_eq!(parse_media_path("/7", None), None);
    }

    #[test]
    fn serves_ranges_of_a_file() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("clip.mp4");
        std::fs::write(&p, b"0123456789").unwrap();
        let full = serve_file(&p, None);
        assert_eq!(full.status(), StatusCode::OK);
        assert_eq!(full.body().len(), 10);
        assert_eq!(full.headers()[header::CONTENT_TYPE], "video/mp4");
        assert_eq!(full.headers()[header::ACCEPT_RANGES], "bytes");
        let part = serve_file(&p, Some("bytes=2-5"));
        assert_eq!(part.status(), StatusCode::PARTIAL_CONTENT);
        assert_eq!(part.body().as_slice(), b"2345");
        assert_eq!(part.headers()[header::CONTENT_RANGE], "bytes 2-5/10");
        let bad = serve_file(&p, Some("bytes=50-"));
        assert_eq!(bad.status(), StatusCode::RANGE_NOT_SATISFIABLE);
        assert_eq!(
            serve_file(&tmp.path().join("none.mp4"), None).status(),
            StatusCode::NOT_FOUND
        );
    }
}
```

Dans le module `tests` de `state.rs` (la jaquette du jeu d'essai est un fichier vide, donc illisible comme image) :

```rust
    #[test]
    fn media_protocol_end_to_end() {
        use crate::protocol::respond;
        use tauri::http::{Request, StatusCode};
        let (_tmp, s) = state();
        let id = actraiser(&s);
        let get = |uri: String| respond(&s, &Request::builder().uri(uri).body(Vec::new()).unwrap());
        let orig = get(format!("gu://localhost/{id}/cover"));
        assert_eq!(orig.status(), StatusCode::OK);
        assert_eq!(orig.headers()["content-type"], "image/png");
        assert_eq!(
            get(format!("gu://localhost/{id}/cover?s=poster")).status(),
            StatusCode::NOT_FOUND,
            "unreadable image"
        );
        assert_eq!(get(format!("gu://localhost/{id}/video")).status(), StatusCode::NOT_FOUND);
        assert_eq!(get("gu://localhost/abc/cover".into()).status(), StatusCode::BAD_REQUEST);
    }
```

`main.rs` : ajouter `mod protocol;`.

- [ ] **Step 2: Lancer, il doit échouer**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gameunite`
Expected: FAIL à la compilation (`parse_media_path`, `serve_file`, `respond` introuvables).

- [ ] **Step 3: Implémenter** — en tête de `protocol.rs` :

```rust
//! `gu://localhost/<id>/<kind>[?s=poster|wide|backdrop]` (WebView2: `http://gu.localhost/…`).
//! Thumbnails come from the cache; originals and videos are served with byte ranges.

use crate::state::{AppState, Want};
use gu_core::{GameId, MediaKind};
use gu_media::range::{mime_for, parse_range, ByteRange};
use gu_media::ThumbSize;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use tauri::http::{header, Request, Response, StatusCode};
use tauri::{Manager, Runtime, UriSchemeContext, UriSchemeResponder};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MediaRequest {
    pub id: GameId,
    pub want: Want,
    pub size: Option<ThumbSize>,
}

pub fn parse_media_path(path: &str, query: Option<&str>) -> Option<MediaRequest> {
    let mut parts = path.trim_start_matches('/').split('/');
    let id: GameId = parts.next()?.parse().ok()?;
    let want = match parts.next()? {
        "art" => Want::Art,
        k => Want::Kind(MediaKind::parse(k)?),
    };
    if parts.next().is_some() {
        return None;
    }
    let size = query
        .unwrap_or("")
        .split('&')
        .find_map(|kv| kv.strip_prefix("s="))
        .and_then(|s| match s {
            "poster" => Some(ThumbSize::Poster),
            "wide" => Some(ThumbSize::Wide),
            "backdrop" => Some(ThumbSize::Backdrop),
            _ => None,
        });
    Some(MediaRequest { id, want, size })
}

fn status(code: StatusCode) -> Response<Vec<u8>> {
    Response::builder()
        .status(code)
        .body(Vec::new())
        .expect("valid response")
}

/// Whole file, or the asked byte range.
pub fn serve_file(path: &Path, range: Option<&str>) -> Response<Vec<u8>> {
    let Ok(mut file) = std::fs::File::open(path) else {
        return status(StatusCode::NOT_FOUND);
    };
    let len = file.metadata().map(|m| m.len()).unwrap_or(0);
    let builder = Response::builder()
        .header(header::CONTENT_TYPE, mime_for(path))
        .header(header::ACCEPT_RANGES, "bytes")
        .header(header::CACHE_CONTROL, "max-age=3600");
    match parse_range(range, len) {
        ByteRange::Full => {
            let mut body = Vec::with_capacity(len as usize);
            if file.read_to_end(&mut body).is_err() {
                return status(StatusCode::INTERNAL_SERVER_ERROR);
            }
            builder
                .status(StatusCode::OK)
                .body(body)
                .expect("valid response")
        }
        ByteRange::Partial(start, end) => {
            let mut body = vec![0; (end - start + 1) as usize];
            if file.seek(SeekFrom::Start(start)).is_err() || file.read_exact(&mut body).is_err() {
                return status(StatusCode::INTERNAL_SERVER_ERROR);
            }
            builder
                .status(StatusCode::PARTIAL_CONTENT)
                .header(header::CONTENT_RANGE, format!("bytes {start}-{end}/{len}"))
                .body(body)
                .expect("valid response")
        }
        ByteRange::Unsatisfiable => Response::builder()
            .status(StatusCode::RANGE_NOT_SATISFIABLE)
            .header(header::CONTENT_RANGE, format!("bytes */{len}"))
            .body(Vec::new())
            .expect("valid response"),
    }
}

pub fn respond(state: &AppState, req: &Request<Vec<u8>>) -> Response<Vec<u8>> {
    let uri = req.uri();
    let Some(m) = parse_media_path(uri.path(), uri.query()) else {
        return status(StatusCode::BAD_REQUEST);
    };
    let path = match state.media_file(m.id, m.want) {
        Ok(Some(p)) => p,
        Ok(None) => return status(StatusCode::NOT_FOUND),
        Err(e) => {
            tracing::warn!("media {uri}: {e:#}");
            return status(StatusCode::INTERNAL_SERVER_ERROR);
        }
    };
    if let Some(size) = m.size.filter(|_| mime_for(&path).starts_with("image/")) {
        return match state.thumbs.thumbnail(&path, size) {
            Ok(thumb) => serve_file(&thumb, None),
            Err(e) => {
                tracing::warn!("thumbnail {}: {e}", path.display());
                status(StatusCode::NOT_FOUND)
            }
        };
    }
    let range = req
        .headers()
        .get(header::RANGE)
        .and_then(|v| v.to_str().ok());
    serve_file(&path, range)
}

/// Registered as the `gu` scheme: answers off the main thread.
pub fn handler<R: Runtime>(
    ctx: UriSchemeContext<'_, R>,
    request: Request<Vec<u8>>,
    responder: UriSchemeResponder,
) {
    let app = ctx.app_handle().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        responder.respond(respond(&state, &request));
    });
}
```

`main.rs`, dans la chaîne du `Builder`, juste après `.manage(state)` :

```rust
        .register_asynchronous_uri_scheme_protocol("gu", protocol::handler)
```

(`ThumbSize` dérive déjà `Debug, Clone, Copy, PartialEq, Eq` dans `gu-media`.)

- [ ] **Step 4: Lancer les tests**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gameunite`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings
git add src-tauri
git commit -m "feat(app): gu:// media protocol with thumbnails and byte ranges"
```

### Task 13: Manettes branchées sur l'interface

**Files:**
- Create: `src-tauri/src/input.rs`
- Modify: `src-tauri/src/main.rs`

Pas de test automatique (matériel) : la logique est testée dans `gu-input` ; vérification manuelle à la tâche 22.

- [ ] **Step 1: Implémenter** — `src-tauri/src/input.rs` :

```rust
//! Gamepad thread → `nav` and `pad_changed` events. Commands are sent only while the
//! GameUnite window has the focus (a game in front keeps its gamepad to itself).

use crate::events::PadChanged;
use crate::state::AppState;
use gu_input::InputEvent;
use tauri::{AppHandle, Emitter, Manager};

fn focused(app: &AppHandle) -> bool {
    app.get_webview_window("main")
        .and_then(|w| w.is_focused().ok())
        .unwrap_or(false)
}

pub fn start(app: AppHandle) {
    let confirm_east = app.state::<AppState>().ui_settings().nintendo_confirm_east;
    let handle = app.clone();
    let started = gu_input::spawn(confirm_east, move |ev| match ev {
        InputEvent::Nav(nav) => {
            if focused(&handle) {
                let _ = handle.emit("nav", nav);
            }
        }
        InputEvent::PadChanged {
            kind,
            name,
            connected,
        } => {
            tracing::info!("gamepad {name} ({kind:?}) connected: {connected}");
            let _ = handle.emit(
                "pad_changed",
                PadChanged {
                    kind,
                    name,
                    connected,
                },
            );
        }
    });
    if let Err(e) = started {
        tracing::warn!("gamepads unavailable: {e}");
    }
}
```

`main.rs` : `mod input;` et, dans `.setup(|app| { … })`, après `commands::start_import(…)` : `input::start(app.handle().clone());`.

- [ ] **Step 2: Construire**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo clippy --workspace --all-targets -- -D warnings && cargo test -p gameunite`
Expected: PASS.

- [ ] **Step 3: Commit**

```bash
cargo fmt --all
git add src-tauri
git commit -m "feat(app): gamepad thread wired to nav and pad_changed events"
```

# Partie C — interface

Toutes les commandes `npm` de cette partie se lancent dans `ui/` (`cd /c/Users/Wabfall/Documents/Git/GameUnite/ui`). L'interface reprend le prototype validé (`docs/maquettes/prototype/salon.template.html`) : mêmes classes CSS, mêmes attributs (`data-g`, `data-sys`, `data-col`, `data-tab`, `data-filter`, `data-key`, `data-act`), même moteur de focus. Les éléments focalisables portent la classe `fx` ; le focus est la classe `f` (jamais le focus DOM : boutons en `tabindex="-1"`) ; « A / Entrée » appelle `click()` sur l'élément qui a le focus, donc chaque bouton porte son action dans son `onclick`.

### Task 14: Textes (i18n), formats, médias, glyphes

**Files:**
- Create: `ui/src/lib/i18n/index.ts`, `ui/src/lib/i18n/fr.json`, `ui/src/lib/i18n/en.json`, `ui/src/lib/i18n/i18n.test.ts`
- Create: `ui/src/lib/format.ts`, `ui/src/lib/format.test.ts`
- Create: `ui/src/lib/media.ts`, `ui/src/lib/media.test.ts`
- Create: `ui/src/lib/glyphs.ts`, `ui/src/lib/glyphs.test.ts`
- Create: `ui/src/lib/icons.ts`

- [ ] **Step 1: Écrire les tests qui échouent**

`ui/src/lib/i18n/i18n.test.ts` :

```ts
import { beforeEach, describe, expect, it } from "vitest";
import en from "./en.json";
import fr from "./fr.json";
import { plural, setLanguage, t } from "./index";

const placeholders = (s: string) => [...s.matchAll(/\{(\w+)\}/g)].map((m) => m[1]).sort();

describe("i18n", () => {
  beforeEach(() => setLanguage("fr"));

  it("has the same keys and placeholders in French and English", () => {
    expect(Object.keys(en).sort()).toEqual(Object.keys(fr).sort());
    for (const [k, v] of Object.entries(fr)) {
      expect(placeholders((en as Record<string, string>)[k]), k).toEqual(placeholders(v));
    }
  });

  it("fills placeholders and follows the language", () => {
    expect(t("toast.launching", { name: "Zelda" })).toBe("Lancement de Zelda");
    setLanguage("en-GB");
    expect(t("toast.launching", { name: "Zelda" })).toBe("Launching Zelda");
    expect(t("no.such.key")).toBe("no.such.key");
  });

  it("plurals: French singular up to 1, English only for 1", () => {
    expect(plural("meta.games", 0)).toBe("0 jeu");
    expect(plural("meta.games", 1)).toBe("1 jeu");
    expect(plural("meta.games", 2)).toBe("2 jeux");
    setLanguage("en");
    expect(plural("meta.games", 0)).toBe("0 games");
    expect(plural("meta.games", 1)).toBe("1 game");
  });

  it("unknown languages fall back to English, missing setting to the system", () => {
    setLanguage("de");
    expect(t("tabs.home")).toBe("Home");
    setLanguage("fr");
    expect(t("tabs.home")).toBe("Accueil");
  });
});
```

`ui/src/lib/format.test.ts` :

```ts
import { beforeEach, describe, expect, it } from "vitest";
import { setLanguage } from "./i18n";
import { ago, duration, formatDate, gamesCount, players, stars, statusLine } from "./format";

const NOW = Date.UTC(2026, 10, 11, 12, 0, 0);
const S = NOW / 1000;

describe("format (fr)", () => {
  beforeEach(() => setLanguage("fr"));

  it("ago", () => {
    expect(ago(null, NOW)).toBe("");
    expect(ago(S - 600, NOW)).toBe("Joué à l'instant");
    expect(ago(S - 5 * 3600, NOW)).toBe("Joué il y a 5 h");
    expect(ago(S - 86400, NOW)).toBe("Joué hier");
    expect(ago(S - 5 * 86400, NOW)).toBe("Joué il y a 5 jours");
    expect(ago(S - 90 * 86400, NOW)).toBe("Joué en août 2026");
  });

  it("duration", () => {
    expect(duration(0)).toBe("");
    expect(duration(30)).toBe("1 min");
    expect(duration(600)).toBe("10 min");
    expect(duration(3600)).toBe("1 h");
    expect(duration(5400)).toBe("1 h 30");
    expect(duration(37800)).toBe("10 h");
  });

  it("stars, players, counts, dates", () => {
    expect(stars(0.82)).toBe("4,1");
    expect(stars(null)).toBe("");
    expect(players(null)).toBe("");
    expect(players(1)).toBe("1 joueur");
    expect(players(4)).toBe("Jusqu'à 4 joueurs");
    expect(gamesCount(2826)).toBe("2 826 jeux");
    expect(formatDate("1990-12-16")).toBe("16 décembre 1990");
    expect(formatDate("1990")).toBe("1990");
  });

  it("status line", () => {
    expect(statusLine({ lastPlayed: null, playtimeS: 0, playCount: 0 }, NOW)).toBe("");
    expect(statusLine({ lastPlayed: S - 86400, playtimeS: 5400, playCount: 3 }, NOW)).toBe(
      "Joué hier · 1 h 30 de jeu · lancé 3 fois",
    );
  });
});

describe("format (en)", () => {
  beforeEach(() => setLanguage("en"));
  it("uses English words", () => {
    expect(duration(5400)).toBe("1h 30m");
    expect(players(4)).toBe("Up to 4 players");
    expect(stars(0.82)).toBe("4.1");
  });
});
```

Si `gamesCount(2826)` donne un autre espace (espace fine insécable ` ` selon la version d'ICU), adapter l'attendu à `new Intl.NumberFormat("fr-FR").format(2826) + " jeux"` plutôt que de changer le code.

`ui/src/lib/media.test.ts` :

```ts
import { describe, expect, it } from "vitest";
import { art, has, mediaUrl } from "./media";

describe("media", () => {
  it("builds protocol URLs", () => {
    expect(mediaUrl(12, "cover", "poster")).toBe("gu://localhost/12/cover?s=poster");
    expect(mediaUrl(12, "video")).toBe("gu://localhost/12/video");
    expect(mediaUrl(3, "art", "backdrop")).toBe("gu://localhost/3/art?s=backdrop");
  });

  it("prefers an illustration and softens a lone cover", () => {
    expect(art({ id: 1, media: ["cover", "screenshot"] }, "wide")).toEqual({
      url: "gu://localhost/1/art?s=wide",
      soft: false,
    });
    expect(art({ id: 2, media: ["cover"] }, "backdrop")).toEqual({
      url: "gu://localhost/2/cover?s=backdrop",
      soft: true,
    });
    expect(art({ id: 3, media: [] }, "wide")).toBeNull();
    expect(has({ id: 1, media: ["video"] }, "video")).toBe(true);
  });
});
```

`ui/src/lib/glyphs.test.ts` :

```ts
import { expect, it } from "vitest";
import { glyph } from "./glyphs";

it("labels buttons by pad", () => {
  expect(glyph("xbox", "accept")).toBe("A");
  expect(glyph("playstation", "accept")).toBe("✕");
  expect(glyph("playstation", "favorite")).toBe("△");
  expect(glyph("nintendo", "accept")).toBe("A");
  expect(glyph("nintendo", "back")).toBe("B");
  expect(glyph("nintendo", "accept", false)).toBe("B");
  expect(glyph("nintendo", "back", false)).toBe("A");
  expect(glyph("keyboard", "back")).toBe("Esc");
});
```

- [ ] **Step 2: Lancer, ils doivent échouer**

Run: `npm test`
Expected: FAIL (modules introuvables).

- [ ] **Step 3: Implémenter**

`ui/src/lib/i18n/fr.json` :

```json
{
  "tabs.home": "Accueil",
  "tabs.systems": "Consoles",
  "tabs.collections": "Collections",
  "tabs.favorites": "Favoris",
  "tabs.search": "Recherche",
  "home.row.continue": "Continuer",
  "home.row.favorites": "Tes favoris",
  "home.row.because_you_played": "Parce que tu as joué à {name}",
  "home.row.systems": "Consoles",
  "home.row.top_rated": "Les mieux notés",
  "home.row.collection": "{name}",
  "home.row.collections": "Collections",
  "home.row.never_played": "Jamais lancés, très bien notés",
  "home.row.random": "Au hasard",
  "home.row.filter": "Sélection",
  "home.row.system": "{name}",
  "home.row.recently_added": "Ajoutés récemment",
  "tile.more.favorites": "Tous les favoris ({n})",
  "tile.more.all": "Voir les {n} jeux",
  "meta.favorite": "♥ Favori",
  "meta.collection": "Collection",
  "meta.players.one": "{n} joueur",
  "meta.players.other": "Jusqu'à {n} joueurs",
  "meta.games.one": "{n} jeu",
  "meta.games.other": "{n} jeux",
  "meta.systems.one": "{n} console",
  "meta.systems.other": "{n} consoles",
  "meta.collections.one": "{n} collection",
  "meta.collections.other": "{n} collections",
  "ago.now": "Joué à l'instant",
  "ago.hours": "Joué il y a {n} h",
  "ago.yesterday": "Joué hier",
  "ago.days": "Joué il y a {n} jours",
  "ago.month": "Joué en {date}",
  "playtime": "{d} de jeu",
  "launched": "lancé {n} fois",
  "duration.h": "{h} h",
  "duration.hm": "{h} h {m}",
  "duration.min": "{m} min",
  "filter.all": "Tous",
  "filter.favorites": "Favoris",
  "filter.top": "Mieux notés",
  "filter.recent": "Plus récents",
  "filter.az": "De A à Z",
  "filter.never": "Jamais lancés",
  "page.systems": "Consoles",
  "page.collections": "Collections",
  "page.favorites": "Favoris",
  "page.empty": "Rien ici pour l'instant.",
  "systems.other": "Autres",
  "collections.group.default": "Collections",
  "search.placeholder": "Jeu, console, genre, studio…",
  "search.space": "Espace",
  "search.delete": "Effacer",
  "search.clear": "Tout effacer",
  "search.suggestions": "Suggestions",
  "search.hits": "Consoles et collections",
  "search.games.one": "{n} jeu",
  "search.games.other": "{n} jeux",
  "search.none": "Aucun jeu ne correspond à « {q} ».",
  "game.play": "Jouer",
  "game.favorite.add": "Ajouter aux favoris",
  "game.favorite.on": "Dans tes favoris",
  "game.see_also": "Voir aussi",
  "game.all_of": "Tous les jeux {name}",
  "game.similar": "Dans le même esprit",
  "fact.developer": "Développeur",
  "fact.publisher": "Éditeur",
  "fact.release": "Sortie",
  "fact.players": "Joueurs",
  "fact.playtime": "Temps de jeu",
  "fact.launched": "Lancé",
  "fact.launched_n": "{n} fois",
  "hint.open": "Ouvrir",
  "hint.type": "Taper",
  "hint.back": "Retour",
  "hint.favorite": "Favori",
  "hint.sound.on": "Son",
  "hint.sound.off": "Couper le son",
  "hint.tabs": "Onglets",
  "toast.fav.added": "{name} ajouté aux favoris",
  "toast.fav.removed": "{name} retiré des favoris",
  "toast.sound.on": "Son des aperçus activé",
  "toast.sound.off": "Son des aperçus coupé",
  "toast.launching": "Lancement de {name}",
  "toast.launch_failed": "Impossible de lancer {name} : {error}",
  "import.running": "Lecture de la bibliothèque…",
  "import.done": "Bibliothèque à jour : {added} ajoutés, {removed} retirés",
  "import.failed": "Import impossible : {error}",
  "error.load": "Impossible de charger cette page.",
  "error.retry": "Réessayer",
  "empty.library": "Aucun jeu trouvé. GameUnite lit ES-DE (dossier ES-DE du profil ou installation portable) et les jeux Steam, Epic et Ubisoft installés.",
  "pad.connected": "Manette : {name}",
  "pad.keyboard": "Flèches · Entrée · Échap · F favori · Tab onglets"
}
```

`ui/src/lib/i18n/en.json` :

```json
{
  "tabs.home": "Home",
  "tabs.systems": "Consoles",
  "tabs.collections": "Collections",
  "tabs.favorites": "Favorites",
  "tabs.search": "Search",
  "home.row.continue": "Continue",
  "home.row.favorites": "Your favorites",
  "home.row.because_you_played": "Because you played {name}",
  "home.row.systems": "Consoles",
  "home.row.top_rated": "Top rated",
  "home.row.collection": "{name}",
  "home.row.collections": "Collections",
  "home.row.never_played": "Never played, highly rated",
  "home.row.random": "At random",
  "home.row.filter": "Selection",
  "home.row.system": "{name}",
  "home.row.recently_added": "Recently added",
  "tile.more.favorites": "All favorites ({n})",
  "tile.more.all": "See all {n} games",
  "meta.favorite": "♥ Favorite",
  "meta.collection": "Collection",
  "meta.players.one": "{n} player",
  "meta.players.other": "Up to {n} players",
  "meta.games.one": "{n} game",
  "meta.games.other": "{n} games",
  "meta.systems.one": "{n} console",
  "meta.systems.other": "{n} consoles",
  "meta.collections.one": "{n} collection",
  "meta.collections.other": "{n} collections",
  "ago.now": "Played just now",
  "ago.hours": "Played {n} h ago",
  "ago.yesterday": "Played yesterday",
  "ago.days": "Played {n} days ago",
  "ago.month": "Played in {date}",
  "playtime": "{d} played",
  "launched": "launched {n} times",
  "duration.h": "{h}h",
  "duration.hm": "{h}h {m}m",
  "duration.min": "{m} min",
  "filter.all": "All",
  "filter.favorites": "Favorites",
  "filter.top": "Top rated",
  "filter.recent": "Newest",
  "filter.az": "A to Z",
  "filter.never": "Never played",
  "page.systems": "Consoles",
  "page.collections": "Collections",
  "page.favorites": "Favorites",
  "page.empty": "Nothing here yet.",
  "systems.other": "Others",
  "collections.group.default": "Collections",
  "search.placeholder": "Game, console, genre, studio…",
  "search.space": "Space",
  "search.delete": "Delete",
  "search.clear": "Clear",
  "search.suggestions": "Suggestions",
  "search.hits": "Consoles and collections",
  "search.games.one": "{n} game",
  "search.games.other": "{n} games",
  "search.none": "No game matches “{q}”.",
  "game.play": "Play",
  "game.favorite.add": "Add to favorites",
  "game.favorite.on": "In your favorites",
  "game.see_also": "See also",
  "game.all_of": "All {name} games",
  "game.similar": "In the same spirit",
  "fact.developer": "Developer",
  "fact.publisher": "Publisher",
  "fact.release": "Released",
  "fact.players": "Players",
  "fact.playtime": "Play time",
  "fact.launched": "Launched",
  "fact.launched_n": "{n} times",
  "hint.open": "Open",
  "hint.type": "Type",
  "hint.back": "Back",
  "hint.favorite": "Favorite",
  "hint.sound.on": "Sound",
  "hint.sound.off": "Mute",
  "hint.tabs": "Tabs",
  "toast.fav.added": "{name} added to favorites",
  "toast.fav.removed": "{name} removed from favorites",
  "toast.sound.on": "Preview sound on",
  "toast.sound.off": "Preview sound off",
  "toast.launching": "Launching {name}",
  "toast.launch_failed": "Cannot launch {name}: {error}",
  "import.running": "Reading the library…",
  "import.done": "Library updated: {added} added, {removed} removed",
  "import.failed": "Import failed: {error}",
  "error.load": "This page could not be loaded.",
  "error.retry": "Retry",
  "empty.library": "No game found. GameUnite reads ES-DE (ES-DE folder in your profile or a portable install) and installed Steam, Epic and Ubisoft games.",
  "pad.connected": "Gamepad: {name}",
  "pad.keyboard": "Arrows · Enter · Esc · F favorite · Tab tabs"
}
```

`ui/src/lib/i18n/index.ts` :

```ts
import en from "./en.json";
import fr from "./fr.json";

export type Lang = "fr" | "en";
const dicts: Record<Lang, Record<string, string>> = { fr, en };
let current: Lang = "fr";

/** `fr…` → French, anything else → English; without a setting, the system language. */
export function setLanguage(setting?: string | null): void {
  const code = (setting || (typeof navigator !== "undefined" ? navigator.language : "fr")).toLowerCase();
  current = code.startsWith("fr") ? "fr" : "en";
  if (typeof document !== "undefined") document.documentElement.lang = current;
}

export const lang = (): Lang => current;
export const locale = (): string => (current === "fr" ? "fr-FR" : "en-GB");

export function t(key: string, params: Record<string, string | number> = {}): string {
  const s = dicts[current][key] ?? dicts.fr[key] ?? key;
  return s.replace(/\{(\w+)\}/g, (whole, k: string) => (k in params ? String(params[k]) : whole));
}

/** `<key>.one` / `<key>.other`; `{n}` is the count unless `params.n` overrides it. */
export function plural(key: string, n: number, params: Record<string, string | number> = {}): string {
  const one = current === "fr" ? n <= 1 : n === 1;
  return t(`${key}.${one ? "one" : "other"}`, { n, ...params });
}
```

`ui/src/lib/format.ts` :

```ts
import { locale, plural, t } from "./i18n";

/** "Played 5 days ago"; `lastPlayed` in Unix seconds. */
export function ago(lastPlayed: number | null, nowMs = Date.now()): string {
  if (!lastPlayed) return "";
  const h = (nowMs - lastPlayed * 1000) / 36e5;
  if (h < 1) return t("ago.now");
  if (h < 24) return t("ago.hours", { n: Math.round(h) });
  const d = Math.round(h / 24);
  if (d === 1) return t("ago.yesterday");
  if (d < 30) return t("ago.days", { n: d });
  const date = new Date(lastPlayed * 1000).toLocaleDateString(locale(), { month: "long", year: "numeric" });
  return t("ago.month", { date });
}

export function duration(seconds: number): string {
  if (!seconds) return "";
  const h = Math.floor(seconds / 3600);
  const m = Math.round((seconds % 3600) / 60);
  if (h) return m && h < 10 ? t("duration.hm", { h, m: String(m).padStart(2, "0") }) : t("duration.h", { h });
  return t("duration.min", { m: Math.max(1, m) });
}

/** Rating 0–1 as stars out of 5, one decimal. */
export function stars(rating: number | null): string {
  return rating ? (rating * 5).toLocaleString(locale(), { minimumFractionDigits: 1, maximumFractionDigits: 1 }) : "";
}

export function players(max: number | null): string {
  return max ? plural("meta.players", max) : "";
}

export function gamesCount(n: number): string {
  return plural("meta.games", n, { n: n.toLocaleString(locale()) });
}

/** `YYYY-MM-DD` as a long date; anything else unchanged. */
export function formatDate(iso: string): string {
  const m = /^(\d{4})-(\d{2})-(\d{2})/.exec(iso);
  if (!m) return iso;
  const d = new Date(Date.UTC(+m[1], +m[2] - 1, +m[3]));
  return d.toLocaleDateString(locale(), { day: "numeric", month: "long", year: "numeric", timeZone: "UTC" });
}

export function statusLine(
  g: { lastPlayed: number | null; playtimeS: number; playCount: number },
  nowMs = Date.now(),
): string {
  if (!g.lastPlayed) return "";
  return [
    ago(g.lastPlayed, nowMs),
    g.playtimeS ? t("playtime", { d: duration(g.playtimeS) }) : "",
    g.playCount > 1 ? t("launched", { n: g.playCount }) : "",
  ]
    .filter(Boolean)
    .join(" · ");
}
```

Pour le format anglais du test (`1h 30m`), `duration.hm` vaut `{h}h {m}m` et `m` est complété à deux chiffres : `5400` donne bien `1h 30m`.

`ui/src/lib/media.ts` :

```ts
import type { MediaKind } from "./bindings/MediaKind";

export type Size = "poster" | "wide" | "backdrop";
export type Want = MediaKind | "art";

/** WebView2 exposes custom schemes as http://<scheme>.localhost. */
const BASE =
  typeof navigator !== "undefined" && /Windows/.test(navigator.userAgent)
    ? "http://gu.localhost/"
    : "gu://localhost/";

export function mediaUrl(id: number, want: Want, size?: Size): string {
  return `${BASE}${id}/${want}${size ? `?s=${size}` : ""}`;
}

export interface WithMedia {
  id: number;
  media: MediaKind[];
}

export const has = (g: WithMedia, kind: MediaKind): boolean => g.media.includes(kind);

/** Wide illustration (fanart, screenshot, title screen); a lone cover is shown blurred. */
export function art(g: WithMedia, size: Size): { url: string; soft: boolean } | null {
  if (has(g, "fanart") || has(g, "screenshot") || has(g, "titlescreen")) {
    return { url: mediaUrl(g.id, "art", size), soft: false };
  }
  if (has(g, "cover")) return { url: mediaUrl(g.id, "cover", size), soft: true };
  return null;
}
```

`ui/src/lib/glyphs.ts` :

```ts
import type { PadKind } from "./bindings/PadKind";

export type Action = "accept" | "back" | "favorite" | "sound" | "tabs";

const LABELS: Record<PadKind | "keyboard", Record<Action, string>> = {
  xbox: { accept: "A", back: "B", favorite: "Y", sound: "X", tabs: "LB RB" },
  playstation: { accept: "✕", back: "○", favorite: "△", sound: "□", tabs: "L1 R1" },
  nintendo: { accept: "A", back: "B", favorite: "X", sound: "Y", tabs: "L R" },
  generic: { accept: "A", back: "B", favorite: "Y", sound: "X", tabs: "LB RB" },
  keyboard: { accept: "⏎", back: "Esc", favorite: "F", sound: "M", tabs: "Tab" },
};

/** Label printed on the button that does `action` (Nintendo: A/B swap is a setting). */
export function glyph(kind: PadKind | "keyboard", action: Action, nintendoConfirmEast = true): string {
  if (kind === "nintendo" && !nintendoConfirmEast) {
    if (action === "accept") return "B";
    if (action === "back") return "A";
  }
  return LABELS[kind][action];
}
```

`ui/src/lib/icons.ts` (tracés SVG du prototype) :

```ts
export const HEART =
  "M12 21s-7.5-4.6-9.6-9.3C.9 8.2 3 4.5 6.6 4.5c2.1 0 3.6 1.2 5.4 3.2 1.8-2 3.3-3.2 5.4-3.2 3.6 0 5.7 3.7 4.2 7.2C19.5 16.4 12 21 12 21z";
export const SEARCH =
  "M10 3a7 7 0 015.6 11.2l5 5-1.4 1.4-5-5A7 7 0 1110 3zm0 2a5 5 0 100 10 5 5 0 000-10z";
export const PLAY = "M3 2l10 6-10 6z";
```

- [ ] **Step 4: Lancer les tests et la vérification de types**

Run: `npm test && npm run check`
Expected: PASS ; 0 erreur, 0 avertissement.

- [ ] **Step 5: Commit**

```bash
git add src/lib
git commit -m "feat(ui): French and English texts, formats, media URLs, pad glyphs"
```

### Task 15: Moteur de focus

**Files:**
- Create: `ui/src/lib/focus/spatial.ts`, `ui/src/lib/focus/spatial.test.ts`
- Create: `ui/src/lib/focus/engine.ts`, `ui/src/lib/focus/engine.test.ts`

Repris du prototype (`move`, `setFocus`, `reveal`) : demi-plan de la direction, score `principal + secondaire × 4` à l'horizontale, `principal × 1,2 + secondaire × 0,6` à la verticale ; mémoire par rangée (`.lane`) et par vue (`.view`) ; en descendant de la barre d'onglets, retour au dernier élément de la vue.

- [ ] **Step 1: Écrire les tests qui échouent**

`ui/src/lib/focus/spatial.test.ts` :

```ts
import { describe, expect, it } from "vitest";
import { best, score, type Box } from "./spatial";

const box = (left: number, top: number, w = 100, h = 100): Box => ({ left, top, right: left + w, bottom: top + h });

describe("spatial", () => {
  const from = box(200, 200);

  it("ignores what is not in the direction", () => {
    expect(score(from, box(0, 200), "right")).toBeNull();
    expect(score(from, box(200, 0), "down")).toBeNull();
    expect(score(from, box(400, 200), "right")).toBe(100);
  });

  it("weights the cross axis more horizontally than vertically", () => {
    expect(score(from, box(400, 260), "right")).toBe(100 + 60 * 4);
    expect(score(from, box(260, 400), "down")).toBe(100 * 1.2 + 60 * 0.6);
  });

  it("picks the nearest aligned candidate", () => {
    const cands = [
      { item: "far", box: box(700, 200) },
      { item: "near", box: box(320, 200) },
      { item: "below", box: box(320, 330) },
    ];
    expect(best(from, cands, "right")).toBe("near");
    expect(best(from, cands, "down")).toBe("below");
    expect(best(from, cands, "left")).toBeNull();
  });

  it("goes from a wide tile to the poster under its centre", () => {
    const wide = box(0, 0, 380, 214);
    const posters = [0, 1, 2, 3].map((i) => ({ item: i, box: box(i * 200, 300, 180, 270) }));
    expect(best(wide, posters, "down")).toBe(1);
  });
});
```

`ui/src/lib/focus/engine.test.ts` :

```ts
import { beforeAll, describe, expect, it, vi } from "vitest";
import { FocusEngine } from "./engine";

function rect(e: Element, left: number, top: number, w: number, h: number) {
  e.getBoundingClientRect = () =>
    ({ left, top, right: left + w, bottom: top + h, width: w, height: h, x: left, y: top, toJSON() {} }) as DOMRect;
}

beforeAll(() => {
  Element.prototype.getClientRects = function () {
    return [{}] as unknown as DOMRectList;
  };
  Element.prototype.scrollTo = function () {} as typeof Element.prototype.scrollTo;
});

function setup() {
  document.body.innerHTML = "";
  const view = document.createElement("section");
  view.className = "view";
  document.body.appendChild(view);
  const tiles = [0, 1].map((r) => {
    const row = document.createElement("section");
    row.className = "row";
    const lane = document.createElement("div");
    lane.className = "lane";
    rect(lane, 0, r * 300, 2000, 250);
    row.appendChild(lane);
    view.appendChild(row);
    return [0, 1, 2].map((c) => {
      const b = document.createElement("button");
      b.className = "fx tile";
      rect(b, c * 200, r * 300, 180, 250);
      lane.appendChild(b);
      return b;
    });
  });
  const focused: HTMLElement[] = [];
  const engine = new FocusEngine({ roots: () => [view], onFocus: (e) => focused.push(e) });
  return { view, tiles, engine, focused };
}

describe("FocusEngine", () => {
  it("moves and marks the focus", () => {
    const { tiles, engine, focused } = setup();
    engine.set(tiles[0][0]);
    engine.move("right");
    expect(engine.cur).toBe(tiles[0][1]);
    expect(tiles[0][1].classList.contains("f")).toBe(true);
    expect(tiles[0][0].classList.contains("f")).toBe(false);
    engine.move("down");
    expect(engine.cur).toBe(tiles[1][1]);
    expect(focused).toEqual([tiles[0][0], tiles[0][1], tiles[1][1]]);
  });

  it("stays put at an edge", () => {
    const { tiles, engine } = setup();
    engine.set(tiles[0][0]);
    engine.move("left");
    engine.move("up");
    expect(engine.cur).toBe(tiles[0][0]);
  });

  it("comes back to the tile left in a lane", () => {
    const { tiles, engine } = setup();
    engine.set(tiles[0][2]);
    engine.move("down");
    engine.move("left");
    engine.move("left");
    expect(engine.cur).toBe(tiles[1][0]);
    engine.move("up");
    expect(engine.cur).toBe(tiles[0][2]);
  });

  it("restores the view memory and clicks on activate", () => {
    const { tiles, engine } = setup();
    engine.set(tiles[1][2]);
    engine.set(tiles[0][0]);
    engine.set(tiles[1][2]);
    engine.cur = null;
    engine.focusFirst();
    expect(engine.cur).toBe(tiles[1][2]);
    const click = vi.fn();
    tiles[1][2].addEventListener("click", click);
    engine.activate();
    expect(click).toHaveBeenCalledOnce();
  });

  it("focuses the first element when nothing has the focus", () => {
    const { tiles, engine } = setup();
    engine.move("right");
    expect(engine.cur).toBe(tiles[0][0]);
  });
});
```

- [ ] **Step 2: Lancer, ils doivent échouer**

Run: `npm test`
Expected: FAIL (modules introuvables).

- [ ] **Step 3: Implémenter**

`ui/src/lib/focus/spatial.ts` :

```ts
export type Dir = "up" | "down" | "left" | "right";

export interface Box {
  left: number;
  top: number;
  right: number;
  bottom: number;
}

/** Distance from `a` to `b` going `dir`, or null when `b` is not that way. Lower is better. */
export function score(a: Box, b: Box, dir: Dir): number | null {
  const aw = a.right - a.left;
  const ah = a.bottom - a.top;
  const ax = a.left + aw / 2;
  const ay = a.top + ah / 2;
  const bx = (b.left + b.right) / 2;
  const by = (b.top + b.bottom) / 2;
  let primary: number;
  let secondary: number;
  switch (dir) {
    case "right":
      if (b.left < a.left + aw * 0.5 || bx <= ax) return null;
      primary = Math.max(0, b.left - a.right);
      secondary = Math.abs(by - ay);
      break;
    case "left":
      if (b.right > a.right - aw * 0.5 || bx >= ax) return null;
      primary = Math.max(0, a.left - b.right);
      secondary = Math.abs(by - ay);
      break;
    case "down":
      if (b.top < a.top + ah * 0.5 || by <= ay) return null;
      primary = Math.max(0, b.top - a.bottom);
      secondary = Math.abs(bx - ax);
      break;
    case "up":
      if (b.bottom > a.bottom - ah * 0.5 || by >= ay) return null;
      primary = Math.max(0, a.top - b.bottom);
      secondary = Math.abs(bx - ax);
      break;
  }
  return dir === "left" || dir === "right" ? primary + secondary * 4 : primary * 1.2 + secondary * 0.6;
}

export function best<T>(from: Box, candidates: Array<{ item: T; box: Box }>, dir: Dir): T | null {
  let found: T | null = null;
  let bestScore = Infinity;
  for (const c of candidates) {
    const s = score(from, c.box, dir);
    if (s !== null && s < bestScore) {
      bestScore = s;
      found = c.item;
    }
  }
  return found;
}
```

`ui/src/lib/focus/engine.ts` :

```ts
import { best, type Dir } from "./spatial";

export interface EngineHooks {
  /** Containers of the focusable elements; the last one is the active view. */
  roots(): HTMLElement[];
  onFocus(el: HTMLElement, pointer: boolean): void;
  /** More candidates for a move (home: the row above, hidden while scrolled past). */
  extra?(dir: Dir, from: HTMLElement): HTMLElement[];
  /** Vertical placement handled by the view (home rows); true when done. */
  align?(el: HTMLElement): boolean;
}

export class FocusEngine {
  cur: HTMLElement | null = null;
  private laneMemory = new WeakMap<Element, HTMLElement>();
  private viewMemory = new WeakMap<Element, HTMLElement>();

  constructor(private hooks: EngineHooks) {}

  activeView(): HTMLElement | null {
    const r = this.hooks.roots();
    return r[r.length - 1] ?? null;
  }

  inRoots(el: Element): boolean {
    return this.hooks.roots().some((r) => r.contains(el));
  }

  private candidates(): HTMLElement[] {
    return this.hooks
      .roots()
      .flatMap((r) => [...r.querySelectorAll<HTMLElement>(".fx")])
      .filter((e) => e !== this.cur && e.getClientRects().length > 0 && !e.closest(".row.above, [hidden]"));
  }

  set(el: HTMLElement | null, pointer = false): void {
    if (!el || el === this.cur) return;
    if (this.cur) {
      this.cur.classList.remove("f");
      this.cur.style.removeProperty("--rx");
      this.cur.style.removeProperty("--ry");
    }
    this.cur = el;
    el.classList.add("f");
    const view = el.closest(".view");
    if (view) this.viewMemory.set(view, el);
    const lane = el.closest(".lane");
    if (lane) this.laneMemory.set(lane, el);
    if (!pointer) this.reveal(el);
    this.hooks.onFocus(el, pointer);
  }

  /** The element last focused in the view, else its first focusable. */
  focusFirst(view: Element | null = this.activeView()): void {
    if (!view) return;
    const mem = this.viewMemory.get(view);
    this.set(mem && mem.isConnected && view.contains(mem) ? mem : view.querySelector<HTMLElement>(".fx"));
  }

  move(dir: Dir): void {
    const cur = this.cur;
    if (!cur || !cur.isConnected || cur.closest("[hidden]")) {
      this.cur = null;
      this.focusFirst();
      return;
    }
    let list = this.candidates();
    if (this.hooks.extra) list = list.concat(this.hooks.extra(dir, cur).filter((e) => e !== cur));
    const target = best(
      cur.getBoundingClientRect(),
      list.map((item) => ({ item, box: item.getBoundingClientRect() })),
      dir,
    );
    if (!target) return;
    let next = target;
    if (dir === "down" && cur.closest(".top")) {
      const v = this.activeView();
      const mem = v ? this.viewMemory.get(v) : undefined;
      if (mem && mem.isConnected && v!.contains(mem)) next = mem;
    }
    const lane = next.closest(".lane");
    if ((dir === "up" || dir === "down") && lane && lane !== cur.closest(".lane")) {
      const mem = this.laneMemory.get(lane);
      if (mem && lane.contains(mem)) next = mem;
    }
    this.set(next);
  }

  activate(): void {
    this.cur?.click();
  }

  reveal(el: HTMLElement): void {
    const lane = el.closest<HTMLElement>(".lane");
    if (lane) {
      const lr = lane.getBoundingClientRect();
      const er = el.getBoundingClientRect();
      const pad = parseFloat(getComputedStyle(lane).paddingLeft) || 0;
      if (er.left < lr.left + pad * 0.8 || er.right > lr.right - pad * 0.8) {
        lane.scrollTo({
          left: Math.max(0, lane.scrollLeft + er.left - lr.left - pad - lr.width * 0.12),
          behavior: "smooth",
        });
      }
    }
    if (this.hooks.align?.(el)) return;
    const scroller =
      el.closest<HTMLElement>(".scroller") ?? this.activeView()?.querySelector<HTMLElement>(".scroller") ?? null;
    if (!scroller) return;
    if (el.closest(".top") || el.closest(".g-top")) {
      scroller.scrollTo({ top: 0, behavior: "smooth" });
      return;
    }
    const sr = scroller.getBoundingClientRect();
    const er = el.getBoundingClientRect();
    if (er.top < sr.top + 120 || er.bottom > sr.bottom - 70) {
      scroller.scrollTo({
        top: Math.max(0, scroller.scrollTop + er.top - sr.top - sr.height * 0.36),
        behavior: "smooth",
      });
    }
  }
}
```

- [ ] **Step 4: Lancer les tests**

Run: `npm test && npm run check`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add src/lib/focus
git commit -m "feat(ui): spatial focus engine ported from the prototype"
```

### Task 16: Appels au cœur, état de l'interface, lecteur d'aperçus

**Files:**
- Create: `ui/src/lib/api.ts`, `ui/src/lib/ui.svelte.ts`, `ui/src/lib/preview.ts`, `ui/src/lib/preview.test.ts`

- [ ] **Step 1: Écrire le test qui échoue** — `ui/src/lib/preview.test.ts` :

```ts
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
import { PreviewPlayer } from "./preview";

beforeAll(() => {
  Object.defineProperty(HTMLMediaElement.prototype, "play", { configurable: true, value: vi.fn(() => Promise.resolve()) });
  Object.defineProperty(HTMLMediaElement.prototype, "pause", { configurable: true, value: vi.fn() });
  Object.defineProperty(HTMLMediaElement.prototype, "load", { configurable: true, value: vi.fn() });
});

describe("PreviewPlayer", () => {
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => vi.useRealTimers());

  it("starts after the delay, once per game", () => {
    const v = document.createElement("video");
    const states: boolean[] = [];
    const p = new PreviewPlayer(v, (on) => states.push(on));
    p.play(5, 1300, false);
    vi.advanceTimersByTime(1000);
    expect(v.getAttribute("src")).toBeNull();
    vi.advanceTimersByTime(400);
    expect(v.src).toContain("/5/video");
    expect(v.muted).toBe(true);
    p.play(5, 1300, false);
    vi.advanceTimersByTime(2000);
    expect(HTMLMediaElement.prototype.play).toHaveBeenCalledTimes(1);
    v.dispatchEvent(new Event("playing"));
    expect(states).toEqual([true]);
  });

  it("a new game cancels the pending one", () => {
    const v = document.createElement("video");
    const p = new PreviewPlayer(v, () => {});
    p.play(1, 1300, true);
    vi.advanceTimersByTime(500);
    p.play(2, 1300, true);
    vi.advanceTimersByTime(1300);
    expect(v.src).toContain("/2/video");
    expect(v.muted).toBe(false);
  });

  it("stop before the delay plays nothing", () => {
    const v = document.createElement("video");
    const p = new PreviewPlayer(v, () => {});
    p.play(3, 800, false);
    p.stop();
    vi.advanceTimersByTime(2000);
    expect(v.getAttribute("src")).toBeNull();
  });
});
```

- [ ] **Step 2: Lancer, il doit échouer**

Run: `npm test`
Expected: FAIL (`./preview` introuvable).

- [ ] **Step 3: Implémenter**

`ui/src/lib/preview.ts` :

```ts
import { mediaUrl } from "./media";

/** One preview video at a time (spec §7.4): start after a delay, fade the sound in and out. */
export class PreviewPlayer {
  private forId: number | null = null;
  private timer: ReturnType<typeof setTimeout> | undefined;
  private fade: ReturnType<typeof setInterval> | undefined;
  private on = false;

  constructor(
    private video: HTMLVideoElement,
    private onChange: (playing: boolean) => void,
  ) {
    video.addEventListener("playing", () => {
      if (this.forId === null) return;
      this.on = true;
      onChange(true);
      if (!video.muted) this.fadeTo(0.7);
    });
    video.addEventListener("ended", () => {
      this.on = false;
      onChange(false);
    });
  }

  play(id: number, delay: number, sound: boolean): void {
    if (this.forId === id) return;
    this.stop();
    this.forId = id;
    this.timer = setTimeout(() => {
      if (this.forId !== id) return;
      const v = this.video;
      v.src = mediaUrl(id, "video");
      v.muted = !sound;
      v.volume = 0;
      v.play()?.catch(() => {
        v.muted = true;
        v.play()?.catch(() => {});
      });
    }, delay);
  }

  stop(): void {
    clearTimeout(this.timer);
    this.forId = null;
    if (!this.on && this.video.paused) return;
    this.on = false;
    this.onChange(false);
    this.fadeTo(0);
    setTimeout(() => {
      if (!this.on) this.video.pause();
    }, 700);
  }

  setSound(on: boolean): void {
    const v = this.video;
    if (v.paused) return;
    v.muted = !on;
    if (on) this.fadeTo(0.7);
  }

  release(): void {
    this.stop();
    this.video.removeAttribute("src");
    this.video.load();
  }

  private fadeTo(to: number): void {
    clearInterval(this.fade);
    const v = this.video;
    this.fade = setInterval(() => {
      const d = to - v.volume;
      if (Math.abs(d) < 0.05) {
        v.volume = to;
        clearInterval(this.fade);
      } else {
        v.volume = Math.min(1, Math.max(0, v.volume + Math.sign(d) * 0.05));
      }
    }, 50);
  }
}
```

`ui/src/lib/api.ts` (un appel par commande de `src-tauri/src/commands.rs` ; les noms d'arguments sont ceux des fonctions Rust) :

```ts
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { CollectionRow } from "./bindings/CollectionRow";
import type { GameDetail } from "./bindings/GameDetail";
import type { GameQuery } from "./bindings/GameQuery";
import type { GameStarted } from "./bindings/GameStarted";
import type { GameSummary } from "./bindings/GameSummary";
import type { HomeRow } from "./bindings/HomeRow";
import type { LibraryChanged } from "./bindings/LibraryChanged";
import type { Nav } from "./bindings/Nav";
import type { PadChanged } from "./bindings/PadChanged";
import type { SystemRow } from "./bindings/SystemRow";
import type { UiSettings } from "./bindings/UiSettings";

export const api = {
  uiSettings: () => invoke<UiSettings>("ui_settings"),
  homeRows: () => invoke<HomeRow[]>("home_rows"),
  listGames: (query: Partial<GameQuery>) => invoke<GameSummary[]>("list_games", { query }),
  countGames: (query: Partial<GameQuery>) => invoke<number>("count_games", { query }),
  game: (id: number) => invoke<GameDetail | null>("game", { id }),
  similar: (id: number) => invoke<GameSummary[]>("similar", { id }),
  systems: () => invoke<SystemRow[]>("systems"),
  collections: () => invoke<CollectionRow[]>("collections"),
  search: (text: string, offset = 0, limit = 60) => invoke<GameSummary[]>("search", { text, offset, limit }),
  toggleFavorite: (id: number) => invoke<boolean>("toggle_favorite", { id }),
  launch: (id: number) => invoke<void>("launch", { id }),
  reimport: () => invoke<void>("reimport"),
};

const on =
  <T>(name: string) =>
  (f: (payload: T) => void): Promise<UnlistenFn> =>
    listen<T>(name, (e) => f(e.payload));

export const events = {
  nav: on<Nav>("nav"),
  padChanged: on<PadChanged>("pad_changed"),
  libraryChanged: on<LibraryChanged>("library_changed"),
  gameStarted: on<GameStarted>("game_started"),
};
```

`ui/src/lib/ui.svelte.ts` :

```ts
import { tick } from "svelte";
import { api } from "./api";
import type { PadKind } from "./bindings/PadKind";
import { t } from "./i18n";

export type Tab = "home" | "systems" | "collections" | "favorites" | "search";
export const TABS: Tab[] = ["home", "systems", "collections", "favorites", "search"];

export type NewPage =
  | { kind: "system"; id: string }
  | { kind: "collection"; id: number }
  | { kind: "game"; id: number };
export type Page = NewPage & { key: number };

let nextKey = 1;

/** Interface state shared by every view. */
class Ui {
  tab = $state<Tab>("home");
  /** Root views already built (kept alive, hidden, to keep their scroll and focus). */
  visited = $state<Tab[]>(["home"]);
  pages = $state<Page[]>([]);
  favs = $state<Record<number, boolean>>({});
  favVersion = $state(0);
  /** Changes on each visit to the Favorites tab: the view is rebuilt with fresh data. */
  favViewKey = $state(0);
  libraryVersion = $state(0);
  importing = $state(true);
  sound = $state(false);
  toast = $state<{ text: string; n: number } | null>(null);
  backdrop = $state<{ url: string; soft: boolean } | null>(null);
  preview = $state<{ id: number; delay: number } | null>(null);
  previewPlaying = $state(false);
  pad = $state<{ kind: PadKind; name: string } | null>(null);
  confirmEast = $state(true);
  inGame = $state(false);
  query = $state("");
  focus = $state<{ game?: number; key?: boolean; hasVideo?: boolean }>({});

  private soundChosen = false;
  /** Set by App: moves the focus once the DOM has changed. */
  afterChange: (what: "tab" | "push" | "pop", focusContent: boolean) => void = () => {};
  /** Set by App: focuses the active view when nothing visible has the focus. */
  focusFirstIfNone: () => void = () => {};

  get top(): Page | null {
    return this.pages.length ? this.pages[this.pages.length - 1] : null;
  }

  isFav(g: { id: number; favorite: boolean }): boolean {
    return this.favs[g.id] ?? g.favorite;
  }

  async switchTab(name: Tab, focusContent = false): Promise<void> {
    this.pages = [];
    if (!this.visited.includes(name)) this.visited = [...this.visited, name];
    if (name === "favorites" && this.tab !== "favorites") this.favViewKey++;
    this.tab = name;
    await tick();
    this.afterChange("tab", focusContent);
  }

  async open(page: NewPage): Promise<void> {
    this.pages = [...this.pages, { ...page, key: nextKey++ }];
    await tick();
    this.afterChange("push", true);
  }

  /** False when there was no page to close. */
  async back(): Promise<boolean> {
    if (!this.pages.length) return false;
    this.pages = this.pages.slice(0, -1);
    await tick();
    this.afterChange("pop", true);
    return true;
  }

  notify(text: string): void {
    this.toast = { text, n: Date.now() };
  }

  async toggleFavorite(id: number, name: string): Promise<void> {
    try {
      const on = await api.toggleFavorite(id);
      this.favs = { ...this.favs, [id]: on };
      this.favVersion++;
      this.notify(t(on ? "toast.fav.added" : "toast.fav.removed", { name }));
    } catch (e) {
      this.notify(String(e));
    }
  }

  /** First user action: preview sound becomes allowed (spec §7.4). */
  firstGesture(): void {
    if (this.soundChosen) return;
    this.soundChosen = true;
    this.sound = true;
  }

  toggleSound(): void {
    this.soundChosen = true;
    this.sound = !this.sound;
    this.notify(t(this.sound ? "toast.sound.on" : "toast.sound.off"));
  }

  async launch(id: number, name: string): Promise<void> {
    this.notify(t("toast.launching", { name }));
    try {
      await api.launch(id);
    } catch (e) {
      this.notify(t("toast.launch_failed", { name, error: String(e) }));
    }
  }
}

export const ui = new Ui();
```

- [ ] **Step 4: Lancer les tests**

Run: `npm test && npm run check`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add src/lib
git commit -m "feat(ui): core calls, shared interface state, preview player"
```

### Task 17: Coquille de l'application (thème Salon, onglets, fond, aides, notifications, commandes)

**Files:**
- Create: `ui/src/styles/salon.css`
- Create: `ui/src/components/Stage.svelte`, `ui/src/components/TopBar.svelte`, `ui/src/components/Hints.svelte`, `ui/src/components/Toast.svelte`
- Create: `ui/src/views/Home.svelte`, `Systems.svelte`, `Collections.svelte`, `Favorites.svelte`, `Search.svelte`, `SystemPage.svelte`, `CollectionPage.svelte`, `Game.svelte` (provisoires, remplacés aux tâches 19 à 21)
- Modify: `ui/src/main.ts`, `ui/src/App.svelte`

- [ ] **Step 1: Feuille du thème Salon** — reprendre le CSS du prototype tel quel, puis ajouter les compléments :

```bash
cd /c/Users/Wabfall/Documents/Git/GameUnite
mkdir -p ui/src/styles
sed -n '7,210p' docs/maquettes/prototype/salon.template.html > ui/src/styles/salon.css
head -1 ui/src/styles/salon.css   # doit afficher « :root { »
tail -1 ui/src/styles/salon.css   # doit afficher « } » (fin du bloc prefers-reduced-motion)
```

Ajouter à la fin de `ui/src/styles/salon.css` :

```css
/* ---------- GameUnite : compléments au prototype ---------- */
body { margin: 0; }
.tile .tname { pointer-events: none; }
.tile.poster .tname { left: 8%; right: 8%; bottom: 8%; font-size: 15px; }
.home-empty { position: absolute; z-index: 3; left: var(--gl); right: var(--gr); top: 42vh; max-width: 60ch; display: flex; flex-direction: column; align-items: flex-start; gap: 16px; font-size: 17px; line-height: 1.5; color: var(--fg-dim); }
.home-empty p { margin: 0; }
```

- [ ] **Step 2: Composants de la coquille**

`ui/src/components/Stage.svelte` (fond plein écran en fondu, vidéo d'aperçu de l'accueil) :

```svelte
<script lang="ts">
  import { untrack } from "svelte";
  import { PreviewPlayer } from "../lib/preview";
  import { ui } from "../lib/ui.svelte";

  type Layer = { key: number; url: string; soft: boolean; on: boolean };
  let layers = $state<Layer[]>([]);
  let video = $state<HTMLVideoElement>();
  let videoOn = $state(false);
  let player = $state<PreviewPlayer>();
  let n = 0;
  let wanted = "";
  let timer: ReturnType<typeof setTimeout> | undefined;

  // New background: preload, add on top, fade in, drop the old layers (prototype setBg).
  $effect(() => {
    const b = ui.backdrop;
    if (!b) return;
    const k = `${b.url}|${b.soft}`;
    if (k === wanted) return;
    wanted = k;
    clearTimeout(timer);
    timer = setTimeout(() => {
      const img = new Image();
      img.onload = () => {
        if (wanted !== k) return;
        const key = ++n;
        layers = [...layers, { key, url: b.url, soft: b.soft, on: false }];
        requestAnimationFrame(() =>
          requestAnimationFrame(() => {
            layers = layers.map((l) => ({ ...l, on: l.key === key }));
            setTimeout(() => (layers = layers.filter((l) => l.key >= key)), 900);
          }),
        );
      };
      img.src = b.url;
    }, 140);
  });

  $effect(() => {
    if (!video) return;
    const p = new PreviewPlayer(video, (on) => {
      videoOn = on;
      ui.previewPlaying = on;
    });
    player = p;
    return () => p.release();
  });

  $effect(() => {
    const p = ui.preview;
    const blocked = ui.inGame;
    const pl = player;
    if (!pl) return;
    untrack(() => {
      if (!p || blocked) pl.stop();
      else pl.play(p.id, p.delay, ui.sound);
    });
  });

  $effect(() => {
    const s = ui.sound;
    untrack(() => player)?.setSound(s);
  });
</script>

<div class="stage">
  {#each layers as l (l.key)}
    <img src={l.url} alt="" class:on={l.on} class:soft={l.soft} />
  {/each}
  <video bind:this={video} class:on={videoOn} muted playsinline preload="auto"></video>
</div>
```

`ui/src/components/TopBar.svelte` :

```svelte
<script lang="ts">
  import { locale, t } from "../lib/i18n";
  import { HEART, SEARCH } from "../lib/icons";
  import { TABS, ui, type Tab } from "../lib/ui.svelte";

  let { el = $bindable(), gone }: { el?: HTMLElement; gone: boolean } = $props();
  const icons: Partial<Record<Tab, string>> = { favorites: HEART, search: SEARCH };
  let now = $state(new Date());
  $effect(() => {
    const h = setInterval(() => (now = new Date()), 15000);
    return () => clearInterval(h);
  });
</script>

<header class="top" class:gone bind:this={el}>
  <nav class="tabs" aria-label="Sections">
    {#each TABS as tab (tab)}
      <button class="fx tab" class:on={ui.tab === tab} data-tab={tab} tabindex="-1" onclick={() => ui.switchTab(tab, true)}>
        {#if icons[tab]}
          <svg viewBox="0 0 24 24"><path d={icons[tab]} /></svg><span>{t(`tabs.${tab}`)}</span>
        {:else}
          {t(`tabs.${tab}`)}
        {/if}
      </button>
    {/each}
  </nav>
  <div class="clock">{now.toLocaleTimeString(locale(), { hour: "2-digit", minute: "2-digit" })}</div>
</header>
```

`ui/src/components/Hints.svelte` :

```svelte
<script lang="ts">
  import { glyph } from "../lib/glyphs";
  import { t } from "../lib/i18n";
  import { ui } from "../lib/ui.svelte";

  const kind = $derived(ui.pad?.kind ?? "keyboard");
  const items = $derived.by(() => {
    const g = (a: Parameters<typeof glyph>[1]) => glyph(kind, a, ui.confirmEast);
    const out: [string, string][] = [
      [g("accept"), t(ui.focus.key ? "hint.type" : "hint.open")],
      [g("back"), t("hint.back")],
    ];
    const onGamePage = ui.top?.kind === "game";
    if (ui.focus.game !== undefined || onGamePage) out.push([g("favorite"), t("hint.favorite")]);
    if (ui.focus.hasVideo || onGamePage) out.push([g("sound"), t(ui.sound ? "hint.sound.off" : "hint.sound.on")]);
    if (!ui.pages.length) out.push([g("tabs"), t("hint.tabs")]);
    return out;
  });
</script>

<div class="pad">{ui.pad ? t("pad.connected", { name: ui.pad.name }) : t("pad.keyboard")}</div>
<div class="hints">
  {#each items as [key, label] (label)}
    <span><b>{key}</b>{label}</span>
  {/each}
</div>
```

`ui/src/components/Toast.svelte` :

```svelte
<script lang="ts">
  import { ui } from "../lib/ui.svelte";

  let on = $state(false);
  let hide: ReturnType<typeof setTimeout> | undefined;
  $effect(() => {
    if (!ui.toast) return;
    void ui.toast.n;
    on = true;
    clearTimeout(hide);
    hide = setTimeout(() => (on = false), 2600);
  });
</script>

<div class="toast" class:on>
  {#if ui.toast}<span>{ui.toast.text}</span>{/if}
</div>
```

- [ ] **Step 3: Vues provisoires** — pour pouvoir assembler l'application maintenant, créer chacune des huit vues avec un contenu minimal ; elles sont remplacées aux tâches 19 à 21. `ui/src/views/Home.svelte` :

```svelte
<script lang="ts">
  import { t } from "../lib/i18n";
</script>

<div class="home-empty"><p>{t("import.running")}</p></div>
```

`Systems.svelte`, `Collections.svelte`, `Favorites.svelte`, `Search.svelte` :

```svelte
<div class="scroller"><div class="inner"></div></div>
```

`SystemPage.svelte` :

```svelte
<script lang="ts">
  let { id }: { id: string } = $props();
</script>

<div class="scroller"><div class="inner"><h1>{id}</h1></div></div>
```

`CollectionPage.svelte` :

```svelte
<script lang="ts">
  let { id }: { id: number } = $props();
</script>

<div class="scroller"><div class="inner"><h1>{id}</h1></div></div>
```

`Game.svelte` :

```svelte
<script lang="ts">
  let { id, active }: { id: number; active: boolean } = $props();
</script>

<div class="scroller"><div class="inner"><h1>{id} {active}</h1></div></div>
```

- [ ] **Step 4: `ui/src/main.ts`**

```ts
import "@fontsource/inter/400.css";
import "@fontsource/inter/500.css";
import "@fontsource/inter/600.css";
import "@fontsource/inter-tight/500.css";
import "@fontsource/inter-tight/600.css";
import "@fontsource/inter-tight/700.css";
import "@fontsource/inter-tight/800.css";
import "./styles/salon.css";
import { mount } from "svelte";
import App from "./App.svelte";
import { api } from "./lib/api";
import { setLanguage } from "./lib/i18n";
import { ui } from "./lib/ui.svelte";

async function start(): Promise<void> {
  const settings = await api.uiSettings().catch(() => null);
  setLanguage(settings?.language);
  ui.confirmEast = settings?.nintendoConfirmEast ?? true;
  mount(App, { target: document.getElementById("app")! });
}

void start();
```

- [ ] **Step 5: `ui/src/App.svelte`** — vues, moteur de focus, clavier, manettes, souris (repris du prototype) :

```svelte
<script lang="ts">
  import { onMount } from "svelte";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { events } from "./lib/api";
  import type { Nav } from "./lib/bindings/Nav";
  import { FocusEngine } from "./lib/focus/engine";
  import type { Dir } from "./lib/focus/spatial";
  import { t } from "./lib/i18n";
  import { TABS, ui, type Tab } from "./lib/ui.svelte";
  import Hints from "./components/Hints.svelte";
  import Stage from "./components/Stage.svelte";
  import Toast from "./components/Toast.svelte";
  import TopBar from "./components/TopBar.svelte";
  import CollectionPage from "./views/CollectionPage.svelte";
  import Collections from "./views/Collections.svelte";
  import Favorites from "./views/Favorites.svelte";
  import Game from "./views/Game.svelte";
  import Home from "./views/Home.svelte";
  import Search from "./views/Search.svelte";
  import SystemPage from "./views/SystemPage.svelte";
  import Systems from "./views/Systems.svelte";

  let topEl = $state<HTMLElement>();
  const activeView = () => document.querySelector<HTMLElement>("#views > .view:not([hidden])");

  const engine = new FocusEngine({
    roots: () => {
      const out: HTMLElement[] = [];
      if (ui.pages.length === 0 && topEl) out.push(topEl);
      const v = activeView();
      if (v) out.push(v);
      return out;
    },
    onFocus: (el, pointer) => {
      const d = el.dataset;
      ui.focus = { game: d.g ? Number(d.g) : undefined, key: d.key !== undefined, hasVideo: d.video === "1" };
      if (d.tab && d.tab !== ui.tab) void ui.switchTab(d.tab as Tab);
      el.dispatchEvent(new CustomEvent("gu-focus", { bubbles: true, detail: { pointer } }));
    },
    // Home: the row above is hidden (scrolled past) but stays reachable going up.
    extra: (dir, from) => {
      const v = activeView();
      if (dir !== "up" || !v?.classList.contains("home")) return [];
      const row = from.closest<HTMLElement>(".row");
      if (!row) return [];
      const rows = [...v.querySelectorAll<HTMLElement>(".track > .row")];
      const i = rows.indexOf(row);
      return i > 0 ? [...rows[i - 1].querySelectorAll<HTMLElement>(".fx")] : [];
    },
    align: (el) => {
      const v = el.closest<HTMLElement>(".view") ?? activeView();
      if (!v?.classList.contains("home")) return false;
      v.dispatchEvent(new CustomEvent("gu-align", { detail: el }));
      return true;
    },
  });

  ui.afterChange = (what, focusContent) => {
    if (what !== "tab" || focusContent) engine.focusFirst();
  };
  ui.focusFirstIfNone = () => {
    const c = engine.cur;
    if (!c || !c.isConnected || c.closest("[hidden]")) {
      engine.cur = null;
      engine.focusFirst();
    }
  };

  async function back() {
    if (await ui.back()) return;
    if (!engine.cur?.closest(".top")) {
      engine.set(topEl?.querySelector<HTMLElement>(`[data-tab="${ui.tab}"]`) ?? null);
      return;
    }
    if (ui.tab !== "home") {
      await ui.switchTab("home");
      engine.set(topEl?.querySelector<HTMLElement>('[data-tab="home"]') ?? null);
    }
  }

  function cycleTab(step: number) {
    if (ui.pages.length) return;
    const i = TABS.indexOf(ui.tab);
    void ui.switchTab(TABS[(i + step + TABS.length) % TABS.length], true);
  }

  function favKey() {
    const el = engine.cur?.dataset.g ? engine.cur : activeView()?.querySelector<HTMLElement>("[data-gpage]");
    if (el?.dataset.g) void ui.toggleFavorite(Number(el.dataset.g), el.dataset.name ?? "");
  }

  function handleNav(n: Nav) {
    ui.firstGesture();
    switch (n) {
      case "up":
      case "down":
      case "left":
      case "right":
        engine.move(n);
        break;
      case "accept":
        engine.activate();
        break;
      case "back":
        void back();
        break;
      case "favorite":
        favKey();
        break;
      case "sound":
        ui.toggleSound();
        break;
      case "tab_prev":
        cycleTab(-1);
        break;
      case "tab_next":
        cycleTab(1);
        break;
      default:
        break; // page_prev, page_next, menu, select: milestone 3
    }
  }

  async function toggleFullscreen() {
    const w = getCurrentWindow();
    await w.setFullscreen(!(await w.isFullscreen()));
  }

  const DIRS: Record<string, Dir> = { ArrowLeft: "left", ArrowRight: "right", ArrowUp: "up", ArrowDown: "down" };

  function onKey(e: KeyboardEvent) {
    if (e.ctrlKey || e.metaKey || e.altKey) return;
    if (e.key === "F11") {
      e.preventDefault();
      void toggleFullscreen();
      return;
    }
    ui.firstGesture();
    const inSearch = ui.tab === "search" && ui.pages.length === 0;
    const k = e.key;
    if (DIRS[k]) {
      e.preventDefault();
      engine.move(DIRS[k]);
    } else if (k === "Enter" || (k === " " && !inSearch)) {
      e.preventDefault();
      engine.activate();
    } else if (k === "Escape") {
      e.preventDefault();
      void back();
    } else if (k === "Backspace") {
      e.preventDefault();
      if (inSearch) ui.query = ui.query.slice(0, -1);
      else void back();
    } else if (k === "Tab") {
      e.preventDefault();
      cycleTab(e.shiftKey ? -1 : 1);
    } else if (inSearch && k.length === 1) {
      e.preventDefault();
      ui.query = (ui.query + k.toLowerCase()).slice(0, 40);
    } else if (k.toLowerCase() === "f") {
      e.preventDefault();
      favKey();
    } else if (k.toLowerCase() === "m") {
      e.preventDefault();
      ui.toggleSound();
    } else if (/^[a-z0-9]$/i.test(k) && ui.pages.length === 0) {
      // A letter typed anywhere opens the search (spec §7.1).
      e.preventDefault();
      ui.query = k.toLowerCase();
      void ui.switchTab("search", true);
    }
  }

  function onPointerMove(e: PointerEvent) {
    if (e.pointerType === "touch") return;
    const el = (e.target as Element | null)?.closest<HTMLElement>(".fx");
    if (!el || !engine.inRoots(el)) return;
    engine.set(el, true);
    if (el.classList.contains("tile")) {
      const b = el.getBoundingClientRect();
      const x = (e.clientX - b.left) / b.width;
      const y = (e.clientY - b.top) / b.height;
      el.style.setProperty("--ry", `${(x - 0.5) * 10}deg`);
      el.style.setProperty("--rx", `${(0.5 - y) * 10}deg`);
      el.style.setProperty("--gx", `${x * 100}%`);
      el.style.setProperty("--gy", `${y * 100}%`);
    }
  }

  // Capture phase: the focus moves before the button's own action runs.
  function onClickCapture(e: MouseEvent) {
    ui.firstGesture();
    const el = (e.target as Element | null)?.closest<HTMLElement>(".fx");
    if (el && engine.inRoots(el)) engine.set(el, true);
  }

  let lastWheel = 0;
  function onWheel(e: WheelEvent) {
    if (!activeView()?.classList.contains("home") || Math.abs(e.deltaY) < Math.abs(e.deltaX)) return;
    e.preventDefault();
    const now = Date.now();
    if (now - lastWheel < 260) return;
    lastWheel = now;
    engine.move(e.deltaY > 0 ? "down" : "up");
  }

  let touchY: number | null = null;
  const onTouchStart = (e: TouchEvent) => (touchY = e.touches[0].clientY);
  function onTouchEnd(e: TouchEvent) {
    if (touchY === null || !activeView()?.classList.contains("home")) return;
    const dy = e.changedTouches[0].clientY - touchY;
    touchY = null;
    if (Math.abs(dy) > 50) engine.move(dy < 0 ? "down" : "up");
  }

  onMount(() => {
    const unlisten = [
      events.nav(handleNav),
      events.padChanged((p) => (ui.pad = p.connected ? { kind: p.kind, name: p.name } : null)),
      events.libraryChanged((r) => {
        ui.importing = false;
        if (!r.ok) {
          ui.notify(t("import.failed", { error: r.error ?? "" }));
          return;
        }
        ui.libraryVersion++;
        if (r.added || r.removed) ui.notify(t("import.done", { added: r.added, removed: r.removed }));
      }),
      events.gameStarted(() => (ui.inGame = true)),
    ];
    const onWindowFocus = () => (ui.inGame = false);
    window.addEventListener("focus", onWindowFocus);
    document.addEventListener("pointermove", onPointerMove);
    document.addEventListener("click", onClickCapture, true);
    document.addEventListener("wheel", onWheel, { passive: false });
    document.addEventListener("touchstart", onTouchStart, { passive: true });
    document.addEventListener("touchend", onTouchEnd, { passive: true });
    void getCurrentWindow().show();
    return () => {
      unlisten.forEach((p) => p.then((f) => f()));
      window.removeEventListener("focus", onWindowFocus);
      document.removeEventListener("pointermove", onPointerMove);
      document.removeEventListener("click", onClickCapture, true);
      document.removeEventListener("wheel", onWheel);
      document.removeEventListener("touchstart", onTouchStart);
      document.removeEventListener("touchend", onTouchEnd);
    };
  });

  // The home preview stops as soon as the home is not shown.
  $effect(() => {
    if (ui.tab !== "home" || ui.pages.length) ui.preview = null;
  });

  const veilOn = $derived(ui.pages.length ? ui.top?.kind !== "game" : ui.tab !== "home");
</script>

<svelte:window onkeydown={onKey} />

<Stage />
<div class="veil" class:on={veilOn}></div>
<TopBar bind:el={topEl} gone={ui.pages.length > 0} />

<div id="views">
  {#each ui.visited as name (name)}
    <section class="view {name === 'home' ? 'home' : 'page'}" hidden={ui.pages.length > 0 || ui.tab !== name}>
      {#if name === "home"}
        <Home />
      {:else if name === "systems"}
        <Systems />
      {:else if name === "collections"}
        <Collections />
      {:else if name === "favorites"}
        {#key ui.favViewKey}<Favorites />{/key}
      {:else}
        <Search />
      {/if}
    </section>
  {/each}
  {#each ui.pages as p, i (p.key)}
    <section class="view {p.kind === 'game' ? 'game' : 'page sub'}" hidden={i !== ui.pages.length - 1}>
      {#if p.kind === "system"}
        <SystemPage id={p.id} />
      {:else if p.kind === "collection"}
        <CollectionPage id={p.id} />
      {:else}
        <Game id={p.id} active={i === ui.pages.length - 1} />
      {/if}
    </section>
  {/each}
</div>

<Hints />
<Toast />
```

- [ ] **Step 6: Vérifier**

Run: `npm run check && npm test && npm run build`
Expected: 0 erreur, 0 avertissement ; build produit.

Puis, depuis la racine : `npm run tauri dev`. Expected : la fenêtre s'affiche sur fond sombre avec la barre d'onglets (Accueil, Consoles, Collections, Favoris, Recherche) et l'horloge ; flèches gauche/droite et Tab changent d'onglet ; Échap remonte aux onglets ; F11 bascule le plein écran.

- [ ] **Step 7: Commit**

```bash
git add src
git commit -m "feat(ui): application shell (Salon theme, tabs, backdrop, hints, toasts, keyboard, gamepad, mouse)"
```

### Task 18: Vignettes et en-têtes de jeu

**Files:**
- Create: `ui/src/components/Poster.svelte`, `Wide.svelte`, `SystemTile.svelte`, `CollectionTile.svelte`, `MoreTile.svelte`, `GameLogo.svelte`, `GameMeta.svelte`

Chaque vignette de jeu porte `data-g` (identifiant), `data-name` (pour la notification de favori) et `data-video="1"` quand un aperçu existe ; elle ouvre la fiche au clic.

- [ ] **Step 1: Écrire les composants**

`ui/src/components/Poster.svelte` :

```svelte
<script lang="ts">
  import type { GameSummary } from "../lib/bindings/GameSummary";
  import { HEART } from "../lib/icons";
  import { has, mediaUrl } from "../lib/media";
  import { ui } from "../lib/ui.svelte";

  let { g, index }: { g: GameSummary; index?: number } = $props();
  let loaded = $state(false);
  let failed = $state(false);
</script>

<button
  class="fx tile poster"
  class:fav={ui.isFav(g)}
  data-g={g.id}
  data-name={g.name}
  data-video={has(g, "video") ? "1" : undefined}
  data-i={index}
  aria-label={g.name}
  tabindex="-1"
  onclick={() => ui.open({ kind: "game", id: g.id })}
>
  <div class="clip">
    {#if has(g, "cover") && !failed}
      <img class="art" class:ld={loaded} src={mediaUrl(g.id, "cover", "poster")} alt="" loading="lazy"
        onload={() => (loaded = true)} onerror={() => (failed = true)} />
    {:else}
      <div class="tname">{g.name}</div>
    {/if}
  </div>
  <span class="heart"><svg viewBox="0 0 24 24"><path d={HEART} /></svg></span>
  <div class="glare"></div>
  <div class="cap">{g.name}</div>
</button>
```

`ui/src/components/Wide.svelte` :

```svelte
<script lang="ts">
  import type { GameSummary } from "../lib/bindings/GameSummary";
  import { HEART } from "../lib/icons";
  import { art, has, mediaUrl } from "../lib/media";
  import { ui } from "../lib/ui.svelte";

  let { g, sub }: { g: GameSummary; sub?: string } = $props();
  const a = $derived(art(g, "wide"));
  let loaded = $state(false);
  let failed = $state(false);
  let logoLoaded = $state(false);
  let logoFailed = $state(false);
</script>

<button
  class="fx tile wide"
  class:fav={ui.isFav(g)}
  data-g={g.id}
  data-name={g.name}
  data-video={has(g, "video") ? "1" : undefined}
  aria-label={g.name}
  tabindex="-1"
  onclick={() => ui.open({ kind: "game", id: g.id })}
>
  <div class="clip">
    {#if a && !failed}
      <img class="art" class:soft={a.soft} class:ld={loaded} src={a.url} alt="" loading="lazy"
        onload={() => (loaded = true)} onerror={() => (failed = true)} />
    {/if}
    <div class="shade"></div>
  </div>
  {#if has(g, "marquee") && !logoFailed}
    <img class="tlogo" class:ld={logoLoaded} src={mediaUrl(g.id, "marquee", "wide")} alt="" loading="lazy"
      onload={() => (logoLoaded = true)} onerror={() => (logoFailed = true)} />
  {:else}
    <div class="tname">{g.name}</div>
  {/if}
  <span class="heart"><svg viewBox="0 0 24 24"><path d={HEART} /></svg></span>
  <div class="glare"></div>
  <div class="cap">{sub || `${g.name} · ${g.systemName}`}</div>
</button>
```

`ui/src/components/SystemTile.svelte` :

```svelte
<script lang="ts">
  import type { SystemRow } from "../lib/bindings/SystemRow";
  import { gamesCount } from "../lib/format";
  import { mediaUrl } from "../lib/media";
  import { ui } from "../lib/ui.svelte";

  let { s }: { s: SystemRow } = $props();
  let loaded = $state(false);
</script>

<button class="fx tile sys" data-sys={s.id} aria-label={s.name} tabindex="-1" onclick={() => ui.open({ kind: "system", id: s.id })}>
  <div class="clip">
    {#if s.artGame !== null}
      <img class="art" class:ld={loaded} src={mediaUrl(s.artGame, "art", "wide")} alt="" loading="lazy" onload={() => (loaded = true)} />
    {/if}
    <div class="shade"></div>
  </div>
  <div class="tname">{s.name}</div>
  <div class="glare"></div>
  <div class="cap">{s.name} · {gamesCount(s.gameCount)}</div>
</button>
```

`ui/src/components/CollectionTile.svelte` :

```svelte
<script lang="ts">
  import type { CollectionRow } from "../lib/bindings/CollectionRow";
  import { gamesCount } from "../lib/format";
  import { mediaUrl } from "../lib/media";
  import { ui } from "../lib/ui.svelte";

  let { c }: { c: CollectionRow } = $props();
  let loaded = $state(false);
</script>

<button class="fx tile coll" data-col={c.id} aria-label={c.name} tabindex="-1" onclick={() => ui.open({ kind: "collection", id: c.id })}>
  <div class="clip">
    {#if c.artGame !== null}
      <img class="art" class:ld={loaded} src={mediaUrl(c.artGame, "art", "wide")} alt="" loading="lazy" onload={() => (loaded = true)} />
    {/if}
    <div class="shade strong"></div>
  </div>
  <div class="cname">{c.name}</div>
  <div class="ccount">{gamesCount(c.gameCount)}</div>
  <div class="glare"></div>
</button>
```

`ui/src/components/MoreTile.svelte` :

```svelte
<script lang="ts">
  let { label, onclick }: { label: string; onclick: () => void } = $props();
</script>

<button class="fx tile poster more" tabindex="-1" {onclick}><span><b>›</b>{label}</span></button>
```

`ui/src/components/GameLogo.svelte` (logo si présent, sinon le nom ; le CSS masque le nom quand le logo est chargé) :

```svelte
<script lang="ts">
  import type { GameSummary } from "../lib/bindings/GameSummary";
  import { has, mediaUrl } from "../lib/media";

  let { g }: { g: GameSummary } = $props();
  let loaded = $state(false);
  let failed = $state(false);
</script>

{#if has(g, "marquee") && !failed}
  <img class="hero-logo" class:ld={loaded} src={mediaUrl(g.id, "marquee", "wide")} alt={g.name}
    onload={() => (loaded = true)} onerror={() => (failed = true)} />
{/if}
<div class="hero-name">{g.name}</div>
```

`ui/src/components/GameMeta.svelte` :

```svelte
<script lang="ts">
  import type { GameSummary } from "../lib/bindings/GameSummary";
  import { players, stars, statusLine } from "../lib/format";
  import { t } from "../lib/i18n";
  import { ui } from "../lib/ui.svelte";

  let { g }: { g: GameSummary } = $props();
  const parts = $derived([g.year ? String(g.year) : "", g.genre ?? "", players(g.playersMax)].filter(Boolean));
  const status = $derived(statusLine(g));
</script>

<div class="meta">
  <span class="chip">{g.systemName}</span>
  {#each parts as p (p)}<span class="dot">{p}</span>{/each}
  {#if g.rating}<span class="dot star">★ {stars(g.rating)}</span>{/if}
  {#if ui.isFav(g)}<span class="dot lovd">{t("meta.favorite")}</span>{/if}
</div>
{#if status}<div class="status">{status}</div>{/if}
```

- [ ] **Step 2: Vérifier**

Run: `npm run check && npm test`
Expected: 0 erreur, 0 avertissement.

- [ ] **Step 3: Commit**

```bash
git add src/components
git commit -m "feat(ui): game, console and collection tiles, game header"
```

### Task 19: Accueil

**Files:**
- Modify: `ui/src/views/Home.svelte` (remplace le provisoire)

Repris du prototype : présentation de ce qui a le focus (logo ou nom, console, année, genre, joueurs, note, favori, dernière partie, début de la description), fond plein écran, rangées horizontales ; la rangée qui a le focus remonte sous la présentation (ancre à 55 % de la hauteur, CSS `--anchor`), celles du dessus s'effacent ; aperçu vidéo après 1,3 s, description effacée 2,5 s plus tard (classe `playing`, CSS du prototype).

- [ ] **Step 1: Écrire la vue**

```svelte
<script lang="ts">
  import { tick } from "svelte";
  import { api } from "../lib/api";
  import type { CollectionRow } from "../lib/bindings/CollectionRow";
  import type { GameSummary } from "../lib/bindings/GameSummary";
  import type { HomeRow } from "../lib/bindings/HomeRow";
  import type { SystemRow } from "../lib/bindings/SystemRow";
  import { ago, duration, gamesCount } from "../lib/format";
  import { t } from "../lib/i18n";
  import { art, has, mediaUrl } from "../lib/media";
  import { ui } from "../lib/ui.svelte";
  import CollectionTile from "../components/CollectionTile.svelte";
  import GameLogo from "../components/GameLogo.svelte";
  import GameMeta from "../components/GameMeta.svelte";
  import MoreTile from "../components/MoreTile.svelte";
  import Poster from "../components/Poster.svelte";
  import SystemTile from "../components/SystemTile.svelte";
  import Wide from "../components/Wide.svelte";

  type Hero =
    | { kind: "game"; g: GameSummary }
    | { kind: "system"; s: SystemRow }
    | { kind: "collection"; c: CollectionRow };

  let rows = $state<HomeRow[]>([]);
  let failed = $state(false);
  let hero = $state<Hero | null>(null);
  let rowIndex = $state(-1);
  let offset = $state(0);
  let root = $state<HTMLElement>();
  let track = $state<HTMLElement>();
  let seenFav = 0;

  const games = $derived(new Map(rows.flatMap((r) => r.games.map((g) => [g.id, g] as const))));
  const systems = $derived(new Map(rows.flatMap((r) => r.systems.map((s) => [s.id, s] as const))));
  const cols = $derived(new Map(rows.flatMap((r) => r.collections.map((c) => [c.id, c] as const))));

  async function load() {
    try {
      rows = await api.homeRows();
      failed = false;
    } catch {
      failed = true;
    }
    await tick();
    ui.focusFirstIfNone();
  }

  // On start and after each import.
  $effect(() => {
    void ui.libraryVersion;
    void load();
  });

  // A favorite changed elsewhere: refresh, unless the focus is inside the favorites row.
  $effect(() => {
    const v = ui.favVersion;
    if (v === seenFav || ui.tab !== "home" || ui.pages.length) return;
    if (document.querySelector('.home .row[data-k="favorites"] .f')) return;
    seenFav = v;
    void load();
  });

  function continueSub(g: GameSummary): string {
    return [ago(g.lastPlayed), g.playtimeS ? t("playtime", { d: duration(g.playtimeS) }) : ""]
      .filter(Boolean)
      .join(" · ");
  }

  function rowTitle(r: HomeRow): string {
    return r.title ?? t(`home.row.${r.kind}`, { name: r.subject ?? "" });
  }

  function onFocus(e: Event) {
    const d = (e.target as HTMLElement).dataset;
    if (d.g) {
      const g = games.get(Number(d.g));
      if (!g) return;
      hero = { kind: "game", g };
      const a = art(g, "backdrop");
      if (a) ui.backdrop = a;
      ui.preview = has(g, "video") ? { id: g.id, delay: 1300 } : null;
    } else if (d.sys) {
      const s = systems.get(d.sys);
      if (!s) return;
      hero = { kind: "system", s };
      ui.preview = null;
      if (s.artGame !== null) ui.backdrop = { url: mediaUrl(s.artGame, "art", "backdrop"), soft: true };
    } else if (d.col) {
      const c = cols.get(Number(d.col));
      if (!c) return;
      hero = { kind: "collection", c };
      ui.preview = null;
      if (c.artGame !== null) ui.backdrop = { url: mediaUrl(c.artGame, "art", "backdrop"), soft: false };
    } else {
      ui.preview = null;
    }
  }

  // Row with the focus goes up to the anchor; rows above fade out (prototype homeAlign).
  function onAlign(e: Event) {
    const el = (e as CustomEvent<HTMLElement>).detail;
    if (!track) return;
    const list = [...track.querySelectorAll<HTMLElement>(":scope > .row")];
    const row = el.closest<HTMLElement>(".row");
    const idx = row ? list.indexOf(row) : -1;
    offset = idx > 0 ? list[idx].offsetTop - list[0].offsetTop : 0;
    rowIndex = idx;
  }

  $effect(() => {
    const r = root;
    const view = r?.closest<HTMLElement>(".view");
    if (!r || !view) return;
    r.addEventListener("gu-focus", onFocus);
    view.addEventListener("gu-align", onAlign);
    return () => {
      r.removeEventListener("gu-focus", onFocus);
      view.removeEventListener("gu-align", onAlign);
    };
  });
</script>

<div bind:this={root}>
  <div class="hero" class:playing={ui.previewPlaying}>
    {#if hero?.kind === "game"}
      {#key hero.g.id}
        <GameLogo g={hero.g} />
        <GameMeta g={hero.g} />
        {#if hero.g.excerpt}<p class="blurb">{hero.g.excerpt}</p>{/if}
      {/key}
    {:else if hero?.kind === "system"}
      {#key hero.s.id}
        <div class="hero-name">{hero.s.name}</div>
        <div class="meta">
          {#if hero.s.manufacturer}<span class="chip">{hero.s.manufacturer}</span>{/if}
          {#if hero.s.year}<span class="dot">{hero.s.year}</span>{/if}
          <span class="dot">{gamesCount(hero.s.gameCount)}</span>
        </div>
      {/key}
    {:else if hero?.kind === "collection"}
      {#key hero.c.id}
        <div class="hero-name">{hero.c.name}</div>
        <div class="meta">
          <span class="chip">{t("meta.collection")}</span>
          <span class="dot">{gamesCount(hero.c.gameCount)}</span>
        </div>
      {/key}
    {/if}
  </div>

  <div class="shelf">
    <div class="track" bind:this={track} style:transform="translateY({-offset}px)">
      {#each rows as r, i (`${r.kind}:${i}`)}
        <section class="row" class:above={i < rowIndex} class:cur={i === rowIndex} data-k={r.kind}>
          <h2>{rowTitle(r)}</h2>
          <div class="lane">
            {#if r.kind === "systems"}
              {#each r.systems as s (s.id)}<SystemTile {s} />{/each}
            {:else if r.kind === "collections"}
              {#each r.collections as c (c.id)}<CollectionTile {c} />{/each}
            {:else}
              {#each r.games as g (g.id)}
                {#if r.shape === "wide"}
                  <Wide {g} sub={r.kind === "continue" ? continueSub(g) : undefined} />
                {:else}
                  <Poster {g} />
                {/if}
              {/each}
              {#if r.kind === "favorites" && r.total}
                <MoreTile label={t("tile.more.favorites", { n: r.total })} onclick={() => ui.switchTab("favorites", true)} />
              {/if}
              {#if r.collectionId !== null && (r.total ?? 0) > r.games.length}
                {@const id = r.collectionId}
                <MoreTile label={t("tile.more.all", { n: r.total ?? 0 })} onclick={() => ui.open({ kind: "collection", id })} />
              {/if}
              {#if r.systemId !== null && (r.total ?? 0) > r.games.length}
                {@const id = r.systemId}
                <MoreTile label={t("tile.more.all", { n: r.total ?? 0 })} onclick={() => ui.open({ kind: "system", id })} />
              {/if}
            {/if}
          </div>
        </section>
      {/each}
    </div>
  </div>

  {#if !rows.length}
    <div class="home-empty">
      {#if failed}
        <p>{t("error.load")}</p>
        <button class="fx btn" tabindex="-1" onclick={load}>{t("error.retry")}</button>
      {:else if ui.importing}
        <p>{t("import.running")}</p>
      {:else}
        <p>{t("empty.library")}</p>
      {/if}
    </div>
  {/if}
</div>
```

- [ ] **Step 2: Vérifier**

Run: `npm run check && npm test`
Expected: 0 erreur, 0 avertissement.

Puis `npm run tauri dev` (racine) : l'accueil montre les rangées de la vraie bibliothèque (Continuer, Tes favoris, Parce que tu as joué à…, Consoles, Les mieux notés, Collections…) ; la première vignette a le focus ; flèches : le fond change en fondu, la présentation suit, la rangée active remonte et celles du dessus s'effacent ; un jeu avec vidéo la lance après 1,3 s.

- [ ] **Step 3: Commit**

```bash
git add src/views/Home.svelte
git commit -m "feat(ui): home view with home.json rows, hero, backdrop and video preview"
```

### Task 20: Consoles, Collections, Favoris, pages de console et de collection

**Files:**
- Create: `ui/src/components/ListPage.svelte`
- Modify: `ui/src/views/Systems.svelte`, `Collections.svelte`, `Favorites.svelte`, `SystemPage.svelte`, `CollectionPage.svelte` (remplacent les provisoires)

`ListPage` : en-tête (fourni par la vue), filtres rapides (Tous, Favoris, Mieux notés, Plus récents, De A à Z, Jamais lancés — ou par console pour les Favoris), grille de jaquettes rendue par tranches de 120.

- [ ] **Step 1: `ui/src/components/ListPage.svelte`**

```svelte
<script lang="ts">
  import { tick, type Snippet } from "svelte";
  import type { GameSummary } from "../lib/bindings/GameSummary";
  import { locale, t } from "../lib/i18n";
  import { art } from "../lib/media";
  import { ui } from "../lib/ui.svelte";
  import Poster from "./Poster.svelte";

  let {
    load,
    bySystem = false,
    head,
  }: { load: () => Promise<GameSummary[]>; bySystem?: boolean; head: Snippet<[GameSummary[]]> } = $props();

  const CHUNK = 120;
  let all = $state<GameSummary[]>([]);
  let status = $state<"loading" | "ready" | "failed">("loading");
  let filter = $state("all");
  let shown = $state(CHUNK);
  let root = $state<HTMLElement>();

  async function fetchAll() {
    status = "loading";
    try {
      all = await load();
      status = "ready";
    } catch {
      status = "failed";
    }
    await tick();
    ui.focusFirstIfNone();
  }
  $effect(() => {
    void fetchAll();
  });

  const rating = (g: GameSummary) => g.rating ?? 0;
  const byRating = (a: GameSummary, b: GameSummary) => rating(b) - rating(a);
  const SORTS: Record<string, { label: string; f: (l: GameSummary[]) => GameSummary[] }> = {
    all: { label: "filter.all", f: (l) => [...l].sort((a, b) => Number(ui.isFav(b)) - Number(ui.isFav(a)) || byRating(a, b)) },
    fav: { label: "filter.favorites", f: (l) => l.filter((g) => ui.isFav(g)).sort(byRating) },
    top: { label: "filter.top", f: (l) => l.filter((g) => rating(g) >= 0.8).sort(byRating) },
    recent: { label: "filter.recent", f: (l) => [...l].sort((a, b) => (b.year ?? 0) - (a.year ?? 0)) },
    az: { label: "filter.az", f: (l) => [...l].sort((a, b) => a.name.localeCompare(b.name, locale())) },
    never: { label: "filter.never", f: (l) => l.filter((g) => !g.lastPlayed && !g.playCount).sort(byRating) },
  };

  const chips = $derived.by(() => {
    if (bySystem) {
      const counts = new Map<string, { name: string; n: number }>();
      for (const g of all) counts.set(g.systemId, { name: g.systemName, n: (counts.get(g.systemId)?.n ?? 0) + 1 });
      return [
        { id: "all", label: t("filter.all"), n: all.length },
        ...[...counts].sort((a, b) => b[1].n - a[1].n).map(([id, c]) => ({ id, label: c.name, n: c.n })),
      ];
    }
    return Object.entries(SORTS)
      .map(([id, s]) => ({ id, label: t(s.label), n: s.f(all).length }))
      .filter((c) => c.n > 0 || c.id === "all");
  });

  const list = $derived(
    bySystem ? (filter === "all" ? all : all.filter((g) => g.systemId === filter)) : (SORTS[filter] ?? SORTS.all).f(all),
  );

  function setFilter(id: string) {
    filter = id;
    shown = CHUNK;
  }

  function more() {
    if (shown < list.length) shown += CHUNK;
  }

  function onScroll(e: Event) {
    const s = e.currentTarget as HTMLElement;
    if (s.scrollTop + s.clientHeight > s.scrollHeight - 800) more();
  }

  $effect(() => {
    const el = root;
    if (!el) return;
    const onFocus = (e: Event) => {
      const d = (e.target as HTMLElement).dataset;
      if (d.i && Number(d.i) > shown - 30) more();
      if (d.g) {
        const g = all.find((x) => x.id === Number(d.g));
        const a = g ? art(g, "backdrop") : null;
        if (a) ui.backdrop = { url: a.url, soft: true };
      }
    };
    el.addEventListener("gu-focus", onFocus);
    return () => el.removeEventListener("gu-focus", onFocus);
  });
</script>

<div class="scroller" bind:this={root} onscroll={onScroll}>
  <div class="inner">
    <header class="p-head">{@render head(all)}</header>
    {#if status === "ready" && all.length}
      <div class="chips">
        {#each chips as c (c.id)}
          <button class="fx chipb" class:on={filter === c.id} data-filter={c.id} tabindex="-1" onclick={() => setFilter(c.id)}>
            {c.label} <small>{c.n}</small>
          </button>
        {/each}
      </div>
    {/if}
    {#if status === "failed"}
      <div class="empty">
        {t("error.load")}
        <button class="fx chipb" tabindex="-1" onclick={fetchAll}>{t("error.retry")}</button>
      </div>
    {:else if status === "ready" && list.length}
      <div class="grid posters">
        {#each list.slice(0, shown) as g, i (g.id)}<Poster {g} index={i} />{/each}
      </div>
    {:else if status === "ready"}
      <div class="empty">{t("page.empty")}</div>
    {/if}
  </div>
</div>
```

- [ ] **Step 2: Vues racines**

`ui/src/views/Systems.svelte` :

```svelte
<script lang="ts">
  import { tick } from "svelte";
  import { api } from "../lib/api";
  import type { SystemRow } from "../lib/bindings/SystemRow";
  import { gamesCount } from "../lib/format";
  import { plural, t } from "../lib/i18n";
  import { mediaUrl } from "../lib/media";
  import { ui } from "../lib/ui.svelte";
  import SystemTile from "../components/SystemTile.svelte";

  let systems = $state<SystemRow[]>([]);
  let failed = $state(false);
  let root = $state<HTMLElement>();

  async function load() {
    try {
      systems = (await api.systems()).filter((s) => s.gameCount > 0);
      failed = false;
    } catch {
      failed = true;
    }
    await tick();
    if (ui.tab === "systems") ui.focusFirstIfNone();
  }
  $effect(() => {
    void ui.libraryVersion;
    void load();
  });

  const groups = $derived.by(() => {
    const m = new Map<string, SystemRow[]>();
    for (const s of systems) {
      const k = s.manufacturer ?? t("systems.other");
      m.set(k, [...(m.get(k) ?? []), s]);
    }
    return [...m];
  });
  const total = $derived(systems.reduce((a, s) => a + s.gameCount, 0));

  $effect(() => {
    const el = root;
    if (!el) return;
    const onFocus = (e: Event) => {
      const s = systems.find((x) => x.id === (e.target as HTMLElement).dataset.sys);
      if (s && s.artGame !== null) ui.backdrop = { url: mediaUrl(s.artGame, "art", "backdrop"), soft: true };
    };
    el.addEventListener("gu-focus", onFocus);
    return () => el.removeEventListener("gu-focus", onFocus);
  });
</script>

<div class="scroller" bind:this={root}>
  <div class="inner">
    <header class="p-head">
      <h1>{t("page.systems")}</h1>
      <div class="meta"><span>{plural("meta.systems", systems.length)}</span><span class="dot">{gamesCount(total)}</span></div>
    </header>
    {#if failed}
      <div class="empty">{t("error.load")} <button class="fx chipb" tabindex="-1" onclick={load}>{t("error.retry")}</button></div>
    {/if}
    {#each groups as [maker, list] (maker)}
      <section class="sect">
        <h2>{maker}</h2>
        <div class="grid systems">{#each list as s (s.id)}<SystemTile {s} />{/each}</div>
      </section>
    {/each}
  </div>
</div>
```

`ui/src/views/Collections.svelte` :

```svelte
<script lang="ts">
  import { tick } from "svelte";
  import { api } from "../lib/api";
  import type { CollectionRow } from "../lib/bindings/CollectionRow";
  import { plural, t } from "../lib/i18n";
  import { mediaUrl } from "../lib/media";
  import { ui } from "../lib/ui.svelte";
  import CollectionTile from "../components/CollectionTile.svelte";

  let cols = $state<CollectionRow[]>([]);
  let failed = $state(false);
  let root = $state<HTMLElement>();

  async function load() {
    try {
      cols = (await api.collections()).filter((c) => c.gameCount > 0);
      failed = false;
    } catch {
      failed = true;
    }
    await tick();
    if (ui.tab === "collections") ui.focusFirstIfNone();
  }
  $effect(() => {
    void ui.libraryVersion;
    void load();
  });

  const groups = $derived.by(() => {
    const m = new Map<string, CollectionRow[]>();
    for (const c of cols) {
      const k = c.groupName ?? t("collections.group.default");
      m.set(k, [...(m.get(k) ?? []), c]);
    }
    return [...m];
  });

  $effect(() => {
    const el = root;
    if (!el) return;
    const onFocus = (e: Event) => {
      const c = cols.find((x) => x.id === Number((e.target as HTMLElement).dataset.col));
      if (c && c.artGame !== null) ui.backdrop = { url: mediaUrl(c.artGame, "art", "backdrop"), soft: true };
    };
    el.addEventListener("gu-focus", onFocus);
    return () => el.removeEventListener("gu-focus", onFocus);
  });
</script>

<div class="scroller" bind:this={root}>
  <div class="inner">
    <header class="p-head">
      <h1>{t("page.collections")}</h1>
      <div class="meta"><span>{plural("meta.collections", cols.length)}</span></div>
    </header>
    {#if failed}
      <div class="empty">{t("error.load")} <button class="fx chipb" tabindex="-1" onclick={load}>{t("error.retry")}</button></div>
    {/if}
    {#each groups as [group, list] (group)}
      <section class="sect">
        <h2>{group}</h2>
        <div class="grid colls">{#each list as c (c.id)}<CollectionTile {c} />{/each}</div>
      </section>
    {/each}
  </div>
</div>
```

`ui/src/views/Favorites.svelte` :

```svelte
<script lang="ts">
  import { api } from "../lib/api";
  import { gamesCount } from "../lib/format";
  import { t } from "../lib/i18n";
  import ListPage from "../components/ListPage.svelte";

  const load = () => api.listGames({ favoritesOnly: true, sort: "ratingDesc", limit: 5000 });
</script>

<ListPage {load} bySystem>
  {#snippet head(all)}
    <h1>{t("page.favorites")}</h1>
    <div class="meta"><span>{gamesCount(all.length)}</span></div>
  {/snippet}
</ListPage>
```

- [ ] **Step 3: Pages de console et de collection**

`ui/src/views/SystemPage.svelte` :

```svelte
<script lang="ts">
  import { api } from "../lib/api";
  import type { SystemRow } from "../lib/bindings/SystemRow";
  import { gamesCount } from "../lib/format";
  import { mediaUrl } from "../lib/media";
  import { ui } from "../lib/ui.svelte";
  import ListPage from "../components/ListPage.svelte";

  let { id }: { id: string } = $props();
  let sys = $state<SystemRow | null>(null);

  $effect(() => {
    const want = id;
    void api.systems().then((list) => {
      sys = list.find((s) => s.id === want) ?? null;
      if (sys && sys.artGame !== null) ui.backdrop = { url: mediaUrl(sys.artGame, "art", "backdrop"), soft: true };
    });
  });

  const load = () => api.listGames({ system: id, sort: "ratingDesc", limit: 5000 });
</script>

<ListPage {load}>
  {#snippet head(all)}
    <h1>{sys?.name ?? id}</h1>
    <div class="meta">
      {#if sys?.manufacturer}<span>{sys.manufacturer}</span>{/if}
      {#if sys?.year}<span class="dot">{sys.year}</span>{/if}
      <span class="dot">{gamesCount(all.length)}</span>
    </div>
  {/snippet}
</ListPage>
```

`ui/src/views/CollectionPage.svelte` :

```svelte
<script lang="ts">
  import { api } from "../lib/api";
  import type { CollectionRow } from "../lib/bindings/CollectionRow";
  import { gamesCount } from "../lib/format";
  import { plural } from "../lib/i18n";
  import { mediaUrl } from "../lib/media";
  import { ui } from "../lib/ui.svelte";
  import ListPage from "../components/ListPage.svelte";

  let { id }: { id: number } = $props();
  let col = $state<CollectionRow | null>(null);

  $effect(() => {
    const want = id;
    void api.collections().then((list) => {
      col = list.find((c) => c.id === want) ?? null;
      if (col && col.artGame !== null) ui.backdrop = { url: mediaUrl(col.artGame, "art", "backdrop"), soft: false };
    });
  });

  const load = () => api.listGames({ collection: id, sort: "position", limit: 5000 });
</script>

<ListPage {load}>
  {#snippet head(all)}
    <h1>{col?.name ?? ""}</h1>
    <div class="meta">
      <span>{gamesCount(all.length)}</span>
      <span class="dot">{plural("meta.systems", new Set(all.map((g) => g.systemId)).size)}</span>
    </div>
  {/snippet}
</ListPage>
```

- [ ] **Step 4: Vérifier**

Run: `npm run check && npm test`
Expected: 0 erreur, 0 avertissement.

Puis `npm run tauri dev` : Consoles groupées par constructeur, Collections, Favoris filtrables par console ; une console ou une collection s'ouvre (A / Entrée / clic) avec filtres rapides et grille ; descendre loin dans une grande console (PS2, PSX) charge les vignettes suivantes ; B / Échap revient à la vignette quittée.

- [ ] **Step 5: Commit**

```bash
git add src
git commit -m "feat(ui): consoles, collections, favorites and list pages with quick filters"
```

### Task 21: Recherche et fiche de jeu

**Files:**
- Modify: `ui/src/views/Search.svelte`, `ui/src/views/Game.svelte` (remplacent les provisoires)

- [ ] **Step 1: `ui/src/views/Search.svelte`** (clavier à l'écran, suggestions, consoles et collections filtrées dans l'interface, jeux par la recherche plein texte du cœur)

```svelte
<script lang="ts">
  import { api } from "../lib/api";
  import type { CollectionRow } from "../lib/bindings/CollectionRow";
  import type { GameSummary } from "../lib/bindings/GameSummary";
  import type { SystemRow } from "../lib/bindings/SystemRow";
  import { plural, t } from "../lib/i18n";
  import { ui } from "../lib/ui.svelte";
  import CollectionTile from "../components/CollectionTile.svelte";
  import Poster from "../components/Poster.svelte";
  import SystemTile from "../components/SystemTile.svelte";

  const KEYS = [..."abcdefghijklmnopqrstuvwxyz0123456789"];
  const LIMIT = 60;
  let results = $state<GameSummary[]>([]);
  let systems = $state<SystemRow[]>([]);
  let cols = $state<CollectionRow[]>([]);
  let timer: ReturnType<typeof setTimeout> | undefined;

  $effect(() => {
    void ui.libraryVersion;
    void api.systems().then((s) => (systems = s.filter((x) => x.gameCount > 0)));
    void api.collections().then((c) => (cols = c.filter((x) => x.gameCount > 0)));
  });

  $effect(() => {
    const q = ui.query.trim();
    clearTimeout(timer);
    if (!q) {
      results = [];
      return;
    }
    timer = setTimeout(async () => {
      try {
        const r = await api.search(q, 0, LIMIT);
        if (ui.query.trim() === q) results = r;
      } catch {
        results = [];
      }
    }, 120);
  });

  const norm = (s: string) => s.normalize("NFD").replace(/\p{Diacritic}/gu, "").toLowerCase();
  const nq = $derived(norm(ui.query.trim()));
  const sysHits = $derived(nq ? systems.filter((s) => norm(s.name).includes(nq) || norm(s.fullName).includes(nq)) : []);
  const colHits = $derived(nq ? cols.filter((c) => norm(c.name).includes(nq)) : []);
  const suggestions = $derived([
    ...new Set([
      ...[...cols].sort((a, b) => b.gameCount - a.gameCount).slice(0, 8).map((c) => c.name),
      ...[...systems].sort((a, b) => b.gameCount - a.gameCount).slice(0, 4).map((s) => s.name),
    ]),
  ]);

  function type(k: string) {
    if (k === "⌫") ui.query = ui.query.slice(0, -1);
    else if (k === "clear") ui.query = "";
    else ui.query = (ui.query + k).slice(0, 40);
  }
</script>

<div class="scroller">
  <div class="inner">
    <div class="query">
      {#if ui.query}{ui.query}{:else}<span class="ph">{t("search.placeholder")}</span>{/if}<span class="caret"></span>
    </div>
    <div class="kbd">
      {#each KEYS as k (k)}
        <button class="fx key" data-key={k} tabindex="-1" onclick={() => type(k)}>{k.toUpperCase()}</button>
      {/each}
      <button class="fx key w4" data-key=" " tabindex="-1" onclick={() => type(" ")}>{t("search.space")}</button>
      <button class="fx key w3" data-key="⌫" tabindex="-1" onclick={() => type("⌫")}>{t("search.delete")}</button>
      <button class="fx key w3" data-key="clear" tabindex="-1" onclick={() => type("clear")}>{t("search.clear")}</button>
    </div>
    {#if !ui.query.trim()}
      <section class="sect">
        <h2>{t("search.suggestions")}</h2>
        <div class="chips">
          {#each suggestions as s (s)}
            <button class="fx chipb" tabindex="-1" onclick={() => (ui.query = s)}>{s}</button>
          {/each}
        </div>
      </section>
    {:else}
      {#if sysHits.length || colHits.length}
        <section class="sect">
          <h2>{t("search.hits")}</h2>
          <div class="grid colls">
            {#each sysHits as s (s.id)}<SystemTile {s} />{/each}
            {#each colHits as c (c.id)}<CollectionTile {c} />{/each}
          </div>
        </section>
      {/if}
      <section class="sect">
        <h2>{plural("search.games", results.length, { n: results.length >= LIMIT ? `${LIMIT}+` : results.length })}</h2>
        {#if results.length}
          <div class="grid posters">{#each results as g (g.id)}<Poster {g} />{/each}</div>
        {:else}
          <div class="empty">{t("search.none", { q: ui.query.trim() })}</div>
        {/if}
      </section>
    {/if}
  </div>
</div>
```

- [ ] **Step 2: `ui/src/views/Game.svelte`** (fiche : fond, logo, méta, Jouer, Favori, description, jaquette et faits, Voir aussi, Dans le même esprit ; aperçu vidéo après 0,8 s)

```svelte
<script lang="ts">
  import { tick, untrack } from "svelte";
  import { api } from "../lib/api";
  import type { GameDetail } from "../lib/bindings/GameDetail";
  import type { GameSummary } from "../lib/bindings/GameSummary";
  import { duration, formatDate, players } from "../lib/format";
  import { t } from "../lib/i18n";
  import { HEART, PLAY } from "../lib/icons";
  import { art, has, mediaUrl } from "../lib/media";
  import { PreviewPlayer } from "../lib/preview";
  import { ui } from "../lib/ui.svelte";
  import GameLogo from "../components/GameLogo.svelte";
  import GameMeta from "../components/GameMeta.svelte";
  import Poster from "../components/Poster.svelte";

  let { id, active }: { id: number; active: boolean } = $props();
  let d = $state<GameDetail | null>(null);
  let sim = $state<GameSummary[]>([]);
  let failed = $state(false);
  let video = $state<HTMLVideoElement>();
  let videoOn = $state(false);
  let player = $state<PreviewPlayer>();
  let bgLoaded = $state(false);
  let coverLoaded = $state(false);

  const g = $derived(d?.summary);
  const bg = $derived(g ? art(g, "backdrop") : null);
  const fav = $derived(g ? ui.isFav(g) : false);

  async function load() {
    failed = false;
    try {
      d = await api.game(id);
      sim = await api.similar(id);
      if (!d) failed = true;
    } catch {
      failed = true;
    }
    await tick();
    ui.focusFirstIfNone();
  }

  $effect(() => {
    void id;
    untrack(() => {
      ui.preview = null;
      void load();
    });
  });

  $effect(() => {
    if (!video) return;
    const p = new PreviewPlayer(video, (on) => (videoOn = on));
    player = p;
    return () => p.release();
  });

  $effect(() => {
    const ok = active && !ui.inGame && !!g && has(g, "video");
    const pl = player;
    if (!pl) return;
    untrack(() => {
      if (ok) pl.play(id, 800, ui.sound);
      else pl.stop();
    });
  });

  $effect(() => {
    const s = ui.sound;
    untrack(() => player)?.setSound(s);
  });

  const facts = $derived.by((): [string, string][] => {
    if (!d || !g) return [];
    const list: [string, string][] = [
      [t("fact.developer"), d.developer ?? ""],
      [t("fact.publisher"), d.publisher && d.publisher !== d.developer ? d.publisher : ""],
      [t("fact.release"), d.releaseDate ? formatDate(d.releaseDate) : ""],
      [t("fact.players"), players(g.playersMax)],
      [t("fact.playtime"), duration(g.playtimeS)],
      [t("fact.launched"), g.playCount ? t("fact.launched_n", { n: g.playCount }) : ""],
    ];
    return list.filter((f) => f[1]);
  });
</script>

<div class="g-bg">
  {#if bg}
    <img src={bg.url} alt="" class:soft={bg.soft} class:ld={bgLoaded} onload={() => (bgLoaded = true)} />
  {/if}
  <video bind:this={video} class:on={videoOn} muted playsinline preload="auto"></video>
</div>
<div class="scroller">
  {#if g && d}
    <div data-gpage data-g={g.id} data-name={g.name}>
      <div class="g-top">
        <div class="g-main">
          <GameLogo {g} />
          <GameMeta {g} />
          <div class="actions">
            <button class="fx btn" data-act="play" tabindex="-1" onclick={() => ui.launch(g.id, g.name)}>
              <svg viewBox="0 0 16 16"><path d={PLAY} /></svg>{t("game.play")}
            </button>
            <button class="fx btn" class:lovd={fav} data-act="fav" tabindex="-1" onclick={() => ui.toggleFavorite(g.id, g.name)}>
              <svg viewBox="0 0 24 24"><path d={HEART} /></svg><span>{t(fav ? "game.favorite.on" : "game.favorite.add")}</span>
            </button>
          </div>
          {#if d.description}<p class="desc">{d.description}</p>{/if}
        </div>
        <aside class="g-side">
          {#if has(g, "cover")}
            <img class="g-cover" class:ld={coverLoaded} src={mediaUrl(g.id, "cover", "poster")} alt="" onload={() => (coverLoaded = true)} />
          {/if}
          <dl class="facts">
            {#each facts as [k, v] (k)}<div><dt>{k}</dt><dd>{v}</dd></div>{/each}
          </dl>
        </aside>
      </div>
      <div class="g-more">
        <section class="row">
          <h2>{t("game.see_also")}</h2>
          <div class="chips">
            <button class="fx chipb" data-sys={g.systemId} tabindex="-1" onclick={() => ui.open({ kind: "system", id: g.systemId })}>
              {t("game.all_of", { name: g.systemName })}
            </button>
            {#each d.collections as c (c.id)}
              <button class="fx chipb" data-col={c.id} tabindex="-1" onclick={() => ui.open({ kind: "collection", id: c.id })}>{c.name}</button>
            {/each}
          </div>
        </section>
        {#if sim.length}
          <section class="row">
            <h2>{t("game.similar")}</h2>
            <div class="lane">{#each sim as s (s.id)}<Poster g={s} />{/each}</div>
          </section>
        {/if}
      </div>
    </div>
  {:else if failed}
    <div class="g-top">
      <div class="g-main">
        <p class="desc">{t("error.load")}</p>
        <div class="actions"><button class="fx btn" tabindex="-1" onclick={load}>{t("error.retry")}</button></div>
      </div>
    </div>
  {/if}
</div>
```

Remarque : la fiche est poussée au-dessus de la vue précédente ; tant que son contenu n'est pas chargé, la vue n'a aucun élément focalisable et le focus reste sur la vignette masquée ; `ui.focusFirstIfNone()` (fin de `load`) le déplace sur « Jouer ».

- [ ] **Step 3: Vérifier**

Run: `npm run check && npm test && npm run build`
Expected: 0 erreur, 0 avertissement ; build produit.

Puis `npm run tauri dev` : une lettre tapée depuis l'accueil ouvre la Recherche avec cette lettre ; le clavier à l'écran tape à la manette ; « Pokémon » trouve la collection et les jeux. Une fiche s'ouvre avec fond, logo, faits, « Voir aussi » et « Dans le même esprit » ; la vidéo démarre après 0,8 s ; Y / F bascule le favori (la notification s'affiche, le cœur apparaît sur les vignettes) ; « Jouer » lance le jeu (émulateur d'ES-DE).

- [ ] **Step 4: Commit**

```bash
git add src/views
git commit -m "feat(ui): search with on-screen keyboard, game page with play, favorite and similar games"
```

### Task 22: CI, documentation et vérifications manuelles

**Files:**
- Modify: `.github/workflows/ci.yml`
- Modify: `docs/superpowers/specs/2026-11-11-gameunite-design.md` (§13, §17)
- Modify: `README.md`
- Create: `docs/verifications/jalon-1b.md`

- [ ] **Step 1: CI** — remplacer `.github/workflows/ci.yml` :

```yaml
name: CI
on:
  push:
    branches: [main]
  pull_request:

jobs:
  build:
    runs-on: windows-latest
    steps:
      - uses: actions/checkout@v4
      - uses: actions/setup-node@v4
        with:
          node-version: 24
          cache: npm
          cache-dependency-path: |
            package-lock.json
            ui/package-lock.json
      - uses: dtolnay/rust-toolchain@stable
        with:
          components: rustfmt, clippy
      - uses: Swatinem/rust-cache@v2
      - run: npm ci
      - run: npm ci --prefix ui
      - run: npm --prefix ui run check
      - run: npm --prefix ui test
      - run: npm --prefix ui run build
      - run: cargo fmt --all --check
      - run: cargo clippy --workspace --all-targets -- -D warnings
      - run: cargo test --workspace
      - name: TypeScript bindings are up to date
        run: git diff --exit-code -- ui/src/lib/bindings
      - run: npm run tauri build -- --no-bundle
```

- [ ] **Step 2: Vérifier toute la chaîne en local**

```bash
cd /c/Users/Wabfall/Documents/Git/GameUnite
export PATH="$HOME/.cargo/bin:$PATH"
npm --prefix ui run check && npm --prefix ui test && npm --prefix ui run build \
  && cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings \
  && cargo test --workspace && git diff --exit-code -- ui/src/lib/bindings \
  && npm run tauri build -- --no-bundle
```

Expected: tout passe ; `target/release/gameunite.exe` existe. Le lancer directement : la fenêtre s'ouvre sans console, la bibliothèque s'affiche, le journal du jour est dans `%LOCALAPPDATA%\GameUnite\logs\`.

- [ ] **Step 3: Spec** — dans `docs/superpowers/specs/2026-11-11-gameunite-design.md` :
  - §13, phrase « Découpage du jalon 1 » : ajouter « 1b : plan `2026-11-11-jalon-1b-interface.md` ».
  - §17 : renommer le sous-titre « À trancher ou faire avant le jalon 1b et le jalon 2 » en « À faire avant le jalon 2 » et n'y garder que la suppression douce et `emulator_override` ; ajouter une section :

```markdown
## 18. Décisions prises pendant le jalon 1b

- Types TypeScript générés par `ts-rs` (et non `specta`, encore en release candidate) dans `ui/src/lib/bindings/`, versionnés ; la CI vérifie qu'ils sont à jour. Appels écrits à la main dans `ui/src/lib/api.ts`.
- Plus aucun chemin de fichier dans les résumés : `media` liste les types présents, l'interface demande `gu://localhost/<id>/<kind>[?s=poster|wide|backdrop]` (`http://gu.localhost/…` sous WebView2) ; `art` = première image parmi illustration, capture, écran titre, jaquette. Seconde connexion SQLite en lecture seule pour le protocole.
- `games.install_dir` (migration 0002) et images Steam lues dans `appcache/librarycache/<appid>/`.
- Doublons `windows` / `pcgames` : réglage `pcGames.hideEsdeDuplicates` (vrai par défaut), rapprochement par `steam://rungameid/<appid>` dans le `.bat`, sinon par nom normalisé.
- Accueil par défaut générique (aucune collection nommée) ; la rangée `recently_added` est omise quand tous les jeux sont « nouveaux » (premier import).
- Import à chaque démarrage, en arrière-plan ; événement `library_changed`.
- Grilles : rendu par tranches de 120 vignettes et images en `loading="lazy"` au lieu d'une virtualisation complète.
- Thème Salon = `ui/src/styles/salon.css` (CSS du prototype) ; format `themes/` au jalon 5. Polices Inter et Inter Tight embarquées (`@fontsource`).
- WebView2 lancé avec `--autoplay-policy=no-user-gesture-required` : les actions de manette (lues par le cœur) ne comptent pas comme gestes pour la WebView. Le son reste coupé jusqu'à la première action.
- Manettes : `gu-input` émet `nav` seulement quand la fenêtre a le focus ; Select, LT/RT et Menu sont émis mais sans action avant le jalon 3.
- Réglages ajoutés : `language`, `input.nintendoConfirmEast` (vrai par défaut), `pcGames.hideEsdeDuplicates`.
```

- [ ] **Step 4: README** — remplacer la ligne « Statut » par :

```markdown
Statut : jalon 1b (interface) terminé : `npm run tauri dev` (développement) ou `npm run tauri build` (exécutable). Outil en ligne de commande : `cargo run -p gu-app --bin gameunite-cli -- import | stats | check-systems | resolve <système>/<fichier> | launch <jeu> | list favorites`.

Développement : Rust stable (MSVC), Node 24 ; `npm ci && npm ci --prefix ui` une fois, puis `npm run tauri dev`. Les types partagés avec l'interface (`ui/src/lib/bindings/`) se régénèrent par `cargo test --workspace`.
```

- [ ] **Step 5: Liste des vérifications manuelles** — `docs/verifications/jalon-1b.md` :

```markdown
# Jalon 1b — vérifications manuelles

À faire sur le PC de Wabfall avec `target/release/gameunite.exe` (ou `npm run tauri dev`), ES-DE fermé.

## Bibliothèque
- [ ] Premier démarrage : la fenêtre s'ouvre en moins de 2 s ; « Lecture de la bibliothèque… » puis les rangées.
- [ ] Compte : `cargo run -p gu-app --bin gameunite-cli -- stats` donne le même total que l'en-tête de l'écran Consoles.
- [ ] Les jeux Steam, Epic, Ubisoft apparaissent dans la console « PC » avec leurs images ; plus de doublon dans « Microsoft Windows » (Minecraft, PokeMMO y restent).

## Navigation
- [ ] Accueil fluide en maintenant une direction (répétition 360 ms puis 105 ms), sur l'écran 3440 × 1440 et sur une télé 1080p (F11 plein écran). Outils de développement (clic droit › Inspecter en mode dev) › Performance : 60 i/s.
- [ ] La rangée active remonte sous la présentation, celles du dessus s'effacent, on y remonte par le haut ; on retrouve la vignette quittée dans chaque rangée.
- [ ] Fond en fondu ; aperçu vidéo après 1,3 s (accueil) et 0,8 s (fiche), description effacée pendant la vidéo ; son après la première action, X / M le coupe.
- [ ] Consoles (par constructeur), Collections, Favoris (filtre par console), pages console et collection (filtres rapides), grande console (PS2) parcourue jusqu'au bout.
- [ ] Recherche : une lettre tapée depuis un onglet ouvre la recherche ; clavier à l'écran à la manette ; suggestions ; consoles et collections trouvées.
- [ ] Fiche : Jouer, Favori (Y / F, notification, cœur sur les vignettes, conservé après redémarrage), Voir aussi, Dans le même esprit.
- [ ] Souris : survol = focus avec inclinaison et reflet ; clic ouvre ; molette sur l'accueil change de rangée.

## Manettes
- [ ] Manette Xbox : glyphes A/B/X/Y, LB/RB changent d'onglet.
- [ ] Manette PS4 : glyphes ✕ ○ □ △.
- [ ] Pro Controller : A (droite) valide, B (bas) revient ; glyphes Nintendo.
- [ ] Débranchement / rebranchement : le bas de l'écran l'indique.
- [ ] Une fois un jeu lancé et au premier plan, la manette ne fait plus bouger GameUnite.

## Lancement
- [ ] Un jeu de chaque console se lance depuis la fiche (même émulateur qu'ES-DE ; liste des consoles : `gameunite-cli stats`).
- [ ] Un jeu Steam, un jeu Epic, un jeu Ubisoft se lancent.
- [ ] Un émulateur introuvable affiche une notification « Impossible de lancer … » avec la raison.

## Streaming
- [ ] Depuis le Mac par Moonlight (application Apollo pointée sur `gameunite.exe` pour l'essai) : la manette virtuelle Xbox 360 navigue.

## Journal
- [ ] `%LOCALAPPDATA%\GameUnite\logs\gameunite.<date>.log` contient le démarrage, l'import et les lancements.
```

- [ ] **Step 6: Commit**

```bash
git add .github/workflows/ci.yml docs README.md
git commit -m "ci: UI checks, bindings check and Tauri build; docs: milestone 1b decisions and manual checks"
```

- [ ] **Step 7: Revue finale et fin de branche** — demander une revue de toute la branche `jalon-1b` (superpowers:requesting-code-review), corriger, puis superpowers:finishing-a-development-branch. **Ne pas fusionner dans `main` avant qu'Wabfall ait fait les vérifications manuelles.**
