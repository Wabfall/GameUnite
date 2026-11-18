# Jalon 4 — gestion : plan d'implémentation

> **Status:** done, merged into `main` in November 2026. The checkboxes below were not ticked as the work went: they are not open work.

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** tenir sa ludothèque à la manette, sans ES-DE : éditeur de fiche avec verrous et « Rétablir », masquer un jeu, changer la jaquette, scraper à trois sources (ScreenScraper, base LaunchBox, miniatures libretro) avec quota et reprise, lecteur de manuels PDF.

**Architecture:** `gu-library` sait éditer un champ (verrou + valeur d'origine), appliquer un résultat de scraper sans toucher aux champs verrouillés, tenir la file du scraper, son état par source et le quota. Le nouveau crate `gu-scraper` ne fait que **chercher** : il identifie un jeu (sommes de contrôle, identifiant interne, nom), interroge les sources derrière un trait `Http` (testable sans réseau) et fusionne leurs réponses. `gu-app` assemble : réglages, identifiants (gestionnaire d'identifiants de Windows), écriture des médias au format ES-DE, exécution d'un travail de la file, ligne de commande. `src-tauri` fait tourner le scraper dans un fil à part (jamais pendant une partie) et expose les commandes. L'interface ajoute l'éditeur, l'écran Scraper, le lecteur de manuels et les entrées du menu rapide.

**Tech Stack:** Rust 1.95 (MSVC), rusqlite, serde, ts-rs 10, quick-xml 0.37, reqwest 0.12 (bloquant, rustls), zip 2, crc32fast, md-5, sha1, keyring 3, regex, Tauri 2 ; Svelte 5, TypeScript, Vitest, pdfjs-dist 4.10.38.

---

## Prérequis

**Les jalons 2 et 3 doivent être fusionnés dans `main`** (le 12/11/2026, le jalon 3 était implémenté sur la branche `jalon-3`, pas encore fusionné). Ce plan s'appuie sur ces noms :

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
### Task 6: File, état et application du scraper dans `gu-library`

**Files:**
- Create: `crates/gu-library/src/scrape.rs`
- Modify: `crates/gu-library/src/lib.rs` (module, exports)
- Modify: `crates/gu-library/src/edit.rs` (`queue_meta` partagé)

- [ ] **Step 1: Écrire les tests qui échouent**

Créer `crates/gu-library/src/scrape.rs` avec son module de tests :

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{EditField, EditValue, ImportBatch, ImportGame, ImportSystem, Library};
    use gu_core::SystemInfo;

    fn setup() -> (Library, GameId, GameId) {
        let mut lib = Library::open_in_memory().unwrap();
        let mut a = ImportGame::new("A (Europe).zip", "Alpha", "esde");
        a.meta.genre = Some("Action".into());
        let b = ImportGame::new("Bravo (USA).zip", "Bravo (USA)", "esde");
        lib.apply_import(
            &ImportBatch {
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
                    games: vec![a, b],
                }],
                collections: vec![],
            },
            1,
        )
        .unwrap();
        let a = lib.game_id("snes", "A (Europe).zip").unwrap().unwrap();
        let b = lib.game_id("snes", "Bravo (USA).zip").unwrap().unwrap();
        (lib, a, b)
    }

    #[test]
    fn queue_order_and_forced_games_first() {
        let (mut lib, a, b) = setup();
        let snes = ScrapeScope::System { id: "snes".into() };
        assert_eq!(lib.enqueue_scrape(&snes, false, None, 5).unwrap(), 2);
        assert_eq!(lib.next_scrape_job().unwrap().unwrap().game_id, a, "sorted by name");
        lib.enqueue_scrape(&ScrapeScope::Game { id: b }, false, Some(&[MediaKind::Cover]), 6)
            .unwrap();
        let job = lib.next_scrape_job().unwrap().unwrap();
        assert_eq!(
            job,
            ScrapeJob { game_id: b, overwrite: false, forced: true, kinds: Some(vec![MediaKind::Cover]) }
        );
        assert_eq!(lib.scrape_queue_len().unwrap(), 2);
        lib.finish_scrape_job(b).unwrap();
        assert_eq!(lib.next_scrape_job().unwrap().unwrap().game_id, a);
        assert_eq!(lib.clear_scrape_jobs().unwrap(), 1);
        assert!(lib.next_scrape_job().unwrap().is_none());
        assert_eq!(lib.enqueue_scrape(&ScrapeScope::All, true, None, 7).unwrap(), 2);
    }

    #[test]
    fn target_tells_what_is_empty_and_locked() {
        let (mut lib, a, b) = setup();
        lib.edit_game(a, EditField::Developer, EditValue::Text(Some("Quintet".into())))
            .unwrap();
        let t = lib.scrape_target(a).unwrap().unwrap();
        assert_eq!(t.platform_ids, vec!["snes"]);
        assert_eq!(t.rom_dir, PathBuf::from("D:/roms/snes"));
        assert!(!t.empty.contains(&ScrapeField::Name));
        assert!(!t.empty.contains(&ScrapeField::Genre));
        assert!(t.empty.contains(&ScrapeField::Description));
        assert_eq!(t.locked, vec![ScrapeField::Developer]);
        let t = lib.scrape_target(b).unwrap().unwrap();
        assert!(t.empty.contains(&ScrapeField::Name), "the file name counts as no name");
    }

    #[test]
    fn applying_fills_empty_unlocked_fields_and_queues_them() {
        let (mut lib, a, _) = setup();
        lib.edit_game(a, EditField::Description, EditValue::Text(Some("Mine".into())))
            .unwrap();
        lib.conn.execute("DELETE FROM esde_dirty", []).unwrap();
        let found = ScrapedFields {
            name: Some("Alpha Prime".into()),
            description: Some("Theirs".into()),
            genre: Some("RPG".into()),
            developer: Some("Studio".into()),
            players: Some((1, 2)),
            rating: Some(0.9),
            age_rating: Some(12),
            ..ScrapedFields::default()
        };
        let filled = lib.apply_scrape(a, &found, false, &ScrapeField::ALL).unwrap();
        assert_eq!(
            filled,
            vec![ScrapeField::Developer, ScrapeField::Players, ScrapeField::Rating, ScrapeField::AgeRating]
        );
        let f = lib.game_fields(a).unwrap().unwrap();
        assert_eq!(f.name, "Alpha");
        assert_eq!(f.description.as_deref(), Some("Mine"), "locked");
        assert_eq!(f.genre.as_deref(), Some("Action"), "not empty");
        let dirty: i64 = lib
            .conn
            .query_row(
                "SELECT count(*) FROM esde_dirty WHERE game_id = ?1 AND field LIKE 'meta:%'",
                [a],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(dirty, 3, "developer, players, rating; no ES-DE element for the age");

        let some = [ScrapeField::Name, ScrapeField::Genre, ScrapeField::Description];
        let filled = lib.apply_scrape(a, &found, true, &some).unwrap();
        assert_eq!(filled, vec![ScrapeField::Name, ScrapeField::Genre]);
        assert_eq!(lib.search("prime", 0, 5).unwrap().len(), 1);
    }

    #[test]
    fn source_states_and_quota() {
        let (mut lib, a, _) = setup();
        lib.record_source(a, "launchbox", "not_found", None, None, 10, Some(100))
            .unwrap();
        lib.record_source(a, "screenscraper", "found", Some("checksum"), Some("fields, cover"), 10, None)
            .unwrap();
        let s = lib.source_states(a).unwrap();
        assert_eq!(s.len(), 2);
        assert_eq!(
            s["launchbox"],
            SourceState { status: "not_found".into(), last_try: Some(10), retry_after: Some(100) }
        );
        assert!(lib.quota("screenscraper").unwrap().is_none());
        lib.set_quota("screenscraper", 15, 20_000, Some(99)).unwrap();
        lib.set_quota("screenscraper", 16, 20_000, None).unwrap();
        assert_eq!(
            lib.quota("screenscraper").unwrap(),
            Some(QuotaRow { used: 16, max: 20_000, blocked_until: None })
        );
    }
}
```

Dans `crates/gu-library/src/lib.rs` : `pub mod scrape;` et `pub use scrape::{QuotaRow, ScrapeField, ScrapeJob, ScrapeScope, ScrapeTarget, ScrapedFields, SourceState};`.

- [ ] **Step 2: Lancer les tests pour les voir échouer**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-library scrape::`
Expected: FAIL à la compilation.

- [ ] **Step 3: Partager `queue_meta`**

Dans `crates/gu-library/src/edit.rs`, `fn queue_meta` devient `pub(crate) fn queue_meta`.

- [ ] **Step 4: Écrire `scrape.rs`**

Au-dessus du module de tests :

```rust
//! The scraper's side of the library (spec §9): what is missing, the work queue, what each
//! source found, the daily quota, and applying a result without touching locked fields.

use crate::edit::{queue_meta, refresh_fts};
use crate::{Library, LibraryError, Result};
use gu_core::{GameId, MediaKind};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ScrapeField {
    Name,
    Description,
    ReleaseDate,
    Developer,
    Publisher,
    Genre,
    Players,
    Rating,
    AgeRating,
}

impl ScrapeField {
    pub const ALL: [ScrapeField; 9] = [
        ScrapeField::Name,
        ScrapeField::Description,
        ScrapeField::ReleaseDate,
        ScrapeField::Developer,
        ScrapeField::Publisher,
        ScrapeField::Genre,
        ScrapeField::Players,
        ScrapeField::Rating,
        ScrapeField::AgeRating,
    ];

    pub fn columns(self) -> &'static [&'static str] {
        match self {
            ScrapeField::Name => &["name"],
            ScrapeField::Description => &["description"],
            ScrapeField::ReleaseDate => &["release_date"],
            ScrapeField::Developer => &["developer"],
            ScrapeField::Publisher => &["publisher"],
            ScrapeField::Genre => &["genre"],
            ScrapeField::Players => &["players_min", "players_max"],
            ScrapeField::Rating => &["rating"],
            ScrapeField::AgeRating => &["age_rating"],
        }
    }

    /// Gamelist element; ES-DE has none for the age rating.
    pub fn esde(self) -> Option<&'static str> {
        Some(match self {
            ScrapeField::Name => "name",
            ScrapeField::Description => "desc",
            ScrapeField::ReleaseDate => "releasedate",
            ScrapeField::Developer => "developer",
            ScrapeField::Publisher => "publisher",
            ScrapeField::Genre => "genre",
            ScrapeField::Players => "players",
            ScrapeField::Rating => "rating",
            ScrapeField::AgeRating => return None,
        })
    }
}

/// Descriptive fields found by the scraper.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ScrapedFields {
    pub name: Option<String>,
    pub description: Option<String>,
    /// `YYYY-MM-DD`
    pub release_date: Option<String>,
    pub developer: Option<String>,
    pub publisher: Option<String>,
    pub genre: Option<String>,
    pub players: Option<(u8, u8)>,
    /// 0 to 1.
    pub rating: Option<f32>,
    /// Minimum age (PEGI or equivalent).
    pub age_rating: Option<u8>,
}

impl ScrapedFields {
    pub fn has(&self, f: ScrapeField) -> bool {
        match f {
            ScrapeField::Name => self.name.is_some(),
            ScrapeField::Description => self.description.is_some(),
            ScrapeField::ReleaseDate => self.release_date.is_some(),
            ScrapeField::Developer => self.developer.is_some(),
            ScrapeField::Publisher => self.publisher.is_some(),
            ScrapeField::Genre => self.genre.is_some(),
            ScrapeField::Players => self.players.is_some(),
            ScrapeField::Rating => self.rating.is_some(),
            ScrapeField::AgeRating => self.age_rating.is_some(),
        }
    }

    pub fn is_empty(&self) -> bool {
        !ScrapeField::ALL.into_iter().any(|f| self.has(f))
    }

    /// Takes from `other` what is still missing here.
    pub fn fill_from(&mut self, other: &ScrapedFields) {
        fn take<T: Clone>(a: &mut Option<T>, b: &Option<T>) {
            if a.is_none() {
                a.clone_from(b);
            }
        }
        take(&mut self.name, &other.name);
        take(&mut self.description, &other.description);
        take(&mut self.release_date, &other.release_date);
        take(&mut self.developer, &other.developer);
        take(&mut self.publisher, &other.publisher);
        take(&mut self.genre, &other.genre);
        take(&mut self.players, &other.players);
        take(&mut self.rating, &other.rating);
        take(&mut self.age_rating, &other.age_rating);
    }
}

/// What the scraper is asked to do.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export)]
pub enum ScrapeScope {
    Game {
        #[ts(type = "number")]
        id: GameId,
    },
    System {
        id: String,
    },
    All,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScrapeJob {
    pub game_id: GameId,
    pub overwrite: bool,
    /// Asked for this game alone: sources are asked again whatever they answered before.
    pub forced: bool,
    /// Only these media kinds, and no field.
    pub kinds: Option<Vec<MediaKind>>,
}

/// What the scraper needs to know about a game.
#[derive(Debug, Clone, PartialEq)]
pub struct ScrapeTarget {
    pub id: GameId,
    pub system_id: String,
    pub platform_ids: Vec<String>,
    pub rom_dir: PathBuf,
    pub path: String,
    pub is_dir: bool,
    pub name: String,
    /// Fields without a value (a name equal to the file name counts as none).
    pub empty: Vec<ScrapeField>,
    pub locked: Vec<ScrapeField>,
    pub media: Vec<MediaKind>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceState {
    /// `found` or `not_found`.
    pub status: String,
    pub last_try: Option<i64>,
    pub retry_after: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QuotaRow {
    pub used: u32,
    pub max: u32,
    pub blocked_until: Option<i64>,
}

/// The name a game gets without a gamelist entry (with and without a folder extension).
fn is_default_name(name: &str, path: &str) -> bool {
    let file = path.rsplit('/').next().unwrap_or(path);
    let stem = match file.rfind('.') {
        Some(i) if i > 0 => &file[..i],
        _ => file,
    };
    name == file || name == stem
}

impl Library {
    /// Queues the present games of `scope` (hidden ones too). A game asked alone goes first
    /// and is `forced`; a game already queued takes the new options.
    pub fn enqueue_scrape(
        &mut self,
        scope: &ScrapeScope,
        overwrite: bool,
        kinds: Option<&[MediaKind]>,
        now: i64,
    ) -> Result<usize> {
        let kinds = kinds.map(|k| serde_json::to_string(k).expect("media kinds"));
        let tx = self.conn.transaction()?;
        let ids: Vec<GameId> = match scope {
            ScrapeScope::Game { id } => tx
                .query_row(
                    "SELECT id FROM games WHERE id = ?1 AND missing_since IS NULL",
                    [id],
                    |r| r.get(0),
                )
                .optional()?
                .into_iter()
                .collect(),
            ScrapeScope::System { id } => tx
                .prepare(
                    "SELECT id FROM games WHERE system_id = ?1 AND missing_since IS NULL ORDER BY sort_name",
                )?
                .query_map([id], |r| r.get(0))?
                .collect::<rusqlite::Result<_>>()?,
            ScrapeScope::All => tx
                .prepare(
                    "SELECT g.id FROM games g JOIN systems s ON s.id = g.system_id \
                     WHERE g.missing_since IS NULL AND s.hidden = 0 ORDER BY s.sort_order, g.sort_name",
                )?
                .query_map([], |r| r.get(0))?
                .collect::<rusqlite::Result<_>>()?,
        };
        let forced = matches!(scope, ScrapeScope::Game { .. });
        let mut seq: i64 = tx.query_row(
            if forced {
                "SELECT COALESCE(MIN(seq), 1) - 1 FROM scrape_jobs"
            } else {
                "SELECT COALESCE(MAX(seq), 0) + 1 FROM scrape_jobs"
            },
            [],
            |r| r.get(0),
        )?;
        for id in &ids {
            tx.execute(
                "INSERT INTO scrape_jobs (game_id, queued_at, seq, overwrite, forced, kinds) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6) \
                 ON CONFLICT(game_id) DO UPDATE SET overwrite = excluded.overwrite, \
                 forced = MAX(forced, excluded.forced), kinds = excluded.kinds, \
                 seq = CASE WHEN excluded.forced = 1 THEN excluded.seq ELSE seq END",
                params![id, now, seq, overwrite, forced, kinds],
            )?;
            seq += 1;
        }
        tx.commit()?;
        Ok(ids.len())
    }

    pub fn next_scrape_job(&self) -> Result<Option<ScrapeJob>> {
        Ok(self
            .conn
            .query_row(
                "SELECT game_id, overwrite, forced, kinds FROM scrape_jobs ORDER BY seq LIMIT 1",
                [],
                |r| {
                    let kinds: Option<String> = r.get(3)?;
                    Ok(ScrapeJob {
                        game_id: r.get(0)?,
                        overwrite: r.get(1)?,
                        forced: r.get(2)?,
                        kinds: kinds.and_then(|k| serde_json::from_str(&k).ok()),
                    })
                },
            )
            .optional()?)
    }

    pub fn finish_scrape_job(&mut self, id: GameId) -> Result<()> {
        self.conn
            .execute("DELETE FROM scrape_jobs WHERE game_id = ?1", [id])?;
        Ok(())
    }

    pub fn clear_scrape_jobs(&mut self) -> Result<usize> {
        Ok(self.conn.execute("DELETE FROM scrape_jobs", [])?)
    }

    pub fn scrape_queue_len(&self) -> Result<i64> {
        Ok(self
            .conn
            .query_row("SELECT count(*) FROM scrape_jobs", [], |r| r.get(0))?)
    }

    pub fn scrape_target(&self, id: GameId) -> Result<Option<ScrapeTarget>> {
        type Row = (String, String, String, String, bool, String, [bool; 8]);
        let row: Option<Row> = self
            .conn
            .query_row(
                "SELECT g.system_id, s.platform_ids, s.rom_dir, g.path, g.is_dir, g.name, \
                 g.description IS NULL, g.release_date IS NULL, g.developer IS NULL, \
                 g.publisher IS NULL, g.genre IS NULL, g.players_max IS NULL, g.rating IS NULL, \
                 g.age_rating IS NULL \
                 FROM games g JOIN systems s ON s.id = g.system_id WHERE g.id = ?1",
                [id],
                |r| {
                    let mut nulls = [false; 8];
                    for (i, e) in nulls.iter_mut().enumerate() {
                        *e = r.get(6 + i)?;
                    }
                    Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, nulls))
                },
            )
            .optional()?;
        let Some((system_id, platforms, rom_dir, path, is_dir, name, nulls)) = row else {
            return Ok(None);
        };
        let mut empty = Vec::new();
        if is_default_name(&name, &path) {
            empty.push(ScrapeField::Name);
        }
        // Same order as ScrapeField::ALL after Name.
        empty.extend(
            ScrapeField::ALL[1..]
                .iter()
                .zip(nulls)
                .filter(|(_, null)| *null)
                .map(|(f, _)| *f),
        );
        let locks: Vec<String> = self
            .conn
            .prepare("SELECT field FROM game_locks WHERE game_id = ?1")?
            .query_map([id], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        let locked = ScrapeField::ALL
            .into_iter()
            .filter(|f| f.columns().iter().any(|c| locks.iter().any(|l| l == c)))
            .collect();
        let kinds: Vec<String> = self
            .conn
            .prepare("SELECT kind FROM media WHERE game_id = ?1")?
            .query_map([id], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(Some(ScrapeTarget {
            id,
            system_id,
            platform_ids: platforms
                .split(',')
                .filter(|p| !p.is_empty())
                .map(String::from)
                .collect(),
            rom_dir: PathBuf::from(rom_dir),
            path,
            is_dir,
            name,
            empty,
            locked,
            media: MediaKind::ALL
                .into_iter()
                .filter(|k| kinds.iter().any(|x| x == k.as_str()))
                .collect(),
        }))
    }

    pub fn source_states(&self, id: GameId) -> Result<HashMap<String, SourceState>> {
        let mut stmt = self.conn.prepare(
            "SELECT source, status, last_try, retry_after FROM scrape_state WHERE game_id = ?1",
        )?;
        let rows = stmt.query_map([id], |r| {
            Ok((
                r.get::<_, String>(0)?,
                SourceState {
                    status: r.get(1)?,
                    last_try: r.get(2)?,
                    retry_after: r.get(3)?,
                },
            ))
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn record_source(
        &mut self,
        id: GameId,
        source: &str,
        status: &str,
        matched_by: Option<&str>,
        detail: Option<&str>,
        now: i64,
        retry_after: Option<i64>,
    ) -> Result<()> {
        self.conn.execute(
            "INSERT OR REPLACE INTO scrape_state \
             (game_id, source, status, matched_by, last_try, retry_after, detail) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![id, source, status, matched_by, now, retry_after, detail],
        )?;
        Ok(())
    }

    /// Writes the found fields: only empty ones unless `overwrite`, never locked ones, only
    /// those in `allowed`. Each written field is queued for ES-DE. Returns them.
    pub fn apply_scrape(
        &mut self,
        id: GameId,
        f: &ScrapedFields,
        overwrite: bool,
        allowed: &[ScrapeField],
    ) -> Result<Vec<ScrapeField>> {
        let t = self
            .scrape_target(id)?
            .ok_or(LibraryError::Invalid("not_found"))?;
        let tx = self.conn.transaction()?;
        let mut filled = Vec::new();
        for &field in allowed {
            if t.locked.contains(&field)
                || !f.has(field)
                || (!overwrite && !t.empty.contains(&field))
            {
                continue;
            }
            match field {
                ScrapeField::Name => {
                    let n = f.name.as_deref().unwrap_or_default();
                    tx.execute(
                        "UPDATE games SET name = ?2, sort_name = ?3 WHERE id = ?1",
                        params![id, n, crate::sort_name(n)],
                    )?;
                }
                ScrapeField::Players => {
                    let (min, max) = f.players.unwrap_or((1, 1));
                    tx.execute(
                        "UPDATE games SET players_min = ?2, players_max = ?3 WHERE id = ?1",
                        params![id, min, max],
                    )?;
                }
                ScrapeField::Rating => {
                    tx.execute(
                        "UPDATE games SET rating = ?2 WHERE id = ?1",
                        params![id, f.rating.map(f64::from)],
                    )?;
                }
                ScrapeField::AgeRating => {
                    tx.execute(
                        "UPDATE games SET age_rating = ?2 WHERE id = ?1",
                        params![id, f.age_rating],
                    )?;
                }
                text => {
                    let value = match text {
                        ScrapeField::Description => &f.description,
                        ScrapeField::ReleaseDate => &f.release_date,
                        ScrapeField::Developer => &f.developer,
                        ScrapeField::Publisher => &f.publisher,
                        _ => &f.genre,
                    };
                    tx.execute(
                        &format!("UPDATE games SET {} = ?2 WHERE id = ?1", text.columns()[0]),
                        params![id, value],
                    )?;
                }
            }
            if let Some(el) = field.esde() {
                queue_meta(&tx, id, el)?;
            }
            filled.push(field);
        }
        let searchable = |f: &ScrapeField| {
            matches!(
                f,
                ScrapeField::Name | ScrapeField::Genre | ScrapeField::Developer | ScrapeField::Publisher
            )
        };
        if filled.iter().any(searchable) {
            refresh_fts(&tx, id)?;
        }
        tx.commit()?;
        Ok(filled)
    }

    pub fn quota(&self, source: &str) -> Result<Option<QuotaRow>> {
        Ok(self
            .conn
            .query_row(
                "SELECT used, max, blocked_until FROM scrape_quota WHERE source = ?1",
                [source],
                |r| {
                    Ok(QuotaRow {
                        used: r.get(0)?,
                        max: r.get(1)?,
                        blocked_until: r.get(2)?,
                    })
                },
            )
            .optional()?)
    }

    pub fn set_quota(
        &mut self,
        source: &str,
        used: u32,
        max: u32,
        blocked_until: Option<i64>,
    ) -> Result<()> {
        self.conn.execute(
            "INSERT INTO scrape_quota (source, used, max, blocked_until) VALUES (?1, ?2, ?3, ?4) \
             ON CONFLICT(source) DO UPDATE SET used = excluded.used, max = excluded.max, \
             blocked_until = excluded.blocked_until",
            params![source, used, max, blocked_until],
        )?;
        Ok(())
    }
}
```

- [ ] **Step 5: Lancer les tests**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-library`
Expected: PASS. `ScrapeField.ts` et `ScrapeScope.ts` apparaissent dans les bindings.

- [ ] **Step 6: Commit**

```bash
export PATH="$HOME/.cargo/bin:$PATH"; cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
git add crates/gu-library ui/src/lib/bindings
git commit -m "feat(library): scraper queue, per-source state, daily quota, results applied around locks"
```

---

### Task 7: Crate `gu-scraper` : types, HTTP, noms, plateformes

**Files:**
- Create: `crates/gu-scraper/Cargo.toml`, `crates/gu-scraper/src/lib.rs`, `crates/gu-scraper/src/http.rs`, `crates/gu-scraper/src/names.rs`, `crates/gu-scraper/src/platforms.rs`

- [ ] **Step 1: Le crate**

`crates/gu-scraper/Cargo.toml` :

```toml
[package]
name = "gu-scraper"
version.workspace = true
edition.workspace = true
license.workspace = true
publish.workspace = true

[dependencies]
gu-core.workspace = true
gu-library.workspace = true
chrono.workspace = true
crc32fast.workspace = true
md-5.workspace = true
quick-xml.workspace = true
regex.workspace = true
reqwest.workspace = true
rusqlite.workspace = true
serde.workspace = true
serde_json.workspace = true
sha1.workspace = true
zip.workspace = true

[dev-dependencies]
tempfile.workspace = true
```

`crates/gu-scraper/src/lib.rs` (les modules `identity`, `titledb`, `screenscraper`, `launchbox`, `libretro`, `engine` s'ajoutent aux tâches suivantes, chacun quand il existe) :

```rust
//! Scraper (spec §9): identifies a game, asks ScreenScraper, the LaunchBox base and libretro
//! thumbnails, and merges what they know. Writing into the library is `gu-library`'s job.

pub mod http;
pub mod names;
pub mod platforms;

use gu_core::MediaKind;
pub use gu_library::{ScrapeField, ScrapedFields};

/// What identifies a game for the sources.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Identity {
    /// ES-DE system id (`snes`, `pcgames`…).
    pub system: String,
    /// ES-DE platform ids of the system.
    pub platforms: Vec<String>,
    /// Last path component: `Super Metroid (Europe).zip`.
    pub file_name: String,
    /// Without the extension (a folder game keeps its full name).
    pub stem: String,
    /// Name in the library.
    pub name: String,
    pub size: Option<u64>,
    /// Upper-case hexadecimal.
    pub crc32: Option<String>,
    /// Lower-case hexadecimal.
    pub md5: Option<String>,
    pub sha1: Option<String>,
    /// The single file inside a `.zip` (No-Intro name), whose size and sums are given.
    pub inner_name: Option<String>,
    /// Internal id: GameCube/Wii disc id, NDS code, PS2 serial.
    pub serial: Option<String>,
    /// Title found for `serial` (GameTDB, PCSX2).
    pub id_title: Option<String>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum MatchedBy {
    Checksum,
    Id,
    FileName,
    #[default]
    Name,
}

