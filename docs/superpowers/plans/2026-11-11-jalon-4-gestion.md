# Jalon 4 — gestion : plan d'implémentation

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** tenir sa ludothèque à la manette, sans ES-DE : éditeur de fiche avec verrous et « Rétablir », masquer un jeu, changer la jaquette, scraper à trois sources (ScreenScraper, base LaunchBox, miniatures libretro) avec quota et reprise, lecteur de manuels PDF.

**Architecture:** `gu-library` sait éditer un champ (verrou + valeur d'origine), appliquer un résultat de scraper sans toucher aux champs verrouillés, tenir la file du scraper, son état par source et le quota. Le nouveau crate `gu-scraper` ne fait que **chercher** : il identifie un jeu (sommes de contrôle, identifiant interne, nom), interroge les sources derrière un trait `Http` (testable sans réseau) et fusionne leurs réponses. `gu-app` assemble : réglages, identifiants (gestionnaire d'identifiants de Windows), écriture des médias au format ES-DE, exécution d'un travail de la file, ligne de commande. `src-tauri` fait tourner le scraper dans un fil à part (jamais pendant une partie) et expose les commandes. L'interface ajoute l'éditeur, l'écran Scraper, le lecteur de manuels et les entrées du menu rapide.

**Tech Stack:** Rust 1.95 (MSVC), rusqlite, serde, ts-rs 10, quick-xml 0.37, reqwest 0.12 (bloquant, rustls), zip 2, crc32fast, md-5, sha1, keyring 3, regex, Tauri 2 ; Svelte 5, TypeScript, Vitest, pdfjs-dist 4.10.38.

---

## Prérequis

**Les jalons 2 et 3 doivent être fusionnés dans `main`** (le 11/11/2026 au soir, le jalon 2 était en cours sur la branche `jalon-2` et le jalon 3 seulement planifié). Ce plan s'appuie sur ces noms :

| Jalon | Nom | Utilisé ici pour |
|---|---|---|
| 2 | `esde_dirty`, `Library::esde_dirty`, `DirtyGame`, `esde_sync::flush`, `fields()` | réécriture des champs de fiche dans les gamelists |
| 2 | `games.missing_since`, `AppState::wake_esde_writer`, `AppState.active` | jeux présents, écriture ES-DE, « pas pendant une partie » |
| 2 | `ui.openModal`, `ui.closeModal`, `ChoiceOption`, `ChoiceModal.svelte` (`on`, `detail`) | choix de valeurs dans l'éditeur |
| 3 | `LibraryError::Invalid(&'static str)`, codes `not_found` | refus typés (`field_invalid`) |
| 3 | `query::Restriction`, `visible_sql`, `Library::set_restriction`, `gu_app::modes::restriction` | jeux masqués affichés ou non |
| 3 | `AppState::edit`, `require_full`, `update_settings` | éditions refusées hors mode Complet |
| 3 | `ui.askText`, `TextModal.svelte`, `OnScreenKeyboard.svelte`, `ui.errorText`, `ui.confirm` | saisie de texte |
| 3 | `menu.ts` (`MenuAction`, `MenuCtx`, `menuEntries`), `quickmenu.ts` (`openQuickMenu`, `run`), `menu.test.ts` | entrées du menu rapide |
| 3 | `api.genres`, `GenreCount` (genres d'une vue) | liste des genres de l'éditeur |

Si un nom a changé pendant l'exécution des jalons 2 ou 3, garder le nom réel et adapter l'extrait (le comportement attendu ne change pas).

## Critère de fin (spec §13, jalon 4)

À la manette seule : corriger le nom, le genre, les joueurs, la note et la date d'un jeu, voir le champ verrouillé survivre à un réimport, le rétablir ; masquer un jeu et le retrouver avec « Afficher les jeux masqués » ; remplacer sa jaquette par une capture ; lancer le scraper sur une console, le voir remplir descriptions et images (dans `downloaded_media`, visibles aussi par ES-DE), s'arrêter sur le quota et reprendre le lendemain ; lire un manuel PDF page par page avec zoom. Vérifications manuelles : `docs/verifications/jalon-4.md` (tâche 21).

## Décisions prises pour ce plan

- **Champs éditables** (spec §8) : nom, description, genre, joueurs, note, date de sortie, développeur, éditeur, adapté aux enfants, masqué. Chaque champ modifié est **verrouillé** (`game_locks`, une ligne par colonne : `players_min` et `players_max` pour les joueurs) ; l'import (déjà au jalon 1a) et le scraper n'y touchent plus. La première modification garde l'ancienne valeur dans `game_locks.original` (JSON) : « Rétablir » (X) la remet et retire le verrou. Les modifications s'enregistrent tout de suite ; B ferme l'éditeur.
- **Saisie** : texte au clavier à l'écran (celui du jalon 3) ou au clavier physique ; description sur plusieurs lignes, 4 000 caractères au plus à la saisie ; date tapée `JJ MM AAAA`, `JJMMAAAA` ou `AAAA` (le clavier à l'écran n'a ni `/` ni `-`), rangée en `AAAA-MM-JJ` (année seule → 1er janvier) ; joueurs et note choisis dans une liste (note par demi-étoile, 0 à 5 = 0 à 1) ; genre choisi parmi ceux de la bibliothèque, ou tapé (« Autre… »). Valeur refusée → code `field_invalid`.
- **Réécriture ES-DE** : chaque champ changé par l'éditeur **ou rempli par le scraper** est mis en file sous `meta:<élément ES-DE>` (`meta:name`, `meta:desc`, `meta:releasedate`, `meta:developer`, `meta:publisher`, `meta:genre`, `meta:players`, `meta:rating`, `meta:kidgame`, `meta:hidden`) ; seuls ces éléments sont écrits (spec §5.4). La classification d'âge n'existe pas dans ES-DE : jamais écrite.
- **Masquer** : par le menu rapide ou l'éditeur (`games.hidden`, verrouillé comme les autres champs). `library.showHiddenGames` (faux par défaut, dans `settings.json`, basculé par le menu rapide en attendant l'écran Réglages du jalon 5) : les jeux masqués reviennent dans les listes, grisés, avec la mention « Masqué » sur leur fiche. Jamais en mode Kiosque ni Enfant.
- **Jaquette** : « Changer la jaquette… » propose les images du jeu (capture, écran titre, illustration, boîte 3D, support, mix) et « Récupérer depuis le scraper » (travail forcé, jaquette seulement, en écrasant). Le fichier choisi est copié à l'emplacement de la jaquette ; une jaquette existante est gardée en `<nom>.<ext>.bak-gameunite`, de même que toute image du même jeu et du même type sous une autre extension (sinon ES-DE et GameUnite garderaient la PNG au lieu de la nouvelle JPG).
- **Où vont les médias** : avec la compatibilité ES-DE (`esde.writeBack`) et une installation ES-DE trouvée, dans son `downloaded_media/<système>/<dossier ES-DE>/<chemin du jeu sans extension>.<ext>` (un jeu en dossier garde son extension, comme à la lecture) ; sinon, et toujours pour les jeux des boutiques, dans le dossier de médias de GameUnite `<configuration>\media\` avec la même organisation (`:` des clés `steam:42` remplacé par `_`). À l'import, les médias de GameUnite passent avant ceux d'ES-DE et des boutiques.
- **Sources** (spec §9), dans l'ordre de `scraper.sources` (défaut `screenscraper`, `launchbox`, `libretro`) ; on n'interroge une source que pour ce qui manque encore après les précédentes (économie de quota) :
  - **ScreenScraper** (`api2/jeuInfos.php`) : sommes de contrôle CRC32, MD5, SHA1 et taille (fichiers de 64 Mio au plus ; pour un `.zip` d'un seul fichier, celles du fichier intérieur et son nom, comme No-Intro), nom du fichier ; tous les champs et tous les médias. Identifiants de **développeur** de GameUnite pris à la compilation (`GU_SS_DEVID`, `GU_SS_DEVPASSWORD`), sinon dans le gestionnaire d'identifiants de Windows (`GameUnite` / `screenscraper-dev`, posés par `gameunite --scraper-login --dev`) : sans eux, la source est ignorée avec un message ; compte de l'**utilisateur** dans le gestionnaire d'identifiants (`GameUnite` / `screenscraper`), saisi dans l'écran Scraper ou par `gameunite --scraper-login`. Aucune URL de ScreenScraper n'est journalisée (elle contient les mots de passe).
  - **LaunchBox** : `Metadata.zip` (~110 Mo) téléchargé dans le cache, transformé en index SQLite (`cache\launchbox\index.db`), refait après 30 jours ; correspondance par `Files.xml` (nom de fichier No-Intro), `Mame.xml` (arcade), puis nom normalisé et noms alternatifs ; descriptions en anglais (pas de Wikipédia), genres traduits en français quand le français passe d'abord ; images de `images.launchbox-app.com`, région préférée d'abord.
  - **libretro** : index des pages `thumbnails.libretro.com/<système>/<type>/` (cache 30 jours) ; nom exact (caractères interdits remplacés par `_`), sinon même titre en préférant la région ; jaquette, capture, écran titre, logo.
- **Identifiants internes** : identifiant de disque GameCube/Wii (`.iso`, `.gcm`, `.wbfs`, `.rvz`, `.wia`), code NDS (`.nds`), série PS2 (`SYSTEM.CNF` d'un `.iso`) ; traduits en titre par GameTDB (`wiitdb.txt`, `dstdb.txt`) et la base de PCSX2 (`GameIndex.yaml`), en cache 30 jours ; ce titre est essayé par LaunchBox et libretro avant le nom du fichier (`matched_by = id`). PS1, Switch, 3DS et CHD : pas d'identifiant lu en v1 (reporté).
- **Correspondance enregistrée** (`scrape_state.matched_by`) : `checksum`, `id`, `file_name` (Files.xml ou nom libretro exact), `name` ; affichée dans l'écran Scraper (« ≈ trouvé par le nom » quand toutes les sources n'ont trouvé que par le nom).
- **Langue et région** : `scraper.regions` (défaut `fr`, `eu`, `us`, `wor`, `jp`) pour noms, dates et images ; `scraper.languages` (défaut `fr`, `en`) pour descriptions et genres.
- **Champs et médias voulus** : `scraper.fields` (défaut tous : nom, description, date, développeur, éditeur, genre, joueurs, note, classification d'âge) ; `scraper.media` (défaut `cover`, `screenshot`, `titlescreen`, `marquee`, `fanart`, `3dbox`, `video`, `manual`). Un nom égal au nom du fichier (sans extension) compte comme vide. Hors mode « écraser », seuls les champs vides et les images absentes sont remplis ; jamais un champ verrouillé.
- **File et reprise** : `scrape_jobs` (un jeu par ligne, ordonnée). Par jeu, une source qui l'a trouvé n'est plus redemandée, une source qui ne l'a pas trouvé est redemandée après `scraper.retryDays` (30) jours, sauf travail **forcé** (un jeu demandé seul) ou « écraser ». Un jeu déjà complet est passé sans réseau (« — déjà complet »).
- **Quota** : lu dans chaque réponse de ScreenScraper (`ssuser.requeststoday`, `maxrequestsperday`) ; on s'arrête quand il reste moins de 15 requêtes (un jeu et ses images), ou sur une réponse 430. La file entière attend alors minuit (heure locale) + 5 min (`scrape_quota.blocked_until`), sans rien marquer d'« introuvable » : le jeu en cours reste en tête de file.
- **Arrière-plan** : un fil `scraper` dans l'application ; jamais pendant une partie (`scraper.duringGame`, faux) ; pause et reprise dans l'écran Scraper ; `library_changed` émis tous les 20 jeux et à la fin pour rafraîchir les vues ; `scrape_progress` à chaque jeu. Ligne de commande : `gameunite --scrape all|system:<id>|<système>/<fichier> [--overwrite]`.
- **Écran Scraper** (maquette 10) : page ouverte par « Scraper… » du menu rapide ; avancement, quota du jour, sources, « Ne remplir que les champs vides » (`scraper.overwrite` inversé), compte ScreenScraper, Mettre en pause / Reprendre, Tout le catalogue, Vider la file, 20 derniers jeux. Les autres réglages du scraper restent dans `settings.json` (écran Réglages au jalon 5).
- **Manuels** : bouton « Manuel » de la fiche quand le jeu a un PDF (`media` `manual`) ; lecteur pdf.js plein écran : LB / RB et ← → page précédente / suivante, LT / RT zoom (1, 1,5, 2, 3 fois), A bascule page entière / pleine largeur, croix et stick font défiler quand la page dépasse l'écran, B ferme. Clavier : flèches, Page précédente / suivante, `+` / `-`, Entrée, Échap. Lisible dans tous les modes.
- **Modes** : éditer, masquer, changer la jaquette, lancer le scraper sont refusés hors mode Complet (`mode_locked`) ; les entrées correspondantes du menu rapide n'y apparaissent pas.

## Fichiers

```
Cargo.toml                                          dépendances reqwest, zip, crc32fast, md-5, sha1, keyring, gu-scraper
crates/gu-library/migrations/0005_manage.sql        (nouveau) original des verrous, file ES-DE meta:*, file et quota du scraper
crates/gu-library/src/
  lib.rs                 migration 0005, modules edit et scrape
  edit.rs                (nouveau) champs éditables, validation, verrous, Rétablir, médias, FTS d'un jeu
  scrape.rs              (nouveau) ScrapeField, ScrapedFields, ScrapeScope, file, cible, état par source, quota, application
  query.rs               Restriction.show_hidden_games, GameSummary.hidden
  user.rs                DirtyGame : champs de fiche
  import.rs              file_stem partagé