impl MatchedBy {
    pub fn as_str(self) -> &'static str {
        match self {
            MatchedBy::Checksum => "checksum",
            MatchedBy::Id => "id",
            MatchedBy::FileName => "file_name",
            MatchedBy::Name => "name",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MediaRef {
    pub kind: MediaKind,
    pub url: String,
    /// Lower case, without the dot.
    pub ext: String,
}

/// What a source knows about a game.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Found {
    pub fields: ScrapedFields,
    pub media: Vec<MediaRef>,
    pub matched_by: MatchedBy,
}

impl Found {
    /// `fields, cover, video`: for the Scraper screen and `scrape_state.detail`.
    pub fn describe(&self) -> String {
        let mut parts: Vec<&str> = Vec::new();
        if !self.fields.is_empty() {
            parts.push("fields");
        }
        parts.extend(self.media.iter().map(|m| m.kind.as_str()));
        parts.join(", ")
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Lookup {
    Found(Box<Found>),
    NotFound,
    /// The source has nothing for this platform: nothing is recorded.
    Unsupported,
    /// Daily quota used up; `until` when the source says it.
    Quota { until: Option<i64> },
    /// Network, credentials, closed service…: nothing is recorded.
    Unavailable(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Prefs {
    /// `fr`, `eu`, `us`, `wor`, `jp`, in order of preference.
    pub regions: Vec<String>,
    /// `fr`, `en`…
    pub languages: Vec<String>,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            regions: ["fr", "eu", "us", "wor", "jp"].map(String::from).to_vec(),
            languages: ["fr", "en"].map(String::from).to_vec(),
        }
    }
}

pub trait Source: Send {
    /// `screenscraper`, `launchbox`, `libretro`.
    fn id(&self) -> &'static str;
    fn lookup(&mut self, game: &Identity, prefs: &Prefs) -> Lookup;
    /// `(used, max)` of the day, for sources with a quota.
    fn quota(&self) -> Option<(u32, u32)> {
        None
    }
}

/// Extension of a media URL, `png` when it cannot be told.
pub fn url_ext(url: &str) -> String {
    let path = url.split(['?', '#']).next().unwrap_or(url);
    let last = path.rsplit('/').next().unwrap_or(path);
    match last.rfind('.') {
        Some(i) if last.len() - i <= 5 && i + 1 < last.len() => last[i + 1..].to_lowercase(),
        _ => "png".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extensions_and_descriptions() {
        assert_eq!(url_ext("https://x/a/Box%20-%20Front.JPG"), "jpg");
        assert_eq!(url_ext("https://x/media.php?media=box-2D"), "png");
        let f = Found {
            fields: ScrapedFields {
                genre: Some("RPG".into()),
                ..ScrapedFields::default()
            },
            media: vec![MediaRef {
                kind: MediaKind::Cover,
                url: "u".into(),
                ext: "png".into(),
            }],
            matched_by: MatchedBy::Checksum,
        };
        assert_eq!(f.describe(), "fields, cover");
        assert_eq!(MatchedBy::FileName.as_str(), "file_name");
    }
}
```

- [ ] **Step 2: HTTP**

`crates/gu-scraper/src/http.rs` :

```rust
//! HTTP behind a trait: the sources never touch the network in tests (`FakeHttp`).
//! URLs are never logged: ScreenScraper's carry passwords.

use std::path::Path;
use std::sync::Mutex;
use std::time::Duration;

/// Cached lists and bases are refreshed after this long.
pub const MONTH: Duration = Duration::from_secs(30 * 86_400);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Response {
    pub status: u16,
    pub body: Vec<u8>,
}

pub trait Http: Send + Sync {
    fn get(&self, url: &str) -> Result<Response, String>;

    /// A large file straight to disk (LaunchBox base). Returns the HTTP status.
    fn download(&self, url: &str, dest: &Path) -> Result<u16, String> {
        let r = self.get(url)?;
        if r.status == 200 {
            std::fs::write(dest, &r.body).map_err(|e| e.to_string())?;
        }
        Ok(r.status)
    }
}

pub struct ReqwestHttp {
    client: reqwest::blocking::Client,
}

impl ReqwestHttp {
    pub fn new() -> Result<Self, String> {
        let client = reqwest::blocking::Client::builder()
            .user_agent(concat!("GameUnite/", env!("CARGO_PKG_VERSION")))
            .connect_timeout(Duration::from_secs(20))
            .timeout(Duration::from_secs(900))
            .build()
            .map_err(|e| e.without_url().to_string())?;
        Ok(Self { client })
    }
}

impl Http for ReqwestHttp {
    fn get(&self, url: &str) -> Result<Response, String> {
        let r = self
            .client
            .get(url)
            .send()
            .map_err(|e| e.without_url().to_string())?;
        let status = r.status().as_u16();
        let body = r.bytes().map_err(|e| e.without_url().to_string())?.to_vec();
        Ok(Response { status, body })
    }

    fn download(&self, url: &str, dest: &Path) -> Result<u16, String> {
        let mut r = self
            .client
            .get(url)
            .send()
            .map_err(|e| e.without_url().to_string())?;
        let status = r.status().as_u16();
        if status == 200 {
            let tmp = dest.with_extension("part");
            let mut f = std::fs::File::create(&tmp).map_err(|e| e.to_string())?;
            r.copy_to(&mut f).map_err(|e| e.without_url().to_string())?;
            drop(f);
            std::fs::rename(&tmp, dest).map_err(|e| e.to_string())?;
        }
        Ok(status)
    }
}

/// Test double: answers by part of URL (the route added last wins), 404 otherwise.
#[derive(Default)]
pub struct FakeHttp {
    routes: Mutex<Vec<(String, u16, Vec<u8>)>>,
    calls: Mutex<Vec<String>>,
}

impl FakeHttp {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn on(&self, part: &str, status: u16, body: impl Into<Vec<u8>>) -> &Self {
        self.routes
            .lock()
            .unwrap()
            .push((part.to_string(), status, body.into()));
        self
    }

    pub fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }
}

impl Http for FakeHttp {
    fn get(&self, url: &str) -> Result<Response, String> {
        self.calls.lock().unwrap().push(url.to_string());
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
}

/// A list kept in `file` for `max_age`; an old copy is used when the download fails.
pub fn cached(http: &dyn Http, file: &Path, url: &str, max_age: Duration) -> Result<Vec<u8>, String> {
    let fresh = std::fs::metadata(file)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.elapsed().ok())
        .is_some_and(|age| age < max_age);
    if fresh {
        if let Ok(b) = std::fs::read(file) {
            return Ok(b);
        }
    }
    match http.get(url) {
        Ok(r) if r.status == 200 => {
            if let Some(d) = file.parent() {
                let _ = std::fs::create_dir_all(d);
            }
            let _ = std::fs::write(file, &r.body);
            Ok(r.body)
        }
        other => std::fs::read(file).map_err(|_| match other {
            Ok(r) => format!("HTTP {}", r.status),
            Err(e) => e,
        }),
    }
}

/// Percent-encoding of a query value or a path segment.
pub fn enc(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fake_routes_and_cache() {
        let http = FakeHttp::new();
        http.on("a.txt", 200, "one");
        let tmp = tempfile::tempdir().unwrap();
        let f = tmp.path().join("c/a.txt");
        assert_eq!(cached(&http, &f, "https://x/a.txt", MONTH).unwrap(), b"one");
        http.on("a.txt", 500, "");
        assert_eq!(cached(&http, &f, "https://x/a.txt", MONTH).unwrap(), b"one", "fresh copy");
        assert_eq!(
            cached(&http, &f, "https://x/a.txt", Duration::ZERO).unwrap(),
            b"one",
            "old copy when the download fails"
        );
        assert!(cached(&http, &tmp.path().join("none"), "https://x/b", MONTH).is_err());
        assert_eq!(http.calls().len(), 3);
        assert_eq!(enc("Zelda & co/é"), "Zelda%20%26%20co%2F%C3%A9");
    }
}
```

- [ ] **Step 3: Noms**

`crates/gu-scraper/src/names.rs` :

```rust
//! Comparable titles (No-Intro names, LaunchBox names, typed names) and region preferences.

/// Lower case, Latin accents removed.
pub fn fold(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars().flat_map(char::to_lowercase) {
        match c {
            'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => out.push('a'),
            'ç' => out.push('c'),
            'è' | 'é' | 'ê' | 'ë' => out.push('e'),
            'ì' | 'í' | 'î' | 'ï' => out.push('i'),
            'ñ' => out.push('n'),
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' => out.push('o'),
            'ù' | 'ú' | 'û' | 'ü' => out.push('u'),
            'ý' | 'ÿ' => out.push('y'),
            'œ' => out.push_str("oe"),
            'æ' => out.push_str("ae"),
            'ß' => out.push_str("ss"),
            _ => out.push(c),
        }
    }
    out
}

/// `Legend of Zelda, The - A Link to the Past (USA)` and `The Legend of Zelda: A Link to the
/// Past` give the same key: tags cut, accents folded, `&` = `and`, leading article put back.
pub fn title_key(name: &str) -> String {
    let base = name.split(['(', '[']).next().unwrap_or(name);
    let t = fold(base).replace('&', " and ").replace('_', " ");
    let t = move_article(&t);
    t.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn move_article(t: &str) -> String {
    for art in ["the", "a", "an", "le", "la", "les", "l'"] {
        let pat = format!(", {art}");
        if let Some(i) = t.find(&pat) {
            let after = &t[i + pat.len()..];
            let rest = after.trim_start();
            if rest.is_empty() || rest.starts_with(['-', ':']) {
                return format!("{art} {}{after}", &t[..i]);
            }
        }
    }
    t.to_string()
}

/// Words inside `(…)` and `[…]`: `USA`, `En`, `Fr`, `Rev 1`…
pub fn tags(name: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut depth = 0;
    let mut cur = String::new();
    for c in name.chars() {
        match c {
            '(' | '[' => {
                depth += 1;
                cur.clear();
            }
            ')' | ']' if depth > 0 => {
                depth -= 1;
                out.extend(
                    cur.split(',')
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty()),
                );
                cur.clear();
            }
            _ if depth > 0 => cur.push(c),
            _ => {}
        }
    }
    out
}

/// No-Intro region words of a preference code.
pub fn region_words(code: &str) -> &'static [&'static str] {
    match code {
        "fr" => &["France"],
        "eu" => &["Europe"],
        "us" => &["USA"],
        "wor" => &["World"],
        "jp" => &["Japan"],
        _ => &[],
    }
}

/// Lower is better: rank of the first preferred region in the tags of `name`.
pub fn region_rank(name: &str, regions: &[String]) -> usize {
    let t = tags(name);
    regions
        .iter()
        .position(|r| region_words(r).iter().any(|w| t.iter().any(|x| x == w)))
        .unwrap_or(regions.len())
}

/// libretro thumbnail names replace `` &*/:`<>?\|" `` with `_`.
pub fn libretro_safe(name: &str) -> String {
    name.chars()
        .map(|c| if "&*/:`<>?\\|\"".contains(c) { '_' } else { c })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles_compare() {
        assert_eq!(
            title_key("Legend of Zelda, The - A Link to the Past (USA)"),
            "the legend of zelda a link to the past"
        );
        assert_eq!(
            title_key("The Legend of Zelda: A Link to the Past"),
            "the legend of zelda a link to the past"
        );
        assert_eq!(title_key("Pokémon - Version Émeraude (France)"), "pokemon version emeraude");
        assert_eq!(title_key("Mario & Luigi [!]"), "mario and luigi");
        assert_eq!(title_key("Final_Fantasy"), "final fantasy");
    }

    #[test]
    fn tags_and_regions() {
        assert_eq!(
            tags("Zelda (Europe) (En,Fr,De) [!]"),
            vec!["Europe", "En", "Fr", "De", "!"]
        );
        let regions: Vec<String> = ["fr", "eu", "us"].map(String::from).to_vec();
        assert_eq!(region_rank("X (Europe)", &regions), 1);
        assert_eq!(region_rank("X (USA, Europe)", &regions), 1);
        assert_eq!(region_rank("X (Japan)", &regions), 3);
        assert_eq!(libretro_safe("Q*bert: Rev?"), "Q_bert_ Rev_");
    }
}
```

- [ ] **Step 4: Plateformes**

`crates/gu-scraper/src/platforms.rs` :

```rust
//! ES-DE platform → ScreenScraper system id, LaunchBox platforms, libretro thumbnail folders.
//! The ScreenScraper ids are checked by hand against `systemesListe.php` (jalon-4.md).

pub struct Platform {
    pub id: &'static str,
    /// 0: none.
    pub screenscraper: u32,
    pub launchbox: &'static [&'static str],
    pub libretro: &'static [&'static str],
}

const fn p(
    id: &'static str,
    screenscraper: u32,
    launchbox: &'static [&'static str],
    libretro: &'static [&'static str],
) -> Platform {
    Platform { id, screenscraper, launchbox, libretro }
}

const MAME: &[&str] = &["MAME", "FBNeo - Arcade Games"];
const ARCADE: &[&str] = &["Arcade"];
const NES: &[&str] = &["Nintendo - Nintendo Entertainment System"];
const SNES: &[&str] = &["Nintendo - Super Nintendo Entertainment System"];
const MD: &[&str] = &["Sega - Mega Drive - Genesis"];
const MCD: &[&str] = &["Sega - Mega-CD - Sega CD"];
const PCE: &[&str] = &["NEC - PC Engine - TurboGrafx 16"];
const PCECD: &[&str] = &["NEC - PC Engine CD - TurboGrafx-CD"];

pub const PLATFORMS: &[Platform] = &[
    p("arcade", 75, ARCADE, MAME),
    p("mame", 75, ARCADE, MAME),
    p("fbneo", 75, ARCADE, &["FBNeo - Arcade Games", "MAME"]),
    p("cps1", 6, ARCADE, MAME),
    p("cps2", 7, ARCADE, MAME),
    p("cps3", 8, ARCADE, MAME),
    p("neogeo", 142, &["SNK Neo Geo AES", "Arcade"], &["SNK - Neo Geo", "MAME", "FBNeo - Arcade Games"]),
    p("naomi", 56, &["Sega Naomi"], &["Sega - Naomi"]),
    p("nes", 3, &["Nintendo Entertainment System"], NES),
    p("famicom", 3, &["Nintendo Entertainment System"], NES),
    p("fds", 106, &["Nintendo Famicom Disk System"], &["Nintendo - Family Computer Disk System"]),
    p("snes", 4, &["Super Nintendo Entertainment System"], SNES),
    p("sfc", 4, &["Super Nintendo Entertainment System"], SNES),
    p("satellaview", 107, &["Nintendo Satellaview"], &["Nintendo - Satellaview"]),
    p("n64", 14, &["Nintendo 64"], &["Nintendo - Nintendo 64"]),
    p("gc", 13, &["Nintendo GameCube"], &["Nintendo - GameCube"]),
    p("wii", 16, &["Nintendo Wii"], &["Nintendo - Wii"]),
    p("wiiu", 18, &["Nintendo Wii U"], &["Nintendo - Wii U"]),
    p("switch", 225, &["Nintendo Switch"], &[]),
    p("gb", 9, &["Nintendo Game Boy"], &["Nintendo - Game Boy"]),
    p("gbc", 10, &["Nintendo Game Boy Color"], &["Nintendo - Game Boy Color"]),
    p("gba", 12, &["Nintendo Game Boy Advance"], &["Nintendo - Game Boy Advance"]),
    p("nds", 15, &["Nintendo DS"], &["Nintendo - Nintendo DS"]),
    p("n3ds", 17, &["Nintendo 3DS"], &["Nintendo - Nintendo 3DS"]),
    p("virtualboy", 11, &["Nintendo Virtual Boy"], &["Nintendo - Virtual Boy"]),
    p("pokemini", 211, &["Nintendo Pokemon Mini"], &["Nintendo - Pokemon Mini"]),
    p("mastersystem", 2, &["Sega Master System"], &["Sega - Master System - Mark III"]),
    p("megadrive", 1, &["Sega Genesis"], MD),
    p("genesis", 1, &["Sega Genesis"], MD),
    p("sega32x", 19, &["Sega 32X"], &["Sega - 32X"]),
    p("segacd", 20, &["Sega CD"], MCD),
    p("megacd", 20, &["Sega CD"], MCD),
    p("gamegear", 21, &["Sega Game Gear"], &["Sega - Game Gear"]),
    p("sg-1000", 109, &["Sega SG-1000"], &["Sega - SG-1000"]),
    p("saturn", 22, &["Sega Saturn"], &["Sega - Saturn"]),
    p("dreamcast", 23, &["Sega Dreamcast"], &["Sega - Dreamcast"]),
    p("psx", 57, &["Sony Playstation"], &["Sony - PlayStation"]),
    p("ps2", 58, &["Sony Playstation 2"], &["Sony - PlayStation 2"]),
    p("ps3", 59, &["Sony Playstation 3"], &["Sony - PlayStation 3"]),
    p("ps4", 60, &["Sony Playstation 4"], &[]),
    p("psp", 61, &["Sony PSP"], &["Sony - PlayStation Portable"]),
    p("psvita", 62, &["Sony Playstation Vita"], &["Sony - PlayStation Vita"]),
    p("pcengine", 31, &["NEC TurboGrafx-16"], PCE),
    p("tg16", 31, &["NEC TurboGrafx-16"], PCE),
    p("pcenginecd", 114, &["NEC TurboGrafx-CD"], PCECD),
    p("tg-cd", 114, &["NEC TurboGrafx-CD"], PCECD),
    p("supergrafx", 105, &["PC Engine SuperGrafx"], &["NEC - PC Engine SuperGrafx"]),
    p("neogeocd", 70, &["SNK Neo Geo CD"], &["SNK - Neo Geo CD"]),
    p("ngp", 25, &["SNK Neo Geo Pocket"], &["SNK - Neo Geo Pocket"]),
    p("ngpc", 82, &["SNK Neo Geo Pocket Color"], &["SNK - Neo Geo Pocket Color"]),
    p("wonderswan", 45, &["WonderSwan"], &["Bandai - WonderSwan"]),
    p("wonderswancolor", 46, &["WonderSwan Color"], &["Bandai - WonderSwan Color"]),
    p("atari2600", 26, &["Atari 2600"], &["Atari - 2600"]),
    p("atari5200", 40, &["Atari 5200"], &["Atari - 5200"]),
    p("atari7800", 41, &["Atari 7800"], &["Atari - 7800"]),
    p("atarilynx", 28, &["Atari Lynx"], &["Atari - Lynx"]),
    p("atarijaguar", 27, &["Atari Jaguar"], &["Atari - Jaguar"]),
    p("colecovision", 48, &["ColecoVision"], &["Coleco - ColecoVision"]),
    p("3do", 29, &["3DO Interactive Multiplayer"], &["The 3DO Company - 3DO"]),
    p("xbox", 32, &["Microsoft Xbox"], &["Microsoft - Xbox"]),
    p("xbox360", 33, &["Microsoft Xbox 360"], &["Microsoft - Xbox 360"]),
    p("msx", 113, &["Microsoft MSX"], &["Microsoft - MSX"]),
    p("c64", 66, &["Commodore 64"], &["Commodore - 64"]),
    p("amiga", 64, &["Commodore Amiga"], &["Commodore - Amiga"]),
    p("amstradcpc", 65, &["Amstrad CPC"], &["Amstrad - CPC"]),
    p("pc", 135, &["MS-DOS"], &["DOS"]),
    p("windows", 138, &["Windows"], &[]),
    p("pcgames", 138, &["Windows"], &[]),
];

/// The system id first (`pcgames` is not ES-DE's DOS `pc`), then its platform ids.
pub fn find(system: &str, platforms: &[String]) -> Option<&'static Platform> {
    std::iter::once(system)
        .chain(platforms.iter().map(String::as_str))
        .find_map(|id| PLATFORMS.iter().find(|p| p.id == id))
}

/// Games named by MAME short names (`1942.zip`).
pub fn is_arcade(p: &Platform) -> bool {
    p.launchbox.contains(&"Arcade")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_by_system_then_platform() {
        assert_eq!(find("snesna", &["snes".into()]).unwrap().screenscraper, 4);
        assert_eq!(find("pcgames", &["pc".into()]).unwrap().launchbox, &["Windows"]);
        assert_eq!(find("pc", &["pc".into()]).unwrap().libretro, &["DOS"]);
        assert!(find("nope", &[]).is_none());
        assert!(is_arcade(find("cps2", &[]).unwrap()));
        let mut ids: Vec<&str> = PLATFORMS.iter().map(|p| p.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), PLATFORMS.len(), "no duplicate ids");
    }
}
```

- [ ] **Step 5: Lancer les tests**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-scraper`
Expected: PASS.

- [ ] **Step 6: Commit**

```bash
export PATH="$HOME/.cargo/bin:$PATH"; cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
git add Cargo.lock crates/gu-scraper
git commit -m "feat(scraper): gu-scraper crate, HTTP trait with a fake, comparable titles, platform table"
```

---

### Task 8: Identification d'un jeu (sommes de contrôle, zip, identifiants internes)

**Files:**
- Create: `crates/gu-scraper/src/identity.rs`
- Modify: `crates/gu-scraper/src/lib.rs` (`pub mod identity;`)

- [ ] **Step 1: Écrire les tests qui échouent**

`crates/gu-scraper/src/identity.rs`, module de tests seul pour commencer :

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn rom<'a>(file: &'a Path, rel: &'a str) -> RomRef<'a> {
        RomRef { system: "snes", platforms: &[], file: Some(file), rel_path: rel, is_dir: false, name: "Hello" }
    }

    #[test]
    fn plain_file_sums() {
        let tmp = tempfile::tempdir().unwrap();
        let f = tmp.path().join("Hello (Europe).sfc");
        std::fs::write(&f, "hello").unwrap();
        let id = identify(&rom(&f, "sub/Hello (Europe).sfc"));
        assert_eq!(id.file_name, "Hello (Europe).sfc");
        assert_eq!(id.stem, "Hello (Europe)");
        assert_eq!(id.size, Some(5));
        assert_eq!(id.crc32.as_deref(), Some("3610A686"));
        assert_eq!(id.md5.as_deref(), Some("5d41402abc4b2a76b9719d911017c592"));
        assert_eq!(id.sha1.as_deref(), Some("aaf4c61ddcc5e8a2dabede0f3b482cd9aea9434d"));
        assert_eq!(id.inner_name, None);
    }

    #[test]
    fn single_file_zip_gives_the_inner_rom() {
        let tmp = tempfile::tempdir().unwrap();
        let f = tmp.path().join("Hello.zip");
        let mut z = zip::ZipWriter::new(std::fs::File::create(&f).unwrap());
        z.start_file("Hello (Europe).sfc", zip::write::SimpleFileOptions::default())
            .unwrap();
        z.write_all(b"hello").unwrap();
        z.finish().unwrap();
        let id = identify(&rom(&f, "Hello.zip"));
        assert_eq!(id.inner_name.as_deref(), Some("Hello (Europe).sfc"));
        assert_eq!(id.size, Some(5));
        assert_eq!(id.crc32.as_deref(), Some("3610A686"));
        assert_eq!(id.md5.as_deref(), Some("5d41402abc4b2a76b9719d911017c592"));
    }

    #[test]
    fn disc_ids_and_nds_codes() {
        let tmp = tempfile::tempdir().unwrap();
        let gc = tmp.path().join("melee.iso");
        let mut b = vec![0u8; 0x40];
        b[..6].copy_from_slice(b"GALE01");
        b[0x1C..0x20].copy_from_slice(&[0xC2, 0x33, 0x9F, 0x3D]);
        std::fs::write(&gc, &b).unwrap();
        assert_eq!(identify(&rom(&gc, "melee.iso")).serial.as_deref(), Some("GALE01"));

        let rvz = tmp.path().join("wii.rvz");
        let mut b = vec![0u8; 0x80];
        b[0x58..0x5E].copy_from_slice(b"RZTP01");
        std::fs::write(&rvz, &b).unwrap();
        assert_eq!(identify(&rom(&rvz, "wii.rvz")).serial.as_deref(), Some("RZTP01"));

        let nds = tmp.path().join("p.nds");
        let mut b = vec![0u8; 0x20];
        b[0x0C..0x10].copy_from_slice(b"ADAE");
        std::fs::write(&nds, &b).unwrap();
        assert_eq!(identify(&rom(&nds, "p.nds")).serial.as_deref(), Some("ADAE"));
    }

    /// A tiny ISO 9660 image: PVD at sector 16, root directory at 20, SYSTEM.CNF at 21.
    fn ps2_iso(cnf: &str) -> Vec<u8> {
        let mut img = vec![0u8; 22 * 2048];
        let pvd = 16 * 2048;
        img[pvd] = 1;
        img[pvd + 1..pvd + 6].copy_from_slice(b"CD001");
        img[pvd + 158..pvd + 162].copy_from_slice(&20u32.to_le_bytes());
        img[pvd + 166..pvd + 170].copy_from_slice(&2048u32.to_le_bytes());
        let dir = 20 * 2048;
        let name = b"SYSTEM.CNF;1";
        img[dir] = (33 + name.len()) as u8;
        img[dir + 2..dir + 6].copy_from_slice(&21u32.to_le_bytes());
        img[dir + 10..dir + 14].copy_from_slice(&(cnf.len() as u32).to_le_bytes());
        img[dir + 32] = name.len() as u8;
        img[dir + 33..dir + 33 + name.len()].copy_from_slice(name);
        img[21 * 2048..21 * 2048 + cnf.len()].copy_from_slice(cnf.as_bytes());
        img
    }

    #[test]
    fn ps2_serial_from_system_cnf() {
        let tmp = tempfile::tempdir().unwrap();
        let iso = tmp.path().join("burnout.iso");
        std::fs::write(&iso, ps2_iso("BOOT2 = cdrom0:\\SLES_525.85;1\r\nVER = 1.00\r\n")).unwrap();
        assert_eq!(identify(&rom(&iso, "burnout.iso")).serial.as_deref(), Some("SLES-52585"));
    }

    #[test]
    fn store_games_have_no_file() {
        let id = identify(&RomRef {
            system: "pcgames",
            platforms: &[],
            file: None,
            rel_path: "steam:400",
            is_dir: true,
            name: "Portal",
        });
        assert_eq!((id.stem.as_str(), id.name.as_str(), id.size), ("steam:400", "Portal", None));
    }
}
```

- [ ] **Step 2: Lancer les tests pour les voir échouer**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-scraper identity`
Expected: FAIL à la compilation.

- [ ] **Step 3: Écrire `identity.rs`**

Au-dessus du module de tests :

```rust
//! What identifies a game for the sources: sizes and sums (64 MiB at most; the single file
//! of a `.zip`, like No-Intro), and internal ids read from disc images and cartridges.

use crate::Identity;
use md5::Md5;
use regex::Regex;
use sha1::{Digest, Sha1};
use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::Path;
use std::sync::OnceLock;

/// Larger files are not hashed (disc images): their name and internal id are used.
pub const HASH_LIMIT: u64 = 64 << 20;

pub struct RomRef<'a> {
    pub system: &'a str,
    pub platforms: &'a [String],
    /// The file on disk; `None` for store games.
    pub file: Option<&'a Path>,
    /// Relative to the system folder, `/` separators.
    pub rel_path: &'a str,
    pub is_dir: bool,
    pub name: &'a str,
}

pub fn identify(r: &RomRef) -> Identity {
    let file_name = r.rel_path.rsplit('/').next().unwrap_or(r.rel_path).to_string();
    let stem = match file_name.rfind('.') {
        Some(i) if !r.is_dir && i > 0 => file_name[..i].to_string(),
        _ => file_name.clone(),
    };
    let mut id = Identity {
        system: r.system.to_string(),
        platforms: r.platforms.to_vec(),
        file_name,
        stem,
        name: r.name.to_string(),
        ..Identity::default()
    };
    let Some(path) = r.file.filter(|p| p.is_file()) else {
        return id;
    };
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    id.size = std::fs::metadata(path).ok().map(|m| m.len());
    let zipped = ext == "zip" && zip_single(path, &mut id).unwrap_or(false);
    if !zipped && id.size.is_some_and(|s| s <= HASH_LIMIT) {
        if let Ok(f) = File::open(path) {
            if let Ok((c, m, s)) = digests(&mut BufReader::new(f)) {
                id.crc32 = Some(c);
                id.md5 = Some(m);
                id.sha1 = Some(s);
            }
        }
    }
    id.serial = read_serial(path, &ext);
    id
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn digests(r: &mut impl Read) -> std::io::Result<(String, String, String)> {
    let (mut c, mut m, mut s) = (crc32fast::Hasher::new(), Md5::new(), Sha1::new());
    let mut buf = vec![0u8; 1 << 16];
    loop {
        let n = r.read(&mut buf)?;
        if n == 0 {
            break;
        }
        c.update(&buf[..n]);
        m.update(&buf[..n]);
        s.update(&buf[..n]);
    }
    Ok((format!("{:08X}", c.finalize()), hex(&m.finalize()), hex(&s.finalize())))
}

/// A `.zip` holding one file: its name, size and sums. `false` for other zips.
fn zip_single(path: &Path, id: &mut Identity) -> zip::result::ZipResult<bool> {
    let mut z = zip::ZipArchive::new(BufReader::new(File::open(path)?))?;
    let files: Vec<usize> = (0..z.len())
        .filter(|&i| z.by_index_raw(i).map(|e| e.is_file()).unwrap_or(false))
        .collect();
    let [i] = files[..] else {
        return Ok(false);
    };
    let mut e = z.by_index(i)?;
    id.inner_name = Some(e.name().rsplit('/').next().unwrap_or(e.name()).to_string());
    id.size = Some(e.size());
    id.crc32 = Some(format!("{:08X}", e.crc32()));
    if e.size() <= HASH_LIMIT {
        let (_, m, s) = digests(&mut e)?;
        id.md5 = Some(m);
        id.sha1 = Some(s);
    }
    Ok(true)
}

fn read_at(f: &mut File, pos: u64, n: usize) -> Option<Vec<u8>> {
    f.seek(SeekFrom::Start(pos)).ok()?;
    let mut b = vec![0; n];
    f.read_exact(&mut b).ok()?;
    Some(b)
}

fn ascii_id(b: &[u8]) -> Option<String> {
    b.iter()
        .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
        .then(|| String::from_utf8_lossy(b).into_owned())
}

fn read_serial(path: &Path, ext: &str) -> Option<String> {
    let mut f = File::open(path).ok()?;
    match ext {
        "nds" => ascii_id(&read_at(&mut f, 0x0C, 4)?),
        "gcm" | "iso" | "wbfs" | "rvz" | "wia" => {
            let off = match ext {
                "wbfs" => 0x200,
                "rvz" | "wia" => 0x58,
                _ => 0,
            };
            let head = read_at(&mut f, off, 0x20)?;
            let wii = head[0x18..0x1C] == [0x5D, 0x1C, 0x9E, 0xA3];
            let gc = head[0x1C..0x20] == [0xC2, 0x33, 0x9F, 0x3D];
            if wii || gc || ext != "iso" {
                return ascii_id(&head[..6]);
            }
            iso_serial(&mut f)
        }
        _ => None,
    }
}

fn le32(b: &[u8]) -> u64 {
    u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as u64
}

/// PS2 (or PS1) serial of an ISO 9660 image: `BOOT2` of `SYSTEM.CNF`, else a root file named
/// like a serial (`SLUS_207.76`) → `SLUS-20776`.
fn iso_serial(f: &mut File) -> Option<String> {
    static SERIAL: OnceLock<Regex> = OnceLock::new();
    let re = SERIAL.get_or_init(|| Regex::new(r"(?i)([A-Z]{4})[_-](\d{3})\.(\d{2})").expect("regex"));
    let pvd = read_at(f, 16 * 2048, 2048)?;
    if &pvd[1..6] != b"CD001" {
        return None;
    }
    let lba = le32(&pvd[158..162]);
    let size = le32(&pvd[166..170]).min(65_536) as usize;
    let dir = read_at(f, lba * 2048, size)?;
    let mut texts = Vec::new();
    let mut i = 0;
    while i + 33 < dir.len() {
        let n = dir[i] as usize;
        if n == 0 {
            i = (i / 2048 + 1) * 2048;
            continue;
        }
        let len = dir[i + 32] as usize;
        let name = String::from_utf8_lossy(dir.get(i + 33..i + 33 + len)?).to_uppercase();
        if name.starts_with("SYSTEM.CNF") {
            let at = le32(&dir[i + 2..i + 6]);
            let sz = le32(&dir[i + 10..i + 14]).min(4096) as usize;
            if let Some(cnf) = read_at(f, at * 2048, sz) {
                texts.insert(0, String::from_utf8_lossy(&cnf).into_owned());
            }
        }
        texts.push(name);
        i += n;
    }
    texts.iter().find_map(|t| {
        re.captures(t)
            .map(|c| format!("{}-{}{}", c[1].to_uppercase(), &c[2], &c[3]))
    })
}
```

Ajouter `pub mod identity;` dans `lib.rs`.

- [ ] **Step 4: Lancer les tests**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-scraper`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
export PATH="$HOME/.cargo/bin:$PATH"; cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
git add crates/gu-scraper
git commit -m "feat(scraper): game identity with sums, single-file zips, GameCube/Wii, NDS and PS2 ids"
```

---

### Task 9: Titres des identifiants internes (GameTDB, PCSX2)

**Files:**
- Create: `crates/gu-scraper/src/titledb.rs`
- Modify: `crates/gu-scraper/src/lib.rs` (`pub mod titledb;`)

- [ ] **Step 1: Écrire le test qui échoue**

`crates/gu-scraper/src/titledb.rs`, module de tests seul :

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::FakeHttp;

    #[test]
    fn titles_by_internal_id() {
        let http = Arc::new(FakeHttp::new());
        http.on(
            "wiitdb.txt",
            200,
            "TITLES = https://www.gametdb.com\nGALE01 = Super Smash Bros. Melee\nRZTP01 = Wii Sports Resort\n",
        );
        http.on("dstdb.txt", 200, "TITLES = x\nADAE = Pokemon Diamond\n");
        http.on(
            "GameIndex.yaml",
            200,
            "SLES-52585:\n  name: \"Burnout 3 - Takedown\"\n  region: \"PAL-E\"\nSLUS-20776:\n  name: \"X\"\n",
        );
        let tmp = tempfile::tempdir().unwrap();
        let mut db = TitleDb::new(http.clone(), tmp.path().to_path_buf());
        let id = |s: &str| Identity { serial: Some(s.into()), ..Identity::default() };
        assert_eq!(db.title(&id("GALE01")).as_deref(), Some("Super Smash Bros. Melee"));
        assert_eq!(db.title(&id("ADAE")).as_deref(), Some("Pokemon Diamond"));
        assert_eq!(db.title(&id("SLES-52585")).as_deref(), Some("Burnout 3 - Takedown"));
        assert_eq!(db.title(&id("ZZZZ99")), None);
        assert_eq!(db.title(&Identity::default()), None);
        db.title(&id("RZTP01"));
        assert_eq!(http.calls().len(), 3, "each list downloaded once");
    }
}
```

- [ ] **Step 2: Lancer le test pour le voir échouer**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-scraper titledb`
Expected: FAIL à la compilation.

- [ ] **Step 3: Écrire `titledb.rs`**

Au-dessus du module de tests :