crates/gu-esde/src/gamelist.rs                      format_esde_date, format_players, format_rating
crates/gu-core/src/paths.rs                         media_dir
crates/gu-scraper/                                  (nouveau crate)
  src/lib.rs             Identity, Found, MediaRef, MatchedBy, Lookup, Prefs, Source
  src/http.rs            Http, ReqwestHttp, FakeHttp, cached
  src/names.rs           titres comparables, régions, noms libretro
  src/platforms.rs       système ES-DE → ScreenScraper, LaunchBox, libretro
  src/identity.rs        sommes de contrôle, zip, identifiants internes
  src/titledb.rs         identifiant interne → titre (GameTDB, PCSX2)
  src/screenscraper.rs   source ScreenScraper, quota
  src/launchbox.rs       index de Metadata.zip, source LaunchBox
  src/libretro.rs        source libretro
  src/engine.rs          ordre des sources, fusion, arrêt sur quota
  tests/fixtures/ss-jeuinfos.json
crates/gu-app/src/
  settings.rs            library.showHiddenGames, scraper
  modes.rs               restriction : jeux masqués
  media_files.rs         (nouveau) emplacement et écriture des médias, jaquette depuis une autre image
  pipeline.rs            médias de GameUnite à l'import
  esde_sync.rs           champs meta:*
  credentials.rs         (nouveau) gestionnaire d'identifiants de Windows
  scrape_run.rs          (nouveau) moteur, besoins d'un jeu, exécution d'un travail
  cli.rs                 --scrape, --scraper-login
  lib.rs
src-tauri/src/
  scraper.rs             (nouveau) fil du scraper
  state.rs commands.rs events.rs main.rs
src-tauri/tauri.conf.json                            CSP : pdf.js lit gu://
ui/src/
  lib/api.ts lib/ui.svelte.ts lib/media.ts lib/i18n/{fr,en}.json lib/menu.ts lib/quickmenu.ts lib/menu.test.ts
  lib/edit.ts            (nouveau) lignes de l'éditeur, valeurs, choix
  lib/scraper.ts         (nouveau) textes des lignes de l'écran Scraper
  lib/manual.ts          (nouveau) pages et zoom du lecteur
  components/TextModal.svelte OnScreenKeyboard.svelte Poster.svelte Wide.svelte Hints.svelte
  views/Editor.svelte Scraper.svelte Manual.svelte   (nouveaux)
  views/Game.svelte App.svelte styles/salon.css