```rust
//! Internal id → title: GameTDB for GameCube/Wii (6 characters) and DS (4), PCSX2's game
//! index for PS2 serials. Lists cached for a month.

use crate::http::{cached, Http, MONTH};
use crate::Identity;
use regex::Regex;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

const LISTS: [(&str, &str, &str); 3] = [
    ("wii", "https://www.gametdb.com/wiitdb.txt?LANG=EN", "wiitdb.txt"),
    ("ds", "https://www.gametdb.com/dstdb.txt?LANG=EN", "dstdb.txt"),
    (
        "ps2",
        "https://raw.githubusercontent.com/PCSX2/pcsx2/master/bin/resources/GameIndex.yaml",
        "pcsx2-gameindex.yaml",
    ),
];

pub struct TitleDb {
    http: Arc<dyn Http>,
    dir: PathBuf,
    maps: HashMap<&'static str, HashMap<String, String>>,
}

impl TitleDb {
    pub fn new(http: Arc<dyn Http>, dir: PathBuf) -> Self {
        Self { http, dir, maps: HashMap::new() }
    }

    pub fn title(&mut self, game: &Identity) -> Option<String> {
        let serial = game.serial.as_deref()?;
        let kind = if serial.contains('-') {
            "ps2"
        } else if serial.len() == 6 {
            "wii"
        } else if serial.len() == 4 {
            "ds"
        } else {
            return None;
        };
        self.map(kind).get(serial).cloned()
    }

    fn map(&mut self, kind: &'static str) -> &HashMap<String, String> {
        if !self.maps.contains_key(kind) {
            let (_, url, file) = LISTS.iter().find(|l| l.0 == kind).expect("known list");
            let text = cached(self.http.as_ref(), &self.dir.join(file), url, MONTH)
                .map(|b| String::from_utf8_lossy(&b).into_owned())
                .unwrap_or_default();
            let map = if kind == "ps2" {
                parse_pcsx2(&text)
            } else {
                parse_gametdb(&text)
            };
            self.maps.insert(kind, map);
        }
        &self.maps[kind]
    }
}

fn parse_gametdb(text: &str) -> HashMap<String, String> {
    text.lines()
        .skip(1)
        .filter_map(|l| l.split_once(" = "))
        .map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))
        .collect()
}

fn parse_pcsx2(text: &str) -> HashMap<String, String> {
    let re = Regex::new(r#"(?m)^([A-Z]{4}-\d{5}):\s*\n\s+name:\s*"([^"]*)""#).expect("regex");
    re.captures_iter(text)
        .map(|c| (c[1].to_string(), c[2].to_string()))
        .collect()
}
```

Ajouter `pub mod titledb;` dans `lib.rs`.

- [ ] **Step 4: Lancer les tests**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-scraper`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
export PATH="$HOME/.cargo/bin:$PATH"; cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
git add crates/gu-scraper
git commit -m "feat(scraper): titles of internal ids from GameTDB and PCSX2's game index"
```

---

### Task 10: Source ScreenScraper

**Files:**
- Create: `crates/gu-scraper/src/screenscraper.rs`
- Create: `crates/gu-scraper/tests/fixtures/ss-jeuinfos.json`
- Modify: `crates/gu-scraper/src/lib.rs` (`pub mod screenscraper;`)

- [ ] **Step 1: La réponse de référence**

`crates/gu-scraper/tests/fixtures/ss-jeuinfos.json` (forme de `jeuInfos.php`, réduite) :

```json
{
  "header": { "success": "true" },
  "response": {
    "ssuser": { "id": "me", "requeststoday": "120", "maxrequestsperday": "20000" },
    "jeu": {
      "id": "3",
      "noms": [
        { "region": "ss", "text": "Super Metroid" },
        { "region": "fr", "text": "Super Metroid (FR)" }
      ],
      "synopsis": [
        { "langue": "en", "text": "The last Metroid is in captivity." },
        { "langue": "fr", "text": "Le dernier Metroid est captif." }
      ],
      "dates": [
        { "region": "us", "text": "1994-04-18" },
        { "region": "eu", "text": "1994-07-28" }
      ],
      "developpeur": { "id": "1", "text": "Nintendo R&D1" },
      "editeur": { "id": "2", "text": "Nintendo" },
      "genres": [
        { "id": "1", "principale": "1", "noms": [ { "langue": "en", "text": "Action" }, { "langue": "fr", "text": "Action" } ] },
        { "id": "2", "noms": [ { "langue": "en", "text": "Platform" }, { "langue": "fr", "text": "Plates-formes" } ] }
      ],
      "joueurs": { "text": "1" },
      "note": { "text": "18" },
      "classifications": [ { "type": "ESRB", "text": "E" }, { "type": "PEGI", "text": "7" } ],
      "rom": { "romcrc": "3610a686" },
      "medias": [
        { "type": "box-2D", "region": "us", "url": "https://neoclone.screenscraper.fr/api2/mediaJeu.php?media=box-2D(us)", "format": "png" },
        { "type": "box-2D", "region": "eu", "url": "https://neoclone.screenscraper.fr/api2/mediaJeu.php?media=box-2D(eu)", "format": "png" },
        { "type": "ss", "region": "wor", "url": "https://neoclone.screenscraper.fr/api2/mediaJeu.php?media=ss", "format": "jpg" },
        { "type": "wheel", "region": "wor", "url": "https://neoclone.screenscraper.fr/api2/mediaJeu.php?media=wheel", "format": "png" },
        { "type": "video-normalized", "url": "https://neoclone.screenscraper.fr/api2/mediaVideoJeu.php?media=video-normalized", "format": "mp4" },
        { "type": "manuel", "region": "eu", "url": "https://neoclone.screenscraper.fr/api2/mediaManuelJeu.php?media=manuel", "format": "pdf" }
      ]
    }
  }
}
```

- [ ] **Step 2: Écrire les tests qui échouent**

`crates/gu-scraper/src/screenscraper.rs`, module de tests seul :

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::FakeHttp;

    const JSON: &str = include_str!("../tests/fixtures/ss-jeuinfos.json");

    fn game() -> Identity {
        Identity {
            system: "snes".into(),
            platforms: vec!["snes".into()],
            file_name: "Super Metroid.zip".into(),
            stem: "Super Metroid".into(),
            name: "Super Metroid".into(),
            size: Some(5),
            crc32: Some("3610A686".into()),
            md5: Some("5d41402abc4b2a76b9719d911017c592".into()),
            inner_name: Some("Super Metroid (Europe) (En,Fr,De).sfc".into()),
            ..Identity::default()
        }
    }

    fn source(http: &Arc<FakeHttp>, user: bool) -> ScreenScraper {
        ScreenScraper::new(
            http.clone(),
            Credentials { id: "dev".into(), password: "devpw".into() },
            user.then(|| Credentials { id: "me".into(), password: "secret pw".into() }),
        )
    }

    #[test]
    fn asks_by_sums_and_reads_everything() {
        let http = Arc::new(FakeHttp::new());
        http.on("jeuInfos.php", 200, JSON);
        let mut ss = source(&http, true);
        let Lookup::Found(f) = ss.lookup(&game(), &Prefs::default()) else { panic!() };
        let url = &http.calls()[0];
        for part in [
            "systemeid=4",
            "crc=3610A686",
            "md5=5d41402abc4b2a76b9719d911017c592",
            "romtaille=5",
            "romnom=Super%20Metroid%20%28Europe%29%20%28En%2CFr%2CDe%29.sfc",
            "ssid=me",
            "sspassword=secret%20pw",
            "output=json",
        ] {
            assert!(url.contains(part), "{part} in {url}");
        }
        assert_eq!(f.matched_by, MatchedBy::Checksum);
        let x = &f.fields;
        assert_eq!(x.name.as_deref(), Some("Super Metroid (FR)"));
        assert_eq!(x.description.as_deref(), Some("Le dernier Metroid est captif."));
        assert_eq!(x.release_date.as_deref(), Some("1994-07-28"), "no French date: Europe");
        assert_eq!(x.developer.as_deref(), Some("Nintendo R&D1"));
        assert_eq!(x.publisher.as_deref(), Some("Nintendo"));
        assert_eq!(x.genre.as_deref(), Some("Action / Plates-formes"));
        assert_eq!(x.players, Some((1, 1)));
        assert_eq!(x.rating, Some(0.9));
        assert_eq!(x.age_rating, Some(7), "PEGI first");
        let kinds: Vec<MediaKind> = f.media.iter().map(|m| m.kind).collect();
        assert_eq!(
            kinds,
            vec![MediaKind::Cover, MediaKind::Screenshot, MediaKind::Marquee, MediaKind::Video, MediaKind::Manual]
        );
        assert!(f.media[0].url.ends_with("box-2D(eu)"), "Europe before USA");
        assert_eq!((f.media[1].ext.as_str(), f.media[3].ext.as_str(), f.media[4].ext.as_str()), ("jpg", "mp4", "pdf"));
        assert_eq!(ss.quota(), Some((120, 20_000)));
    }

    #[test]
    fn answers_without_a_game() {
        let http = Arc::new(FakeHttp::new());
        let mut ss = source(&http, false);
        http.on("jeuInfos.php", 404, "Erreur : Rom/Iso/Dossier non trouvée !");
        assert_eq!(ss.lookup(&game(), &Prefs::default()), Lookup::NotFound);
        assert!(!http.calls()[0].contains("ssid="), "no user account");
        http.on("jeuInfos.php", 430, "Votre quota de scrape est dépassé");
        assert_eq!(ss.lookup(&game(), &Prefs::default()), Lookup::Quota { until: None });
        http.on("jeuInfos.php", 403, "");
        assert!(matches!(ss.lookup(&game(), &Prefs::default()), Lookup::Unavailable(_)));
        http.on("jeuInfos.php", 200, "Erreur de login : Vérifier vos identifiants développeur !");
        assert!(matches!(ss.lookup(&game(), &Prefs::default()), Lookup::Unavailable(_)));
        let unknown = Identity { system: "nope".into(), platforms: vec![], ..game() };
        assert_eq!(ss.lookup(&unknown, &Prefs::default()), Lookup::Unsupported);
    }

    #[test]
    fn stops_before_the_quota_runs_out() {
        let http = Arc::new(FakeHttp::new());
        http.on(
            "jeuInfos.php",
            200,
            JSON.replace("\"requeststoday\": \"120\"", "\"requeststoday\": \"19990\""),
        );
        let mut ss = source(&http, true);
        assert!(matches!(ss.lookup(&game(), &Prefs::default()), Lookup::Found(_)));
        assert_eq!(ss.lookup(&game(), &Prefs::default()), Lookup::Quota { until: None });
        assert_eq!(http.calls().len(), 1, "no request once the margin is reached");
    }

    #[test]
    fn small_parsers() {
        assert_eq!(players("1-4"), Some((1, 4)));
        assert_eq!(players("2"), Some((1, 2)));
        assert_eq!(players("?"), None);
        assert_eq!(date("1994").as_deref(), Some("1994-01-01"));
        assert_eq!(date("1994-07").as_deref(), Some("1994-07-01"));
        assert_eq!(date("1994-07-28").as_deref(), Some("1994-07-28"));
        assert_eq!(date("juillet"), None);
        assert_eq!(esrb_age("E10+"), Some(10));
        assert_eq!(esrb_age("M"), Some(17));
    }
}
```

- [ ] **Step 3: Lancer les tests pour les voir échouer**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-scraper screenscraper`
Expected: FAIL à la compilation.

- [ ] **Step 4: Écrire `screenscraper.rs`**

Au-dessus du module de tests :

```rust
//! ScreenScraper (`api2/jeuInfos.php`): sums, size and file name; every field and media
//! kind. The daily quota comes with each answer.

use crate::http::{enc, Http};
use crate::{platforms, url_ext, Found, Identity, Lookup, MatchedBy, MediaRef, Prefs, ScrapedFields, Source};
use gu_core::MediaKind;
use serde_json::Value;
use std::sync::Arc;

const API: &str = "https://api.screenscraper.fr/api2/jeuInfos.php";
/// Requests kept for the images of a game: below this, the source answers "quota".
pub const MARGIN: u32 = 15;

/// ScreenScraper media types for each kind, best first.
const MEDIA: [(MediaKind, &[&str]); 11] = [
    (MediaKind::Cover, &["box-2D"]),
    (MediaKind::Back, &["box-2D-back"]),
    (MediaKind::Fanart, &["fanart"]),
    (MediaKind::Screenshot, &["ss"]),
    (MediaKind::Titlescreen, &["sstitle"]),
    (MediaKind::Marquee, &["wheel-hd", "wheel"]),
    (MediaKind::Box3d, &["box-3D"]),
    (MediaKind::Physical, &["support-2D"]),
    (MediaKind::Video, &["video-normalized", "video"]),
    (MediaKind::Manual, &["manuel"]),
    (MediaKind::Miximage, &["mixrbv2", "mixrbv1"]),
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Credentials {
    pub id: String,
    pub password: String,
}

pub struct ScreenScraper {
    http: Arc<dyn Http>,
    dev: Credentials,
    user: Option<Credentials>,
    quota: Option<(u32, u32)>,
}

impl ScreenScraper {
    pub fn new(http: Arc<dyn Http>, dev: Credentials, user: Option<Credentials>) -> Self {
        Self { http, dev, user, quota: None }
    }

    fn url(&self, system: u32, g: &Identity) -> String {
        let mut q: Vec<(&str, String)> = vec![
            ("devid", self.dev.id.clone()),
            ("devpassword", self.dev.password.clone()),
            ("softname", format!("GameUnite {}", env!("CARGO_PKG_VERSION"))),
            ("output", "json".into()),
            ("systemeid", system.to_string()),
            ("romtype", "rom".into()),
            ("romnom", g.inner_name.clone().unwrap_or_else(|| g.file_name.clone())),
        ];
        if let Some(u) = &self.user {
            q.push(("ssid", u.id.clone()));
            q.push(("sspassword", u.password.clone()));
        }
        if let Some(s) = g.size {
            q.push(("romtaille", s.to_string()));
        }
        for (k, v) in [("crc", &g.crc32), ("md5", &g.md5), ("sha1", &g.sha1)] {
            if let Some(v) = v {
                q.push((k, v.clone()));
            }
        }
        let query: Vec<String> = q.iter().map(|(k, v)| format!("{k}={}", enc(v))).collect();
        format!("{API}?{}", query.join("&"))
    }
}

fn num(v: &Value) -> Option<u32> {
    v.as_u64()
        .map(|n| n as u32)
        .or_else(|| v.as_str()?.trim().parse().ok())
}

fn text(v: &Value) -> Option<String> {
    v["text"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from)
}

/// Text of the item whose `key` (`region`, `langue`) comes first in `prefs`, then a
/// worldwide one, then the first.
fn pick<'a>(list: &'a Value, key: &str, prefs: &[String]) -> Option<&'a str> {
    let items = list.as_array()?;
    let rank = |i: &Value| {
        let code = i[key].as_str().unwrap_or("wor");
        prefs
            .iter()
            .position(|p| p == code)
            .unwrap_or(if code == "wor" || code == "ss" { prefs.len() } else { prefs.len() + 1 })
    };
    items
        .iter()
        .filter(|i| i["text"].as_str().is_some_and(|t| !t.trim().is_empty()))
        .min_by_key(|i| rank(i))
        .and_then(|i| i["text"].as_str())
}

/// `1`, `1-4`, `2+` → (min, max).
pub fn players(s: &str) -> Option<(u8, u8)> {
    let nums: Vec<u8> = s
        .split(|c: char| !c.is_ascii_digit())
        .filter_map(|n| n.parse().ok())
        .collect();
    match nums.as_slice() {
        [] | [0] => None,
        [n] => Some((1, *n)),
        [a, b, ..] => Some(((*a).min(*b).max(1), (*a).max(*b))),
    }
}

/// `1994`, `1994-07`, `1994-07-28` → `YYYY-MM-DD`.
pub fn date(s: &str) -> Option<String> {
    let s = s.trim();
    let ok = |d: &str| d.chars().all(|c| c.is_ascii_digit() || c == '-');
    match s.len() {
        4 if ok(s) => Some(format!("{s}-01-01")),
        7 if ok(s) => Some(format!("{s}-01")),
        10 if ok(s) => Some(s.to_string()),
        _ => None,
    }
}

/// ESRB letters → minimum age.
pub fn esrb_age(s: &str) -> Option<u8> {
    let s = s.trim().to_uppercase();
    [("EC", 3), ("E10", 10), ("E", 6), ("T", 13), ("M", 17), ("AO", 18)]
        .iter()
        .find(|(k, _)| s.starts_with(k))
        .map(|(_, a)| *a)
}

fn age(list: &Value) -> Option<u8> {
    let items = list.as_array()?;
    let of = |t: &str| {
        items
            .iter()
            .find(|i| i["type"].as_str() == Some(t))
            .and_then(|i| i["text"].as_str())
    };
    of("PEGI")
        .and_then(|p| p.trim().parse().ok())
        .or_else(|| of("ESRB").and_then(esrb_age))
}

fn genres(list: &Value, langs: &[String]) -> Option<String> {
    let mut out: Vec<String> = Vec::new();
    for g in list.as_array()? {
        if let Some(n) = pick(&g["noms"], "langue", langs) {
            let n = n.trim().to_string();
            if !out.contains(&n) {
                out.push(n);
            }
        }
    }
    (!out.is_empty()).then(|| out.into_iter().take(3).collect::<Vec<_>>().join(" / "))
}

fn media(list: &Value, ty: &str, regions: &[String]) -> Option<(String, String)> {
    let items = list.as_array()?;
    let rank = |i: &Value| {
        let code = i["region"].as_str().unwrap_or("wor");
        regions
            .iter()
            .position(|p| p == code)
            .unwrap_or(if code == "wor" || code == "ss" { regions.len() } else { regions.len() + 1 })
    };
    items
        .iter()
        .filter(|i| i["type"].as_str() == Some(ty) && i["url"].as_str().is_some())
        .min_by_key(|i| rank(i))
        .map(|i| {
            let url = i["url"].as_str().unwrap_or_default().to_string();
            let ext = i["format"]
                .as_str()
                .map(str::to_lowercase)
                .unwrap_or_else(|| url_ext(&url));
            (url, ext)
        })
}

/// The `jeu` object of an answer.
pub fn parse_game(jeu: &Value, g: &Identity, prefs: &Prefs) -> Found {
    let fields = ScrapedFields {
        name: pick(&jeu["noms"], "region", &prefs.regions).map(|s| s.trim().to_string()),
        description: pick(&jeu["synopsis"], "langue", &prefs.languages).map(|s| s.trim().to_string()),
        release_date: pick(&jeu["dates"], "region", &prefs.regions).and_then(date),
        developer: text(&jeu["developpeur"]),
        publisher: text(&jeu["editeur"]),
        genre: genres(&jeu["genres"], &prefs.languages),
        players: jeu["joueurs"]["text"].as_str().and_then(players),
        rating: jeu["note"]["text"]
            .as_str()
            .and_then(|n| n.trim().parse::<f32>().ok())
            .map(|n| (n / 20.0).clamp(0.0, 1.0)),
        age_rating: age(&jeu["classifications"]),
    };
    let media = MEDIA
        .iter()
        .filter_map(|(kind, types)| {
            types
                .iter()
                .find_map(|t| media(&jeu["medias"], t, &prefs.regions))
                .map(|(url, ext)| MediaRef { kind: *kind, url, ext })
        })
        .collect();
    let rom = &jeu["rom"];
    let same = |key: &str, ours: &Option<String>| {
        matches!((rom[key].as_str(), ours), (Some(a), Some(b)) if a.eq_ignore_ascii_case(b))
    };
    let matched_by = if same("romcrc", &g.crc32) || same("rommd5", &g.md5) || same("romsha1", &g.sha1) {
        MatchedBy::Checksum
    } else {
        MatchedBy::Name
    };
    Found { fields, media, matched_by }
}

impl Source for ScreenScraper {
    fn id(&self) -> &'static str {
        "screenscraper"
    }

    fn quota(&self) -> Option<(u32, u32)> {
        self.quota
    }

    fn lookup(&mut self, g: &Identity, prefs: &Prefs) -> Lookup {
        let Some(p) = platforms::find(&g.system, &g.platforms).filter(|p| p.screenscraper > 0) else {
            return Lookup::Unsupported;
        };
        if let Some((used, max)) = self.quota {
            if used + MARGIN >= max {
                return Lookup::Quota { until: None };
            }
        }
        let r = match self.http.get(&self.url(p.screenscraper, g)) {
            Ok(r) => r,
            Err(e) => return Lookup::Unavailable(format!("ScreenScraper: {e}")),
        };
        match r.status {
            200 => {}
            404 => return Lookup::NotFound,
            430 => return Lookup::Quota { until: None },
            401 | 403 => return Lookup::Unavailable("ScreenScraper refused the credentials".into()),
            423 => return Lookup::Unavailable("ScreenScraper API closed".into()),
            429 => return Lookup::Unavailable("ScreenScraper: too many requests at once".into()),
            s => return Lookup::Unavailable(format!("ScreenScraper HTTP {s}")),
        }
        let Ok(v) = serde_json::from_slice::<Value>(&r.body) else {
            let t = String::from_utf8_lossy(&r.body).to_string();
            return if t.to_lowercase().contains("non trouv") {
                Lookup::NotFound
            } else {
                Lookup::Unavailable(format!("ScreenScraper: {}", t.chars().take(120).collect::<String>()))
            };
        };
        let resp = &v["response"];
        if let (Some(used), Some(max)) = (
            num(&resp["ssuser"]["requeststoday"]),
            num(&resp["ssuser"]["maxrequestsperday"]),
        ) {
            self.quota = Some((used, max));
        }
        if !resp["jeu"].is_object() {
            return Lookup::NotFound;
        }
        Lookup::Found(Box::new(parse_game(&resp["jeu"], g, prefs)))
    }
}
```

Ajouter `pub mod screenscraper;` dans `lib.rs`.

- [ ] **Step 5: Lancer les tests**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-scraper`
Expected: PASS.

- [ ] **Step 6: Commit**

```bash
export PATH="$HOME/.cargo/bin:$PATH"; cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
git add crates/gu-scraper
git commit -m "feat(scraper): ScreenScraper source with sums, French first, media kinds and daily quota"
```

---

### Task 11: Source LaunchBox (index local de `Metadata.zip`)

**Files:**
- Create: `crates/gu-scraper/src/launchbox.rs`
- Modify: `crates/gu-scraper/src/lib.rs` (`pub mod launchbox;`)

- [ ] **Step 1: Écrire les tests qui échouent**

`crates/gu-scraper/src/launchbox.rs`, module de tests seul :

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::FakeHttp;
    use std::io::Write;

    const METADATA: &str = r#"<?xml version="1.0" standalone="yes"?>
<LaunchBox>
  <Game>
    <Name>Super Metroid</Name>
    <ReleaseDate>1994-04-18T02:00:00+02:00</ReleaseDate>
    <Overview>The last Metroid is in captivity &amp; Samus must save it.</Overview>
    <MaxPlayers>1</MaxPlayers>
    <Platform>Super Nintendo Entertainment System</Platform>
    <Developer>Nintendo R&amp;D1</Developer>
    <Publisher>Nintendo</Publisher>
    <Genres>Action; Platform</Genres>
    <CommunityRating>4.5</CommunityRating>
    <ESRB>E - Everyone</ESRB>
    <DatabaseID>10</DatabaseID>
  </Game>
  <Game>
    <Name>The Legend of Zelda: A Link to the Past</Name>
    <ReleaseYear>1991</ReleaseYear>
    <Platform>Super Nintendo Entertainment System</Platform>
    <DatabaseID>11</DatabaseID>
  </Game>
  <GameAlternateName>
    <AlternateName>Zelda no Densetsu: Kamigami no Triforce</AlternateName>
    <DatabaseID>11</DatabaseID>
    <Region>Japan</Region>
  </GameAlternateName>
  <GameImage>
    <DatabaseID>10</DatabaseID>
    <FileName>us-front.jpg</FileName>
    <Type>Box - Front</Type>
    <Region>North America</Region>
  </GameImage>
  <GameImage>
    <DatabaseID>10</DatabaseID>
    <FileName>fr-front.jpg</FileName>
    <Type>Box - Front</Type>
    <Region>France</Region>
  </GameImage>
  <GameImage>
    <DatabaseID>10</DatabaseID>
    <FileName>logo.png</FileName>
    <Type>Clear Logo</Type>
  </GameImage>
</LaunchBox>"#;

    const FILES: &str = r#"<?xml version="1.0"?>
<Files>
  <File>
    <Platform>Super Nintendo Entertainment System</Platform>
    <FileName>Super Metroid (Europe) (En,Fr,De)</FileName>
    <GameName>Super Metroid</GameName>
  </File>
</Files>"#;

    const MAME: &str = r#"<?xml version="1.0"?>
<Mame><MameFile><FileName>1942</FileName><Name>1942 (Revision B)</Name></MameFile></Mame>"#;

    fn zip_bytes() -> Vec<u8> {
        let mut buf = std::io::Cursor::new(Vec::new());
        {
            let mut z = zip::ZipWriter::new(&mut buf);
            let o = zip::write::SimpleFileOptions::default();
            for (name, text) in [("Metadata.xml", METADATA), ("Files.xml", FILES), ("Mame.xml", MAME)] {
                z.start_file(name, o).unwrap();
                z.write_all(text.as_bytes()).unwrap();
            }
            z.finish().unwrap();
        }
        buf.into_inner()
    }

    fn game(stem: &str) -> Identity {
        Identity {
            system: "snes".into(),
            platforms: vec!["snes".into()],
            file_name: format!("{stem}.zip"),
            stem: stem.into(),
            name: stem.into(),
            ..Identity::default()
        }
    }

    #[test]
    fn builds_the_index_once_and_matches() {
        let http = Arc::new(FakeHttp::new());
        http.on("Metadata.zip", 200, zip_bytes());
        let tmp = tempfile::tempdir().unwrap();
        let mut lb = LaunchBox::new(http.clone(), tmp.path().to_path_buf());

        let Lookup::Found(f) = lb.lookup(&game("Super Metroid (Europe) (En,Fr,De)"), &Prefs::default()) else {
            panic!()
        };
        assert_eq!(f.matched_by, MatchedBy::FileName);
        let x = &f.fields;
        assert_eq!(x.name.as_deref(), Some("Super Metroid"));
        assert_eq!(x.description.as_deref(), Some("The last Metroid is in captivity & Samus must save it."));
        assert_eq!(x.release_date.as_deref(), Some("1994-04-18"));
        assert_eq!(x.developer.as_deref(), Some("Nintendo R&D1"));
        assert_eq!(x.genre.as_deref(), Some("Action / Plates-formes"), "translated");
        assert_eq!(x.players, Some((1, 1)));
        assert_eq!(x.rating, Some(0.9));
        assert_eq!(x.age_rating, Some(6));
        assert_eq!(f.media.len(), 2);
        assert_eq!(f.media[0].kind, MediaKind::Cover);
        assert_eq!(f.media[0].url, "https://images.launchbox-app.com/fr-front.jpg", "France first");
        assert_eq!(f.media[1].kind, MediaKind::Marquee);

        let Lookup::Found(z) = lb.lookup(&game("Zelda no Densetsu - Kamigami no Triforce (Japan)"), &Prefs::default())
        else {
            panic!()
        };
        assert_eq!(z.matched_by, MatchedBy::Name);
        assert_eq!(z.fields.release_date.as_deref(), Some("1991-01-01"));
        assert_eq!(lb.lookup(&game("Nothing Like It"), &Prefs::default()), Lookup::NotFound);

        let mut again = LaunchBox::new(http.clone(), tmp.path().to_path_buf());
        assert!(matches!(again.lookup(&game("Super Metroid"), &Prefs::default()), Lookup::Found(_)));
        assert_eq!(http.calls().len(), 1, "the index is kept");
        assert!(!tmp.path().join("Metadata.zip").exists(), "the archive is removed once indexed");
    }

    #[test]
    fn arcade_names_and_failures() {
        let http = Arc::new(FakeHttp::new());
        let tmp = tempfile::tempdir().unwrap();
        let mut lb = LaunchBox::new(http.clone(), tmp.path().to_path_buf());
        assert!(matches!(lb.lookup(&game("x"), &Prefs::default()), Lookup::Unavailable(_)));
        assert!(matches!(lb.lookup(&game("x"), &Prefs::default()), Lookup::Unavailable(_)));
        assert_eq!(http.calls().len(), 1, "a failed download is not retried in the same run");
        assert_eq!(esrb_age("T - Teen"), Some(13));
    }
}
```

- [ ] **Step 2: Lancer les tests pour les voir échouer**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-scraper launchbox`
Expected: FAIL à la compilation.

- [ ] **Step 3: Écrire `launchbox.rs`**

Au-dessus du module de tests :

```rust
//! LaunchBox games database (`Metadata.zip`, ~110 MB): downloaded into the cache and turned
//! into a SQLite index, rebuilt after a month. Matching by No-Intro file name (`Files.xml`),
//! MAME short name (`Mame.xml`), title from an internal id, then comparable title (alternate
//! names too). Overviews are in English; genres are translated when French comes first.

use crate::http::{Http, MONTH};
use crate::names::title_key;
use crate::platforms::{self, is_arcade};
use crate::{Found, Identity, Lookup, MatchedBy, MediaRef, Prefs, ScrapedFields, Source};
pub use crate::screenscraper::esrb_age;
use gu_core::MediaKind;
use quick_xml::events::Event;
use rusqlite::{params, Connection, OptionalExtension};
use std::collections::HashMap;
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::sync::Arc;

const URL: &str = "https://gamesdb.launchbox-app.com/Metadata.zip";
const IMAGES: &str = "https://images.launchbox-app.com/";
const INDEX_VERSION: i64 = 1;

const IMAGE_TYPES: [(MediaKind, &[&str]); 8] = [
    (MediaKind::Cover, &["Box - Front"]),
    (MediaKind::Back, &["Box - Back"]),
    (MediaKind::Fanart, &["Fanart - Background"]),
    (MediaKind::Screenshot, &["Screenshot - Gameplay"]),
    (MediaKind::Titlescreen, &["Screenshot - Game Title"]),
    (MediaKind::Marquee, &["Clear Logo"]),
    (MediaKind::Box3d, &["Box - 3D"]),
    (MediaKind::Physical, &["Cart - Front", "Disc"]),
];

const GENRES_FR: [(&str, &str); 28] = [
    ("Action", "Action"), ("Adventure", "Aventure"), ("Shooter", "Tir"), ("Platform", "Plates-formes"),
    ("Puzzle", "Réflexion"), ("Role-Playing", "Jeu de rôle"), ("Strategy", "Stratégie"), ("Sports", "Sport"),
    ("Racing", "Course"), ("Education", "Éducatif"), ("Fighting", "Combat"), ("Board Game", "Jeu de société"),
    ("Construction and Management Simulation", "Gestion"), ("Visual Novel", "Visual novel"),
    ("Compilation", "Compilation"), ("Casino", "Casino"), ("Pinball", "Flipper"), ("Horror", "Horreur"),
    ("Life Simulation", "Simulation de vie"), ("Beat 'em Up", "Beat'em up"), ("Music", "Musique"),
    ("Flight Simulator", "Simulation de vol"), ("Quiz", "Quiz"), ("Vehicle Simulation", "Simulation de véhicule"),
    ("Sandbox", "Bac à sable"), ("Party", "Party game"), ("Stealth", "Infiltration"), ("MMO", "MMO"),
];

const SCHEMA: &str = "
PRAGMA journal_mode = OFF;
PRAGMA synchronous = OFF;
CREATE TABLE games (id TEXT PRIMARY KEY, platform TEXT NOT NULL, name TEXT NOT NULL, overview TEXT,
    release_date TEXT, developer TEXT, publisher TEXT, genres TEXT, max_players INTEGER, rating REAL, esrb TEXT);