ui/package.json                                      pdfjs-dist
docs/verifications/jalon-4.md                        (nouveau)
docs/superpowers/specs/2026-11-11-gameunite-design.md   §21 décisions du jalon 4
README.md                                            éditeur, scraper, manuels
```

## Rappels d'environnement

- Dépôt : `C:\Users\Wabfall\Documents\Git\GameUnite`. `cargo` est dans `~/.cargo/bin`, absent du PATH de Git Bash : préfixer `export PATH="$HOME/.cargo/bin:$PATH";` aux commandes Bash.
- Code, identifiants et messages de commit en anglais ; textes de l'interface en français et en anglais ; docs en français.
- Avant chaque commit Rust : `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`. Avant chaque commit d'interface : `npm --prefix ui run check` et `npm --prefix ui test`.
- `cargo test` régénère les types TypeScript dans `ui/src/lib/bindings/` (ts-rs, `TS_RS_EXPORT_DIR` de `.cargo/config.toml`) : les committer avec le code Rust qui les change.
- Aucun test ne touche le réseau ni le gestionnaire d'identifiants : `FakeHttp` et `MemSecrets`.
- Branche de travail : `jalon-4` (créée à la tâche 1, depuis `main` après la fusion du jalon 3).

---

### Task 1: Branche, dépendances et migration 0005

**Files:**
- Modify: `Cargo.toml`
- Create: `crates/gu-library/migrations/0005_manage.sql`
- Modify: `crates/gu-library/src/lib.rs`

- [ ] **Step 1: Créer la branche**

```bash
cd /c/Users/Wabfall/Documents/Git/GameUnite && git checkout main && git pull --ff-only && git log --oneline -3 && git checkout -b jalon-4
```

Expected : `git log` montre la fusion du jalon 3 (`Merge branch 'jalon-3'…`). Sinon, s'arrêter : le jalon 3 n'est pas fusionné.

- [ ] **Step 2: Dépendances de l'espace de travail**

Dans `Cargo.toml`, section `[workspace.dependencies]`, ajouter (ordre alphabétique, `gu-scraper` avec les autres `gu-*`) :

```toml
gu-scraper = { path = "crates/gu-scraper" }
crc32fast = "1"
keyring = { version = "3", features = ["windows-native"] }
md-5 = "0.10"
reqwest = { version = "0.12", default-features = false, features = ["blocking", "rustls-tls"] }
sha1 = "0.10"
zip = { version = "2", default-features = false, features = ["deflate"] }
```

- [ ] **Step 3: Écrire le test de migration qui échoue**

Dans le module de tests de `crates/gu-library/src/lib.rs`, ajouter :

```rust
    #[test]
    fn migration_5_tables() {
        let lib = Library::open_in_memory().unwrap();
        lib.conn
            .execute_batch(
                "INSERT INTO systems (id, name, full_name, rom_dir, extensions, platform_ids) VALUES ('snes', 's', 's', '', '', '');
                 INSERT INTO games (id, system_id, path, name, sort_name, source, added_at, updated_at)
                   VALUES (1, 'snes', 'A.zip', 'A', 'a', 'esde', 0, 0);
                 INSERT INTO game_locks (game_id, field, original) VALUES (1, 'name', '\"A\"');
                 INSERT INTO esde_dirty (game_id, field) VALUES (1, 'meta:name'), (1, 'favorite');
                 INSERT INTO scrape_jobs (game_id, queued_at, seq) VALUES (1, 0, 1);
                 INSERT INTO scrape_quota (source, used, max) VALUES ('screenscraper', 1, 10000);",
            )
            .unwrap();
        assert!(
            lib.conn
                .execute("INSERT INTO esde_dirty (game_id, field) VALUES (1, 'bogus')", [])
                .is_err(),
            "unknown groups are still refused"
        );
        let detail: Option<String> = lib
            .conn
            .query_row("SELECT detail FROM scrape_state LIMIT 1", [], |r| r.get(0))
            .optional()
            .unwrap()
            .flatten();
        assert_eq!(detail, None);
    }
```

Ajouter `use rusqlite::OptionalExtension;` en tête du module de tests.

- [ ] **Step 4: Lancer le test pour le voir échouer**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-library migration_5`
Expected: FAIL (`no such column: original`).

- [ ] **Step 5: Écrire la migration**

`crates/gu-library/migrations/0005_manage.sql` :

```sql
-- Value of a field before its first manual edit, as JSON ("Reset" puts it back).
ALTER TABLE game_locks ADD COLUMN original TEXT;

-- ES-DE write-back queue: the groups of milestone 2 plus one entry per descriptive field
-- changed by the editor or filled by the scraper ('meta:name', 'meta:desc'…).
CREATE TABLE esde_dirty_new (
    game_id INTEGER NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    field TEXT NOT NULL CHECK (field IN ('favorite', 'play', 'emulator') OR field LIKE 'meta:%'),
    PRIMARY KEY (game_id, field)
);
INSERT INTO esde_dirty_new (game_id, field) SELECT game_id, field FROM esde_dirty;
DROP TABLE esde_dirty;
ALTER TABLE esde_dirty_new RENAME TO esde_dirty;

-- What a source found for a game ("fields, cover, video").
ALTER TABLE scrape_state ADD COLUMN detail TEXT;

-- Scraper work, one game per row, done in `seq` order.
CREATE TABLE scrape_jobs (
    game_id INTEGER PRIMARY KEY REFERENCES games(id) ON DELETE CASCADE,
    queued_at INTEGER NOT NULL,
    seq INTEGER NOT NULL,
    overwrite INTEGER NOT NULL DEFAULT 0,
    -- Asked for this game alone: every source is asked again.
    forced INTEGER NOT NULL DEFAULT 0,
    -- JSON list of media kinds; NULL: the fields and media kinds of the settings.
    kinds TEXT
);
CREATE INDEX scrape_jobs_seq ON scrape_jobs(seq);

-- Daily quota of a source; nothing is asked before `blocked_until` (Unix seconds).
CREATE TABLE scrape_quota (
    source TEXT PRIMARY KEY,
    used INTEGER NOT NULL,
    max INTEGER NOT NULL,
    blocked_until INTEGER
);
```

Dans `crates/gu-library/src/lib.rs`, ajouter `include_str!("../migrations/0005_manage.sql"),` à la fin de `MIGRATIONS`.

- [ ] **Step 6: Lancer les tests**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-library`
Expected: PASS (dont `migrating_an_old_database_makes_a_backup`, qui passe toutes les migrations).

- [ ] **Step 7: Commit**

```bash
export PATH="$HOME/.cargo/bin:$PATH"; cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
git add Cargo.toml Cargo.lock crates/gu-library
git commit -m "feat(library): migration 0005, lock originals, meta write-back queue, scraper queue and quota"
```

---

### Task 2: Éditeur de fiche dans `gu-library`

**Files:**
- Create: `crates/gu-library/src/edit.rs`
- Modify: `crates/gu-library/src/lib.rs` (module, exports)
- Modify: `crates/gu-library/src/import.rs` (`file_stem` partagé)

- [ ] **Step 1: Écrire les tests qui échouent**

Créer `crates/gu-library/src/edit.rs` avec seulement son module de tests :

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ImportBatch, ImportGame, ImportSystem, Library};
    use gu_core::SystemInfo;
    use std::path::PathBuf;

    fn batch(games: Vec<ImportGame>) -> ImportBatch {
        ImportBatch {
            systems: vec![ImportSystem {
                info: SystemInfo {
                    id: "snes".into(),
                    name: "SNES".into(),
                    full_name: "Super Nintendo".into(),
                    manufacturer: None,
                    year: None,
                    rom_dir: PathBuf::from("D:/roms/snes"),
                    extensions: vec![".zip".into()],
                    platform_ids: vec!["snes".into()],
                    sort_order: 0,
                    hidden: false,
                },
                alt_emulator: None,
                games,
            }],
            collections: vec![],
        }
    }

    fn alpha() -> ImportGame {
        let mut g = ImportGame::new("A.zip", "Alpha", "esde");
        g.meta.genre = Some("Action".into());
        g.meta.players_min = Some(1);
        g.meta.players_max = Some(2);
        g
    }

    fn setup() -> (Library, GameId) {
        let mut lib = Library::open_in_memory().unwrap();
        lib.apply_import(&batch(vec![alpha()]), 1).unwrap();
        let id = lib.game_id("snes", "A.zip").unwrap().unwrap();
        (lib, id)
    }

    fn text(s: &str) -> EditValue {
        EditValue::Text(Some(s.into()))
    }

    fn dirty(lib: &Library, id: GameId) -> Vec<String> {
        let mut v: Vec<String> = lib
            .conn
            .prepare("SELECT field FROM esde_dirty WHERE game_id = ?1")
            .unwrap()
            .query_map([id], |r| r.get(0))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        v.sort();
        v
    }

    #[test]
    fn an_edit_is_locked_survives_imports_and_can_be_reset() {
        let (mut lib, id) = setup();
        lib.edit_game(id, EditField::Name, text("  Alpha FR ")).unwrap();
        lib.edit_game(id, EditField::Name, text("Alpha VF")).unwrap();
        let f = lib.game_fields(id).unwrap().unwrap();
        assert_eq!(f.name, "Alpha VF");
        assert_eq!(f.locked, vec![EditField::Name]);
        assert_eq!(dirty(&lib, id), vec!["meta:name"]);
        assert_eq!(lib.search("vf", 0, 5).unwrap().len(), 1, "search follows the new name");

        lib.apply_import(&batch(vec![alpha()]), 2).unwrap();
        assert_eq!(lib.game_fields(id).unwrap().unwrap().name, "Alpha VF");

        lib.reset_field(id, EditField::Name).unwrap();
        let f = lib.game_fields(id).unwrap().unwrap();
        assert_eq!(f.name, "Alpha", "the value from before the first edit");
        assert!(f.locked.is_empty());
        lib.reset_field(id, EditField::Name).unwrap();
    }

    #[test]
    fn players_rating_dates_and_flags() {
        let (mut lib, id) = setup();
        lib.edit_game(id, EditField::Players, EditValue::Players(Some(PlayerRange { min: 1, max: 4 })))
            .unwrap();
        lib.edit_game(id, EditField::Rating, EditValue::Rating(Some(0.73))).unwrap();
        lib.edit_game(id, EditField::ReleaseDate, text("20 03 2020")).unwrap();
        lib.edit_game(id, EditField::KidFriendly, EditValue::Flag(true)).unwrap();
        lib.edit_game(id, EditField::Genre, EditValue::Text(Some("  ".into()))).unwrap();
        let f = lib.game_fields(id).unwrap().unwrap();
        assert_eq!(f.players, Some(PlayerRange { min: 1, max: 4 }));
        assert_eq!(f.rating, Some(0.75), "rounded to a 20th");
        assert_eq!(f.release_date.as_deref(), Some("2020-03-20"));
        assert!(f.kid_friendly);
        assert_eq!(f.genre, None, "blank text clears the field");
        assert_eq!(
            dirty(&lib, id),
            vec!["meta:genre", "meta:kidgame", "meta:players", "meta:rating", "meta:releasedate"]
        );
        let locks: i64 = lib
            .conn
            .query_row("SELECT count(*) FROM game_locks WHERE game_id = ?1", [id], |r| r.get(0))
            .unwrap();
        assert_eq!(locks, 6, "players lock both columns");

        lib.reset_field(id, EditField::Players).unwrap();
        assert_eq!(
            lib.game_fields(id).unwrap().unwrap().players,
            Some(PlayerRange { min: 1, max: 2 })
        );
    }

    #[test]
    fn bad_values_are_refused() {
        let (mut lib, id) = setup();
        let code = |r: Result<()>| match r {
            Err(LibraryError::Invalid(c)) => c,
            other => panic!("{other:?}"),
        };
        assert_eq!(code(lib.edit_game(id, EditField::Name, EditValue::Text(None))), "field_invalid");
        assert_eq!(code(lib.edit_game(id, EditField::Name, text(" "))), "field_invalid");
        assert_eq!(code(lib.edit_game(id, EditField::ReleaseDate, text("32 13 2020"))), "field_invalid");
        assert_eq!(
            code(lib.edit_game(id, EditField::Players, EditValue::Players(Some(PlayerRange { min: 3, max: 2 })))),
            "field_invalid"
        );
        assert_eq!(code(lib.edit_game(id, EditField::Rating, EditValue::Rating(Some(1.5)))), "field_invalid");
        assert_eq!(code(lib.edit_game(id, EditField::Hidden, text("yes"))), "field_invalid");
        assert_eq!(code(lib.edit_game(999, EditField::Name, text("X"))), "not_found");
        assert!(lib.game_fields(999).unwrap().is_none());
    }

    #[test]
    fn hiding_a_game() {
        let (mut lib, id) = setup();
        lib.set_hidden(id, true).unwrap();
        assert!(lib.game_fields(id).unwrap().unwrap().hidden);
        assert_eq!(lib.list_games(&crate::GameQuery::default()).unwrap().len(), 0);
        lib.apply_import(&batch(vec![alpha()]), 2).unwrap();
        assert!(lib.game_fields(id).unwrap().unwrap().hidden, "locked against the import");
    }

    #[test]
    fn media_rows() {
        let (mut lib, id) = setup();
        lib.set_media(id, MediaKind::Cover, std::path::Path::new("D:/m/a.png")).unwrap();
        assert_eq!(
            lib.media_path(id, MediaKind::Cover).unwrap().unwrap(),
            PathBuf::from("D:/m/a.png")
        );
        assert_eq!(lib.game_fields(id).unwrap().unwrap().media, vec![MediaKind::Cover]);
    }

    #[test]
    fn dates() {
        assert_eq!(normalize_date("2020").as_deref(), Some("2020-01-01"));
        assert_eq!(normalize_date("1994-04").as_deref(), Some("1994-04-01"));
        assert_eq!(normalize_date("1994-04-28").as_deref(), Some("1994-04-28"));
        assert_eq!(normalize_date("28/04/1994").as_deref(), Some("1994-04-28"));
        assert_eq!(normalize_date("28041994").as_deref(), Some("1994-04-28"));
        assert_eq!(normalize_date("19940428").as_deref(), Some("1994-04-28"));
        assert_eq!(normalize_date("31 02 1994"), None);
        assert_eq!(normalize_date("1800"), None);
        assert_eq!(normalize_date("abc"), None);
    }
}
```