CREATE TABLE names (platform TEXT NOT NULL, key TEXT NOT NULL, id TEXT NOT NULL);
CREATE TABLE alts (id TEXT NOT NULL, key TEXT NOT NULL);
CREATE TABLE files (platform TEXT NOT NULL, file TEXT NOT NULL, game_name TEXT NOT NULL);
CREATE TABLE mame (file TEXT NOT NULL, name TEXT NOT NULL);
CREATE TABLE images (id TEXT NOT NULL, type TEXT NOT NULL, region TEXT, file TEXT NOT NULL);
";

const FINISH: &str = "
INSERT INTO names (platform, key, id) SELECT g.platform, a.key, a.id FROM alts a JOIN games g ON g.id = a.id;
DROP TABLE alts;
CREATE INDEX names_key ON names(platform, key);
CREATE INDEX files_key ON files(platform, file);
CREATE INDEX mame_file ON mame(file);
CREATE INDEX images_id ON images(id);
";

/// Every child of the root element as `(tag, {field: text})`.
fn records<R: BufRead>(r: R, mut f: impl FnMut(&str, &HashMap<String, String>) -> rusqlite::Result<()>) -> Result<(), String> {
    let mut reader = quick_xml::Reader::from_reader(r);
    reader.config_mut().trim_text(true);
    let mut buf = Vec::new();
    let (mut depth, mut tag, mut field) = (0usize, String::new(), String::new());
    let mut fields: HashMap<String, String> = HashMap::new();
    loop {
        match reader.read_event_into(&mut buf).map_err(|e| e.to_string())? {
            Event::Start(e) => {
                depth += 1;
                let name = String::from_utf8_lossy(e.name().as_ref()).into_owned();
                if depth == 2 {
                    tag = name;
                    fields.clear();
                } else if depth == 3 {
                    field = name;
                }
            }
            Event::Text(t) if depth == 3 => {
                let v = t.unescape().map_err(|e| e.to_string())?;
                fields.entry(field.clone()).or_default().push_str(&v);
            }
            Event::CData(t) if depth == 3 => {
                fields
                    .entry(field.clone())
                    .or_default()
                    .push_str(&String::from_utf8_lossy(&t));
            }
            Event::End(_) => {
                if depth == 2 {
                    f(&tag, &fields).map_err(|e| e.to_string())?;
                }
                depth = depth.saturating_sub(1);
            }
            Event::Eof => break,
            _ => {}
        }
        buf.clear();
    }
    Ok(())
}

/// LaunchBox release date (`1994-04-18T02:00:00+02:00`) or year → `YYYY-MM-DD`.
fn lb_date(m: &HashMap<String, String>) -> Option<String> {
    let d = m.get("ReleaseDate").map(String::as_str).unwrap_or_default();
    if d.len() >= 10 && d[..10].chars().all(|c| c.is_ascii_digit() || c == '-') {
        return Some(d[..10].to_string());
    }
    m.get("ReleaseYear")
        .filter(|y| y.len() == 4 && y.chars().all(|c| c.is_ascii_digit()))
        .map(|y| format!("{y}-01-01"))
}

/// Builds the index of a downloaded `Metadata.zip` into `db`.
pub fn build_index(zip: &Path, db: &Path) -> Result<(), String> {
    let mut conn = Connection::open(db).map_err(|e| e.to_string())?;
    conn.execute_batch(SCHEMA).map_err(|e| e.to_string())?;
    let mut z = zip::ZipArchive::new(BufReader::new(File::open(zip).map_err(|e| e.to_string())?))
        .map_err(|e| e.to_string())?;
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    {
        let get = |m: &HashMap<String, String>, k: &str| m.get(k).filter(|v| !v.is_empty()).cloned();
        let mut game = tx.prepare(
            "INSERT OR IGNORE INTO games (id, platform, name, overview, release_date, developer, publisher, \
             genres, max_players, rating, esrb) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        ).map_err(|e| e.to_string())?;
        let mut name = tx.prepare("INSERT INTO names (platform, key, id) VALUES (?1, ?2, ?3)").map_err(|e| e.to_string())?;
        let mut alt = tx.prepare("INSERT INTO alts (id, key) VALUES (?1, ?2)").map_err(|e| e.to_string())?;
        let mut image = tx.prepare("INSERT INTO images (id, type, region, file) VALUES (?1, ?2, ?3, ?4)").map_err(|e| e.to_string())?;
        let wanted: Vec<&str> = IMAGE_TYPES.iter().flat_map(|(_, t)| t.iter().copied()).collect();
        let meta = z.by_name("Metadata.xml").map_err(|e| e.to_string())?;
        records(BufReader::new(meta), |tag, m| {
            match tag {
                "Game" => {
                    let (Some(id), Some(platform), Some(n)) = (get(m, "DatabaseID"), get(m, "Platform"), get(m, "Name")) else {
                        return Ok(());
                    };
                    game.execute(params![
                        id, platform, n, get(m, "Overview"), lb_date(m), get(m, "Developer"), get(m, "Publisher"),
                        get(m, "Genres"), get(m, "MaxPlayers").and_then(|p| p.parse::<i64>().ok()),
                        get(m, "CommunityRating").and_then(|r| r.parse::<f64>().ok()), get(m, "ESRB")
                    ])?;
                    name.execute(params![platform, title_key(&n), id])?;
                }
                "GameAlternateName" => {
                    if let (Some(id), Some(n)) = (get(m, "DatabaseID"), get(m, "AlternateName")) {
                        alt.execute(params![id, title_key(&n)])?;
                    }
                }
                "GameImage" => {
                    if let (Some(id), Some(t), Some(file)) = (get(m, "DatabaseID"), get(m, "Type"), get(m, "FileName")) {
                        if wanted.contains(&t.as_str()) {
                            image.execute(params![id, t, get(m, "Region"), file])?;
                        }
                    }
                }
                _ => {}
            }
            Ok(())
        })?;
    }
    {
        let mut file = tx.prepare("INSERT INTO files (platform, file, game_name) VALUES (?1, ?2, ?3)").map_err(|e| e.to_string())?;
        let files = z.by_name("Files.xml").map_err(|e| e.to_string())?;
        records(BufReader::new(files), |_, m| {
            if let (Some(p), Some(f), Some(g)) = (m.get("Platform"), m.get("FileName"), m.get("GameName")) {
                file.execute(params![p, f.to_lowercase(), g])?;
            }
            Ok(())
        })?;
    }
    if let Ok(mame) = z.by_name("Mame.xml") {
        let mut row = tx.prepare("INSERT INTO mame (file, name) VALUES (?1, ?2)").map_err(|e| e.to_string())?;
        records(BufReader::new(mame), |_, m| {
            if let (Some(f), Some(n)) = (m.get("FileName"), m.get("Name")) {
                row.execute(params![f.to_lowercase(), n])?;
            }
            Ok(())
        })?;
    }
    tx.execute_batch(FINISH).map_err(|e| e.to_string())?;
    tx.pragma_update(None, "user_version", INDEX_VERSION).map_err(|e| e.to_string())?;
    tx.commit().map_err(|e| e.to_string())
}

pub struct LaunchBox {
    http: Arc<dyn Http>,
    dir: PathBuf,
    db: Option<Connection>,
    failed: Option<String>,
}

impl LaunchBox {
    pub fn new(http: Arc<dyn Http>, dir: PathBuf) -> Self {
        Self { http, dir, db: None, failed: None }
    }

    fn index(&mut self) -> Result<&Connection, String> {
        if self.db.is_none() {
            if let Some(e) = &self.failed {
                return Err(e.clone());
            }
            match self.open_or_build() {
                Ok(c) => self.db = Some(c),
                Err(e) => {
                    self.failed = Some(e.clone());
                    return Err(e);
                }
            }
        }
        Ok(self.db.as_ref().expect("opened"))
    }

    fn open_or_build(&self) -> Result<Connection, String> {
        let db = self.dir.join("index.db");
        let open = |p: &Path| Connection::open(p).map_err(|e| e.to_string());
        let fresh = std::fs::metadata(&db)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok())
            .is_some_and(|age| age < MONTH);
        if fresh {
            let c = open(&db)?;
            let v: i64 = c.pragma_query_value(None, "user_version", |r| r.get(0)).map_err(|e| e.to_string())?;
            if v == INDEX_VERSION {
                return Ok(c);
            }
        }
        std::fs::create_dir_all(&self.dir).map_err(|e| e.to_string())?;
        let zip = self.dir.join("Metadata.zip");
        let status = self.http.download(URL, &zip)?;
        if status != 200 {
            return if db.exists() { open(&db) } else { Err(format!("LaunchBox HTTP {status}")) };
        }
        let tmp = self.dir.join("index.db.part");
        let _ = std::fs::remove_file(&tmp);
        build_index(&zip, &tmp)?;
        std::fs::rename(&tmp, &db).map_err(|e| e.to_string())?;
        let _ = std::fs::remove_file(&zip);
        open(&db)
    }
}

/// The game of `(platform, title key)`, the one with an overview first.
fn game_by_key(db: &Connection, platform: &str, key: &str) -> rusqlite::Result<Option<HashMap<&'static str, rusqlite::types::Value>>> {
    db.query_row(
        "SELECT g.id, g.name, g.overview, g.release_date, g.developer, g.publisher, g.genres, \
         g.max_players, g.rating, g.esrb FROM names n JOIN games g ON g.id = n.id \
         WHERE n.platform = ?1 AND n.key = ?2 ORDER BY g.overview IS NULL, length(g.name) LIMIT 1",
        params![platform, key],
        |r| {
            let cols = ["id", "name", "overview", "release_date", "developer", "publisher", "genres", "max_players", "rating", "esrb"];
            let mut m = HashMap::new();
            for (i, c) in cols.into_iter().enumerate() {
                m.insert(c, r.get::<_, rusqlite::types::Value>(i)?);
            }
            Ok(m)
        },
    )
    .optional()
}

fn text(m: &HashMap<&'static str, rusqlite::types::Value>, k: &str) -> Option<String> {
    match m.get(k) {
        Some(rusqlite::types::Value::Text(t)) if !t.trim().is_empty() => Some(t.trim().to_string()),
        _ => None,
    }
}

fn number(m: &HashMap<&'static str, rusqlite::types::Value>, k: &str) -> Option<f64> {
    match m.get(k) {
        Some(rusqlite::types::Value::Integer(i)) => Some(*i as f64),
        Some(rusqlite::types::Value::Real(r)) => Some(*r),
        _ => None,
    }
}

fn region_code(lb: Option<&str>) -> &'static str {
    match lb {
        Some("France") => "fr",
        Some("Europe") | Some("United Kingdom") | Some("Germany") => "eu",
        Some("North America") | Some("United States") => "us",
        Some("Japan") => "jp",
        _ => "wor",
    }
}

impl Source for LaunchBox {
    fn id(&self) -> &'static str {
        "launchbox"
    }

    fn lookup(&mut self, g: &Identity, prefs: &Prefs) -> Lookup {
        let Some(p) = platforms::find(&g.system, &g.platforms).filter(|p| !p.launchbox.is_empty()) else {
            return Lookup::Unsupported;
        };
        let db = match self.index() {
            Ok(d) => d,
            Err(e) => return Lookup::Unavailable(format!("LaunchBox: {e}")),
        };
        let mut stems = vec![g.stem.clone()];
        if let Some(inner) = &g.inner_name {
            let s = inner.rsplit_once('.').map_or(inner.as_str(), |(a, _)| a).to_string();
            if !stems.contains(&s) {
                stems.insert(0, s);
            }
        }
        let mut names: Vec<(String, MatchedBy)> = Vec::new();
        if let Some(t) = &g.id_title {
            names.push((t.clone(), MatchedBy::Id));
        }
        for plat in p.launchbox {
            for s in &stems {
                if let Ok(Some(n)) = db
                    .query_row(
                        "SELECT game_name FROM files WHERE platform = ?1 AND file = ?2",
                        params![plat, s.to_lowercase()],
                        |r| r.get::<_, String>(0),
                    )
                    .optional()
                {
                    names.push((n, MatchedBy::FileName));
                }
            }
        }
        if is_arcade(p) {
            for s in &stems {
                if let Ok(Some(n)) = db
                    .query_row("SELECT name FROM mame WHERE file = ?1", [s.to_lowercase()], |r| r.get::<_, String>(0))
                    .optional()
                {
                    names.push((n, MatchedBy::FileName));
                }
            }
        }
        names.extend(stems.iter().map(|s| (s.clone(), MatchedBy::Name)));
        names.push((g.name.clone(), MatchedBy::Name));
        for (name, by) in names {
            let key = title_key(&name);
            if key.is_empty() {
                continue;
            }
            for plat in p.launchbox {
                let Ok(Some(row)) = game_by_key(db, plat, &key) else {
                    continue;
                };
                return Lookup::Found(Box::new(build(db, &row, by, prefs)));
            }
        }
        Lookup::NotFound
    }
}

fn build(db: &Connection, row: &HashMap<&'static str, rusqlite::types::Value>, by: MatchedBy, prefs: &Prefs) -> Found {
    let french = prefs.languages.first().is_some_and(|l| l == "fr");
    let genre = text(row, "genres").map(|g| {
        g.split(';')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| {
                if french {
                    GENRES_FR.iter().find(|(en, _)| *en == s).map_or(s, |(_, fr)| fr).to_string()
                } else {
                    s.to_string()
                }
            })
            .take(3)
            .collect::<Vec<_>>()
            .join(" / ")
    });
    let fields = ScrapedFields {
        name: text(row, "name"),
        description: text(row, "overview"),
        release_date: text(row, "release_date"),
        developer: text(row, "developer"),
        publisher: text(row, "publisher"),
        genre: genre.filter(|g| !g.is_empty()),
        players: number(row, "max_players").filter(|n| *n >= 1.0).map(|n| (1, n.min(16.0) as u8)),
        rating: number(row, "rating").map(|r| ((r / 5.0) as f32).clamp(0.0, 1.0)),
        age_rating: text(row, "esrb").as_deref().and_then(esrb_age),
    };
    let id = text(row, "id").unwrap_or_default();
    let images: Vec<(String, Option<String>, String)> = db
        .prepare("SELECT type, region, file FROM images WHERE id = ?1")
        .and_then(|mut s| {
            s.query_map([&id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
                .collect::<rusqlite::Result<_>>()
        })
        .unwrap_or_default();
    let rank = |region: &Option<String>| {
        let code = region_code(region.as_deref());
        prefs.regions.iter().position(|p| p == code).unwrap_or(prefs.regions.len())
    };
    let media = IMAGE_TYPES
        .iter()
        .filter_map(|(kind, types)| {
            images
                .iter()
                .filter(|(t, _, _)| types.contains(&t.as_str()))
                .min_by_key(|(_, region, _)| rank(region))
                .map(|(_, _, file)| MediaRef {
                    kind: *kind,
                    url: format!("{IMAGES}{}", file.replace(' ', "%20")),
                    ext: crate::url_ext(file),
                })
        })
        .collect();
    Found { fields, media, matched_by: by }
}
```

(La première attente de `builds_the_index_once_and_matches` sur `Files.xml` cherche le nom de fichier en minuscules : `Super Metroid (Europe) (En,Fr,De)` est rangé en minuscules à l'indexation.)

Ajouter `pub mod launchbox;` dans `lib.rs`.

- [ ] **Step 4: Lancer les tests**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-scraper`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
export PATH="$HOME/.cargo/bin:$PATH"; cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
git add crates/gu-scraper
git commit -m "feat(scraper): LaunchBox source with a local index of Metadata.zip, file names, MAME and alternate names"
```

---

### Task 12: Source libretro (miniatures)

**Files:**
- Create: `crates/gu-scraper/src/libretro.rs`
- Modify: `crates/gu-scraper/src/lib.rs` (`pub mod libretro;`)

- [ ] **Step 1: Écrire les tests qui échouent**

`crates/gu-scraper/src/libretro.rs`, module de tests seul :

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::FakeHttp;

    const BOXARTS: &str = r#"<html><body>
<a href="Super%20Metroid%20%28Japan%2C%20USA%29.png">x</a>
<a href="Super%20Metroid%20%28Europe%29%20%28En%2CFr%2CDe%29.png">x</a>
<a href="Mario%20_%20Luigi%20%28USA%29.png">x</a>
</body></html>"#;

    fn game(stem: &str) -> Identity {
        Identity {
            system: "snes".into(),
            platforms: vec!["snes".into()],
            file_name: format!("{stem}.zip"),
            stem: stem.into(),
            name: stem.into(),
            ..Identity::default()
        }
    }

    #[test]
    fn exact_names_then_titles_in_the_preferred_region() {
        let http = Arc::new(FakeHttp::new());
        http.on("Named_Boxarts/", 200, BOXARTS);
        http.on("Named_Snaps/", 200, "<a href=\"Super%20Metroid%20%28Japan%2C%20USA%29.png\">");
        let tmp = tempfile::tempdir().unwrap();
        let mut lr = Libretro::new(http.clone(), tmp.path().to_path_buf());

        let Lookup::Found(f) = lr.lookup(&game("Super Metroid (France)"), &Prefs::default()) else { panic!() };
        assert_eq!(f.matched_by, MatchedBy::Name);
        assert_eq!(f.media.len(), 2);
        assert_eq!(
            f.media[0].url,
            "https://thumbnails.libretro.com/Nintendo%20-%20Super%20Nintendo%20Entertainment%20System/Named_Boxarts/Super%20Metroid%20%28Europe%29%20%28En%2CFr%2CDe%29.png"
        );
        assert_eq!(f.media[1].kind, MediaKind::Screenshot);

        let Lookup::Found(f) = lr.lookup(&game("Mario & Luigi (USA)"), &Prefs::default()) else { panic!() };
        assert_eq!(f.matched_by, MatchedBy::FileName, "exact libretro name");
        assert_eq!(lr.lookup(&game("Unknown (USA)"), &Prefs::default()), Lookup::NotFound);
        let calls = http.calls().len();
        lr.lookup(&game("Super Metroid (Europe)"), &Prefs::default());
        assert_eq!(http.calls().len(), calls, "index pages are kept");

        let switch = Identity { system: "switch".into(), platforms: vec![], ..game("x") };
        assert_eq!(lr.lookup(&switch, &Prefs::default()), Lookup::Unsupported);
    }

    #[test]
    fn decoding() {
        assert_eq!(decode("A%20%26amp%3B%20B"), "A &amp; B");
        assert_eq!(unescape("A &amp; B &#39;s"), "A & B 's");
    }
}
```

- [ ] **Step 2: Lancer les tests pour les voir échouer**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-scraper libretro`
Expected: FAIL à la compilation.

- [ ] **Step 3: Écrire `libretro.rs`**

Au-dessus du module de tests :

```rust
//! libretro thumbnails (`thumbnails.libretro.com`), named like No-Intro ROMs. Folder index
//! pages are cached for a month; exact name first, then the same title in the preferred region.

use crate::http::{cached, enc, Http, MONTH};
use crate::names::{libretro_safe, region_rank, title_key};
use crate::{platforms, Found, Identity, Lookup, MatchedBy, MediaRef, Prefs, Source};
use gu_core::MediaKind;
use regex::Regex;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

const BASE: &str = "https://thumbnails.libretro.com/";
const TYPES: [(MediaKind, &str); 4] = [
    (MediaKind::Cover, "Named_Boxarts"),
    (MediaKind::Screenshot, "Named_Snaps"),
    (MediaKind::Titlescreen, "Named_Titles"),
    (MediaKind::Marquee, "Named_Logos"),
];

#[derive(Default)]
struct Index {
    names: HashSet<String>,
    by_title: HashMap<String, Vec<String>>,
}

pub struct Libretro {
    http: Arc<dyn Http>,
    dir: PathBuf,
    index: HashMap<(String, &'static str), Index>,
}

/// Percent-decoding of an `href`.
pub fn decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The HTML entities of an index page.
pub fn unescape(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&#39;", "'")
        .replace("&quot;", "\"")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
}

impl Libretro {
    pub fn new(http: Arc<dyn Http>, dir: PathBuf) -> Self {
        Self { http, dir, index: HashMap::new() }
    }

    fn list(&mut self, folder: &str, ty: &'static str) -> &Index {
        let key = (folder.to_string(), ty);
        if !self.index.contains_key(&key) {
            static HREF: OnceLock<Regex> = OnceLock::new();
            let re = HREF.get_or_init(|| Regex::new(r#"href="([^"]+)\.png""#).expect("regex"));
            let url = format!("{BASE}{}/{ty}/", enc(folder));
            let file = self.dir.join(libretro_safe(folder)).join(format!("{ty}.html"));
            let page = cached(self.http.as_ref(), &file, &url, MONTH)
                .map(|b| String::from_utf8_lossy(&b).into_owned())
                .unwrap_or_default();
            let mut idx = Index::default();
            for c in re.captures_iter(&page) {
                let name = unescape(&decode(&c[1]));
                idx.by_title.entry(title_key(&name)).or_default().push(name.clone());
                idx.names.insert(name);
            }
            self.index.insert(key.clone(), idx);
        }
        &self.index[&key]
    }
}

/// Best thumbnail name for the candidates, and how it was matched.
fn choose(idx: &Index, candidates: &[(String, MatchedBy)], regions: &[String]) -> Option<(String, MatchedBy)> {
    for (c, by) in candidates {
        let exact = libretro_safe(c);
        if idx.names.contains(&exact) {
            let by = if *by == MatchedBy::Name { MatchedBy::FileName } else { *by };
            return Some((exact, by));
        }
    }
    for (c, by) in candidates {
        if let Some(list) = idx.by_title.get(&title_key(c)) {
            let best = list
                .iter()
                .min_by_key(|n| (region_rank(n, regions), n.len()))
                .expect("non-empty");
            return Some((best.clone(), *by));
        }
    }
    None
}

impl Source for Libretro {
    fn id(&self) -> &'static str {
        "libretro"
    }

    fn lookup(&mut self, g: &Identity, prefs: &Prefs) -> Lookup {
        let Some(p) = platforms::find(&g.system, &g.platforms).filter(|p| !p.libretro.is_empty()) else {
            return Lookup::Unsupported;
        };
        let mut candidates: Vec<(String, MatchedBy)> = Vec::new();
        if let Some(inner) = &g.inner_name {
            let s = inner.rsplit_once('.').map_or(inner.as_str(), |(a, _)| a);
            candidates.push((s.to_string(), MatchedBy::Name));
        }
        candidates.push((g.stem.clone(), MatchedBy::Name));
        if let Some(t) = &g.id_title {
            candidates.push((t.clone(), MatchedBy::Id));
        }
        candidates.push((g.name.clone(), MatchedBy::Name));
        let mut found = Found::default();
        let mut best: Option<MatchedBy> = None;
        for (kind, ty) in TYPES {
            for folder in p.libretro {
                let idx = self.list(folder, ty);
                if let Some((name, by)) = choose(idx, &candidates, &prefs.regions) {
                    found.media.push(MediaRef {
                        kind,
                        url: format!("{BASE}{}/{ty}/{}.png", enc(folder), enc(&name)),
                        ext: "png".into(),
                    });
                    best = Some(match best {
                        Some(MatchedBy::FileName) => MatchedBy::FileName,
                        _ => by,
                    });
                    break;
                }
            }
        }
        match best {
            None => Lookup::NotFound,
            Some(by) => {
                found.matched_by = by;
                Lookup::Found(Box::new(found))
            }
        }
    }
}
```

Ajouter `pub mod libretro;` dans `lib.rs`.

- [ ] **Step 4: Lancer les tests**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-scraper`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
export PATH="$HOME/.cargo/bin:$PATH"; cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
git add crates/gu-scraper
git commit -m "feat(scraper): libretro thumbnails by exact name, then title in the preferred region"
```

---

### Task 13: Moteur : ordre des sources, fusion, arrêt sur quota

**Files:**
- Create: `crates/gu-scraper/src/engine.rs`
- Modify: `crates/gu-scraper/src/lib.rs` (`pub mod engine;`)

- [ ] **Step 1: Écrire les tests qui échouent**

`crates/gu-scraper/src/engine.rs`, module de tests seul :

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::ScrapedFields;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    struct Stub {
        id: &'static str,
        answer: Lookup,
        calls: Arc<AtomicUsize>,
    }

    impl Source for Stub {
        fn id(&self) -> &'static str {
            self.id
        }
        fn lookup(&mut self, _: &Identity, _: &Prefs) -> Lookup {
            self.calls.fetch_add(1, Ordering::SeqCst);
            self.answer.clone()
        }
    }

    fn found(desc: Option<&str>, genre: Option<&str>, cover: Option<&str>) -> Lookup {
        Lookup::Found(Box::new(Found {
            fields: ScrapedFields {
                description: desc.map(String::from),
                genre: genre.map(String::from),
                ..ScrapedFields::default()
            },
            media: cover
                .map(|u| vec![MediaRef { kind: MediaKind::Cover, url: u.into(), ext: "png".into() }])
                .unwrap_or_default(),
            matched_by: MatchedBy::Checksum,
        }))
    }

    fn engine(answers: Vec<(&'static str, Lookup)>) -> (Engine, Vec<Arc<AtomicUsize>>) {
        let mut counters = Vec::new();
        let sources: Vec<Box<dyn Source>> = answers
            .into_iter()
            .map(|(id, answer)| {
                let calls = Arc::new(AtomicUsize::new(0));
                counters.push(calls.clone());
                Box::new(Stub { id, answer, calls }) as Box<dyn Source>
            })
            .collect();
        (Engine::new(sources, None), counters)
    }

    fn want() -> Want {
        Want {
            fields: vec![ScrapeField::Description, ScrapeField::Genre],
            kinds: vec![MediaKind::Cover],
        }
    }

    #[test]
    fn merges_in_order_and_stops_when_covered() {
        let (mut e, calls) = engine(vec![
            ("a", found(Some("A desc"), None, Some("a.png"))),
            ("b", Lookup::NotFound),
            ("c", found(Some("C desc"), Some("RPG"), Some("c.png"))),
            ("d", found(None, Some("Other"), None)),
        ]);
        let Outcome::Done { found, results } = e.run(&Identity::default(), &Prefs::default(), &want(), &|_| false) else {
            panic!()
        };
        assert_eq!(found.fields.description.as_deref(), Some("A desc"));
        assert_eq!(found.fields.genre.as_deref(), Some("RPG"));
        assert_eq!(found.media[0].url, "a.png", "the first source wins");
        assert_eq!(calls[3].load(Ordering::SeqCst), 0, "nothing left to ask");
        assert_eq!(results[1], ("b", SourceResult::NotFound));
        assert_eq!(results[3], ("d", SourceResult::Skipped));
        assert!(matches!(&results[0].1, SourceResult::Found { detail, .. } if detail == "fields, cover"));
    }

    #[test]
    fn quota_stops_everything_and_skips_are_respected() {
        let (mut e, calls) = engine(vec![
            ("ss", Lookup::Quota { until: Some(99) }),
            ("lb", found(Some("x"), None, None)),
        ]);
        assert_eq!(
            e.run(&Identity::default(), &Prefs::default(), &want(), &|_| false),
            Outcome::Quota { source: "ss", until: Some(99) }
        );
        assert_eq!(calls[1].load(Ordering::SeqCst), 0);
        let Outcome::Done { results, .. } = e.run(&Identity::default(), &Prefs::default(), &want(), &|s| s == "ss") else {
            panic!()
        };
        assert_eq!(results[0], ("ss", SourceResult::Skipped));
        assert_eq!(calls[0].load(Ordering::SeqCst), 1);
    }

    #[test]
    fn unavailable_sources_are_reported_and_passed() {
        let (mut e, _) = engine(vec![
            ("ss", Lookup::Unavailable("no developer credentials".into())),
            ("lb", found(Some("x"), Some("y"), Some("z"))),
        ]);
        let Outcome::Done { found, results } = e.run(&Identity::default(), &Prefs::default(), &want(), &|_| false) else {
            panic!()
        };
        assert_eq!(results[0].1, SourceResult::Error("no developer credentials".into()));
        assert_eq!(found.media.len(), 1);
        assert!(Want::default().is_empty());
    }
}
```

- [ ] **Step 2: Lancer les tests pour les voir échouer**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-scraper engine`
Expected: FAIL à la compilation.

- [ ] **Step 3: Écrire `engine.rs`**

Au-dessus du module de tests :

```rust
//! Sources asked in order, each only for what is still missing; results merged (the first
//! source wins for each field and media kind); a quota stops the whole game (spec §9).

use crate::titledb::TitleDb;
use crate::{Found, Identity, Lookup, MatchedBy, MediaRef, Prefs, ScrapeField, Source};
use gu_core::MediaKind;

/// What a game still lacks.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Want {
    pub fields: Vec<ScrapeField>,
    pub kinds: Vec<MediaKind>,
}

impl Want {
    pub fn is_empty(&self) -> bool {
        self.fields.is_empty() && self.kinds.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum SourceResult {
    Found { matched_by: MatchedBy, detail: String },
    NotFound,
    /// Not asked (nothing left to find, already answered, no data for this platform).
    Skipped,
    Error(String),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    Done {
        found: Found,
        results: Vec<(&'static str, SourceResult)>,
    },
    /// A source ran out of quota: nothing is kept for this game, it is done again later.
    Quota { source: &'static str, until: Option<i64> },
}

pub struct Engine {
    sources: Vec<Box<dyn Source>>,
    titles: Option<TitleDb>,
}

fn covered(f: &Found, w: &Want) -> bool {
    w.fields.iter().all(|x| f.fields.has(*x)) && w.kinds.iter().all(|k| f.media.iter().any(|m| m.kind == *k))
}

impl Engine {
    pub fn new(sources: Vec<Box<dyn Source>>, titles: Option<TitleDb>) -> Self {
        Self { sources, titles }
    }

    pub fn source_ids(&self) -> Vec<&'static str> {
        self.sources.iter().map(|s| s.id()).collect()
    }

    /// `(used, max)` of the first source with a quota.
    pub fn quota(&self) -> Option<(u32, u32)> {
        self.sources.iter().find_map(|s| s.quota())
    }

    /// `skip(source)`: true when that source must not be asked for this game.
    pub fn run(&mut self, game: &Identity, prefs: &Prefs, want: &Want, skip: &dyn Fn(&str) -> bool) -> Outcome {
        let mut game = game.clone();
        if game.id_title.is_none() {
            if let Some(t) = self.titles.as_mut() {
                game.id_title = t.title(&game);
            }
        }
        let mut merged = Found::default();
        let mut results = Vec::new();
        for src in self.sources.iter_mut() {
            let id = src.id();
            if covered(&merged, want) || skip(id) {
                results.push((id, SourceResult::Skipped));
                continue;
            }
            match src.lookup(&game, prefs) {
                Lookup::Found(f) => {
                    results.push((id, SourceResult::Found { matched_by: f.matched_by, detail: f.describe() }));
                    merged.fields.fill_from(&f.fields);
                    for m in f.media {
                        if !merged.media.iter().any(|x: &MediaRef| x.kind == m.kind) {
                            merged.media.push(m);
                        }
                    }
                }
                Lookup::NotFound => results.push((id, SourceResult::NotFound)),
                Lookup::Unsupported => results.push((id, SourceResult::Skipped)),
                Lookup::Quota { until } => return Outcome::Quota { source: id, until },
                Lookup::Unavailable(e) => results.push((id, SourceResult::Error(e))),
            }
        }
        Outcome::Done { found: merged, results }
    }
}
```

Ajouter `pub mod engine;` dans `lib.rs`.

- [ ] **Step 4: Lancer les tests**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-scraper`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
export PATH="$HOME/.cargo/bin:$PATH"; cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
git add crates/gu-scraper
git commit -m "feat(scraper): engine asking sources in order for what is missing, merge, quota stop"
```

---

### Task 14: Réglages, identifiants et exécution d'un travail dans `gu-app`

**Files:**
- Modify: `crates/gu-app/Cargo.toml` (`gu-scraper`, `keyring`)
- Modify: `crates/gu-app/src/settings.rs` (`ScraperSettings`)
- Create: `crates/gu-app/src/credentials.rs`
- Create: `crates/gu-app/src/scrape_run.rs`
- Modify: `crates/gu-app/src/lib.rs` (modules)

- [ ] **Step 1: Dépendances**

Dans `crates/gu-app/Cargo.toml`, `[dependencies]` : `gu-scraper.workspace = true` et `keyring.workspace = true`.

- [ ] **Step 2: Écrire les tests qui échouent**

Dans le module de tests de `crates/gu-app/src/settings.rs` :

```rust
    #[test]
    fn scraper_defaults() {
        use gu_core::MediaKind;
        let s: Settings = serde_json::from_str(r#"{"scraper":{"overwrite":true,"fields":["genre"]}}"#).unwrap();
        assert_eq!(s.scraper.sources, vec!["screenscraper", "launchbox", "libretro"]);
        assert_eq!(s.scraper.regions[0], "fr");
        assert_eq!(s.scraper.languages, vec!["fr", "en"]);
        assert!(s.scraper.media.contains(&MediaKind::Video));
        assert!(!s.scraper.media.contains(&MediaKind::Miximage));
        assert_eq!(s.scraper.fields, vec![gu_library::ScrapeField::Genre]);
        assert!(s.scraper.overwrite && !s.scraper.during_game);
        assert_eq!(s.scraper.retry_days, 30);
    }
```

Créer `crates/gu-app/src/credentials.rs` avec son module de tests :

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn user_and_developer_accounts() {
        let s = MemSecrets::default();
        assert!(user(&s).is_none());
        set_user(&s, " me ", "pa ss").unwrap();
        assert_eq!(user(&s), Some(Credentials { id: "me".into(), password: "pa ss".into() }));
        set_user(&s, "", "").unwrap();
        assert!(user(&s).is_none(), "an empty login forgets the account");
        if option_env!("GU_SS_DEVID").is_none() {
            assert!(dev(&s).is_none());
            set_dev(&s, "dev", "devpw").unwrap();
            assert_eq!(dev(&s).unwrap().id, "dev");
        }
    }
}
```

Créer `crates/gu-app/src/scrape_run.rs` avec son module de tests :

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::credentials::MemSecrets;
    use crate::pipeline::{load_sources, run_import};
    use crate::settings::{PcGamesSettings, Settings};
    use gu_core::AppPaths;
    use gu_scraper::http::FakeHttp;

    const SS: &str = include_str!("../../gu-scraper/tests/fixtures/ss-jeuinfos.json");

    fn copy_dir(from: &Path, to: &Path) {
        std::fs::create_dir_all(to).unwrap();
        for e in std::fs::read_dir(from).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                copy_dir(&p, &to.join(e.file_name()));
            } else {
                std::fs::copy(&p, to.join(e.file_name())).unwrap();
            }
        }
    }

    struct Setup {
        _tmp: tempfile::TempDir,
        ctx: ScrapeCtx,
        lib: Mutex<Library>,
        http: Arc<FakeHttp>,
        engine: Engine,
    }

    fn setup(scraper: ScraperSettings) -> Setup {
        let tmp = tempfile::tempdir().unwrap();
        let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/esde-basic");
        let esde = tmp.path().join("esde");
        copy_dir(&fixture, &esde);
        let settings = Settings {
            esde_data_dir: Some(esde.join("data")),
            esde_install_dir: Some(esde.join("app")),
            pc_games: PcGamesSettings { steam: false, epic: false, ubisoft: false, ..PcGamesSettings::default() },
            ..Settings::default()
        };
        let home = tmp.path().join("home");
        std::fs::create_dir_all(&home).unwrap();
        let paths = AppPaths::portable(tmp.path());
        run_import(&paths, &settings, &home).unwrap();
        let lib = Mutex::new(Library::open(&paths.db_path()).unwrap());
        let http = Arc::new(FakeHttp::new());
        http.on("jeuInfos.php", 200, SS);
        http.on("mediaJeu.php", 200, "png!");
        http.on("mediaVideoJeu.php", 200, "mp4!");
        http.on("mediaManuelJeu.php", 200, "%PDF");
        let secrets = MemSecrets::default();
        crate::credentials::set_dev(&secrets, "dev", "devpw").unwrap();
        let (engine, warnings) = build_engine(&scraper, http.clone(), &paths.scraper_cache_dir(), &secrets);
        assert!(warnings.is_empty(), "{warnings:?}");
        let ctx = ScrapeCtx {
            settings: scraper,
            write_back: true,
            sources: Arc::new(load_sources(&settings, &home)),
            gu_media: paths.media_dir(),
            http: http.clone(),
        };
        Setup { _tmp: tmp, ctx, lib, http, engine }
    }

    fn ss_only() -> ScraperSettings {
        ScraperSettings { sources: vec!["screenscraper".into()], ..ScraperSettings::default() }
    }

    fn id(s: &Setup, path: &str) -> GameId {
        s.lib.lock().unwrap().game_id("snes", path).unwrap().unwrap()
    }

    #[test]
    fn a_game_is_filled_and_its_media_written_for_es_de() {
        let mut s = setup(ss_only());
        let sm = id(&s, "Super Metroid (Europe).zip");
        s.lib.lock().unwrap().enqueue_scrape(&ScrapeScope::System { id: "snes".into() }, false, None, 100).unwrap();
        let mut lines = Vec::new();
        loop {
            match run_next(&s.ctx, &mut s.engine, &s.lib, 100).unwrap() {
                JobResult::Done(l) => lines.push(l),
                JobResult::Empty => break,
                JobResult::Quota { .. } => panic!("no quota"),
            }
        }
        let l = lines.iter().find(|l| l.id == sm).unwrap();
        assert_eq!(l.status, LineStatus::NameOnly, "the fixture zip is empty: no matching sum");
        assert!(l.fields.contains(&ScrapeField::Name) && l.fields.contains(&ScrapeField::Description));
        assert_eq!(l.media, vec![MediaKind::Cover, MediaKind::Screenshot, MediaKind::Marquee, MediaKind::Video, MediaKind::Manual]);
        let root = &s.ctx.sources.media_root;
        let cover = root.join("snes/covers/Super Metroid (Europe).png");
        assert_eq!(std::fs::read(&cover).unwrap(), b"png!");
        assert!(root.join("snes/videos/Super Metroid (Europe).mp4").is_file());
        assert!(root.join("snes/manuals/Super Metroid (Europe).pdf").is_file());
        let lib = s.lib.lock().unwrap();
        assert_eq!(lib.media_path(sm, MediaKind::Cover).unwrap().unwrap(), cover);
        let f = lib.game_fields(sm).unwrap().unwrap();
        assert_eq!(f.name, "Super Metroid (FR)");
        assert_eq!(f.description.as_deref(), Some("Le dernier Metroid est captif."));
        assert_eq!(lib.source_states(sm).unwrap()["screenscraper"].status, "found");
        assert_eq!(lib.quota("screenscraper").unwrap().unwrap().used, 120);
        assert!(lib.esde_dirty().unwrap().games.iter().any(|g| g.id == sm && g.fields.contains(&"meta:desc".to_string())));
        assert!(!s.http.calls().iter().any(|c| c.contains("sspassword")), "no user account here");
    }

    #[test]
    fn quota_stops_the_queue_until_tomorrow() {
        let mut s = setup(ss_only());
        s.http.on("jeuInfos.php", 430, "quota");
        let sm = id(&s, "Super Metroid (Europe).zip");
        s.lib.lock().unwrap().enqueue_scrape(&ScrapeScope::Game { id: sm }, false, None, 100).unwrap();
        let now = 1_800_000_000;
        let JobResult::Quota { until } = run_next(&s.ctx, &mut s.engine, &s.lib, now).unwrap() else { panic!() };
        assert_eq!(until, next_day(now));
        assert!(until > now && until - now <= 86_400 + 3_600);
        assert_eq!(s.lib.lock().unwrap().scrape_queue_len().unwrap(), 1, "the game stays queued");
        assert!(s.lib.lock().unwrap().source_states(sm).unwrap().is_empty(), "nothing marked");
        let calls = s.http.calls().len();
        assert!(matches!(run_next(&s.ctx, &mut s.engine, &s.lib, now + 60).unwrap(), JobResult::Quota { .. }));
        assert_eq!(s.http.calls().len(), calls, "nothing asked while blocked");
    }

    #[test]
    fn complete_games_need_no_request() {
        let mut s = setup(ScraperSettings {
            fields: vec![ScrapeField::Description],
            media: vec![MediaKind::Cover],
            ..ss_only()
        });
        let ar = id(&s, "ActRaiser (France).zip");
        s.lib.lock().unwrap().enqueue_scrape(&ScrapeScope::Game { id: ar }, false, None, 100).unwrap();
        let JobResult::Done(l) = run_next(&s.ctx, &mut s.engine, &s.lib, 100).unwrap() else { panic!() };
        assert_eq!(l.status, LineStatus::Complete);
        assert!(s.http.calls().is_empty());
    }

    #[test]
    fn what_a_job_wants() {
        let s = ScraperSettings::default();
        let t = ScrapeTarget {
            id: 1,
            system_id: "snes".into(),
            platform_ids: vec![],
            rom_dir: PathBuf::new(),
            path: "A.zip".into(),
            is_dir: false,
            name: "A".into(),
            empty: vec![ScrapeField::Description, ScrapeField::Genre],
            locked: vec![ScrapeField::Genre],
            media: vec![MediaKind::Cover],
        };
        let job = |overwrite, kinds| ScrapeJob { game_id: 1, overwrite, forced: false, kinds };
        let w = want(&s, &job(false, None), &t);
        assert_eq!(w.fields, vec![ScrapeField::Description]);
        assert!(!w.kinds.contains(&MediaKind::Cover) && w.kinds.contains(&MediaKind::Video));
        let w = want(&s, &job(true, Some(vec![MediaKind::Cover])), &t);
        assert!(w.fields.is_empty());
        assert_eq!(w.kinds, vec![MediaKind::Cover], "an image job replaces the cover");
        let w = want(&s, &job(true, None), &t);
        assert!(!w.fields.contains(&ScrapeField::Genre), "never a locked field");
        assert!(w.fields.contains(&ScrapeField::Name));
    }
}
```

Dans `crates/gu-app/src/lib.rs` : `pub mod credentials;` et `pub mod scrape_run;`.

- [ ] **Step 3: Lancer les tests pour les voir échouer**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-app scrape && cargo test -p gu-app credentials`
Expected: FAIL à la compilation.

- [ ] **Step 4: Réglages du scraper**

Dans `crates/gu-app/src/settings.rs`, `Settings` gagne `pub scraper: ScraperSettings,` et :

```rust
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ScraperSettings {
    /// `screenscraper`, `launchbox`, `libretro`, asked in this order.
    pub sources: Vec<String>,
    /// `fr`, `eu`, `us`, `wor`, `jp`: names, dates and images.
    pub regions: Vec<String>,
    /// Descriptions and genres.
    pub languages: Vec<String>,
    pub media: Vec<gu_core::MediaKind>,
    pub fields: Vec<gu_library::ScrapeField>,
    /// Replace values already there (never locked ones).
    pub overwrite: bool,
    /// Also work while a game runs.
    pub during_game: bool,
    /// A source that did not find a game is asked again after this many days.
    pub retry_days: u32,
}

impl Default for ScraperSettings {
    fn default() -> Self {
        use gu_core::MediaKind as K;
        Self {
            sources: ["screenscraper", "launchbox", "libretro"].map(String::from).to_vec(),
            regions: ["fr", "eu", "us", "wor", "jp"].map(String::from).to_vec(),
            languages: ["fr", "en"].map(String::from).to_vec(),
            media: vec![K::Cover, K::Screenshot, K::Titlescreen, K::Marquee, K::Fanart, K::Box3d, K::Video, K::Manual],
            fields: gu_library::ScrapeField::ALL.to_vec(),
            overwrite: false,
            during_game: false,
            retry_days: 30,
        }
    }
}
```

- [ ] **Step 5: Identifiants**

Au-dessus du module de tests de `crates/gu-app/src/credentials.rs` :

```rust
//! ScreenScraper accounts in the Windows credential manager (spec §12): never in
//! `settings.json` nor in the log. Entries `GameUnite` / `screenscraper` (the user's account)
//! and `GameUnite` / `screenscraper-dev` (GameUnite's developer account, unless built in).

pub use gu_scraper::screenscraper::Credentials;
use std::collections::HashMap;
use std::sync::Mutex;

pub const SERVICE: &str = "GameUnite";
pub const USER_ENTRY: &str = "screenscraper";
pub const DEV_ENTRY: &str = "screenscraper-dev";

pub trait Secrets: Send + Sync {
    fn get(&self, entry: &str) -> Option<String>;
    fn set(&self, entry: &str, value: &str) -> anyhow::Result<()>;
    fn delete(&self, entry: &str) -> anyhow::Result<()>;
}

/// The Windows credential manager.
pub struct KeyringSecrets;

impl Secrets for KeyringSecrets {
    fn get(&self, entry: &str) -> Option<String> {
        keyring::Entry::new(SERVICE, entry).ok()?.get_password().ok()
    }

    fn set(&self, entry: &str, value: &str) -> anyhow::Result<()> {
        keyring::Entry::new(SERVICE, entry)?.set_password(value)?;
        Ok(())
    }

    fn delete(&self, entry: &str) -> anyhow::Result<()> {
        match keyring::Entry::new(SERVICE, entry)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(e.into()),
        }
    }
}

/// For tests.
#[derive(Default)]
pub struct MemSecrets(Mutex<HashMap<String, String>>);

impl Secrets for MemSecrets {
    fn get(&self, entry: &str) -> Option<String> {
        self.0.lock().unwrap().get(entry).cloned()
    }

    fn set(&self, entry: &str, value: &str) -> anyhow::Result<()> {
        self.0.lock().unwrap().insert(entry.into(), value.into());
        Ok(())
    }

    fn delete(&self, entry: &str) -> anyhow::Result<()> {
        self.0.lock().unwrap().remove(entry);
        Ok(())
    }
}

fn split(v: String) -> Option<Credentials> {
    let (id, password) = v.split_once('\n')?;
    (!id.is_empty()).then(|| Credentials { id: id.into(), password: password.into() })
}

fn store(s: &dyn Secrets, entry: &str, id: &str, password: &str) -> anyhow::Result<()> {
    if id.trim().is_empty() {
        s.delete(entry)
    } else {
        s.set(entry, &format!("{}\n{password}", id.trim()))
    }
}

pub fn user(s: &dyn Secrets) -> Option<Credentials> {
    s.get(USER_ENTRY).and_then(split)
}

/// An empty login forgets the account.
pub fn set_user(s: &dyn Secrets, id: &str, password: &str) -> anyhow::Result<()> {
    store(s, USER_ENTRY, id, password)
}

/// Built in at compile time (`GU_SS_DEVID`, `GU_SS_DEVPASSWORD`), else the credential manager.
pub fn dev(s: &dyn Secrets) -> Option<Credentials> {
    match (option_env!("GU_SS_DEVID"), option_env!("GU_SS_DEVPASSWORD")) {
        (Some(id), Some(pw)) if !id.is_empty() => Some(Credentials { id: id.into(), password: pw.into() }),
        _ => s.get(DEV_ENTRY).and_then(split),
    }
}

pub fn set_dev(s: &dyn Secrets, id: &str, password: &str) -> anyhow::Result<()> {
    store(s, DEV_ENTRY, id, password)
}
```

- [ ] **Step 6: Exécuter un travail**

Au-dessus du module de tests de `crates/gu-app/src/scrape_run.rs` :

```rust
//! One scraper job at a time (spec §9): what the game lacks, its identity, the sources, the
//! media written in ES-DE's layout, the result applied to the library. The library is not
//! locked during network requests.

use crate::credentials::{self, Secrets};
use crate::media_files::{media_root, media_target, store_media};
use crate::pipeline::{Sources, PC_SYSTEM};
use crate::settings::ScraperSettings;
use gu_core::{GameId, MediaKind};
use gu_library::{Library, ScrapeField, ScrapeJob, ScrapeScope, ScrapeTarget};
use gu_scraper::engine::{Engine, Outcome, SourceResult, Want};
use gu_scraper::http::Http;
use gu_scraper::identity::{identify, RomRef};
use gu_scraper::launchbox::LaunchBox;
use gu_scraper::libretro::Libretro;
use gu_scraper::screenscraper::ScreenScraper;
use gu_scraper::titledb::TitleDb;
use gu_scraper::{MatchedBy, Prefs, Source};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use ts_rs::TS;

/// Larger media files are not kept (a broken answer, a huge video).
pub const MAX_MEDIA: usize = 150 << 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum LineStatus {
    /// Found by sums, internal id or file name.
    Found,
    /// Found by the name only: may be the wrong game.
    NameOnly,
    NotFound,
    /// Nothing left to look for.
    Complete,
    Error,
}

/// One game done by the scraper (Scraper screen, command line).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ScrapeLine {
    #[ts(type = "number")]
    pub id: GameId,
    pub name: String,
    pub status: LineStatus,
    pub fields: Vec<ScrapeField>,
    pub media: Vec<MediaKind>,
    /// Best way a source matched it: `checksum`, `id`, `file_name`, `name`.
    pub matched_by: Option<String>,
    /// Sources or files that failed (network, credentials).
    pub errors: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum JobResult {
    Done(ScrapeLine),
    /// Out of quota: nothing is asked before `until`.
    Quota { until: i64 },
    /// The queue is empty.
    Empty,
}

pub struct ScrapeCtx {
    pub settings: ScraperSettings,
    /// ES-DE compatibility (`esde.writeBack`): media go to its `downloaded_media`.
    pub write_back: bool,
    pub sources: Arc<Sources>,
    pub gu_media: PathBuf,
    pub http: Arc<dyn Http>,
}

/// The sources of `settings.sources`, in order; warnings say which were left out and why.
pub fn build_engine(
    settings: &ScraperSettings,
    http: Arc<dyn Http>,
    cache: &Path,
    secrets: &dyn Secrets,
) -> (Engine, Vec<String>) {
    let mut sources: Vec<Box<dyn Source>> = Vec::new();
    let mut warnings = Vec::new();
    for id in &settings.sources {
        match id.as_str() {
            "screenscraper" => match credentials::dev(secrets) {
                Some(dev) => sources.push(Box::new(ScreenScraper::new(http.clone(), dev, credentials::user(secrets)))),
                None => warnings.push("ScreenScraper: no developer credentials (gameunite --scraper-login --dev)".into()),
            },
            "launchbox" => sources.push(Box::new(LaunchBox::new(http.clone(), cache.join("launchbox")))),
            "libretro" => sources.push(Box::new(Libretro::new(http.clone(), cache.join("libretro")))),
            other => warnings.push(format!("unknown scraper source {other}")),
        }
    }
    (Engine::new(sources, Some(TitleDb::new(http, cache.join("titles")))), warnings)
}

/// Fields and media kinds a job asks for a game: missing ones (all with `overwrite`), never
/// locked fields; an image job (`kinds`) asks no field.
pub fn want(s: &ScraperSettings, job: &ScrapeJob, t: &ScrapeTarget) -> Want {
    let fields = if job.kinds.is_some() {
        Vec::new()
    } else {
        s.fields
            .iter()
            .copied()
            .filter(|f| !t.locked.contains(f) && (job.overwrite || t.empty.contains(f)))
            .collect()
    };
    let kinds = job
        .kinds
        .clone()
        .unwrap_or_else(|| s.media.clone())
        .into_iter()
        .filter(|k| job.overwrite || !t.media.contains(k))
        .collect();
    Want { fields, kinds }
}

/// Local midnight after `now`, plus 5 minutes: when ScreenScraper's day starts again.
pub fn next_day(now: i64) -> i64 {
    use chrono::{Local, TimeZone};
    let Some(today) = Local.timestamp_opt(now, 0).single().map(|d| d.date_naive()) else {
        return now + 86_400;
    };
    today
        .succ_opt()
        .and_then(|d| d.and_hms_opt(0, 5, 0))
        .and_then(|d| d.and_local_timezone(Local).earliest())
        .map_or(now + 86_400, |d| d.timestamp())
}

fn locked<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// `all`, `system:<id>`, or a game (`<system>/<file>`, `steam:<appid>`).
pub fn parse_scope(lib: &Library, arg: &str) -> anyhow::Result<ScrapeScope> {
    Ok(match arg.split_once(':') {
        _ if arg == "all" => ScrapeScope::All,
        Some(("system", id)) => ScrapeScope::System { id: id.into() },
        _ => ScrapeScope::Game { id: crate::cli::game_ref(lib, arg)? },
    })
}

/// Does the first job of the queue.
pub fn run_next(ctx: &ScrapeCtx, engine: &mut Engine, lib: &Mutex<Library>, now: i64) -> anyhow::Result<JobResult> {
    let (job, target, states) = loop {
        let mut l = locked(lib);
        if engine.source_ids().contains(&"screenscraper") {
            if let Some(until) = l.quota("screenscraper")?.and_then(|q| q.blocked_until).filter(|b| *b > now) {
                return Ok(JobResult::Quota { until });
            }
        }
        let Some(job) = l.next_scrape_job()? else {
            return Ok(JobResult::Empty);
        };
        match l.scrape_target(job.game_id)? {
            Some(t) => {
                let states = l.source_states(t.id)?;
                break (job, t, states);
            }
            None => l.finish_scrape_job(job.game_id)?,
        }
    };
    let want = want(&ctx.settings, &job, &target);
    let mut line = ScrapeLine {
        id: target.id,
        name: target.name.clone(),
        status: LineStatus::Complete,
        fields: Vec::new(),
        media: Vec::new(),
        matched_by: None,
        errors: Vec::new(),
    };
    if want.is_empty() {
        locked(lib).finish_scrape_job(target.id)?;
        return Ok(JobResult::Done(line));
    }
    let file = (target.system_id != PC_SYSTEM).then(|| target.rom_dir.join(&target.path));
    let identity = identify(&RomRef {
        system: &target.system_id,
        platforms: &target.platform_ids,
        file: file.as_deref(),
        rel_path: &target.path,
        is_dir: target.is_dir,
        name: &target.name,
    });
    let prefs = Prefs {
        regions: ctx.settings.regions.clone(),
        languages: ctx.settings.languages.clone(),
    };
    let fresh = job.forced || job.overwrite;
    let skip = |src: &str| {
        !fresh
            && states.get(src).is_some_and(|s| {
                s.status == "found" || (s.status == "not_found" && s.retry_after.is_some_and(|r| r > now))
            })
    };
    let (found, results) = match engine.run(&identity, &prefs, &want, &skip) {
        Outcome::Quota { until, .. } => {
            let until = until.unwrap_or_else(|| next_day(now));
            let (used, max) = engine.quota().unwrap_or((0, 0));
            locked(lib).set_quota("screenscraper", used, max, Some(until))?;
            return Ok(JobResult::Quota { until });
        }
        Outcome::Done { found, results } => (found, results),
    };
    let root = media_root(&ctx.sources, ctx.write_back, &ctx.gu_media, &target.system_id);
    let mut written = Vec::new();
    for m in found.media.iter().filter(|m| want.kinds.contains(&m.kind)) {
        match ctx.http.get(&m.url) {
            Ok(r) if r.status == 200 && !r.body.is_empty() && r.body.len() <= MAX_MEDIA => {
                let path = media_target(&root, &target.system_id, &target.path, target.is_dir, m.kind, &m.ext);
                match store_media(&path, &r.body) {
                    Ok(()) => written.push((m.kind, path)),
                    Err(e) => line.errors.push(format!("{}: {e}", m.kind.as_str())),
                }
            }
            Ok(r) => line.errors.push(format!("{}: HTTP {}", m.kind.as_str(), r.status)),
            Err(e) => line.errors.push(format!("{}: {e}", m.kind.as_str())),
        }
    }
    let mut l = locked(lib);
    for (kind, path) in &written {
        l.set_media(target.id, *kind, path)?;
    }
    line.media = written.iter().map(|(k, _)| *k).collect();
    line.fields = l.apply_scrape(target.id, &found.fields, job.overwrite, &want.fields)?;
    let retry = now + i64::from(ctx.settings.retry_days) * 86_400;
    let mut matched: Vec<MatchedBy> = Vec::new();
    let mut not_found = false;
    for (src, res) in &results {
        match res {
            SourceResult::Found { matched_by, detail } => {
                l.record_source(target.id, src, "found", Some(matched_by.as_str()), Some(detail), now, None)?;
                matched.push(*matched_by);
            }
            SourceResult::NotFound => {
                l.record_source(target.id, src, "not_found", None, None, now, Some(retry))?;
                not_found = true;
            }
            SourceResult::Error(e) => line.errors.push(format!("{src}: {e}")),
            SourceResult::Skipped => {}
        }
    }
    if let Some((used, max)) = engine.quota() {
        l.set_quota("screenscraper", used, max, None)?;
    }
    l.finish_scrape_job(target.id)?;
    let best = matched.iter().copied().find(|m| *m != MatchedBy::Name).or(matched.first().copied());
    line.matched_by = best.map(|m| m.as_str().to_string());
    line.status = match best {
        Some(MatchedBy::Name) => LineStatus::NameOnly,
        Some(_) => LineStatus::Found,
        None if not_found => LineStatus::NotFound,
        None if line.errors.is_empty() => LineStatus::Complete,
        None => LineStatus::Error,
    };
    Ok(JobResult::Done(line))
}
```

- [ ] **Step 7: Lancer les tests**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test --workspace`
Expected: PASS. `ScrapeLine.ts` et `LineStatus.ts` apparaissent dans les bindings.

- [ ] **Step 8: Commit**

```bash
export PATH="$HOME/.cargo/bin:$PATH"; cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
git add Cargo.lock crates ui/src/lib/bindings
git commit -m "feat(app): scraper settings, credential manager, one job at a time with media in ES-DE layout"
```

---

### Task 15: Ligne de commande du scraper

**Files:**
- Modify: `crates/gu-app/src/cli.rs` (`CliCommand`, `parse_flags`, `run_console`)
- Modify: `crates/gu-app/src/main.rs` (sous-commandes de `gameunite-cli`)

- [ ] **Step 1: Écrire le test qui échoue**

Dans le module de tests de `crates/gu-app/src/cli.rs` (le créer s'il n'existe pas) :

```rust
    #[test]
    fn scraper_flags() {
        let a = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(
            parse_flags(&a(&["--scrape", "system:snes", "--overwrite"])).unwrap(),
            Some(CliCommand::Scrape { scope: "system:snes".into(), overwrite: true })
        );
        assert_eq!(
            parse_flags(&a(&["--scrape", "all"])).unwrap(),
            Some(CliCommand::Scrape { scope: "all".into(), overwrite: false })
        );
        assert_eq!(
            parse_flags(&a(&["--scraper-login", "--dev"])).unwrap(),
            Some(CliCommand::ScraperLogin { dev: true })
        );
        assert!(CliCommand::Scrape { scope: "all".into(), overwrite: false }.is_console());
    }
```

- [ ] **Step 2: Lancer le test pour le voir échouer**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-app scraper_flags`
Expected: FAIL à la compilation.

- [ ] **Step 3: Commandes**

Dans `crates/gu-app/src/cli.rs` :

1. `CliCommand` gagne :

```rust
    /// `all`, `system:<id>` or a game.
    Scrape { scope: String, overwrite: bool },
    /// Reads a login and a password on two lines of the standard input.
    ScraperLogin { dev: bool },
```

2. Dans `parse_flags`, deux variables `let mut overwrite = false; let mut dev = false;` et les cas :

```rust
            "--scrape" => cmd = Some(CliCommand::Scrape { scope: value(&mut it, a)?, overwrite: false }),
            "--overwrite" => overwrite = true,
            "--scraper-login" => cmd = Some(CliCommand::ScraperLogin { dev: false }),
            "--dev" => dev = true,
```

et, après la boucle, avec le réglage de `limit` :

```rust
    match &mut cmd {
        Some(CliCommand::Scrape { overwrite: o, .. }) => *o = overwrite,
        Some(CliCommand::ScraperLogin { dev: d }) => *d = dev,
        _ => {}
    }
```

3. Dans `run_console`, deux cas (les imports : `crate::credentials::{self, KeyringSecrets}`, `crate::scrape_run::{build_engine, parse_scope, run_next, JobResult, LineStatus, ScrapeCtx, ScrapeLine}`, `gu_scraper::http::{Http, ReqwestHttp}`, `std::sync::Arc`) :

```rust
        CliCommand::Scrape { scope, overwrite } => {
            let lib = Mutex::new(Library::open(&paths.db_path())?);
            let now = || chrono::Utc::now().timestamp();
            let scope = parse_scope(&lib.lock().unwrap_or_else(|e| e.into_inner()), scope)?;
            let queued = lib
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .enqueue_scrape(&scope, *overwrite, None, now())?;
            let http: Arc<dyn Http> = Arc::new(ReqwestHttp::new().map_err(|e| anyhow!(e))?);
            let (mut engine, warnings) =
                build_engine(&settings.scraper, http.clone(), &paths.scraper_cache_dir(), &KeyringSecrets);
            for w in warnings {
                println!("warning: {w}");
            }
            println!("{queued} game(s) queued");
            let ctx = ScrapeCtx {
                settings: settings.scraper.clone(),
                write_back: settings.esde.write_back,
                sources: Arc::new(load_sources(settings, home)),
                gu_media: paths.media_dir(),
                http,
            };
            loop {
                match run_next(&ctx, &mut engine, &lib, now())? {
                    JobResult::Done(l) => println!("{}", line_text(&l)),
                    JobResult::Quota { until } => {
                        let at = chrono::DateTime::from_timestamp(until, 0)
                            .map(|d| d.with_timezone(&chrono::Local).format("%d/%m %H:%M").to_string())
                            .unwrap_or_default();
                        return Ok(format!("quota reached: the queue resumes after {at}\n"));
                    }
                    JobResult::Empty => return Ok("done\n".into()),
                }
            }
        }
        CliCommand::ScraperLogin { dev } => {
            let mut login = String::new();
            let mut password = String::new();
            std::io::stdin().read_line(&mut login)?;
            std::io::stdin().read_line(&mut password)?;
            let (login, password) = (login.trim(), password.trim_end_matches(['\r', '\n']));
            if *dev {
                credentials::set_dev(&KeyringSecrets, login, password)?;
            } else {
                credentials::set_user(&KeyringSecrets, login, password)?;
            }
            Ok(if login.is_empty() { "account removed\n" } else { "account saved\n" }.into())
        }
```

et la fonction :

```rust
/// One line of `--scrape` output.
pub fn line_text(l: &ScrapeLine) -> String {
    let mark = match l.status {
        LineStatus::Found => "✓",
        LineStatus::NameOnly => "≈",
        LineStatus::NotFound => "✕",
        LineStatus::Complete => "—",
        LineStatus::Error => "!",
    };
    let fields: Vec<String> = l.fields.iter().map(|f| format!("{f:?}").to_lowercase()).collect();
    let media: Vec<&str> = l.media.iter().map(|m| m.as_str()).collect();
    let mut s = format!("{mark} {}", l.name);
    if !fields.is_empty() {
        s.push_str(&format!(" · {}", fields.join(", ")));
    }
    if !media.is_empty() {
        s.push_str(&format!(" · {}", media.join(", ")));
    }
    if let Some(m) = &l.matched_by {
        s.push_str(&format!(" ({m})"));
    }
    for e in &l.errors {
        s.push_str(&format!("\n    {e}"));
    }
    s
}
```

Ajouter `chrono` aux imports si besoin (`gu-app` en dépend déjà).

- [ ] **Step 4: `gameunite-cli`**

Dans `crates/gu-app/src/main.rs`, `Cmd` gagne :

```rust
    /// Scrape all, system:<id> or <system>/<file>.
    Scrape {
        scope: String,
        #[arg(long)]
        overwrite: bool,
    },
    /// ScreenScraper account: login then password on the standard input.
    ScraperLogin {
        #[arg(long)]
        dev: bool,
    },
```

et le `match` :

```rust
        Cmd::Scrape { scope, overwrite } => console(CliCommand::Scrape { scope, overwrite })?,
        Cmd::ScraperLogin { dev } => console(CliCommand::ScraperLogin { dev })?,
```

- [ ] **Step 5: Lancer les tests**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test --workspace`
Expected: PASS.

- [ ] **Step 6: Commit**

```bash
export PATH="$HOME/.cargo/bin:$PATH"; cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
git add crates/gu-app
git commit -m "feat(app): --scrape and --scraper-login on the command line"
```

---

### Task 16: Application Tauri : fil du scraper, éditions, commandes

**Files:**
- Modify: `src-tauri/Cargo.toml` (`gu-scraper`)
- Create: `src-tauri/src/scraper.rs`
- Modify: `src-tauri/src/state.rs`, `src-tauri/src/commands.rs`, `src-tauri/src/events.rs`, `src-tauri/src/main.rs`, `src-tauri/src/session.rs`

- [ ] **Step 1: Écrire les tests qui échouent**

Dans le module de tests de `src-tauri/src/state.rs` :

```rust
    #[test]
    fn edits_through_the_state_and_their_modes() {
        use gu_library::{EditField, EditValue};
        let (_tmp, s) = state();
        let id = actraiser(&s);
        s.edit_game(id, EditField::Name, EditValue::Text(Some("ActRaiser VF".into()))).unwrap();
        assert_eq!(s.game_fields(id).unwrap().unwrap().locked, vec![EditField::Name]);
        s.reset_field(id, EditField::Name).unwrap();
        s.set_game_hidden(id, true).unwrap();
        assert!(s.game(id).unwrap().is_some(), "a hidden game still has its page");
        assert!(s.search("actraiser", 0, 5).unwrap().is_empty());
        s.set_show_hidden_games(true).unwrap();
        assert!(s.ui_settings().show_hidden_games);
        assert_eq!(s.search("actraiser", 0, 5).unwrap().len(), 1);
        s.update_settings(|x| x.interface.mode = gu_app::settings::UiMode::Kiosk).unwrap();
        let err = s.set_game_hidden(id, false).unwrap_err();
        assert_eq!(format!("{err:#}"), "mode_locked");
        assert!(s.scrape(gu_library::ScrapeScope::All, None, None).is_err());
    }

    #[test]
    fn scraper_through_the_state() {
        use gu_app::credentials::{set_dev, MemSecrets};
        use gu_scraper::http::FakeHttp;
        let (_tmp, mut s) = state();
        let secrets = MemSecrets::default();
        set_dev(&secrets, "dev", "pw").unwrap();
        s.set_secrets(Box::new(secrets));
        let http = Arc::new(FakeHttp::new());
        http.on("jeuInfos.php", 404, "");
        s.set_http(http.clone());
        // Media into GameUnite's folder: the fixture must not be written to.
        s.update_settings(|x| {
            x.esde.write_back = false;
            x.scraper.sources = vec!["screenscraper".into()];
        })
        .unwrap();
        let id = actraiser(&s);
        assert_eq!(s.scrape(gu_library::ScrapeScope::Game { id }, None, None).unwrap(), 1);
        let now = chrono::Utc::now().timestamp();
        assert!(s.scrape_ready(now));
        s.set_scrape_paused(true);
        assert!(!s.scrape_ready(now));
        s.set_scrape_paused(false);
        let JobResult::Done(line) = s.scrape_step(now).unwrap() else { panic!() };
        assert_eq!(line.status, gu_app::scrape_run::LineStatus::NotFound);
        let st = s.scrape_status();
        assert_eq!((st.queued, st.recent.len(), st.has_dev, st.account.is_none()), (0, 1, true, true));
        s.set_scraper_account("me", "pw").unwrap();
        assert_eq!(s.scrape_status().account.as_deref(), Some("me"));
    }
```

- [ ] **Step 2: Lancer les tests pour les voir échouer**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gameunite state::`
Expected: FAIL à la compilation.

- [ ] **Step 3: Événements**

Dans `src-tauri/Cargo.toml`, `[dependencies]` : `gu-scraper.workspace = true`.

Dans `src-tauri/src/events.rs` :

```rust
impl LibraryChanged {
    /// The library changed outside an import (scraper): views reload, no message.
    pub fn refreshed() -> Self {
        Self { ok: true, added: 0, updated: 0, removed: 0, error: None }
    }
}

#[derive(Debug, Clone, Copy, Serialize, TS)]
#[ts(export)]
pub struct QuotaView {
    pub used: u32,
    pub max: u32,
}

/// The scraper, for its screen and the discreet indicator.
#[derive(Debug, Clone, Default, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ScrapeStatus {
    /// A game is being looked up.
    pub running: bool,
    pub paused: bool,
    #[ts(type = "number")]
    pub queued: i64,
    /// Games done since the queue was last empty.
    pub done: u32,
    pub current: Option<String>,
    /// Out of quota until then (Unix seconds).
    #[ts(type = "number | null")]
    pub waiting_until: Option<i64>,
    pub quota: Option<QuotaView>,
    /// Last games done, newest first.
    pub recent: Vec<gu_app::scrape_run::ScrapeLine>,
    pub warnings: Vec<String>,
    /// ScreenScraper login of the user.
    pub account: Option<String>,
    /// GameUnite's developer credentials are there.
    pub has_dev: bool,
    pub overwrite: bool,
    pub sources: Vec<String>,
}
```

`UiSettings` gagne `pub show_hidden_games: bool,`.

- [ ] **Step 4: État**

Dans `src-tauri/src/state.rs` :

1. Imports : `gu_app::credentials::{self as creds, KeyringSecrets, Secrets}`, `gu_app::media_files::{copy_as_cover, media_root}`, `gu_app::scrape_run::{build_engine, run_next, JobResult, ScrapeCtx}`, `gu_library::{EditField, EditValue, GameFields, ScrapeScope}`, `gu_scraper::engine::Engine`, `gu_scraper::http::{Http, ReqwestHttp}`, `crate::events::{QuotaView, ScrapeStatus}`.
2. Champs d'`AppState` (initialisés dans `new`) :

```rust
    scrape: Mutex<ScrapeStatus>,
    /// Built on first use; dropped when the account or the settings change.
    scrape_engine: Mutex<Option<Engine>>,
    scrape_waker: Mutex<Option<mpsc::Sender<()>>>,
    secrets: Box<dyn Secrets>,
    http: Mutex<Option<Arc<dyn Http>>>,
```

avec `scrape: Mutex::new(ScrapeStatus::default()), scrape_engine: Mutex::new(None), scrape_waker: Mutex::new(None), secrets: Box::new(KeyringSecrets), http: Mutex::new(None),`.

3. `ui_settings` remplit `show_hidden_games: s.library.show_hidden_games,`.
4. Méthodes :

```rust
    pub fn set_secrets(&mut self, s: Box<dyn Secrets>) {
        self.secrets = s;
    }

    pub fn set_http(&self, h: Arc<dyn Http>) {
        *locked(&self.http) = Some(h);
    }

    fn http(&self) -> anyhow::Result<Arc<dyn Http>> {
        let mut h = locked(&self.http);
        if h.is_none() {
            *h = Some(Arc::new(ReqwestHttp::new().map_err(|e| anyhow::anyhow!(e))?));
        }
        Ok(h.clone().expect("set"))
    }

    pub fn game_fields(&self, id: GameId) -> anyhow::Result<Option<GameFields>> {
        Ok(locked(&self.lib).game_fields(id)?)
    }

    pub fn edit_game(&self, id: GameId, field: EditField, value: EditValue) -> anyhow::Result<()> {
        self.edit(|l| l.edit_game(id, field, value))
    }

    pub fn reset_field(&self, id: GameId, field: EditField) -> anyhow::Result<()> {
        self.edit(|l| l.reset_field(id, field))
    }

    pub fn set_game_hidden(&self, id: GameId, hidden: bool) -> anyhow::Result<()> {
        self.edit(|l| l.set_hidden(id, hidden))
    }

    pub fn set_show_hidden_games(&self, on: bool) -> anyhow::Result<()> {
        self.require_full()?;
        let next = self.update_settings(|s| s.library.show_hidden_games = on)?;
        locked(&self.lib).set_restriction(gu_app::modes::restriction(&next));
        Ok(())
    }

    /// Another image of the game becomes its cover.
    pub fn cover_from(&self, id: GameId, kind: MediaKind) -> anyhow::Result<()> {
        self.require_full()?;
        let system = locked(&self.lib).game(id)?.context("unknown game")?.summary.system_id;
        let root = media_root(&self.sources(), self.settings().esde.write_back, &self.paths.media_dir(), &system);
        copy_as_cover(&mut locked(&self.lib), &root, id, kind)?;
        Ok(())
    }

    pub fn set_scrape_waker(&self, tx: mpsc::Sender<()>) {
        *locked(&self.scrape_waker) = Some(tx);
    }

    pub fn wake_scraper(&self) {
        if let Some(tx) = locked(&self.scrape_waker).as_ref() {
            let _ = tx.send(());
        }
    }

    /// Queues games; `overwrite` defaults to the setting. Refused outside Full mode.
    pub fn scrape(
        &self,
        scope: ScrapeScope,
        overwrite: Option<bool>,
        kinds: Option<Vec<MediaKind>>,
    ) -> anyhow::Result<usize> {
        let ow = overwrite.unwrap_or(self.settings().scraper.overwrite);
        let now = chrono::Utc::now().timestamp();
        let n = self.edit(|l| l.enqueue_scrape(&scope, ow, kinds.as_deref(), now))?;
        self.wake_scraper();
        Ok(n)
    }

    pub fn scrape_status(&self) -> ScrapeStatus {
        let mut st = locked(&self.scrape).clone();
        let now = chrono::Utc::now().timestamp();
        {
            let lib = locked(&self.lib);
            st.queued = lib.scrape_queue_len().unwrap_or(0);
            if let Ok(Some(q)) = lib.quota("screenscraper") {
                st.quota = Some(QuotaView { used: q.used, max: q.max });
                st.waiting_until = q.blocked_until.filter(|b| *b > now);
            }
        }
        let s = self.settings();
        st.overwrite = s.scraper.overwrite;
        st.sources = s.scraper.sources.clone();
        st.account = creds::user(self.secrets.as_ref()).map(|c| c.id);
        st.has_dev = creds::dev(self.secrets.as_ref()).is_some();
        st
    }

    pub fn set_scrape_paused(&self, paused: bool) {
        locked(&self.scrape).paused = paused;
        self.wake_scraper();
    }

    pub fn clear_scrape(&self) -> anyhow::Result<usize> {
        self.require_full()?;
        let n = locked(&self.lib).clear_scrape_jobs()?;
        locked(&self.scrape).done = 0;
        Ok(n)
    }

    pub fn set_scraper_account(&self, login: &str, password: &str) -> anyhow::Result<()> {
        self.require_full()?;
        creds::set_user(self.secrets.as_ref(), login, password)?;
        *locked(&self.scrape_engine) = None;
        self.wake_scraper();
        Ok(())
    }

    pub fn set_scrape_overwrite(&self, on: bool) -> anyhow::Result<()> {
        self.require_full()?;
        self.update_settings(|s| s.scraper.overwrite = on)?;
        Ok(())
    }

    pub fn in_game(&self) -> bool {
        locked(&self.active).is_some()
    }

    /// The scraper may work now: not paused, not during a game, queue not empty, no quota wait.
    pub fn scrape_ready(&self, now: i64) -> bool {
        if locked(&self.scrape).paused || (self.in_game() && !self.settings().scraper.during_game) {
            return false;
        }
        let lib = locked(&self.lib);
        let blocked = lib
            .quota("screenscraper")
            .ok()
            .flatten()
            .and_then(|q| q.blocked_until)
            .is_some_and(|b| b > now);
        lib.scrape_queue_len().unwrap_or(0) > 0 && !blocked
    }

    /// Does the next job of the queue.
    pub fn scrape_step(&self, now: i64) -> anyhow::Result<JobResult> {
        let http = self.http()?;
        let s = self.settings();
        let mut engine = locked(&self.scrape_engine);
        if engine.is_none() {
            let (e, warnings) =
                build_engine(&s.scraper, http.clone(), &self.paths.scraper_cache_dir(), self.secrets.as_ref());
            for w in &warnings {
                tracing::warn!("scraper: {w}");
            }
            locked(&self.scrape).warnings = warnings;
            *engine = Some(e);
        }
        let current = {
            let l = locked(&self.lib);
            l.next_scrape_job()?
                .and_then(|j| l.summary(j.game_id).ok().flatten())
                .map(|g| g.name)
        };
        {
            let mut st = locked(&self.scrape);
            st.running = true;
            st.current = current;
        }
        let ctx = ScrapeCtx {
            settings: s.scraper.clone(),
            write_back: s.esde.write_back,
            sources: self.sources(),
            gu_media: self.paths.media_dir(),
            http,
        };
        let r = run_next(&ctx, engine.as_mut().expect("built"), &self.lib, now);
        drop(engine);
        let mut st = locked(&self.scrape);
        st.running = false;
        st.current = None;
        match &r {
            Ok(JobResult::Done(line)) => {
                st.done += 1;
                st.recent.insert(0, line.clone());
                st.recent.truncate(20);
                if !line.fields.is_empty() {
                    drop(st);
                    self.wake_esde_writer();
                }
            }
            Ok(JobResult::Empty) => st.done = 0,
            _ => {}
        }
        r
    }
```

`update_settings` (jalon 3) vide aussi le moteur, qui relit les réglages : y ajouter `*locked(&self.scrape_engine) = None;` après l'enregistrement.

- [ ] **Step 5: Fil du scraper**

`src-tauri/src/scraper.rs` :

```rust
//! Scraper thread (spec §9): one game at a time, never during a game unless allowed, waits
//! for the quota; progress to the interface; views refreshed every 20 changed games.

use crate::events::LibraryChanged;
use crate::state::AppState;
use gu_app::scrape_run::JobResult;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

pub fn start(app: AppHandle) {
    let (tx, rx) = mpsc::channel::<()>();
    app.state::<AppState>().set_scrape_waker(tx);
    let spawned = std::thread::Builder::new()
        .name("scraper".into())
        .spawn(move || {
            let mut changed = 0u32;
            loop {
                let state = app.state::<AppState>();
                let now = chrono::Utc::now().timestamp();
                if !state.scrape_ready(now) {
                    if changed > 0 {
                        let _ = app.emit("library_changed", LibraryChanged::refreshed());
                        changed = 0;
                    }
                    let _ = app.emit("scrape_progress", state.scrape_status());
                    if let Err(RecvTimeoutError::Disconnected) = rx.recv_timeout(Duration::from_secs(60)) {
                        break;
                    }
                    continue;
                }
                match state.scrape_step(now) {
                    Ok(JobResult::Done(line)) => {
                        if !line.fields.is_empty() || !line.media.is_empty() {
                            changed += 1;
                        }
                        if changed >= 20 {
                            let _ = app.emit("library_changed", LibraryChanged::refreshed());
                            changed = 0;
                        }
                    }
                    Ok(JobResult::Quota { until }) => tracing::info!("scraper: out of quota until {until}"),
                    Ok(JobResult::Empty) => {}
                    Err(e) => {
                        tracing::warn!("scraper: {e:#}");
                        std::thread::sleep(Duration::from_secs(5));
                    }
                }
                let _ = app.emit("scrape_progress", state.scrape_status());
            }
        });
    if let Err(e) = spawned {
        tracing::warn!("scraper not started: {e}");
    }
}
```

Dans `src-tauri/src/session.rs`, là où `game_ended` est émis (fin de partie) : `app.state::<AppState>().wake_scraper();`.

- [ ] **Step 6: Commandes**

Dans `src-tauri/src/commands.rs` (imports : `crate::events::ScrapeStatus`, `gu_core::MediaKind`, `gu_library::{EditField, EditValue, GameFields, ScrapeScope}`) :

```rust
#[tauri::command(async)]
pub fn game_fields(app: AppHandle, id: i64) -> CmdResult<Option<GameFields>> {
    app.state::<AppState>().game_fields(id).map_err(err)
}

#[tauri::command(async)]
pub fn edit_game(app: AppHandle, id: i64, field: EditField, value: EditValue) -> CmdResult<()> {
    app.state::<AppState>().edit_game(id, field, value).map_err(err)
}

#[tauri::command(async)]
pub fn reset_field(app: AppHandle, id: i64, field: EditField) -> CmdResult<()> {
    app.state::<AppState>().reset_field(id, field).map_err(err)
}

#[tauri::command(async)]
pub fn set_game_hidden(app: AppHandle, id: i64, hidden: bool) -> CmdResult<()> {
    app.state::<AppState>().set_game_hidden(id, hidden).map_err(err)
}

#[tauri::command(async)]
pub fn set_show_hidden_games(app: AppHandle, on: bool) -> CmdResult<()> {
    app.state::<AppState>().set_show_hidden_games(on).map_err(err)
}

#[tauri::command(async)]
pub fn cover_from(app: AppHandle, id: i64, kind: MediaKind) -> CmdResult<()> {
    app.state::<AppState>().cover_from(id, kind).map_err(err)
}

#[tauri::command(async)]
pub fn scrape(
    app: AppHandle,
    scope: ScrapeScope,
    overwrite: Option<bool>,
    kinds: Option<Vec<MediaKind>>,
) -> CmdResult<usize> {
    app.state::<AppState>().scrape(scope, overwrite, kinds).map_err(err)
}

#[tauri::command(async)]
pub fn scraper_status(app: AppHandle) -> ScrapeStatus {
    app.state::<AppState>().scrape_status()
}

#[tauri::command(async)]
pub fn scraper_pause(app: AppHandle, paused: bool) {
    app.state::<AppState>().set_scrape_paused(paused)
}

#[tauri::command(async)]
pub fn scraper_clear(app: AppHandle) -> CmdResult<usize> {
    app.state::<AppState>().clear_scrape().map_err(err)
}

#[tauri::command(async)]
pub fn scraper_set_account(app: AppHandle, login: String, password: String) -> CmdResult<()> {
    app.state::<AppState>().set_scraper_account(&login, &password).map_err(err)
}

#[tauri::command(async)]
pub fn scraper_set_overwrite(app: AppHandle, on: bool) -> CmdResult<()> {
    app.state::<AppState>().set_scrape_overwrite(on).map_err(err)
}
```

`err()` ne journalise que le message (`{e:#}`) : aucune URL n'y figure (les erreurs HTTP de `gu-scraper` sont `without_url`).

- [ ] **Step 7: Brancher dans `main.rs`**

Dans `src-tauri/src/main.rs` : `mod scraper;`, les douze commandes ajoutées à `generate_handler!` (`commands::game_fields`, `commands::edit_game`, `commands::reset_field`, `commands::set_game_hidden`, `commands::set_show_hidden_games`, `commands::cover_from`, `commands::scrape`, `commands::scraper_status`, `commands::scraper_pause`, `commands::scraper_clear`, `commands::scraper_set_account`, `commands::scraper_set_overwrite`) et, dans `setup`, après `writer::start(handle.clone());` : `scraper::start(handle.clone());`.

- [ ] **Step 8: Lancer les tests**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test --workspace`
Expected: PASS. `ScrapeStatus.ts`, `QuotaView.ts` et `UiSettings.ts` (avec `showHiddenGames`) mis à jour.

- [ ] **Step 9: Commit**

```bash
export PATH="$HOME/.cargo/bin:$PATH"; cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
git add Cargo.lock src-tauri ui/src/lib/bindings
git commit -m "feat(app): scraper thread, sheet editing, hidden games and cover commands"
```

---

### Task 17: Interface : appels, saisie étendue, éditeur de fiche

**Files:**
- Modify: `ui/src/lib/api.ts`, `ui/src/lib/ui.svelte.ts`, `ui/src/lib/media.ts`, `ui/src/lib/media.test.ts`, `ui/src/lib/i18n/fr.json`, `ui/src/lib/i18n/en.json`, `ui/src/main.ts`
- Create: `ui/src/lib/edit.ts`, `ui/src/lib/edit.test.ts`, `ui/src/views/Editor.svelte`
- Modify: `ui/src/components/TextModal.svelte`, `ui/src/components/Hints.svelte`, `ui/src/App.svelte`, `ui/src/styles/salon.css`

- [ ] **Step 1: Écrire les tests qui échouent**

`ui/src/lib/edit.test.ts` :

```ts
import { describe, expect, it } from "vitest";
import type { GameFields } from "./bindings/GameFields";
import { coverChoices, dateInput, dateText, fieldRows, playersId, playersText, ratingChoices, ratingText, textOf, words } from "./edit";

const fields: GameFields = {
  id: 1,
  systemId: "snes",
  systemName: "Super Nintendo",
  path: "A.zip",
  name: "Île Paisible",
  description: "Un jeu très calme sur une île.",
  genre: null,
  players: { min: 1, max: 4 },
  rating: 0.75,
  releaseDate: "2020-03-20",
  developer: "Studio",
  publisher: null,
  kidFriendly: true,
  hidden: false,
  locked: ["genre"],
  media: ["cover", "screenshot", "fanart", "video"],
};

const tr = (k: string, v?: Record<string, unknown>) => (v ? `${k}:${JSON.stringify(v)}` : k);

describe("editor values", () => {
  it("formats players, ratings and dates", () => {
    expect(playersText(null)).toBe("—");
    expect(playersText({ min: 1, max: 1 })).toBe("1");
    expect(playersText({ min: 1, max: 4 })).toBe("1–4");
    expect(playersId({ min: 2, max: 4 })).toBe("2-4");
    expect(playersId(null)).toBe("none");
    expect(ratingText(null)).toBe("—");
    expect(ratingText(0.75)).toBe("★★★★☆");
    expect(ratingText(0.7)).toBe("★★★½☆");
    expect(ratingChoices()).toHaveLength(11);
    expect(dateText("2020-03-20")).toBe("20/03/2020");
    expect(dateInput("2020-03-20")).toBe("20 03 2020");
    expect(dateInput(null)).toBe("");
    expect(words(" deux  mots ")).toBe(2);
    expect(words(null)).toBe(0);
  });

  it("builds the rows in the order of the mock-up", () => {
    const rows = fieldRows(fields, tr);
    expect(rows.map((r) => r.field)).toEqual([
      "name", "genre", "players", "rating", "release_date", "developer", "publisher", "description", "kid_friendly", "hidden",
    ]);
    expect(rows[0].value).toBe("Île Paisible");
    expect(rows[1]).toMatchObject({ value: "—", locked: true });
    expect(rows[7].value).toBe('edit.words:{"n":7}');
    expect(rows[8]).toMatchObject({ kind: "flag", on: true });
    expect(textOf(fields, "release_date")).toBe("2020-03-20");
    expect(coverChoices(fields.media)).toEqual(["screenshot", "fanart"]);
  });
});
```

Dans `ui/src/lib/media.test.ts`, ajouter :

```ts
  it("changes the URL of a game whose images changed", () => {
    expect(mediaUrl(9, "cover", "poster")).not.toContain("v=");
    bumpMedia(9);
    expect(mediaUrl(9, "cover", "poster")).toMatch(/\/9\/cover\?s=poster&v=1$/);
    expect(mediaUrl(9, "manual")).toMatch(/\/9\/manual\?v=1$/);
  });
```

(et `bumpMedia` à l'import de `./media`).

- [ ] **Step 2: Lancer les tests pour les voir échouer**

Run: `npm --prefix ui test`
Expected: FAIL (`./edit` absent, `bumpMedia` absent).

- [ ] **Step 3: Appels au cœur**

Dans `ui/src/lib/api.ts`, importer `EditField`, `EditValue`, `GameFields`, `MediaKind`, `ScrapeScope`, `ScrapeStatus` depuis `./bindings/…`, puis ajouter à `api` :

```ts
  gameFields: (id: number) => invoke<GameFields | null>("game_fields", { id }),
  editGame: (id: number, field: EditField, value: EditValue) => invoke<void>("edit_game", { id, field, value }),
  resetField: (id: number, field: EditField) => invoke<void>("reset_field", { id, field }),
  setGameHidden: (id: number, hidden: boolean) => invoke<void>("set_game_hidden", { id, hidden }),
  setShowHiddenGames: (on: boolean) => invoke<void>("set_show_hidden_games", { on }),
  coverFrom: (id: number, kind: MediaKind) => invoke<void>("cover_from", { id, kind }),
  scrape: (scope: ScrapeScope, overwrite: boolean | null = null, kinds: MediaKind[] | null = null) =>
    invoke<number>("scrape", { scope, overwrite, kinds }),
  scraperStatus: () => invoke<ScrapeStatus>("scraper_status"),
  scraperPause: (paused: boolean) => invoke<void>("scraper_pause", { paused }),
  scraperClear: () => invoke<number>("scraper_clear"),
  scraperSetAccount: (login: string, password: string) => invoke<void>("scraper_set_account", { login, password }),
  scraperSetOverwrite: (on: boolean) => invoke<void>("scraper_set_overwrite", { on }),
```

et à `events` : `scrapeProgress: on<ScrapeStatus>("scrape_progress"),`.

- [ ] **Step 4: Images à jour après une modification**

Dans `ui/src/lib/media.ts`, remplacer `mediaUrl` par :

```ts
/** Games whose images changed in this session: their URLs change so the WebView reloads them. */
const versions = new Map<number, number>();

export function bumpMedia(id: number): void {
  versions.set(id, (versions.get(id) ?? 0) + 1);
}

export function mediaUrl(id: number, want: Want, size?: Size): string {
  const v = versions.get(id);
  const q = [size ? `s=${size}` : "", v ? `v=${v}` : ""].filter(Boolean).join("&");
  return `${BASE}${id}/${want}${q ? `?${q}` : ""}`;
}
```

- [ ] **Step 5: Valeurs de l'éditeur**

`ui/src/lib/edit.ts` :

```ts
import type { EditField } from "./bindings/EditField";
import type { GameFields } from "./bindings/GameFields";
import type { MediaKind } from "./bindings/MediaKind";
import type { PlayerRange } from "./bindings/PlayerRange";
import { t } from "./i18n";

type Tr = (key: string, vars?: Record<string, unknown>) => string;

export type RowKind = "text" | "long" | "date" | "genre" | "players" | "rating" | "flag";

export type FieldRow = {
  field: EditField;
  kind: RowKind;
  label: string;
  /** What the row shows on the right. */
  value: string;
  /** Flags: current state. */
  on?: boolean;
  locked: boolean;
};

/** Rows of the editor, in the order of the mock-up. */
const ROWS: [EditField, RowKind][] = [
  ["name", "text"],
  ["genre", "genre"],
  ["players", "players"],
  ["rating", "rating"],
  ["release_date", "date"],
  ["developer", "text"],
  ["publisher", "text"],
  ["description", "long"],
  ["kid_friendly", "flag"],
  ["hidden", "flag"],
];

/** Images that can become the cover, in order of preference. */
export const COVER_FROM: MediaKind[] = ["screenshot", "titlescreen", "fanart", "3dbox", "physical", "miximage", "back"];

export function playersText(p: PlayerRange | null): string {
  if (!p) return "—";
  return p.min === p.max && p.min === 1 ? "1" : `${p.min}–${p.max}`;
}

/** Id of a players choice. */
export function playersId(p: PlayerRange | null): string {
  return p ? `${p.min}-${p.max}` : "none";
}

export const PLAYER_CHOICES: (PlayerRange | null)[] = [
  null,
  { min: 1, max: 1 },
  { min: 1, max: 2 },
  { min: 1, max: 3 },
  { min: 1, max: 4 },
  { min: 1, max: 6 },
  { min: 1, max: 8 },
  { min: 2, max: 2 },
  { min: 2, max: 4 },
];

/** Five stars by halves. */
export function ratingText(r: number | null): string {
  if (r === null) return "—";
  const halves = Math.round(r * 10);
  const full = Math.floor(halves / 2);
  const half = halves % 2;
  return "★".repeat(full) + (half ? "½" : "") + "☆".repeat(5 - full - half);
}

/** No rating, then half a star to five stars. */
export function ratingChoices(): (number | null)[] {
  return [null, ...Array.from({ length: 10 }, (_, i) => (i + 1) / 10)];
}

export function dateText(d: string | null): string {
  if (!d) return "—";
  const [y, m, day] = d.split("-");
  return `${day}/${m}/${y}`;
}

/** What the keyboard starts with: the on-screen keyboard has no `/` nor `-`. */
export function dateInput(d: string | null): string {
  if (!d) return "";
  const [y, m, day] = d.split("-");
  return `${day} ${m} ${y}`;
}

export function words(s: string | null): number {
  return s ? s.trim().split(/\s+/).filter(Boolean).length : 0;
}

/** Text value of a text field. */
export function textOf(f: GameFields, field: EditField): string | null {
  switch (field) {
    case "name":
      return f.name;
    case "description":
      return f.description;
    case "genre":
      return f.genre;
    case "release_date":
      return f.releaseDate;
    case "developer":
      return f.developer;
    case "publisher":
      return f.publisher;
    default:
      return null;
  }
}

export function fieldRows(f: GameFields, tr: Tr = t): FieldRow[] {
  return ROWS.map(([field, kind]) => {
    const row: FieldRow = { field, kind, label: tr(`edit.field.${field}`), value: "", locked: f.locked.includes(field) };
    switch (kind) {
      case "players":
        row.value = playersText(f.players);
        break;
      case "rating":
        row.value = ratingText(f.rating);
        break;
      case "date":
        row.value = dateText(f.releaseDate);
        break;
      case "long":
        row.value = tr("edit.words", { n: words(f.description) });
        break;
      case "flag":
        row.on = field === "hidden" ? f.hidden : f.kidFriendly;
        break;
      default:
        row.value = textOf(f, field) ?? "—";
    }
    return row;
  });
}

export function coverChoices(media: MediaKind[]): MediaKind[] {
  return COVER_FROM.filter((k) => media.includes(k));
}
```

- [ ] **Step 6: État partagé**

Dans `ui/src/lib/ui.svelte.ts` :

1. Imports : `import type { MediaKind } from "./bindings/MediaKind";`, `import type { Nav } from "./bindings/Nav";`, `import type { ScrapeScope } from "./bindings/ScrapeScope";`, `import { bumpMedia } from "./media";`.
2. `NewPage` gagne trois cas :

```ts
  | { kind: "edit"; id: number }
  | { kind: "scraper" }
  | { kind: "manual"; id: number }
```

3. Le cas `text` de `Modal` devient :

```ts
  | {
      kind: "text";
      title: string;
      ok: (value: string) => void | Promise<void>;
      /** Characters at most (60 by default). */
      max?: number;
      /** OK with nothing typed (clears a field). */
      allowEmpty?: boolean;
      /** Long text: shown on several lines. */
      multiline?: boolean;
      /** Shown under the title. */
      hint?: string;
      /** Shown as dots (password). */
      secret?: boolean;
    }
```

4. `askText` prend des options :

```ts
  async askText(
    title: string,
    value: string,
    ok: (v: string) => void | Promise<void>,
    opts: { max?: number; allowEmpty?: boolean; multiline?: boolean; hint?: string; secret?: boolean } = {},
  ): Promise<void> {
    this.text = value;
    await this.openModal({ kind: "text", title, ok, ...opts });
  }
```

5. Champs et méthodes :

```ts
  /** A view that reads the gamepad itself (editor, manual): true when it used the command. */
  navHook: ((n: Nav) => boolean) | null = null;
  showHiddenGames = $state(false);
  /** Bumped after a game was edited: its page reloads. */
  editVersion = $state(0);

  /** A game changed (sheet, images): pages and lists reload, its images too. */
  edited(id: number): void {
    bumpMedia(id);
    this.editVersion++;
    this.libraryVersion++;
  }

  async setHidden(id: number, name: string, hidden: boolean): Promise<void> {
    try {
      await api.setGameHidden(id, hidden);
      this.edited(id);
      this.notify(t(hidden ? "toast.hidden" : "toast.unhidden", { name }));
    } catch (e) {
      this.notify(this.errorText(e));
    }
  }

  async setShowHiddenGames(on: boolean): Promise<void> {
    try {
      await api.setShowHiddenGames(on);
      this.showHiddenGames = on;
      this.libraryVersion++;
    } catch (e) {
      this.notify(this.errorText(e));
    }
  }

  /** Queues games for the scraper; a message says how many. */
  async scrape(scope: ScrapeScope, name: string, opts: { overwrite?: boolean; kinds?: MediaKind[] } = {}): Promise<void> {
    try {
      const n = await api.scrape(scope, opts.overwrite ?? null, opts.kinds ?? null);
      this.notify(t("toast.scrape.queued", { n, name }));
    } catch (e) {
      this.notify(this.errorText(e));
    }
  }
```

Dans `ui/src/main.ts` (là où `api.uiSettings()` est lu au démarrage) : `ui.showHiddenGames = s.showHiddenGames;`.

- [ ] **Step 7: Fenêtre de saisie**

`ui/src/components/TextModal.svelte` devient :

```svelte
<script lang="ts">
  import { t } from "../lib/i18n";
  import { ui, type Modal } from "../lib/ui.svelte";
  import OnScreenKeyboard from "./OnScreenKeyboard.svelte";

  let { m }: { m: Extract<Modal, { kind: "text" }> } = $props();
  let busy = false;

  async function ok() {
    const v = ui.text.trim();
    if (busy || (!v && !m.allowEmpty)) return;
    busy = true;
    try {
      await m.ok(v);
    } finally {
      busy = false;
    }
  }
</script>

<div class="panel text-modal" class:long={m.multiline} role="dialog" aria-label={m.title}>
  <h2>{m.title}</h2>
  {#if m.hint}<p class="hint">{m.hint}</p>{/if}
  <div class="query">
    {#if ui.text}{m.secret ? "•".repeat(ui.text.length) : ui.text}{:else}<span class="ph">{t("text.placeholder")}</span>{/if}<span class="caret"></span>
  </div>
  <OnScreenKeyboard value={ui.text} onchange={(v) => (ui.text = v)} max={m.max ?? 60} shift {ok} />
</div>
```

(La saisie au clavier physique dans cette fenêtre, ajoutée au jalon 3, reste valable ; vérifier qu'elle respecte aussi `m.max ?? 60` au lieu d'un 60 fixe : la remplacer s'il y en a un dans `App.svelte`.)

- [ ] **Step 8: L'éditeur**

`ui/src/views/Editor.svelte` :

```svelte
<script lang="ts">
  import { tick, untrack } from "svelte";
  import { api } from "../lib/api";
  import type { EditField } from "../lib/bindings/EditField";
  import type { EditValue } from "../lib/bindings/EditValue";
  import type { GameFields } from "../lib/bindings/GameFields";
  import type { MediaKind } from "../lib/bindings/MediaKind";
  import type { Nav } from "../lib/bindings/Nav";
  import {
    coverChoices,
    dateInput,
    fieldRows,
    PLAYER_CHOICES,
    playersId,
    playersText,
    ratingChoices,
    ratingText,
    textOf,
    type FieldRow,
  } from "../lib/edit";
  import { t } from "../lib/i18n";
  import type { ChoiceOption } from "../lib/launch";
  import { has, mediaUrl } from "../lib/media";
  import { ui } from "../lib/ui.svelte";

  let { id, active }: { id: number; active: boolean } = $props();
  let f = $state<GameFields | null>(null);
  let failed = $state(false);
  let focused = $state<EditField | null>(null);
  let root = $state<HTMLElement>();

  async function load() {
    failed = false;
    try {
      f = await api.gameFields(id);
      failed = !f;
    } catch {
      failed = true;
    }
    await tick();
    ui.focusFirstIfNone();
  }

  $effect(() => {
    void id;
    untrack(() => void load());
  });

  const rows = $derived(f ? fieldRows(f) : []);
  const covers = $derived(f ? coverChoices(f.media) : []);

  async function save(field: EditField, value: EditValue): Promise<boolean> {
    try {
      await api.editGame(id, field, value);
      await load();
      ui.edited(id);
      return true;
    } catch (e) {
      ui.notify(ui.errorText(e));
      return false;
    }
  }

  async function choose(title: string, options: ChoiceOption[], pick: (o: string) => Promise<void>) {
    await ui.openModal({
      kind: "choice",
      title,
      options,
      pick: async (o) => {
        await ui.closeModal();
        await pick(o);
      },
    });
  }

  async function typeText(r: FieldRow, opts: { max: number; multiline?: boolean; hint?: string; value?: string }) {
    if (!f) return;
    await ui.askText(
      r.label,
      opts.value ?? textOf(f, r.field) ?? "",
      async (v) => {
        if (await save(r.field, { kind: "text", value: v || null })) await ui.closeModal();
      },
      { allowEmpty: r.field !== "name", max: opts.max, multiline: opts.multiline, hint: opts.hint },
    );
  }

  async function change(r: FieldRow) {
    if (!f) return;
    const g = f;
    switch (r.kind) {
      case "flag":
        await save(r.field, { kind: "flag", value: !r.on });
        return;
      case "text":
        await typeText(r, { max: 200 });
        return;
      case "long":
        await typeText(r, { max: 4000, multiline: true });
        return;
      case "date":
        await typeText(r, { max: 10, hint: t("edit.date.hint"), value: dateInput(g.releaseDate) });
        return;
      case "players":
        await choose(
          r.label,
          PLAYER_CHOICES.map((p) => ({
            id: playersId(p),
            label: p ? playersText(p) : t("edit.unknown"),
            on: playersId(p) === playersId(g.players),
          })),
          async (o) => {
            await save("players", { kind: "players", value: PLAYER_CHOICES.find((p) => playersId(p) === o) ?? null });
          },
        );
        return;
      case "rating":
        await choose(
          r.label,
          ratingChoices().map((x) => ({
            id: x === null ? "none" : String(x),
            label: x === null ? t("edit.none") : ratingText(x),
            on: x === null ? g.rating === null : g.rating !== null && Math.abs(g.rating - x) < 0.05,
          })),
          async (o) => {
            await save("rating", { kind: "rating", value: o === "none" ? null : Number(o) });
          },
        );
        return;
      case "genre": {
        const genres = await api.genres({}).catch(() => []);
        await choose(
          r.label,
          [
            { id: "", label: t("edit.none"), on: !g.genre },
            ...genres.map((x) => ({ id: `g:${x.name}`, label: x.name, on: x.name === g.genre })),
            { id: "other", label: t("edit.other") },
          ],
          async (o) => {
            if (o === "other") await typeText(r, { max: 200 });
            else await save("genre", { kind: "text", value: o ? o.slice(2) : null });
          },
        );
        return;
      }
    }
  }

  async function reset(field: EditField) {
    if (!f?.locked.includes(field)) return;
    try {
      await api.resetField(id, field);
      await load();
      ui.edited(id);
      ui.notify(t("edit.reset_done", { field: t(`edit.field.${field}`) }));
    } catch (e) {
      ui.notify(ui.errorText(e));
    }
  }

  async function changeCover() {
    await choose(
      t("edit.cover.title"),
      covers.map((k) => ({ id: k, label: t(`media.kind.${k}`) })),
      async (k) => {
        try {
          await api.coverFrom(id, k as MediaKind);
          ui.edited(id);
          await load();
          ui.notify(t("toast.cover"));
        } catch (e) {
          ui.notify(ui.errorText(e));
        }
      },
    );
  }

  // The focused row, for X (reset).
  $effect(() => {
    const el = root;
    if (!el) return;
    const on = (e: Event) => {
      const field = (e.target as HTMLElement).dataset.field;
      focused = (field as EditField | undefined) ?? null;
    };
    el.addEventListener("gu-focus", on);
    return () => el.removeEventListener("gu-focus", on);
  });

  // X resets the focused field instead of toggling the preview sound.
  $effect(() => {
    if (!active) return;
    const hook = (n: Nav) => {
      if (n !== "sound") return false;
      if (focused) void reset(focused);
      return true;
    };
    ui.navHook = hook;
    return () => {
      if (ui.navHook === hook) ui.navHook = null;
    };
  });
</script>

<div class="editor" bind:this={root}>
  {#if f}
    <header class="editor-head">
      <div class="eyebrow soft">{t("edit.eyebrow")}</div>
      <h1>{f.name}</h1>
      <div class="soft">{f.systemName}</div>
    </header>
    <div class="editor-body">
      <div class="panel form">
        {#each rows as r (r.field)}
          <button class="fx mi" class:locked={r.locked} data-field={r.field} tabindex="-1" onclick={() => change(r)}>
            <span>{r.label}</span>
            {#if r.kind === "flag"}
              <span class="toggle" class:on={r.on}></span>
            {:else}
              <span class="val">{r.value}{#if r.locked}<span class="lock" title={t("edit.locked")}>✎</span>{/if}</span>
            {/if}
          </button>
        {/each}
      </div>
      <div class="panel images">
        <div class="eyebrow soft">{t("edit.images")}</div>
        <div class="thumbs">
          {#if has(f, "cover")}<img class="poster-img" src={mediaUrl(id, "cover", "poster")} alt="" />{/if}
          {#if covers.length}<img class="wide-img" src={mediaUrl(id, "art", "wide")} alt="" />{/if}
        </div>
        {#if covers.length}
          <button class="fx mi" tabindex="-1" onclick={changeCover}>
            <span>{t("edit.cover.change")}</span><span class="val">{t("edit.cover.choices", { n: covers.length })}</span>
          </button>
        {/if}
        <button
          class="fx mi"
          tabindex="-1"
          onclick={() => ui.scrape({ kind: "game", id }, f?.name ?? "", { overwrite: true, kinds: ["cover"] })}
        >
          <span>{t("edit.cover.scrape")}</span>
        </button>
        <p class="note">{t("edit.locked_note")}</p>
      </div>
    </div>
  {:else if failed}
    <div class="panel form">
      <p>{t("error.load")}</p>
      <button class="fx btn" tabindex="-1" onclick={load}>{t("error.retry")}</button>
    </div>
  {/if}
</div>
```

(`has(f, "cover")` : `GameFields` a `id` et `media`, comme `WithMedia`.)

- [ ] **Step 9: Pages, crochet de navigation et indications**

Dans `ui/src/App.svelte` :

1. Imports : `import Editor from "./views/Editor.svelte";`, `import Manual from "./views/Manual.svelte";`, `import Scraper from "./views/Scraper.svelte";` (les deux dernières vues arrivent aux tâches 19 et 20 : les créer vides d'ici là avec `<div></div>` pour que la vérification passe).
2. Au début de `handleNav`, juste après la ligne qui ignore les commandes pendant une fenêtre :

```ts
    if (!ui.modal && ui.navHook?.(n)) return;
```

3. Dans `onKey`, juste après le bloc `if (ui.modal) { … return; }` :

```ts
    const hooked = KEY_NAV[e.key];
    if (hooked && ui.navHook?.(hooked)) {
      e.preventDefault();
      return;
    }
```

avec, près de `DIRS` :

```ts
  /** Keys a view with its own commands (editor, manual) can use. */
  const KEY_NAV: Record<string, Nav> = {
    ArrowLeft: "left",
    ArrowRight: "right",
    ArrowUp: "up",
    ArrowDown: "down",
    Enter: "accept",
    PageUp: "tab_prev",
    PageDown: "tab_next",
    "+": "page_next",
    "-": "page_prev",
    x: "sound",
    X: "sound",
    Delete: "sound",
  };
```

4. Dans la boucle des pages, la classe de la section et son contenu deviennent :

```svelte
    <section
      class="view {p.kind === 'game' ? 'game' : p.kind === 'manual' ? 'manual-view' : 'page sub'}"
      hidden={i !== ui.pages.length - 1}
    >
      {#if p.kind === "system"}
        <SystemPage id={p.id} />
      {:else if p.kind === "collection"}
        <CollectionPage id={p.id} />
      {:else if p.kind === "edit"}
        <Editor id={p.id} active={i === ui.pages.length - 1} />
      {:else if p.kind === "scraper"}
        <Scraper />
      {:else if p.kind === "manual"}
        <Manual id={p.id} active={i === ui.pages.length - 1} />
      {:else}
        <Game id={p.id} active={i === ui.pages.length - 1} />
      {/if}
    </section>
```

Dans `ui/src/components/Hints.svelte`, avant les indications générales (et à leur place quand c'est le cas) :

```ts
  const top = ui.top;
  if (!ui.modal && top?.kind === "edit") {
    out.push([g("accept"), t("hint.edit")], [g("sound"), t("hint.reset")], [g("back"), t("hint.close")]);
    return out;
  }
  if (!ui.modal && top?.kind === "manual") {
    out.push([g("tabs"), t("hint.page")], [g("letters"), t("hint.zoom")], [g("accept"), t("hint.fit")], [g("back"), t("hint.close")]);
    return out;
  }
  if (!ui.modal && top?.kind === "scraper") {
    out.push([g("accept"), t("hint.choose")], [g("back"), t("hint.scraper_back")]);
    return out;
  }
```

(adapter aux noms réels du composant : `out`, `g()` et la forme des paires sont ceux du jalon 3 ; si le calcul est un `$derived.by`, ces blocs vont au début de sa fonction.)

- [ ] **Step 10: Textes**

Dans `ui/src/lib/i18n/fr.json` :

```json
  "edit.eyebrow": "Modifier la fiche",
  "edit.field.name": "Nom",
  "edit.field.description": "Description",
  "edit.field.genre": "Genre",
  "edit.field.players": "Joueurs",
  "edit.field.rating": "Note",
  "edit.field.release_date": "Date de sortie",
  "edit.field.developer": "Développeur",
  "edit.field.publisher": "Éditeur",
  "edit.field.kid_friendly": "Adapté aux enfants",
  "edit.field.hidden": "Masqué",
  "edit.words": "{n} mots ›",
  "edit.none": "Aucun",
  "edit.other": "Autre…",
  "edit.unknown": "Inconnu",
  "edit.date.hint": "JJ MM AAAA, ou l'année seule",
  "edit.locked": "Modifié à la main",
  "edit.images": "Images",
  "edit.cover.change": "Changer la jaquette…",
  "edit.cover.choices": "{n} choix",
  "edit.cover.title": "Nouvelle jaquette",
  "edit.cover.scrape": "Récupérer depuis le scraper",
  "edit.locked_note": "Un champ modifié à la main est verrouillé : le scraper ne l'écrase plus. X le rétablit.",
  "edit.reset_done": "« {field} » rétabli",
  "media.kind.cover": "Jaquette",
  "media.kind.back": "Dos",
  "media.kind.fanart": "Illustration",
  "media.kind.screenshot": "Capture",
  "media.kind.titlescreen": "Écran titre",
  "media.kind.marquee": "Logo",
  "media.kind.3dbox": "Boîte 3D",
  "media.kind.physical": "Support",
  "media.kind.video": "Vidéo",
  "media.kind.manual": "Manuel",
  "media.kind.miximage": "Mix",
  "hint.edit": "Modifier",
  "hint.reset": "Rétablir",
  "hint.close": "Fermer",
  "hint.page": "Page",
  "hint.zoom": "Zoom",
  "hint.fit": "Ajuster",
  "hint.choose": "Choisir",
  "hint.scraper_back": "Retour (continue en fond)",
  "toast.hidden": "« {name} » masqué",
  "toast.unhidden": "« {name} » n'est plus masqué",
  "toast.cover": "Jaquette remplacée",
  "toast.scrape.queued": "Scraper : {n} jeu(x) en file ({name})",
  "error.field_invalid": "Valeur refusée"
```

Dans `ui/src/lib/i18n/en.json` :

```json
  "edit.eyebrow": "Edit the sheet",
  "edit.field.name": "Name",
  "edit.field.description": "Description",
  "edit.field.genre": "Genre",
  "edit.field.players": "Players",
  "edit.field.rating": "Rating",
  "edit.field.release_date": "Release date",
  "edit.field.developer": "Developer",
  "edit.field.publisher": "Publisher",
  "edit.field.kid_friendly": "Kid friendly",
  "edit.field.hidden": "Hidden",
  "edit.words": "{n} words ›",
  "edit.none": "None",
  "edit.other": "Other…",
  "edit.unknown": "Unknown",
  "edit.date.hint": "DD MM YYYY, or the year alone",
  "edit.locked": "Changed by hand",
  "edit.images": "Images",
  "edit.cover.change": "Change the cover…",
  "edit.cover.choices": "{n} choices",
  "edit.cover.title": "New cover",
  "edit.cover.scrape": "Fetch from the scraper",
  "edit.locked_note": "A field changed by hand is locked: the scraper no longer overwrites it. X resets it.",
  "edit.reset_done": "“{field}” reset",
  "media.kind.cover": "Cover",
  "media.kind.back": "Back",
  "media.kind.fanart": "Fan art",
  "media.kind.screenshot": "Screenshot",
  "media.kind.titlescreen": "Title screen",
  "media.kind.marquee": "Logo",
  "media.kind.3dbox": "3D box",
  "media.kind.physical": "Media",
  "media.kind.video": "Video",
  "media.kind.manual": "Manual",
  "media.kind.miximage": "Mix",
  "hint.edit": "Edit",
  "hint.reset": "Reset",
  "hint.close": "Close",
  "hint.page": "Page",
  "hint.zoom": "Zoom",
  "hint.fit": "Fit",
  "hint.choose": "Choose",
  "hint.scraper_back": "Back (keeps going)",
  "toast.hidden": "“{name}” hidden",
  "toast.unhidden": "“{name}” no longer hidden",
  "toast.cover": "Cover replaced",
  "toast.scrape.queued": "Scraper: {n} game(s) queued ({name})",
  "error.field_invalid": "Invalid value"
```

(Une clé déjà présente — `hint.close`, `hint.choose` — garde sa valeur existante : ne pas la dupliquer.)

- [ ] **Step 11: Styles**

À la fin de `ui/src/styles/salon.css` :

```css
/* Editor, scraper (mock-ups 9 and 10) */
.editor, .scraper { position: absolute; inset: 0; padding: 5vw 4.5vw 7vw; display: flex; flex-direction: column; gap: 2.2vw; }
.editor-head h1, .scraper-head h1 { font: 700 3.2vw/1.05 var(--display); margin: .6vw 0 0; }
.editor-body, .scraper-body { display: flex; gap: 2.5vw; min-height: 0; flex: 1; }
.editor .form { width: 50vw; max-height: none; }
.editor .images { flex: 1; max-height: none; }
.mi { display: flex; justify-content: space-between; align-items: center; gap: 1.5vw; padding: .9vw 1.3vw; border-radius: 14px; background: transparent; color: var(--fg); font: 500 1.05vw/1.3 var(--text); text-align: left; border: 0; }
.mi .val { color: var(--fg-soft); max-width: 60%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.mi.locked .val { color: var(--fg); }
.mi .lock { margin-left: .5vw; color: var(--accent); }
.toggle { width: 2.6vw; height: 1.4vw; border-radius: 1vw; background: rgba(255,255,255,.18); position: relative; flex: none; }
.toggle::after { content: ""; position: absolute; top: .15vw; left: .15vw; width: 1.1vw; height: 1.1vw; border-radius: 50%; background: #fff; transition: transform .15s; }
.toggle.on { background: var(--accent); }
.toggle.on::after { transform: translateX(1.2vw); }
.images .thumbs { display: flex; gap: 1.2vw; align-items: flex-end; }
.images .poster-img { width: 9vw; aspect-ratio: 2/3; object-fit: cover; border-radius: 12px; }
.images .wide-img { width: 16vw; aspect-ratio: 16/9; object-fit: cover; border-radius: 12px; }
.images .note, .scraper .note { color: var(--fg-faint); font-size: .9vw; line-height: 1.5; }
.text-modal.long .query { white-space: pre-wrap; max-height: 30vh; overflow: auto; }
.text-modal .hint { color: var(--fg-faint); margin: 0; }
.tile.hid, .poster.hid, .wide.hid { opacity: .45; filter: grayscale(.6); }
.chip.hidden-chip { background: rgba(255,255,255,.12); }
.bar { height: .5vw; border-radius: .3vw; background: rgba(255,255,255,.12); overflow: hidden; }
.bar > i { display: block; height: 100%; background: var(--accent); }
.bar.warn > i { background: var(--warn, #e0a64b); }
.line-ok { color: var(--ok, #6fcf97); }
.line-warn { color: var(--warn, #e0a64b); }
.line-bad { color: var(--bad, #eb6f6f); }
.line-faint { color: var(--fg-faint); }
/* Manual reader */
.manual-view { background: #000; }
.manual { position: absolute; inset: 0; display: flex; flex-direction: column; }
.manual-scroll { flex: 1; overflow: auto; display: flex; justify-content: center; align-items: flex-start; }
.manual-scroll canvas { display: block; margin: auto; box-shadow: 0 0 40px rgba(0,0,0,.6); }
.manual-bar { text-align: center; padding: .6vw; color: var(--fg-soft); font-size: .95vw; }
```

(Reprendre les noms de variables CSS réels du thème Salon — `--fg`, `--fg-soft`, `--fg-faint`, `--accent`, `--display`, `--text` — si l'un d'eux diffère.)

- [ ] **Step 12: Vérifier**

Run: `npm --prefix ui run check && npm --prefix ui test`
Expected: PASS.

- [ ] **Step 13: Commit**

```bash
git add ui/src
git commit -m "feat(ui): game sheet editor with locks and reset, text dialog options, image URLs refreshed after edits"
```

---

### Task 18: Interface : menu rapide, fiche, jeux masqués

**Files:**
- Modify: `ui/src/lib/menu.ts`, `ui/src/lib/menu.test.ts`, `ui/src/lib/quickmenu.ts`
- Modify: `ui/src/views/Game.svelte`, `ui/src/components/Poster.svelte`, `ui/src/components/Wide.svelte`
- Modify: `ui/src/lib/i18n/fr.json`, `ui/src/lib/i18n/en.json`

- [ ] **Step 1: Écrire le test qui échoue**

Dans `ui/src/lib/menu.test.ts` :

```ts
  it("offers the sheet, the scraper and hidden games in Full mode only", () => {
    const base = { mode: "full" as const, collectionsTab: false, showHidden: false, hasCode: true };
    const e = menuEntries({
      ...base,
      game: { id: 1, name: "Zelda", collections: 0, hidden: true },
      system: { id: "snes", name: "Super Nintendo" },
    });
    expect(e.slice(e.indexOf("emulator"), e.indexOf("emulator") + 4)).toEqual([
      "emulator", "edit", "scrape_game", "unhide_game",
    ]);
    expect(e).toContain("scrape_system");
    expect(e.slice(e.indexOf("show_hidden_games"))).toEqual(["show_hidden_games", "scraper", "screensaver", "mode", "code", "quit"]);
    expect(menuEntries({ ...base, showHiddenGames: true })).toContain("hide_hidden_games");
    const kid = menuEntries({ ...base, mode: "kid", game: { id: 1, name: "Zelda", collections: 0 } });
    for (const a of ["edit", "scrape_game", "hide_game", "scraper", "show_hidden_games"]) expect(kid).not.toContain(a);
  });
```

Les attentes exactes existantes (`toEqual([...])`) des tests du jalon 3 en mode Complet changent : pour un jeu, `"edit", "scrape_game", "hide_game"` s'insèrent juste après `"emulator"` ; dans tous les cas, `"show_hidden_games", "scraper"` s'insèrent juste avant `"screensaver"`. Les mettre à jour.

- [ ] **Step 2: Lancer le test pour le voir échouer**

Run: `npm --prefix ui test`
Expected: FAIL.

- [ ] **Step 3: Entrées du menu**

Dans `ui/src/lib/menu.ts` :

1. `MenuAction` gagne `| "edit" | "scrape_game" | "hide_game" | "unhide_game" | "scrape_system" | "scraper" | "show_hidden_games" | "hide_hidden_games"`.
2. `MenuCtx` : `game?: { id: number; name: string; collections: number; hidden?: boolean };`, plus `/** System page shown. */ system?: { id: string; name: string };` et `showHiddenGames?: boolean;`.
3. Dans `menuEntries`, le bloc du jeu devient :

```ts
  if (full && c.game) {
    out.push("add_to_collection");
    if (c.inCollection) out.push("remove_from_collection");
    out.push("emulator", "edit", "scrape_game", c.game.hidden ? "unhide_game" : "hide_game");
  }
  if (full && c.system) out.push("scrape_system");
```

et, juste avant `out.push("screensaver", "mode");` :

```ts
  if (full) out.push(c.showHiddenGames ? "hide_hidden_games" : "show_hidden_games", "scraper");
```

- [ ] **Step 4: Actions**

Dans `ui/src/lib/quickmenu.ts` :

1. Dans `openQuickMenu`, ajouter au `Promise.all` la console de la page affichée :

```ts
    top?.kind === "system" ? api.systems().catch(() => []) : Promise.resolve([]),
```

(récupérée en `systems`), et dans `ctx` :

```ts
    game: target.game
      ? { ...target.game, collections: gameCols.length, hidden: gameDetail?.summary.hidden ?? false }
      : undefined,
    system: top?.kind === "system" ? { id: top.id, name: systems.find((s) => s.id === top.id)?.name ?? top.id } : undefined,
    showHiddenGames: ui.showHiddenGames,
```

2. Dans `label` : `if (id === "scrape_system") return t("menu.scrape_system", { name: c.system?.name ?? "" });`.
3. Dans `run`, les cas :

```ts
    case "edit":
      await ui.closeModal();
      if (c.game) await ui.open({ kind: "edit", id: c.game.id });
      return;
    case "scrape_game":
      await ui.closeModal();
      if (c.game) await ui.scrape({ kind: "game", id: c.game.id }, c.game.name);
      return;
    case "hide_game":
    case "unhide_game":
      await ui.closeModal();
      if (c.game) {
        const top = ui.top;
        await ui.setHidden(c.game.id, c.game.name, a === "hide_game");
        if (a === "hide_game" && !ui.showHiddenGames && top?.kind === "game" && top.id === c.game.id) await ui.back();
      }
      return;
    case "scrape_system":
      await ui.closeModal();
      if (c.system) await ui.scrape({ kind: "system", id: c.system.id }, c.system.name);
      return;
    case "scraper":
      await ui.closeModal();
      await ui.open({ kind: "scraper" });
      return;
    case "show_hidden_games":
    case "hide_hidden_games":
      await ui.closeModal();
      await ui.setShowHiddenGames(a === "show_hidden_games");
      return;
```

- [ ] **Step 5: Fiche du jeu**

Dans `ui/src/views/Game.svelte` :

1. L'effet de chargement relit aussi après une modification :

```ts
  $effect(() => {
    void id;
    void ui.editVersion;
    untrack(() => {
      ui.preview = null;
      void load();
    });
  });
```

2. Après le bouton Favori :

```svelte
            {#if has(g, "manual")}
              <button class="fx btn" data-act="manual" tabindex="-1" onclick={() => ui.open({ kind: "manual", id: g.id })}>
                {t("game.manual")}
              </button>
            {/if}
```

3. Juste après `<GameMeta {g} />` : `{#if g.hidden}<span class="chip hidden-chip">{t("game.hidden")}</span>{/if}`.

Dans `ui/src/components/Poster.svelte` et `ui/src/components/Wide.svelte`, l'élément racine de la vignette gagne `class:hid={g.hidden}`.

- [ ] **Step 6: Textes**

`fr.json` :

```json
  "menu.edit": "Modifier la fiche…",
  "menu.scrape_game": "Récupérer les infos (scraper)",
  "menu.hide_game": "Masquer ce jeu",
  "menu.unhide_game": "Ne plus masquer ce jeu",
  "menu.scrape_system": "Récupérer les infos : {name}",
  "menu.scraper": "Scraper…",
  "menu.show_hidden_games": "Afficher les jeux masqués",
  "menu.hide_hidden_games": "Cacher les jeux masqués",
  "game.manual": "Manuel",
  "game.hidden": "Masqué"
```

`en.json` :

```json
  "menu.edit": "Edit the sheet…",
  "menu.scrape_game": "Fetch info (scraper)",
  "menu.hide_game": "Hide this game",
  "menu.unhide_game": "Unhide this game",
  "menu.scrape_system": "Fetch info: {name}",
  "menu.scraper": "Scraper…",
  "menu.show_hidden_games": "Show hidden games",
  "menu.hide_hidden_games": "Hide hidden games",
  "game.manual": "Manual",
  "game.hidden": "Hidden"
```

- [ ] **Step 7: Vérifier**

Run: `npm --prefix ui run check && npm --prefix ui test`
Expected: PASS. À la main (`npm run tauri dev`) : Menu sur une vignette de jeu → « Modifier la fiche… » ouvre l'éditeur ; changer le genre, le nom ; X rétablit ; B ferme et la fiche montre le nouveau nom ; « Masquer ce jeu » le retire des listes ; « Afficher les jeux masqués » le remontre grisé.

- [ ] **Step 8: Commit**

```bash
git add ui/src
git commit -m "feat(ui): quick menu entries for the sheet, the scraper and hidden games; manual button"
```

---

### Task 19: Interface : écran Scraper

**Files:**
- Create: `ui/src/lib/scraper.ts`, `ui/src/lib/scraper.test.ts`
- Modify: `ui/src/views/Scraper.svelte` (remplace la vue vide de la tâche 17)
- Modify: `ui/src/lib/i18n/fr.json`, `ui/src/lib/i18n/en.json`

- [ ] **Step 1: Écrire les tests qui échouent**

`ui/src/lib/scraper.test.ts` :

```ts
import { describe, expect, it } from "vitest";
import type { ScrapeLine } from "./bindings/ScrapeLine";
import type { ScrapeStatus } from "./bindings/ScrapeStatus";
import { lineText, progress, quotaRatio } from "./scraper";

const tr = (k: string, v?: Record<string, unknown>) => (v ? `${k}:${JSON.stringify(v)}` : k);

const line = (over: Partial<ScrapeLine>): ScrapeLine => ({
  id: 1,
  name: "Course Néon",
  status: "found",
  fields: [],
  media: [],
  matchedBy: "checksum",
  errors: [],
  ...over,
});

describe("scraper screen", () => {
  it("says what each game got", () => {
    expect(lineText(line({ fields: ["genre"], media: ["cover", "video"] }), tr)).toEqual({
      text: 'scraper.line.found:{"what":"scraper.what.fields, media.kind.cover, media.kind.video"}',
      tone: "ok",
    });
    expect(lineText(line({ status: "name_only", media: ["cover"] }), tr).tone).toBe("warn");
    expect(lineText(line({ status: "not_found" }), tr, 30)).toEqual({
      text: 'scraper.line.not_found:{"days":30}',
      tone: "bad",
    });
    expect(lineText(line({ status: "complete" }), tr).tone).toBe("faint");
    expect(lineText(line({ status: "error", errors: ["screenscraper: HTTP 500"] }), tr).text).toContain("HTTP 500");
  });

  it("measures progress and quota", () => {
    const s = { done: 128, queued: 202, quota: { used: 4312, max: 10000 } } as ScrapeStatus;
    expect(progress(s)).toBeCloseTo(128 / 330);
    expect(quotaRatio(s)).toBeCloseTo(0.4312);
    expect(progress({ done: 0, queued: 0 } as ScrapeStatus)).toBe(0);
    expect(quotaRatio({ quota: null } as ScrapeStatus)).toBeNull();
  });
});
```

- [ ] **Step 2: Lancer les tests pour les voir échouer**

Run: `npm --prefix ui test`
Expected: FAIL (`./scraper` absent).

- [ ] **Step 3: Textes des lignes**

`ui/src/lib/scraper.ts` :

```ts
import type { ScrapeLine } from "./bindings/ScrapeLine";
import type { ScrapeStatus } from "./bindings/ScrapeStatus";
import { t } from "./i18n";

type Tr = (key: string, vars?: Record<string, unknown>) => string;
export type Tone = "ok" | "warn" | "bad" | "faint";

/** What a game got, as in mock-up 10. */
export function lineText(l: ScrapeLine, tr: Tr = t, retryDays = 30): { text: string; tone: Tone } {
  const what = [...(l.fields.length ? [tr("scraper.what.fields")] : []), ...l.media.map((k) => tr(`media.kind.${k}`))].join(", ");
  switch (l.status) {
    case "found":
      return { text: tr("scraper.line.found", { what }), tone: "ok" };
    case "name_only":
      return { text: tr("scraper.line.name_only", { what }), tone: "warn" };
    case "not_found":
      return { text: tr("scraper.line.not_found", { days: retryDays }), tone: "bad" };
    case "complete":
      return { text: tr("scraper.line.complete"), tone: "faint" };
    default:
      return { text: tr("scraper.line.error", { error: l.errors[0] ?? "" }), tone: "bad" };
  }
}

/** Share of the queue done since it was last empty. */
export function progress(s: ScrapeStatus): number {
  const total = s.done + s.queued;
  return total ? s.done / total : 0;
}

export function quotaRatio(s: ScrapeStatus): number | null {
  return s.quota && s.quota.max ? s.quota.used / s.quota.max : null;
}
```

- [ ] **Step 4: La vue**

`ui/src/views/Scraper.svelte` :

```svelte
<script lang="ts">
  import { onMount, tick } from "svelte";
  import { api, events } from "../lib/api";
  import type { ScrapeStatus } from "../lib/bindings/ScrapeStatus";
  import { t } from "../lib/i18n";
  import { lineText, progress, quotaRatio } from "../lib/scraper";
  import { ui } from "../lib/ui.svelte";

  let s = $state<ScrapeStatus | null>(null);

  onMount(() => {
    void api.scraperStatus().then(async (x) => {
      s = x;
      await tick();
      ui.focusFirstIfNone();
    });
    const un = events.scrapeProgress((x) => (s = x));
    return () => void un.then((f) => f());
  });

  const at = (secs: number) =>
    new Intl.DateTimeFormat(undefined, { weekday: "long", hour: "2-digit", minute: "2-digit" }).format(new Date(secs * 1000));

  const title = $derived.by(() => {
    if (!s) return "";
    if (s.waitingUntil) return t("scraper.title.waiting", { at: at(s.waitingUntil) });
    if (s.paused) return t("scraper.title.paused");
    if (s.running || s.queued) return t("scraper.title.running");
    return t("scraper.title.idle");
  });

  async function act(f: () => Promise<unknown>) {
    try {
      await f();
      s = await api.scraperStatus();
    } catch (e) {
      ui.notify(ui.errorText(e));
    }
  }

  async function account() {
    await ui.askText(
      t("scraper.account.login"),
      s?.account ?? "",
      async (login) => {
        if (!login) {
          await act(() => api.scraperSetAccount("", ""));
          await ui.closeModal();
          return;
        }
        await ui.askText(
          t("scraper.account.password"),
          "",
          async (pw) => {
            await act(() => api.scraperSetAccount(login, pw));
            await ui.closeModal();
          },
          { secret: true, allowEmpty: true, max: 100 },
        );
      },
      { allowEmpty: true, max: 100 },
    );
  }

  async function clear() {
    if (await ui.confirm(t("scraper.clear.confirm"), t("scraper.clear"))) await act(() => api.scraperClear());
  }
</script>

<div class="scraper">
  {#if s}
    <header class="scraper-head">
      <div class="eyebrow soft">{t("scraper.eyebrow")}</div>
      <h1>{title}</h1>
    </header>
    <div class="scraper-body">
      <div class="panel" style="width: 36vw; max-height: none">
        <div>
          <div class="meta-row"><span>{s.current ?? t("scraper.queue")}</span><span>{s.done} / {s.done + s.queued}</span></div>
          <div class="bar"><i style:width="{progress(s) * 100}%"></i></div>
        </div>
        {#if s.quota}
          <div>
            <div class="meta-row"><span>{t("scraper.quota")}</span><span>{s.quota.used} / {s.quota.max}</span></div>
            <div class="bar warn"><i style:width="{(quotaRatio(s) ?? 0) * 100}%"></i></div>
          </div>
        {/if}
        <div class="mi"><span>{t("scraper.sources")}</span><span class="val">{s.sources.join(" › ")}</span></div>
        <button class="fx mi" tabindex="-1" onclick={() => act(() => api.scraperSetOverwrite(!s!.overwrite))}>
          <span>{t("scraper.only_empty")}</span><span class="toggle" class:on={!s.overwrite}></span>
        </button>
        <button class="fx mi" tabindex="-1" onclick={account}>
          <span>{t("scraper.account")}</span><span class="val">{s.account ?? t("scraper.account.none")}</span>
        </button>
        {#if !s.hasDev}<p class="note">{t("scraper.no_dev")}</p>{/if}
        {#each s.warnings as w (w)}<p class="note">{w}</p>{/each}
        <div class="actions">
          <button class="fx btn" tabindex="-1" onclick={() => act(() => api.scraperPause(!s!.paused))}>
            {t(s.paused ? "scraper.resume" : "scraper.pause")}
          </button>
          <button class="fx btn" tabindex="-1" onclick={() => act(() => ui.scrape({ kind: "all" }, t("scraper.all")))}>
            {t("scraper.all")}
          </button>
          {#if s.queued}
            <button class="fx btn" tabindex="-1" onclick={clear}>{t("scraper.clear")}</button>
          {/if}
        </div>
      </div>
      <div class="panel" style="flex: 1; max-height: none">
        <div class="eyebrow soft">{t("scraper.recent")}</div>
        {#each s.recent as l (l.id)}
          {@const x = lineText(l)}
          <button class="fx mi" data-g={l.id} data-name={l.name} tabindex="-1" onclick={() => ui.open({ kind: "game", id: l.id })}>
            <span>{l.name}</span><span class="val line-{x.tone}">{x.text}</span>
          </button>
        {:else}
          <p class="note">{t("scraper.empty")}</p>
        {/each}
      </div>
    </div>
  {/if}
</div>
```

À la fin de `salon.css` : `.meta-row { display: flex; justify-content: space-between; color: var(--fg-soft); margin-bottom: .6vw; }`.

- [ ] **Step 4 bis: Indicateur discret (spec §9)**

Dans `ui/src/lib/ui.svelte.ts` : `scrapeStatus = $state<ScrapeStatus | null>(null);` (import du type). Dans `ui/src/App.svelte`, `onMount` : `events.scrapeProgress((x) => (ui.scrapeStatus = x)),` dans la liste `unlisten`. Dans `ui/src/components/TopBar.svelte`, à droite des onglets :

```svelte
{#if ui.scrapeStatus && (ui.scrapeStatus.running || ui.scrapeStatus.queued > 0) && !ui.scrapeStatus.paused}
  <span class="scrape-dot" title={t("scraper.title.running")}>⟳ {ui.scrapeStatus.queued}</span>
{/if}
```

et dans `salon.css` : `.scrape-dot { color: var(--fg-faint); font-size: .85vw; margin-left: auto; padding-right: 1vw; }`. Rien ne s'affiche quand la file est vide, en pause ou en attente du quota.

- [ ] **Step 5: Textes**

`fr.json` :

```json
  "scraper.eyebrow": "Scraper",
  "scraper.title.running": "Récupération en cours",
  "scraper.title.paused": "En pause",
  "scraper.title.idle": "Rien en cours",
  "scraper.title.waiting": "Quota atteint, reprise {at}",
  "scraper.queue": "File",
  "scraper.quota": "Quota ScreenScraper du jour",
  "scraper.sources": "Sources",
  "scraper.only_empty": "Ne remplir que les champs vides",
  "scraper.account": "Compte ScreenScraper",
  "scraper.account.none": "Non connecté",
  "scraper.account.login": "Identifiant ScreenScraper (vide : oublier le compte)",
  "scraper.account.password": "Mot de passe ScreenScraper",
  "scraper.no_dev": "Identifiants de développeur absents : ScreenScraper n'est pas interrogé (gameunite --scraper-login --dev).",
  "scraper.pause": "Mettre en pause",
  "scraper.resume": "Reprendre",
  "scraper.all": "Tout le catalogue",
  "scraper.clear": "Vider la file",
  "scraper.clear.confirm": "Retirer tous les jeux de la file du scraper ?",
  "scraper.recent": "Derniers jeux",
  "scraper.empty": "Aucun jeu traité pour l'instant.",
  "scraper.what.fields": "fiche",
  "scraper.line.found": "✓ {what}",
  "scraper.line.name_only": "≈ trouvé par le nom · {what}",
  "scraper.line.not_found": "✕ introuvable · réessai dans {days} j",
  "scraper.line.complete": "— rien de plus à chercher",
  "scraper.line.error": "⚠ {error}"
```

`en.json` :

```json
  "scraper.eyebrow": "Scraper",
  "scraper.title.running": "Fetching",
  "scraper.title.paused": "Paused",
  "scraper.title.idle": "Idle",
  "scraper.title.waiting": "Out of quota, resumes {at}",
  "scraper.queue": "Queue",
  "scraper.quota": "Today's ScreenScraper quota",
  "scraper.sources": "Sources",
  "scraper.only_empty": "Fill empty fields only",
  "scraper.account": "ScreenScraper account",
  "scraper.account.none": "Not signed in",
  "scraper.account.login": "ScreenScraper login (empty: forget the account)",
  "scraper.account.password": "ScreenScraper password",
  "scraper.no_dev": "No developer credentials: ScreenScraper is not asked (gameunite --scraper-login --dev).",
  "scraper.pause": "Pause",
  "scraper.resume": "Resume",
  "scraper.all": "Whole library",
  "scraper.clear": "Empty the queue",
  "scraper.clear.confirm": "Remove every game from the scraper queue?",
  "scraper.recent": "Latest games",
  "scraper.empty": "No game done yet.",
  "scraper.what.fields": "sheet",
  "scraper.line.found": "✓ {what}",
  "scraper.line.name_only": "≈ matched by name · {what}",
  "scraper.line.not_found": "✕ not found · retried in {days} d",
  "scraper.line.complete": "— nothing more to look for",
  "scraper.line.error": "⚠ {error}"
```

- [ ] **Step 6: Vérifier**

Run: `npm --prefix ui run check && npm --prefix ui test`
Expected: PASS.

- [ ] **Step 7: Commit**

```bash
git add ui/src
git commit -m "feat(ui): Scraper screen with progress, quota, account, pause and latest games"
```

---

### Task 20: Interface : lecteur de manuels PDF

**Files:**
- Modify: `ui/package.json`, `ui/package-lock.json` (pdfjs-dist)
- Create: `ui/src/lib/manual.ts`, `ui/src/lib/manual.test.ts`
- Modify: `ui/src/views/Manual.svelte` (remplace la vue vide de la tâche 17)
- Modify: `src-tauri/tauri.conf.json` (CSP), `ui/src/lib/i18n/fr.json`, `ui/src/lib/i18n/en.json`

- [ ] **Step 1: Dépendance**

Run: `npm --prefix ui install pdfjs-dist@4.10.38 --save-exact`
Expected: `ui/package.json` gagne `"pdfjs-dist": "4.10.38"` dans `dependencies`.

- [ ] **Step 2: Écrire les tests qui échouent**

`ui/src/lib/manual.test.ts` :

```ts
import { describe, expect, it } from "vitest";
import { ManualNav, ZOOMS } from "./manual";

describe("manual reader", () => {
  it("turns pages within the document", () => {
    const n = new ManualNav(3);
    expect(n.go(-1)).toBe(false);
    expect(n.go(1)).toBe(true);
    expect(n.go(5)).toBe(true);
    expect(n.page).toBe(3);
    expect(n.go(1)).toBe(false);
  });

  it("zooms and fits", () => {
    const n = new ManualNav(1);
    // A4 portrait page on a 1600 × 900 view.
    expect(n.scale(595, 842, 1600, 900)).toBeCloseTo(900 / 842);
    expect(n.scrolls).toBe(false);
    expect(n.zoomBy(1)).toBe(true);
    expect(n.scale(595, 842, 1600, 900)).toBeCloseTo((900 / 842) * ZOOMS[1]);
    expect(n.scrolls).toBe(true);
    n.zoomBy(-5);
    expect(n.zoom).toBe(0);
    n.toggleFit();
    expect(n.fit).toBe("width");
    expect(n.scale(595, 842, 1600, 900)).toBeCloseTo(1600 / 595);
    expect(n.scrolls).toBe(true);
  });
});
```

- [ ] **Step 3: Lancer les tests pour les voir échouer**

Run: `npm --prefix ui test`
Expected: FAIL (`./manual` absent).

- [ ] **Step 4: Pages et zoom**

`ui/src/lib/manual.ts` :

```ts
/** Zoom steps over the fitted size (LT / RT). */
export const ZOOMS = [1, 1.5, 2, 3];

export type Fit = "page" | "width";

/** Page, fit and zoom of the manual reader. */
export class ManualNav {
  page = 1;
  zoom = 0;
  fit: Fit = "page";

  constructor(public pages: number) {}

  /** False when already at the first or last page. */
  go(step: number): boolean {
    const p = Math.min(this.pages, Math.max(1, this.page + step));
    const moved = p !== this.page;
    this.page = p;
    return moved;
  }

  zoomBy(step: number): boolean {
    const z = Math.min(ZOOMS.length - 1, Math.max(0, this.zoom + step));
    const changed = z !== this.zoom;
    this.zoom = z;
    return changed;
  }

  /** A: whole page ↔ full width. */
  toggleFit(): void {
    this.fit = this.fit === "page" ? "width" : "page";
    this.zoom = 0;
  }

  scale(pageW: number, pageH: number, viewW: number, viewH: number): number {
    const base = this.fit === "page" ? Math.min(viewW / pageW, viewH / pageH) : viewW / pageW;
    return base * ZOOMS[this.zoom];
  }

  /** The page is larger than the view: the directions scroll. */
  get scrolls(): boolean {
    return this.fit === "width" || this.zoom > 0;
  }
}
```

- [ ] **Step 5: La vue**

`ui/src/views/Manual.svelte` :

```svelte
<script lang="ts">
  import { onMount, untrack } from "svelte";
  import * as pdfjs from "pdfjs-dist";
  import type { PDFDocumentProxy, RenderTask } from "pdfjs-dist";
  import workerUrl from "pdfjs-dist/build/pdf.worker.min.mjs?url";
  import type { Nav } from "../lib/bindings/Nav";
  import { t } from "../lib/i18n";
  import { ManualNav } from "../lib/manual";
  import { mediaUrl } from "../lib/media";
  import { ui } from "../lib/ui.svelte";

  pdfjs.GlobalWorkerOptions.workerSrc = workerUrl;

  let { id, active }: { id: number; active: boolean } = $props();
  let canvas = $state<HTMLCanvasElement>();
  let scroller = $state<HTMLElement>();
  let failed = $state(false);
  /** Bumped when the page, fit or zoom changes: the page is drawn again. */
  let rev = $state(0);
  let nav: ManualNav | null = null;
  let doc: PDFDocumentProxy | null = null;
  let task: RenderTask | null = null;

  onMount(() => {
    let dead = false;
    pdfjs
      .getDocument({ url: mediaUrl(id, "manual"), isEvalSupported: false })
      .promise.then((d) => {
        if (dead) {
          void d.destroy();
          return;
        }
        doc = d;
        nav = new ManualNav(d.numPages);
        rev++;
      })
      .catch(() => (failed = true));
    const onResize = () => rev++;
    window.addEventListener("resize", onResize);
    return () => {
      dead = true;
      window.removeEventListener("resize", onResize);
      task?.cancel();
      void doc?.destroy();
    };
  });

  async function render() {
    if (!doc || !nav || !canvas || !scroller) return;
    task?.cancel();
    const page = await doc.getPage(nav.page);
    const base = page.getViewport({ scale: 1 });
    const vp = page.getViewport({ scale: nav.scale(base.width, base.height, scroller.clientWidth, scroller.clientHeight) });
    const dpr = window.devicePixelRatio || 1;
    canvas.width = Math.floor(vp.width * dpr);
    canvas.height = Math.floor(vp.height * dpr);
    canvas.style.width = `${Math.floor(vp.width)}px`;
    canvas.style.height = `${Math.floor(vp.height)}px`;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;
    task = page.render({ canvasContext: ctx, viewport: vp, transform: dpr === 1 ? undefined : [dpr, 0, 0, dpr, 0, 0] });
    try {
      await task.promise;
    } catch {
      // Cancelled by a newer page.
    }
  }

  $effect(() => {
    void rev;
    untrack(() => void render());
  });

  const label = $derived.by(() => {
    void rev;
    if (failed) return t("manual.failed");
    return nav ? t("manual.page", { page: nav.page, pages: nav.pages }) : t("manual.loading");
  });

  function onNav(n: Nav): boolean {
    const v = nav;
    const el = scroller;
    if (!v || !el) return n !== "back";
    const turn = (step: number) => {
      if (v.go(step)) {
        el.scrollTo(0, 0);
        rev++;
      }
    };
    const scroll = (dx: number, dy: number) =>
      el.scrollBy({ left: dx * el.clientWidth * 0.2, top: dy * el.clientHeight * 0.2, behavior: "smooth" });
    switch (n) {
      case "tab_prev":
        turn(-1);
        return true;
      case "tab_next":
        turn(1);
        return true;
      case "left":
        if (v.scrolls) scroll(-1, 0);
        else turn(-1);
        return true;
      case "right":
        if (v.scrolls) scroll(1, 0);
        else turn(1);
        return true;
      case "up":
        if (v.scrolls) scroll(0, -1);
        return true;
      case "down":
        if (v.scrolls) scroll(0, 1);
        return true;
      case "page_prev":
        if (v.zoomBy(-1)) rev++;
        return true;
      case "page_next":
        if (v.zoomBy(1)) rev++;
        return true;
      case "accept":
        v.toggleFit();
        rev++;
        return true;
      default:
        return false;
    }
  }

  $effect(() => {
    if (!active) return;
    ui.navHook = onNav;
    return () => {
      if (ui.navHook === onNav) ui.navHook = null;
    };
  });
</script>

<div class="manual">
  <div class="manual-scroll" bind:this={scroller}><canvas bind:this={canvas}></canvas></div>
  <div class="manual-bar">{label}</div>
</div>
```

- [ ] **Step 6: CSP**

Dans `src-tauri/tauri.conf.json`, la CSP devient (pdf.js lit le PDF par `fetch` et peut compiler du WebAssembly pour certaines images ; son worker vient de l'application) :

```json
      "csp": "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; worker-src 'self' blob:; img-src 'self' data: blob: http://gu.localhost gu:; media-src http://gu.localhost gu:; style-src 'self' 'unsafe-inline'; font-src 'self' data:; connect-src ipc: http://ipc.localhost http://gu.localhost gu:"
```

- [ ] **Step 7: Textes**

`fr.json` : `"manual.page": "Page {page} / {pages}"`, `"manual.loading": "Ouverture du manuel…"`, `"manual.failed": "Impossible d'ouvrir le manuel"`.
`en.json` : `"manual.page": "Page {page} / {pages}"`, `"manual.loading": "Opening the manual…"`, `"manual.failed": "The manual cannot be opened"`.

- [ ] **Step 8: Vérifier**

Run: `npm --prefix ui run check && npm --prefix ui test && npm --prefix ui run build`
Expected: PASS ; `ui/dist/assets/` contient `pdf.worker.min-*.mjs`. À la main : un jeu avec un manuel (`downloaded_media/<système>/manuals/<jeu>.pdf`) → « Manuel » sur sa fiche → pages avec LB / RB, zoom LT / RT, A pleine largeur puis stick pour défiler, B revient à la fiche.

- [ ] **Step 9: Commit**

```bash
git add ui/package.json ui/package-lock.json ui/src src-tauri/tauri.conf.json
git commit -m "feat(ui): PDF manual reader with pages, zoom and fit at the gamepad"
```

---

### Task 21: CI, documentation, vérifications manuelles

**Files:**
- Modify: `.github/workflows/*.yml` (si besoin)
- Create: `docs/verifications/jalon-4.md`
- Modify: `docs/superpowers/specs/2026-11-11-gameunite-design.md` (§21), `README.md`

- [ ] **Step 1: CI**

Vérifier que le flux de travail Windows lance `cargo test --workspace` (le nouveau crate `gu-scraper` est pris par `members = ["crates/*", …]`) et `npm ci` dans `ui` (pour `pdfjs-dist`). Aucun test ne doit toucher le réseau : `grep -rn "ReqwestHttp::new" crates src-tauri` ne doit trouver que `http.rs`, `cli.rs` et `state.rs` (hors tests).

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace && npm --prefix ui run check && npm --prefix ui test && npm --prefix ui run build`
Expected: tout passe.

- [ ] **Step 2: Vérifications manuelles**

`docs/verifications/jalon-4.md` :

```markdown
# Jalon 4 — vérifications manuelles

À faire sur le PC de Wabfall avec `target/release/gameunite.exe` (`npm run tauri build -- --no-bundle`), ES-DE fermé sauf mention contraire. Identifiants de développeur ScreenScraper posés une fois : `gameunite --scraper-login --dev` (identifiant puis mot de passe sur deux lignes).

## Éditeur de fiche
- [ ] Menu → « Modifier la fiche… » sur un jeu : nom, genre (liste puis « Autre… »), joueurs, note, date (`20 03 2020`, puis `1994`), développeur, éditeur, description, adapté aux enfants, masqué ; chaque champ modifié montre ✎.
- [ ] X sur un champ modifié remet la valeur d'avant et retire ✎.
- [ ] Un champ modifié survit à un réimport (`gameunite --import`) ; un champ rétabli suit à nouveau ES-DE.
- [ ] Après fermeture de GameUnite, le `gamelist.xml` du système contient les éléments modifiés (`name`, `genre`, `players`, `rating`, `releasedate`…) et rien d'autre de changé (comparer avec `gamelist.xml.bak-gameunite`) ; ES-DE ouvert pendant la modification : écrit dans la minute qui suit sa fermeture.
- [ ] « Changer la jaquette… » : la capture devient la jaquette, visible tout de suite dans GameUnite et dans ES-DE ; l'ancienne est gardée en `.bak-gameunite`.
- [ ] Valeur refusée (date `32 13 2020`) : message « Valeur refusée », rien n'est changé.

## Jeux masqués
- [ ] « Masquer ce jeu » depuis sa fiche : retour à la liste, le jeu a disparu (accueil, console, recherche).
- [ ] « Afficher les jeux masqués » : il revient grisé, sa fiche dit « Masqué » ; « Ne plus masquer ce jeu » le rétablit ; ES-DE le cache aussi (`<hidden>true</hidden>`).
- [ ] En mode Kiosque ou Enfant, aucune de ces entrées n'apparaît et les jeux masqués restent cachés.

## Scraper
- [ ] Sans compte : Menu → « Scraper… » → Compte ScreenScraper, saisie de l'identifiant et du mot de passe (affiché en points) ; « Identifiants de développeur absents » n'apparaît pas.
- [ ] Vérifier les identifiants de système ScreenScraper de `crates/gu-scraper/src/platforms.rs` avec `systemesListe.php` (au moins snes, n64, gc, wii, nds, n3ds, psx, ps2, psp, megadrive, dreamcast, switch) ; corriger la table si un id diffère.
- [ ] « Récupérer les infos » sur un jeu sans fiche : description française, genre, date, jaquette, capture, logo, vidéo, manuel arrivent dans la minute ; les fichiers sont dans `downloaded_media/<système>/<type>/` et ES-DE les affiche.
- [ ] Une console entière (Menu sur sa page) : l'écran Scraper avance, les lignes disent ✓ / ≈ / ✕ / — ; un jeu déjà complet passe sans requête.
- [ ] « Ne remplir que les champs vides » décoché + « Tout le catalogue » : un nom ou un genre non verrouillé est remplacé, un champ verrouillé jamais.
- [ ] Quota : avec un compte au quota presque épuisé (ou en simulant 430 par un proxy), la file s'arrête sur « Quota atteint, reprise … », le jeu en cours reste en file, rien n'est marqué introuvable ; le lendemain elle reprend seule.
- [ ] Pendant une partie, le scraper s'arrête (`scrape_progress` immobile) et repart à la fin de la partie.
- [ ] Jeux PC (Epic, Ubisoft) : fiche LaunchBox (`Windows`) et images dans `%APPDATA%\GameUnite\media\pcgames\`.
- [ ] GameCube/Wii (`.rvz`) et PS2 (`.iso`) au nom de scène : trouvés par identifiant interne (`matched_by = id` dans `scrape_state`).
- [ ] Le journal (`%LOCALAPPDATA%\GameUnite\logs`) ne contient ni mot de passe ni URL de ScreenScraper.
- [ ] `gameunite --scrape system:gb` affiche une ligne par jeu et s'arrête proprement sur le quota.

## Manuels
- [ ] Un jeu avec un PDF : bouton « Manuel » sur sa fiche ; LB / RB et ← → tournent les pages, LT / RT zooment, A bascule pleine largeur, le stick fait défiler, B revient à la fiche.
- [ ] Clavier : flèches, Page précédente / suivante, `+` / `-`, Entrée, Échap.
- [ ] Un manuel de 100 pages reste fluide (pas plus d'une page dessinée à la fois).
- [ ] Le manuel se lit aussi en mode Enfant.
```

- [ ] **Step 3: Spec, §21**

À la fin de `docs/superpowers/specs/2026-11-11-gameunite-design.md` :

```markdown
## 21. Décisions prises pendant le jalon 4

- Éditeur : nom, description, genre, joueurs, note (demi-étoiles), date (`JJ MM AAAA` ou année seule, rangée `AAAA-MM-JJ`), développeur, éditeur, adapté aux enfants, masqué. Un champ modifié est verrouillé par colonne (`game_locks`) ; la valeur d'avant la première modification est gardée (`game_locks.original`) et « Rétablir » (X) la remet. Enregistrement immédiat, B ferme.
- Réécriture ES-DE : file `esde_dirty` par élément (`meta:<élément>`), pour l'éditeur comme pour le scraper ; la classification d'âge n'est jamais écrite (ES-DE ne l'a pas).
- Jeux masqués : `library.showHiddenGames` (menu rapide en attendant les Réglages du jalon 5), mode Complet seulement ; grisés dans les listes, « Masqué » sur la fiche.
- Jaquette : copie d'une autre image du jeu ou travail de scraper forcé (jaquette seule, en écrasant) ; anciennes images du même jeu et du même type gardées en `.bak-gameunite`.
- Médias : `downloaded_media` d'ES-DE si la compatibilité est active et ES-DE trouvé, sinon `<configuration>\media\` (toujours pour les jeux des boutiques) ; à l'import, les médias de GameUnite passent d'abord.
- Scraper : crate `gu-scraper` sans écriture (trait `Http`, `FakeHttp` pour les tests) ; sources dans l'ordre de `scraper.sources`, chacune interrogée seulement pour ce qui manque encore ; ScreenScraper par sommes (64 Mio au plus, fichier intérieur d'un zip à un fichier), LaunchBox par index SQLite local de `Metadata.zip` (Files.xml, Mame.xml, noms alternatifs ; descriptions anglaises, genres traduits), libretro par nom exact puis titre et région.
- Identifiants internes lus : disque GameCube/Wii, code NDS, série PS2 (ISO) ; titres par GameTDB et la base de PCSX2. PS1, Switch, 3DS et CHD : reportés.
- Identifiants ScreenScraper : développeur à la compilation (`GU_SS_DEVID`, `GU_SS_DEVPASSWORD`) ou dans le gestionnaire d'identifiants (`GameUnite` / `screenscraper-dev`) ; utilisateur dans `GameUnite` / `screenscraper`. Sans identifiants de développeur, la source est ignorée. Aucune URL de ScreenScraper n'est journalisée.
- Quota : arrêt à 15 requêtes du maximum ou sur 430 ; toute la file attend minuit (heure locale) + 5 min, sans rien marquer. Introuvable par source, réessayé après `scraper.retryDays` (30) jours ; un jeu demandé seul redemande toutes les sources.
- Fil `scraper` dans l'application, jamais pendant une partie (`scraper.duringGame`) ; `library_changed` tous les 20 jeux changés et à la fin. Ligne de commande : `--scrape all|system:<id>|<jeu> [--overwrite]`, `--scraper-login [--dev]`.
- Manuels : pdf.js 4.10.38, une page dessinée à la fois ; LB / RB et ← → pages, LT / RT zoom (1 à 3), A page entière ↔ pleine largeur ; CSP élargie (`connect-src` gu, `wasm-unsafe-eval`, worker).
- Réglages du scraper autres que « champs vides seulement » et le compte : `settings.json` seulement jusqu'au jalon 5.
```

- [ ] **Step 4: README**

Dans `README.md`, ajouter une section « Gestion de la bibliothèque » : éditeur de fiche (Menu → Modifier la fiche, X rétablit), jeux masqués, scraper (sources, compte, `gameunite --scraper-login [--dev]`, `gameunite --scrape …`, quota, réglages `scraper.*` de `settings.json` avec leurs valeurs par défaut), manuels PDF et leurs commandes.

- [ ] **Step 5: Commit**

```bash
git add docs README.md .github
git commit -m "docs: milestone 4 decisions, README and manual checks"
```

- [ ] **Step 6: Fin de branche**

Utiliser `superpowers:finishing-a-development-branch` (revue finale, puis fusion de `jalon-4` dans `main` avec l'accord de Wabfall).