Dans `crates/gu-library/src/lib.rs` : `pub mod edit;` et `pub use edit::{EditField, EditValue, GameFields, PlayerRange};`.

- [ ] **Step 2: Lancer les tests pour les voir échouer**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-library edit::`
Expected: FAIL à la compilation (`EditField`, `edit_game`… n'existent pas).

- [ ] **Step 3: Partager `file_stem`**

Dans `crates/gu-library/src/import.rs`, `fn file_stem(path: &str) -> String` devient `pub(crate) fn file_stem(path: &str) -> String`.

- [ ] **Step 4: Écrire `edit.rs`**

Au-dessus du module de tests de `crates/gu-library/src/edit.rs` :

```rust
//! Manual edits of a game sheet (spec §8): a changed field is locked, so imports and the
//! scraper leave it alone; "reset" puts back the value from before the first edit.

use crate::{Library, LibraryError, Result};
use gu_core::{GameId, MediaKind};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::path::Path;
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum EditField {
    Name,
    Description,
    Genre,
    Players,
    Rating,
    ReleaseDate,
    Developer,
    Publisher,
    KidFriendly,
    Hidden,
}

impl EditField {
    pub const ALL: [EditField; 10] = [
        EditField::Name,
        EditField::Description,
        EditField::Genre,
        EditField::Players,
        EditField::Rating,
        EditField::ReleaseDate,
        EditField::Developer,
        EditField::Publisher,
        EditField::KidFriendly,
        EditField::Hidden,
    ];

    /// Columns of `games`, which are also the names of their locks.
    pub fn columns(self) -> &'static [&'static str] {
        match self {
            EditField::Name => &["name"],
            EditField::Description => &["description"],
            EditField::Genre => &["genre"],
            EditField::Players => &["players_min", "players_max"],
            EditField::Rating => &["rating"],
            EditField::ReleaseDate => &["release_date"],
            EditField::Developer => &["developer"],
            EditField::Publisher => &["publisher"],
            EditField::KidFriendly => &["kid_friendly"],
            EditField::Hidden => &["hidden"],
        }
    }

    /// Gamelist element (queued as `meta:<element>`).
    pub fn esde(self) -> &'static str {
        match self {
            EditField::Name => "name",
            EditField::Description => "desc",
            EditField::Genre => "genre",
            EditField::Players => "players",
            EditField::Rating => "rating",
            EditField::ReleaseDate => "releasedate",
            EditField::Developer => "developer",
            EditField::Publisher => "publisher",
            EditField::KidFriendly => "kidgame",
            EditField::Hidden => "hidden",
        }
    }

    fn searchable(self) -> bool {
        matches!(
            self,
            EditField::Name | EditField::Genre | EditField::Developer | EditField::Publisher
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct PlayerRange {
    pub min: u8,
    pub max: u8,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
#[ts(export)]
pub enum EditValue {
    Text(Option<String>),
    Players(Option<PlayerRange>),
    Rating(Option<f32>),
    Flag(bool),
}

/// Everything the editor shows.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct GameFields {
    #[ts(type = "number")]
    pub id: GameId,
    pub system_id: String,
    pub system_name: String,
    pub path: String,
    pub name: String,
    pub description: Option<String>,
    pub genre: Option<String>,
    pub players: Option<PlayerRange>,
    pub rating: Option<f32>,
    pub release_date: Option<String>,
    pub developer: Option<String>,
    pub publisher: Option<String>,
    pub kid_friendly: bool,
    pub hidden: bool,
    /// Fields changed by hand.
    pub locked: Vec<EditField>,
    pub media: Vec<MediaKind>,
}

/// `YYYY`, `YYYY-MM`, `YYYY-MM-DD`, `DD MM YYYY`, `DD/MM/YYYY`, `DDMMYYYY`, `YYYYMMDD`
/// → `YYYY-MM-DD` (a year alone gives the 1st of January).
pub fn normalize_date(input: &str) -> Option<String> {
    let parts: Vec<&str> = input
        .split(|c: char| !c.is_ascii_digit())
        .filter(|p| !p.is_empty())
        .collect();
    let ymd = |y: &str, m: &str, d: &str| -> Option<chrono::NaiveDate> {
        let y: i32 = y.parse().ok()?;
        if !(1950..=2100).contains(&y) {
            return None;
        }
        chrono::NaiveDate::from_ymd_opt(y, m.parse().ok()?, d.parse().ok()?)
    };
    let date = match parts.as_slice() {
        [y] if y.len() == 4 => ymd(y, "1", "1"),
        [x] if x.len() == 8 => ymd(&x[4..], &x[2..4], &x[..2]).or_else(|| ymd(&x[..4], &x[4..6], &x[6..])),
        [y, m] if y.len() == 4 => ymd(y, m, "1"),
        [y, m, d] if y.len() == 4 => ymd(y, m, d),
        [d, m, y] if y.len() == 4 => ymd(y, m, d),
        _ => None,
    }?;
    Some(date.format("%Y-%m-%d").to_string())
}

fn invalid() -> LibraryError {
    LibraryError::Invalid("field_invalid")
}

fn clean_text(v: Option<String>, max: usize) -> Result<Option<String>> {
    let v = v.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    if v.as_ref().is_some_and(|s| s.chars().count() > max) {
        return Err(invalid());
    }
    Ok(v)
}

/// Checks a value for a field and puts it in its stored form.
pub fn validate(field: EditField, value: EditValue) -> Result<EditValue> {
    Ok(match (field, value) {
        (EditField::Name, EditValue::Text(v)) => {
            EditValue::Text(Some(clean_text(v, 200)?.ok_or_else(invalid)?))
        }
        (EditField::Description, EditValue::Text(v)) => EditValue::Text(clean_text(v, 10_000)?),
        (EditField::Genre | EditField::Developer | EditField::Publisher, EditValue::Text(v)) => {
            EditValue::Text(clean_text(v, 200)?)
        }
        (EditField::ReleaseDate, EditValue::Text(v)) => match clean_text(v, 20)? {
            None => EditValue::Text(None),
            Some(s) => EditValue::Text(Some(normalize_date(&s).ok_or_else(invalid)?)),
        },
        (EditField::Players, EditValue::Players(p)) => {
            if p.is_some_and(|r| r.min == 0 || r.min > r.max || r.max > 16) {
                return Err(invalid());
            }
            EditValue::Players(p)
        }
        (EditField::Rating, EditValue::Rating(r)) => match r {
            Some(x) if !(0.0..=1.0).contains(&x) => return Err(invalid()),
            Some(x) => EditValue::Rating(Some((x * 20.0).round() / 20.0)),
            None => EditValue::Rating(None),
        },
        (EditField::KidFriendly | EditField::Hidden, EditValue::Flag(b)) => EditValue::Flag(b),
        _ => return Err(invalid()),
    })
}

fn read_value(conn: &Connection, id: GameId, field: EditField) -> Result<EditValue> {
    let sql = format!("SELECT {} FROM games WHERE id = ?1", field.columns().join(", "));
    conn.query_row(&sql, [id], |r| {
        Ok(match field {
            EditField::Players => EditValue::Players(
                match (r.get::<_, Option<i64>>(0)?, r.get::<_, Option<i64>>(1)?) {
                    (min, Some(max)) => Some(PlayerRange {
                        min: min.unwrap_or(1) as u8,
                        max: max as u8,
                    }),
                    _ => None,
                },
            ),
            EditField::Rating => EditValue::Rating(r.get::<_, Option<f64>>(0)?.map(|x| x as f32)),
            EditField::KidFriendly | EditField::Hidden => EditValue::Flag(r.get(0)?),
            _ => EditValue::Text(r.get(0)?),
        })
    })
    .optional()?
    .ok_or(LibraryError::Invalid("not_found"))
}

fn write_value(conn: &Connection, id: GameId, field: EditField, v: &EditValue) -> Result<()> {
    let col = field.columns()[0];
    match (field, v) {
        (EditField::Players, EditValue::Players(p)) => conn.execute(
            "UPDATE games SET players_min = ?2, players_max = ?3 WHERE id = ?1",
            params![id, p.map(|r| r.min), p.map(|r| r.max)],
        )?,
        (EditField::Rating, EditValue::Rating(x)) => conn.execute(
            "UPDATE games SET rating = ?2 WHERE id = ?1",
            params![id, x.map(f64::from)],
        )?,
        (EditField::KidFriendly | EditField::Hidden, EditValue::Flag(b)) => conn.execute(
            &format!("UPDATE games SET {col} = ?2 WHERE id = ?1"),
            params![id, b],
        )?,
        (EditField::Name, EditValue::Text(Some(n))) => conn.execute(
            "UPDATE games SET name = ?2, sort_name = ?3 WHERE id = ?1",
            params![id, n, crate::sort_name(n)],
        )?,
        (EditField::Name, _) => return Err(invalid()),
        (_, EditValue::Text(t)) => conn.execute(
            &format!("UPDATE games SET {col} = ?2 WHERE id = ?1"),
            params![id, t],
        )?,
        _ => return Err(invalid()),
    };
    Ok(())
}

/// Search row of one game, after a change of its name, genre, developer or publisher.
pub(crate) fn refresh_fts(conn: &Connection, id: GameId) -> Result<()> {
    conn.execute("DELETE FROM games_fts WHERE rowid = ?1", [id])?;
    let row: Option<(String, String, String, String, String, String)> = conn
        .query_row(
            "SELECT g.name, g.path, COALESCE(g.developer, ''), COALESCE(g.publisher, ''), \
             COALESCE(g.genre, ''), s.name || ' ' || s.full_name \
             FROM games g JOIN systems s ON s.id = g.system_id \
             WHERE g.id = ?1 AND g.missing_since IS NULL",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
        )
        .optional()?;
    if let Some((name, path, dev, publ, genre, system)) = row {
        conn.execute(
            "INSERT INTO games_fts (rowid, name, file, developer, publisher, genre, system) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![id, name, crate::import::file_stem(&path), dev, publ, genre, system],
        )?;
    }
    Ok(())
}

fn queue_meta(conn: &Connection, id: GameId, element: &str) -> Result<()> {
    conn.execute(
        "INSERT OR IGNORE INTO esde_dirty (game_id, field) VALUES (?1, ?2)",
        params![id, format!("meta:{element}")],
    )?;
    Ok(())
}

impl Library {
    pub fn game_fields(&self, id: GameId) -> Result<Option<GameFields>> {
        let Some(mut f) = self
            .conn
            .query_row(
                "SELECT g.system_id, s.name, g.path, g.name, g.description, g.genre, g.rating, \
                 g.release_date, g.developer, g.publisher, g.kid_friendly, g.hidden \
                 FROM games g JOIN systems s ON s.id = g.system_id WHERE g.id = ?1",
                [id],
                |r| {
                    Ok(GameFields {
                        id,
                        system_id: r.get(0)?,
                        system_name: r.get(1)?,
                        path: r.get(2)?,
                        name: r.get(3)?,
                        description: r.get(4)?,
                        genre: r.get(5)?,
                        players: None,
                        rating: r.get::<_, Option<f64>>(6)?.map(|x| x as f32),
                        release_date: r.get(7)?,
                        developer: r.get(8)?,
                        publisher: r.get(9)?,
                        kid_friendly: r.get(10)?,
                        hidden: r.get(11)?,
                        locked: Vec::new(),
                        media: Vec::new(),
                    })
                },
            )
            .optional()?
        else {
            return Ok(None);
        };
        if let EditValue::Players(p) = read_value(&self.conn, id, EditField::Players)? {
            f.players = p;
        }
        let cols: Vec<String> = self
            .conn
            .prepare("SELECT field FROM game_locks WHERE game_id = ?1")?
            .query_map([id], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        f.locked = EditField::ALL
            .into_iter()
            .filter(|e| e.columns().iter().any(|c| cols.iter().any(|x| x == c)))
            .collect();
        let kinds: Vec<String> = self
            .conn
            .prepare("SELECT kind FROM media WHERE game_id = ?1")?
            .query_map([id], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        f.media = MediaKind::ALL
            .into_iter()
            .filter(|k| kinds.iter().any(|x| x == k.as_str()))
            .collect();
        Ok(Some(f))
    }

    /// Changes one field: the value is checked, the field locked (its value kept for
    /// "reset" the first time) and queued for ES-DE.
    pub fn edit_game(&mut self, id: GameId, field: EditField, value: EditValue) -> Result<()> {
        let value = validate(field, value)?;
        let tx = self.conn.transaction()?;
        let before = read_value(&tx, id, field)?;
        let locked: bool = tx.query_row(
            "SELECT EXISTS (SELECT 1 FROM game_locks WHERE game_id = ?1 AND field = ?2)",
            params![id, field.columns()[0]],
            |r| r.get(0),
        )?;
        if !locked {
            let original = serde_json::to_string(&before).expect("plain enum");
            for col in field.columns() {
                tx.execute(
                    "INSERT OR REPLACE INTO game_locks (game_id, field, original) VALUES (?1, ?2, ?3)",
                    params![id, col, original],
                )?;
            }
        }
        write_value(&tx, id, field, &value)?;
        queue_meta(&tx, id, field.esde())?;
        if field.searchable() {
            refresh_fts(&tx, id)?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Puts back the value from before the first manual edit and unlocks the field.
    pub fn reset_field(&mut self, id: GameId, field: EditField) -> Result<()> {
        let tx = self.conn.transaction()?;
        let original: Option<Option<String>> = tx
            .query_row(
                "SELECT original FROM game_locks WHERE game_id = ?1 AND field = ?2",
                params![id, field.columns()[0]],
                |r| r.get(0),
            )
            .optional()?;
        let Some(original) = original else {
            return Ok(());
        };
        if let Some(v) = original.and_then(|o| serde_json::from_str::<EditValue>(&o).ok()) {
            write_value(&tx, id, field, &v)?;
        }
        for col in field.columns() {
            tx.execute(
                "DELETE FROM game_locks WHERE game_id = ?1 AND field = ?2",
                params![id, col],
            )?;
        }
        queue_meta(&tx, id, field.esde())?;
        if field.searchable() {
            refresh_fts(&tx, id)?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn set_hidden(&mut self, id: GameId, hidden: bool) -> Result<()> {
        self.edit_game(id, EditField::Hidden, EditValue::Flag(hidden))
    }

    /// A media file written by GameUnite (cover choice, scraper).
    pub fn set_media(&mut self, id: GameId, kind: MediaKind, path: &Path) -> Result<()> {
        self.conn.execute(
            "INSERT OR REPLACE INTO media (game_id, kind, path) VALUES (?1, ?2, ?3)",
            params![id, kind.as_str(), path.to_string_lossy().into_owned()],
        )?;
        Ok(())
    }
}
```

- [ ] **Step 5: Lancer les tests**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-library`
Expected: PASS. Les fichiers `EditField.ts`, `EditValue.ts`, `GameFields.ts`, `PlayerRange.ts` apparaissent dans `ui/src/lib/bindings/`.

- [ ] **Step 6: Commit**

```bash
export PATH="$HOME/.cargo/bin:$PATH"; cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
git add crates/gu-library ui/src/lib/bindings
git commit -m "feat(library): game sheet editor with locks, reset to the value before the first edit"
```

---

### Task 3: Jeux masqués visibles sur demande

**Files:**
- Modify: `crates/gu-library/src/query.rs` (`Restriction`, `visible_sql`, `GameSummary`, `SUMMARY_SELECT`, `summary_from_row`)
- Modify: `crates/gu-app/src/settings.rs` (`LibrarySettings`)
- Modify: `crates/gu-app/src/modes.rs` (`restriction`)

- [ ] **Step 1: Écrire les tests qui échouent**

Dans le module de tests de `crates/gu-library/src/edit.rs`, ajouter :

```rust
    #[test]
    fn hidden_games_shown_on_demand_and_marked() {
        let (mut lib, id) = setup();
        lib.set_hidden(id, true).unwrap();
        assert!(lib.list_games(&crate::GameQuery::default()).unwrap().is_empty());
        lib.set_restriction(crate::Restriction {
            show_hidden_games: true,
            ..crate::Restriction::default()
        });
        let all = lib.list_games(&crate::GameQuery::default()).unwrap();
        assert_eq!(all.len(), 1);
        assert!(all[0].hidden);
        assert_eq!(lib.search("alpha", 0, 5).unwrap().len(), 1);
    }
```

Dans le module de tests de `crates/gu-app/src/modes.rs`, ajouter :

```rust
    #[test]
    fn hidden_games_only_in_full_mode() {
        let mut s = Settings::default();
        s.library.show_hidden_games = true;
        assert!(restriction(&s).show_hidden_games);
        s.interface.mode = UiMode::Kiosk;
        assert!(!restriction(&s).show_hidden_games);
    }
```

et dans celui de `crates/gu-app/src/settings.rs`, dans `library_defaults` : `assert!(!s.library.show_hidden_games);`.

- [ ] **Step 2: Lancer les tests pour les voir échouer**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-library hidden_games && cargo test -p gu-app hidden_games`
Expected: FAIL à la compilation (`show_hidden_games`, `hidden` n'existent pas).

- [ ] **Step 3: `Restriction` et `visible_sql`**

Dans `crates/gu-library/src/query.rs`, `Restriction` gagne un champ :

```rust
    /// Hidden games are listed too (Full mode only, `library.showHiddenGames`).
    pub show_hidden_games: bool,
```

et, dans `visible_sql`, le bloc `if !include_hidden { … }` devient :

```rust
    if !include_hidden {
        if !r.show_hidden_games {
            s.push_str(" AND g.hidden = 0");
        }
        s.push_str(" AND g.system_id IN (SELECT id FROM systems WHERE hidden = 0)");
    }
```

- [ ] **Step 4: `GameSummary.hidden`**

Dans `GameSummary`, après `excerpt` :

```rust
    /// Hidden by the user (listed only when hidden games are shown).
    pub hidden: bool,
```

`SUMMARY_SELECT` gagne `, g.hidden` en **dernière** colonne de la liste (juste avant `FROM games g`) ; dans `summary_from_row`, ajouter `hidden: r.get(14)?,` (adapter l'indice si le jalon 3 a ajouté des colonnes : c'est la dernière). Corriger les constructions littérales de `GameSummary` dans les tests (`hidden: false`), s'il y en a (`grep -rn "GameSummary {" crates src-tauri`).

- [ ] **Step 5: Réglage et restriction**

Dans `crates/gu-app/src/settings.rs`, `LibrarySettings` gagne :

```rust
    /// Hidden games come back in lists, greyed (Full mode only).
    pub show_hidden_games: bool,
```

et `Default` : `show_hidden_games: false,`. Dans `crates/gu-app/src/modes.rs`, `restriction` devient :

```rust
pub fn restriction(settings: &Settings) -> Restriction {
    let full = settings.interface.mode == UiMode::Full;
    Restriction {
        kid_only: settings.interface.mode == UiMode::Kid,
        max_age: settings.kid.max_age,
        show_hidden_games: full && settings.library.show_hidden_games,
    }
}
```

- [ ] **Step 6: Lancer les tests**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test --workspace`
Expected: PASS. `GameSummary.ts` gagne `hidden`.

- [ ] **Step 7: Commit**

```bash
export PATH="$HOME/.cargo/bin:$PATH"; cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
git add crates ui/src/lib/bindings
git commit -m "feat(library): hidden games listed on demand in Full mode, marked in summaries"
```

---

### Task 4: Réécriture des champs de fiche dans les gamelists

**Files:**
- Modify: `crates/gu-esde/src/gamelist.rs` (formats)
- Modify: `crates/gu-library/src/user.rs` (`DirtyGame`, `esde_dirty`)
- Modify: `crates/gu-app/src/esde_sync.rs` (`fields`, tests)

- [ ] **Step 1: Écrire les tests qui échouent**

Dans le module de tests de `crates/gu-esde/src/gamelist.rs` :

```rust
    #[test]
    fn formats_written_back() {
        assert_eq!(format_esde_date("1990-12-16").as_deref(), Some("19901216T000000"));
        assert_eq!(format_esde_date("1990"), None);
        assert_eq!(format_players(1, 1), "1");
        assert_eq!(format_players(1, 4), "1-4");
        assert_eq!(format_players(2, 2), "2-2");
        assert_eq!(parse_players(&format_players(2, 2)), Some((2, 2)));
        assert_eq!(format_rating(0.8), "0.8");
        assert_eq!(format_rating(0.75), "0.75");
        assert_eq!(format_rating(1.0), "1");
        assert_eq!(format_rating(0.0), "0");
    }
```

Dans le module de tests de `crates/gu-app/src/esde_sync.rs` :

```rust
    #[test]
    fn writes_edited_fields_only() {
        use gu_library::{EditField, EditValue, PlayerRange};
        let (tmp, src, mut lib) = setup();
        let a = lib.game_id("snes", "A.zip").unwrap().unwrap();
        lib.edit_game(a, EditField::Name, EditValue::Text(Some("Alpha VF".into())))
            .unwrap();
        lib.edit_game(a, EditField::Players, EditValue::Players(Some(PlayerRange { min: 1, max: 4 })))
            .unwrap();
        lib.edit_game(a, EditField::ReleaseDate, EditValue::Text(Some("1994".into())))
            .unwrap();
        lib.set_hidden(a, true).unwrap();
        let r = flush(&mut lib, &src, false).unwrap();
        assert_eq!((r.files, r.errors.len()), (1, 0));
        let text =
            std::fs::read_to_string(tmp.path().join("ES-DE/gamelists/snes/gamelist.xml")).unwrap();
        let gl = parse_gamelist(&text).unwrap();
        let ea = gl.entries.iter().find(|e| e.path == "A.zip").unwrap();
        assert_eq!(ea.name.as_deref(), Some("Alpha VF"));
        assert_eq!(ea.players, Some((1, 4)));
        assert_eq!(ea.release_date.as_deref(), Some("1994-01-01"));
        assert!(ea.hidden);
        assert_eq!(ea.playcount, 7, "play fields were not queued");
        assert!(text.contains("<sortname>x</sortname>"));
        assert!(!text.contains("<desc>"), "untouched fields are not written");
    }
```

- [ ] **Step 2: Lancer les tests pour les voir échouer**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-esde formats_written && cargo test -p gu-app writes_edited`
Expected: FAIL (fonctions absentes ; le nom n'est pas écrit).

- [ ] **Step 3: Formats ES-DE**

Dans `crates/gu-esde/src/gamelist.rs`, après `parse_players` :

```rust
/// `1990-12-16` → `19901216T000000`.
pub fn format_esde_date(date: &str) -> Option<String> {
    let d: String = date.chars().filter(char::is_ascii_digit).collect();
    (d.len() == 8).then(|| format!("{d}T000000"))
}

/// `(1, 1)` → `1`, `(1, 4)` → `1-4`; any other range keeps both ends (`2-2`).
pub fn format_players(min: u8, max: u8) -> String {
    if min == 1 && max == 1 {
        "1".into()
    } else {
        format!("{min}-{max}")
    }
}

/// `0.80` → `0.8`, `1.0` → `1`.
pub fn format_rating(r: f64) -> String {
    let s = format!("{r:.2}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}
```

- [ ] **Step 4: Champs de fiche dans `DirtyGame`**

Dans `crates/gu-library/src/user.rs`, `DirtyGame` gagne (après `altemulator`) :

```rust
    pub description: Option<String>,
    /// `YYYY-MM-DD`
    pub release_date: Option<String>,
    pub developer: Option<String>,
    pub publisher: Option<String>,
    pub genre: Option<String>,
    pub players: Option<(u8, u8)>,
    pub rating: Option<f64>,
    pub kid_friendly: bool,
    pub hidden: bool,
```

Le commentaire de `fields` devient `/// Queued groups, sorted: \`emulator\`, \`favorite\`, \`meta:<element>\`…, \`play\`.`. Dans `esde_dirty`, la première requête devient :

```rust
        let mut stmt = self.conn.prepare(
            "SELECT g.id, g.system_id, g.path, g.name, g.folderlink IS NOT NULL, \
             COALESCE(u.favorite, 0), COALESCE(u.play_count, 0), COALESCE(u.playtime_s, 0), \
             u.last_played, COALESCE(u.emulator_override, g.alt_emulator), \
             (SELECT group_concat(d.field, ',') FROM esde_dirty d WHERE d.game_id = g.id), \
             g.description, g.release_date, g.developer, g.publisher, g.genre, \
             g.players_min, g.players_max, g.rating, g.kid_friendly, g.hidden \
             FROM games g LEFT JOIN game_user u ON u.game_id = g.id \
             WHERE g.id IN (SELECT game_id FROM esde_dirty) ORDER BY g.system_id, g.path",
        )?;
```

et la construction de `DirtyGame` ajoute, après `fields` :

```rust
                    description: r.get(11)?,
                    release_date: r.get(12)?,
                    developer: r.get(13)?,
                    publisher: r.get(14)?,
                    genre: r.get(15)?,
                    players: match (r.get::<_, Option<i64>>(16)?, r.get::<_, Option<i64>>(17)?) {
                        (min, Some(max)) => Some((min.unwrap_or(1) as u8, max as u8)),
                        _ => None,
                    },
                    rating: r.get(18)?,
                    kid_friendly: r.get(19)?,
                    hidden: r.get(20)?,
```

Corriger les constructions littérales de `DirtyGame` dans les tests existants s'il y en a (`grep -rn "DirtyGame {" crates`).

- [ ] **Step 5: Écrire les éléments `meta:*`**

Dans `crates/gu-app/src/esde_sync.rs`, importer `use gu_esde::gamelist::{format_esde_date, format_esde_datetime, format_players, format_rating};` (remplace l'import seul de `format_esde_datetime`) et ajouter à la fin de `fields`, avant `out` :

```rust
    for el in g.fields.iter().filter_map(|f| f.strip_prefix("meta:")) {
        let value = match el {
            "name" => Some(g.name.clone()),
            "desc" => g.description.clone(),
            "releasedate" => g.release_date.as_deref().and_then(format_esde_date),
            "developer" => g.developer.clone(),
            "publisher" => g.publisher.clone(),
            "genre" => g.genre.clone(),
            "players" => g.players.map(|(min, max)| format_players(min, max)),
            "rating" => g.rating.map(format_rating),
            "kidgame" => g.kid_friendly.then(|| "true".to_string()),
            "hidden" => g.hidden.then(|| "true".to_string()),
            _ => continue,
        };
        out.push((el.to_string(), value));
    }
```

- [ ] **Step 6: Lancer les tests**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test --workspace`
Expected: PASS.

- [ ] **Step 7: Commit**

```bash
export PATH="$HOME/.cargo/bin:$PATH"; cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
git add crates
git commit -m "feat(esde): edited and scraped fields written back to gamelists, one element at a time"
```

---

### Task 5: Médias écrits par GameUnite

**Files:**
- Modify: `crates/gu-core/src/paths.rs` (`media_dir`)
- Create: `crates/gu-app/src/media_files.rs`
- Modify: `crates/gu-app/src/lib.rs` (module)
- Modify: `crates/gu-app/src/pipeline.rs` (`build_batch`, `esde_game`, `pc_system`, `run_import`)

- [ ] **Step 1: Écrire les tests qui échouent**

Dans le module de tests de `crates/gu-core/src/paths.rs`, dans `portable_layout_is_next_to_exe` :

```rust
        assert_eq!(p.media_dir(), Path::new(r"C:\Apps\GameUnite\data\media"));
```

Créer `crates/gu-app/src/media_files.rs` avec son module de tests :

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn names_follow_es_de() {
        assert_eq!(media_name("sub/ActRaiser (France).zip", false), "sub/ActRaiser (France)");
        assert_eq!(media_name("Demon's Souls.ps3", true), "Demon's Souls.ps3");
        assert_eq!(media_name("steam:42", true), "steam_42");
        assert_eq!(media_name("Super Mario Bros. 3", false), "Super Mario Bros");
        assert_eq!(
            media_target(Path::new("M"), "snes", "a/B.zip", false, MediaKind::Cover, "png"),
            Path::new("M").join("snes").join("covers").join("a/B.png")
        );
    }

    #[test]
    fn storing_keeps_older_files_aside() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("snes/covers");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("Game.png"), "old png").unwrap();
        fs::write(dir.join("Other.png"), "other").unwrap();
        let target = dir.join("Game.jpg");
        store_media(&target, b"new jpg").unwrap();
        assert_eq!(fs::read(&target).unwrap(), b"new jpg");
        assert!(!dir.join("Game.png").exists());
        assert_eq!(fs::read(dir.join("Game.png.bak-gameunite")).unwrap(), b"old png");
        assert!(dir.join("Other.png").exists());
        store_media(&target, b"newer").unwrap();
        assert_eq!(fs::read(dir.join("Game.jpg.bak-gameunite")).unwrap(), b"new jpg");
    }

    #[test]
    fn a_screenshot_becomes_the_cover() {
        use gu_library::{ImportBatch, ImportGame, ImportSystem, Library};
        let tmp = tempfile::tempdir().unwrap();
        let shot = tmp.path().join("shot.jpg");
        fs::write(&shot, "jpeg").unwrap();
        let mut g = ImportGame::new("A.zip", "Alpha", "esde");
        g.media = vec![(MediaKind::Screenshot, shot)];
        let mut lib = Library::open_in_memory().unwrap();
        lib.apply_import(
            &ImportBatch {
                systems: vec![ImportSystem {
                    info: gu_core::SystemInfo {
                        id: "snes".into(),
                        name: "snes".into(),
                        full_name: "snes".into(),
                        manufacturer: None,
                        year: None,
                        rom_dir: tmp.path().into(),
                        extensions: vec![],
                        platform_ids: vec![],
                        sort_order: 0,
                        hidden: false,
                    },
                    alt_emulator: None,
                    games: vec![g],
                }],
                collections: vec![],
            },
            1,
        )
        .unwrap();
        let id = lib.game_id("snes", "A.zip").unwrap().unwrap();
        let root = tmp.path().join("media");
        let out = copy_as_cover(&mut lib, &root, id, MediaKind::Screenshot).unwrap();
        assert_eq!(out, root.join("snes/covers/A.jpg"));
        assert_eq!(fs::read(&out).unwrap(), b"jpeg");
        assert_eq!(lib.media_path(id, MediaKind::Cover).unwrap().unwrap(), out);
        assert!(copy_as_cover(&mut lib, &root, id, MediaKind::Video).is_err());
    }
}
```

Dans `crates/gu-app/src/lib.rs` : `pub mod media_files;`.

Dans le module de tests de `crates/gu-app/src/pipeline.rs` :

```rust
    #[test]
    fn gameunite_media_come_first() {
        let tmp = tempfile::tempdir().unwrap();
        let data = tmp.path().join("data");
        std::fs::create_dir_all(data.join("downloaded_media/snes/covers")).unwrap();
        std::fs::create_dir_all(data.join("downloaded_media/snes/screenshots")).unwrap();
        std::fs::create_dir_all(tmp.path().join("gu/snes/covers")).unwrap();
        std::fs::create_dir_all(tmp.path().join("roms/snes")).unwrap();
        std::fs::write(tmp.path().join("roms/snes/A.zip"), "").unwrap();
        std::fs::write(data.join("downloaded_media/snes/covers/A.png"), "").unwrap();
        std::fs::write(data.join("downloaded_media/snes/screenshots/A.png"), "").unwrap();
        std::fs::write(tmp.path().join("gu/snes/covers/A.jpg"), "").unwrap();
        let src = Sources {
            location: Some(EsdeLocation {
                data_dir: data.clone(),
                install_dir: None,
            }),
            esde_settings: EsdeSettings::default(),
            rom_root: tmp.path().join("roms"),
            media_root: data.join("downloaded_media"),
            systems: vec![SystemDef {
                name: "snes".into(),
                full_name: "Super Nintendo".into(),
                path: "%ROMPATH%/snes".into(),
                extensions: vec![".zip".into()],
                commands: vec![],
                platforms: vec!["snes".into()],
            }],
            rules: FindRules::default(),
            warnings: vec![],
        };
        let (batch, _) = build_batch(&src, &[], true, &tmp.path().join("gu"));
        let media = &batch.systems[0].games[0].media;
        let cover = media.iter().find(|(k, _)| *k == gu_core::MediaKind::Cover).unwrap();
        assert!(cover.1.ends_with("gu/snes/covers/A.jpg"), "{:?}", cover.1);
        assert!(media.iter().any(|(k, _)| *k == gu_core::MediaKind::Screenshot));
    }
```

(Si `SystemDef` a d'autres champs, les reprendre tels que `gu_esde::systems` les définit ; les imports `EsdeLocation`, `EsdeSettings`, `FindRules`, `SystemDef` sont déjà en tête de `pipeline.rs`.)

- [ ] **Step 2: Lancer les tests pour les voir échouer**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-core && cargo test -p gu-app media`
Expected: FAIL à la compilation.

- [ ] **Step 3: Dossier de médias**

Dans `crates/gu-core/src/paths.rs`, après `scripts_dir` :

```rust
    /// Media written by GameUnite when ES-DE does not take them (spec §9).
    pub fn media_dir(&self) -> PathBuf {
        self.config_dir.join("media")
    }

    /// Scraper caches (LaunchBox index, libretro and title lists).
    pub fn scraper_cache_dir(&self) -> PathBuf {
        self.cache_dir.join("scraper")
    }
```

- [ ] **Step 4: Écrire `media_files.rs`**

Au-dessus du module de tests de `crates/gu-app/src/media_files.rs` :

```rust
//! Where GameUnite writes media (cover choice, scraper) and how: ES-DE's layout, older files
//! of the same game and kind kept aside as `.bak-gameunite`.

use crate::pipeline::{Sources, PC_SYSTEM};
use anyhow::{anyhow, bail, Context};
use gu_core::{GameId, MediaKind};
use gu_library::Library;
use std::path::{Path, PathBuf};

const MEDIA_EXTS: [&str; 10] = ["png", "jpg", "jpeg", "webp", "gif", "mp4", "mkv", "webm", "avi", "pdf"];

/// Media name of a game, like ES-DE: the relative path without its last extension; folder
/// games keep it; `:` of store keys becomes `_`.
pub fn media_name(rel_path: &str, is_dir: bool) -> String {
    let rel = rel_path.replace(':', "_");
    let name_start = rel.rfind('/').map_or(0, |i| i + 1);
    match rel.rfind('.') {
        Some(i) if !is_dir && i > name_start => rel[..i].to_string(),
        _ => rel,
    }
}

/// ES-DE's `downloaded_media` when it takes GameUnite's media, else GameUnite's own folder.
pub fn media_root(src: &Sources, write_back: bool, gu_root: &Path, system: &str) -> PathBuf {
    if write_back && src.location.is_some() && system != PC_SYSTEM {
        src.media_root.clone()
    } else {
        gu_root.to_path_buf()
    }
}

pub fn media_target(
    root: &Path,
    system: &str,
    rel_path: &str,
    is_dir: bool,
    kind: MediaKind,
    ext: &str,
) -> PathBuf {
    root.join(system)
        .join(kind.esde_dir())
        .join(format!("{}.{ext}", media_name(rel_path, is_dir)))
}

fn same_stem(a: &Path, b: &Path) -> bool {
    match (a.file_stem(), b.file_stem()) {
        (Some(x), Some(y)) => x.to_string_lossy().to_lowercase() == y.to_string_lossy().to_lowercase(),
        _ => false,
    }
}

fn is_media(p: &Path) -> bool {
    p.extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .is_some_and(|e| MEDIA_EXTS.contains(&e.as_str()))
}

fn set_aside(p: &Path) -> std::io::Result<()> {
    let mut bak = p.as_os_str().to_owned();
    bak.push(".bak-gameunite");
    let bak = PathBuf::from(bak);
    if bak.exists() {
        std::fs::remove_file(&bak)?;
    }
    std::fs::rename(p, bak)
}

/// Writes `bytes` at `target`: a file already there, and the same game's files of this kind
/// with another extension, are kept aside (`<file>.bak-gameunite`) so only the new one shows.
pub fn store_media(target: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let dir = target
        .parent()
        .ok_or_else(|| std::io::Error::other("no folder"))?;
    std::fs::create_dir_all(dir)?;
    for e in std::fs::read_dir(dir)?.flatten() {
        let p = e.path();
        if p.is_file() && is_media(&p) && same_stem(&p, target) {
            set_aside(&p)?;
        }
    }
    let tmp = target.with_extension("part-gameunite");
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, target)
}

/// Another image of the game becomes its cover (editor, "Change the cover").
pub fn copy_as_cover(
    lib: &mut Library,
    root: &Path,
    id: GameId,
    from: MediaKind,
) -> anyhow::Result<PathBuf> {
    if matches!(from, MediaKind::Cover | MediaKind::Video | MediaKind::Manual) {
        bail!("not an image for a cover");
    }
    let src = lib
        .media_path(id, from)?
        .ok_or_else(|| anyhow!("no {} image", from.as_str()))?;
    let game = lib.game(id)?.context("unknown game")?;
    let ext = src
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_else(|| "png".into());
    let bytes = std::fs::read(&src).with_context(|| src.display().to_string())?;
    let target = media_target(root, &game.summary.system_id, &game.path, game.is_dir, MediaKind::Cover, &ext);
    store_media(&target, &bytes)?;
    lib.set_media(id, MediaKind::Cover, &target)?;
    Ok(target)
}
```

- [ ] **Step 5: Médias de GameUnite à l'import**

Dans `crates/gu-app/src/pipeline.rs` :

1. Nouvelle fonction (avant `esde_game`) :

```rust
/// Media of a game from several indexes, the first index winning for each kind.
fn merged_media(indexes: &[&MediaIndex], rel_path: &str, is_dir: bool) -> Vec<(MediaKind, PathBuf)> {
    let mut out: Vec<(MediaKind, PathBuf)> = Vec::new();
    for idx in indexes {
        for (k, p) in idx.lookup(rel_path, is_dir) {
            if !out.iter().any(|(x, _)| *x == k) {
                out.push((k, p));
            }
        }
    }
    out
}
```

(ajouter `MediaKind` à l'import de `gu_core`).

2. `esde_game` prend `media: &[&MediaIndex]` au lieu de `media: &MediaIndex`, et `g.media = media.lookup(&rom.rel_path, rom.is_dir);` devient `g.media = merged_media(media, &rom.rel_path, rom.is_dir);`.

3. `pc_system` prend un troisième paramètre `gu_media: &MediaIndex` et le `g.media = p.images.clone();` devient :

```rust
                g.media = merged_media(&[gu_media], &p.key().replace(':', "_"), true);
                for (k, path) in &p.images {
                    if !g.media.iter().any(|(x, _)| x == k) {
                        g.media.push((*k, path.clone()));
                    }
                }
```

4. `build_batch` prend un quatrième paramètre `gu_media_root: &Path`. Dans la boucle des systèmes, après `let media = MediaIndex::build(&src.media_root, &def.name);` : `let gu_media = MediaIndex::build(gu_media_root, &def.name);`, et l'appel devient `esde_game(rom, …, &[&gu_media, &media], &def.extensions)`. L'appel de `pc_system` devient `pc_system(pc_games, src.systems.len(), &MediaIndex::build(gu_media_root, PC_SYSTEM))`.

5. Dans `run_import` : `build_batch(&src, &pc, pc_settings.hide_esde_duplicates, &paths.media_dir())`. Corriger les autres appels de `build_batch` (`grep -rn "build_batch(" crates src-tauri`) en passant un dossier vide (`&tmp.path().join("gu-media")` dans les tests).

- [ ] **Step 6: Lancer les tests**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test --workspace`
Expected: PASS.

- [ ] **Step 7: Commit**

```bash
export PATH="$HOME/.cargo/bin:$PATH"; cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
git add crates
git commit -m "feat(app): media written in ES-DE layout, GameUnite media folder, cover from another image"
```

---
