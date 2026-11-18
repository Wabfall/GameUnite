# Jalon 3 — salon et navigation : plan d'implémentation

> **Status:** done, merged into `main` in November 2026. The checkboxes below were not ticked as the work went: they are not open work.

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** tout ce qui sert au canapé au-delà du lancement : menu rapide (bouton Menu), filtres et tris complets enregistrables en collection « filtre », saut par lettre (LT / RT), Surprends-moi (Select), collections automatiques, collections perso éditables et réécrites en `custom-*.cfg`, écran de veille, modes Kiosque et Enfant protégés par un code de 4 boutons.

**Architecture:** le cœur garde la vérité. `gu-library` sait résoudre une collection automatique ou « filtre » en requête, éditer les collections perso (file d'écriture `esde_dirty_collections`), appliquer une **restriction** de mode (Enfant) à toutes les requêtes et lister les genres d'une vue. `gu-esde` écrit `custom-<nom>.cfg` et `CollectionSystemsCustom` ; `gu-app` ajoute réglages, code et verrouillage (`modes.rs`) et l'écriture des collections à la file ES-DE du jalon 2. `gu-input` émet Select et Menu au relâchement, seulement sans autre bouton. L'interface remplace les filtres locaux de `ListPage` par des requêtes au cœur, ajoute le menu rapide, les fenêtres de saisie (texte, filtres, code), le saut par lettre et l'écran de veille.

**Tech Stack:** Rust 1.95 (MSVC), rusqlite, serde, ts-rs 10, gilrs 0.11, Tauri 2 ; Svelte 5, TypeScript, Vitest.

---

## Prérequis

**Le jalon 2 doit être fusionné dans `main`** avant de commencer (le 11/11/2026 au soir, il était en cours d'exécution sur la branche `jalon-2`). Ce plan s'appuie sur ce que le jalon 2 ajoute, sous ces noms :

| Jalon 2 | Utilisé ici pour |
|---|---|
| `games.missing_since` (migration `0003_launch.sql`) | jeux absents exclus des requêtes |
| `AppState::wake_esde_writer`, `AppState::flush_esde`, `esde_sync::flush`, `FlushReport` | écriture des collections perso |
| `AppState::run_event`, `gu_events::Event::{ScreensaverStart, ScreensaverEnd}` | scripts de l'écran de veille |
| `AppState::set_game_emulator`, `set_system_emulator`, `set_disc` | verrouillés hors mode Complet |
| `ui.openModal`, `ui.closeModal`, `Modal`, `ChoiceModal.svelte`, `ChoiceOption` (`ui/src/lib/launch.ts`), `emulatorOptions` | menu rapide et fenêtres |
| `ui.session` (partie en cours) | pas d'écran de veille pendant une partie |
| `api.emulatorChoice`, `api.setGameEmulator` | entrée « Changer d'émulateur… » du menu rapide |

Si un de ces noms a changé pendant l'exécution du jalon 2, garder le nom réel et adapter les extraits de ce plan (le comportement attendu ne change pas).

## Critère de fin (spec §13, jalon 3)

À la manette seule, sans clavier : filtrer une console (genre, joueurs, note), trier, sauter de lettre en lettre, enregistrer le filtre et le retrouver en rangée d'accueil ; créer une collection, y ajouter et retirer des jeux, la renommer, la ranger dans un groupe, la retrouver dans ES-DE ; Surprends-moi depuis n'importe où ; l'écran de veille démarre et A lance le jeu affiché ; le mode Enfant ne montre que les jeux adaptés et ne se quitte qu'avec le code. Vérifications manuelles : `docs/verifications/jalon-3.md` (tâche 18).

## Décisions prises pour ce plan

- **Collections automatiques** : quatre lignes de `collections` créées par la migration 0004, `kind = 'auto'`, noms techniques `auto:all`, `auto:favorites`, `auto:recent`, `auto:multiplayer` (le `:` est interdit dans un nom de fichier Windows : aucune collection ES-DE ne peut avoir ce nom), règles dans `rules_json` (`{"auto":"recent"}`). L'interface traduit leur nom (`collection.auto.<clé>`). Elles se masquent (`collections.hidden`), ne se renomment ni ne se suppriment, restent en tête (`sort_order` négatifs). « Derniers joués » = les 50 derniers jeux lancés ; « Multijoueur » = 3 joueurs et plus.
- **Collections « filtre »** : `kind = 'filter'`, `rules_json = {"filter": GameFilter, "sort": SortBy}`. Une requête (`GameQuery.collection`) sur une collection auto ou filtre est réécrite en conditions ; seule une collection perso fait une jointure sur `collection_games`. Le tri `position` d'une telle collection est son tri propre. Elles servent de rangée d'accueil par leur nom (`{"type":"collection","collection":"<nom>"}`), comme les autres.
- **Origine d'une collection perso** : colonne `collections.source` : `esde` (lue dans un `custom-*.cfg`, ou déjà écrite par GameUnite) ou `gameunite` (créée ou renommée dans GameUnite, pas encore écrite). L'import ne supprime et ne remplace que les collections `esde`, saute celles dont une écriture est en attente, et garde les jeux qu'ES-DE ne peut pas lister (jeux des boutiques, `games.source <> 'esde'`). Une collection ES-DE qui porte le nom d'une collection GameUnite (filtre, ou perso pas encore écrite) est ignorée : celle de GameUnite gagne. L'ordre n'est lu qu'à la création : déplacer une collection dans GameUnite ne se perd pas au prochain import.
- **Réécriture ES-DE des collections** : file `esde_dirty_collections(name)`, un nom par fichier à réécrire (collection existante) ou à retirer (plus de collection de ce nom) ; le nom vide `''` signale un changement d'ordre seul. Écrite par le même fil que les gamelists (jalon 2), jamais pendant qu'ES-DE tourne : d'abord les retraits (un renommage qui ne change que la casse ne doit pas effacer le nouveau fichier sous Windows), puis les écritures (fichier temporaire, ancien gardé en `.bak-gameunite`), puis `CollectionSystemsCustom` d'`es_settings.xml` (sauvegarde `es_settings.xml.bak-gameunite`) : une collection nouvelle pour ES-DE y est ajoutée (sinon ES-DE ne l'affiche pas), une collection retirée en sort, l'ordre suit celui de GameUnite, les noms qu'ES-DE affiche et que GameUnite ne connaît pas gardent leur place à la fin ; une collection qu'ES-DE masquait (absente de la liste) n'y est pas ajoutée. Un renommage repasse la collection en `source = 'gameunite'` (son nouveau nom est nouveau pour ES-DE). Sans ES-DE détecté ou avec `esde.writeBack` à faux, rien n'est écrit et les collections restent `gameunite`.
- **Noms de collection** : 1 à 60 caractères, sans espace au début ni à la fin, sans `\ / : * ? " < > | ,` ni caractère de contrôle (nom de fichier Windows et liste séparée par des virgules d'ES-DE), unique sans tenir compte de la casse. Erreurs typées renvoyées comme codes (`name_invalid`, `name_taken`, `not_editable`, `not_found`, `mode_locked`) et traduites par l'interface (`error.<code>`).
- **Filtres et tris** : `GameQuery` gagne `genres` (n'importe lequel, contenu dans le texte du genre), `systems` (n'importe laquelle), `text` (recherche FTS), `with_art`, `with_video`. `GameFilter` (genres, consoles, joueurs minimum, note minimale, favoris, jamais lancés, texte) est l'état du panneau de filtres et le contenu d'une collection filtre. Les listes (console, collection, favoris) sont désormais filtrées et triées **par le cœur** ; la liste entière reste chargée (10 000 jeux au plus) et affichée par tranches de 120 comme au jalon 1b. Tris : nom, note, sortie, dernière partie, temps de jeu, parties, ajout, et ordre de la collection. Le tri par nom ignore les accents (`sort_name` sans diacritiques ; recalculé au prochain import).
- **Pastilles d'une liste** : Tous, Favoris, Mieux notés (note ≥ 0,8), Jamais lancés (et une pastille par console sur la page Favoris), « Filtre perso » quand le filtre ne correspond à aucune, « Tri : … » (A fait passer au tri suivant), « Filtrer… » (ouvre le panneau) et « Surprends-moi ». Page de console : tri par nom par défaut (comme ES-DE) ; collection : son ordre ; favoris : nom.
- **Saut par lettre** : seulement dans une liste triée par nom (sinon un message le dit) ; lettre = première lettre du nom sans accent, `#` pour le reste ; LT / RT vont à la lettre précédente / suivante présente, la lettre s'affiche en grand 0,8 s, une réglette à droite montre les lettres présentes et la lettre courante. « Aller à la lettre… » du menu rapide propose la liste des lettres (et passe au tri par nom si besoin).
- **Select et Menu** : émis par `gu-input` au **relâchement**, seulement si aucun autre bouton ni direction n'a été pressé pendant l'appui (spec §7.3) : les combos de Moonlight et le combo de sortie du jalon 2 ne déclenchent ni Surprends-moi ni le menu. Clavier : R Surprends-moi, F10 ou la touche Menu le menu rapide, Page précédente / suivante les lettres.
- **Surprends-moi** : dans une liste, un jeu au hasard de la liste affichée (filtres compris) ; ailleurs (accueil, onglets sans liste, fiche), un jeu au hasard de tout le catalogue visible. Ouvre sa fiche.
- **Menu rapide** : une fenêtre de choix (celle du jalon 2) titrée par ce qui a le focus. Entrées selon le contexte et le mode : Surprends-moi ; Filtrer et trier…, Aller à la lettre… (dans une liste) ; Ajouter à une collection…, Retirer de « X » (fiche ou vignette de jeu, page d'une collection perso), Changer d'émulateur… (jeu) ; Renommer…, Supprimer…, Monter, Descendre, Groupe…, Masquer (collection) ; Afficher les collections masquées (onglet Collections) ; Écran de veille ; Mode…, Changer le code… ; Quitter GameUnite. En Kiosque et Enfant, seules restent Surprends-moi, filtres, lettre, écran de veille, Mode… et Quitter. « Modifier la fiche », « Scraper », « Masquer ce jeu » et « Réglages » arrivent aux jalons 4 et 5.
- **Modes** : `interface.mode` (`full`, `kiosk`, `kid`) et `interface.code` (4 touches parmi `up`, `down`, `left`, `right`, `accept`, `favorite`, `sound`, `tab_prev`, `tab_next`) dans `settings.json`. Passer du mode Complet à un autre ne demande pas de code, sauf s'il n'y en a pas encore : on le choisit (saisi deux fois). Quitter Kiosque ou Enfant demande le code ; 3 erreurs bloquent la saisie 30 s (dans le cœur : relancer l'interface ne lève pas le blocage, relancer GameUnite si). Le cœur applique tout : en mode Enfant, une **restriction** filtre toutes les requêtes (jeux `kid_friendly`, ou `age_rating` ≤ `kid.maxAge` quand ce réglage existe), `game(id)` renvoie `None` pour un jeu non autorisé, seules les rangées `visibleInKidMode` de l'accueil restent, et `kid.collections` (si non vide) limite les collections visibles ; en Kiosque et Enfant, toute édition (collections, choix d'émulateur et de disque) est refusée (`mode_locked`). B annule la saisie du code. Les réglages de l'accueil par défaut rendent visibles en mode Enfant : Continuer, Favoris, Consoles, Collections, Les mieux notés, Au hasard.
- **Écran de veille** : `screensaver.delayMin` (10 ; 0 = jamais), `screensaver.kind` (`video` ou `slideshow`), `screensaver.source` (`all`, `favorites`, `collection:<nom>`), dans `settings.json` seulement (l'écran Réglages arrive au jalon 5) ; l'entrée « Écran de veille » du menu rapide le lance tout de suite. Démarre après le délai sans action (manette, clavier, souris, toucher), jamais pendant une partie (`ui.session`), ni fenêtre cachée. Vidéos : 40 jeux au hasard qui ont une vidéo, chacune jusqu'à sa fin (45 s au plus), sans son ; s'il n'y en a aucune, diaporama. Diaporama : illustrations (fanart ou capture) 8 s chacune, zoom lent. Nom, console, année, genre en bas à gauche, heure en haut à droite. A lance le jeu affiché ; tout autre bouton, touche ou mouvement de souris revient à l'interface sans autre effet. Scripts `screensaver-start` et `screensaver-end` lancés sans attendre.
- **Écran Collections** : groupes dans l'ordre de leur première collection, collections automatiques en tête dans le groupe par défaut ; collections masquées affichées en grisé quand « Afficher les collections masquées » est actif.

## Fichiers

```
crates/gu-library/migrations/0004_collections.sql  (nouveau) hidden, source, file ES-DE, collections auto
crates/gu-library/src/
  lib.rs                 migration 0004, restriction, LibraryError::Invalid, sort_name sans accents, module collections
  query.rs               Restriction, visible_sql, GameQuery (genres, systems, text, with_art, with_video),
                         GameFilter, collections auto et filtre, collections(include_hidden), genres(), is_visible()
  collections.rs         (nouveau) création, renommage, suppression, membres, ordre, groupe, masquage, file ES-DE
  import.rs              synchronisation des collections ES-DE (source, file, jeux des boutiques)
  home.rs                rangées en mode Enfant, collection par nom quel que soit son type
  search.rs              restriction
crates/gu-esde/src/
  collections.rs         écriture et retrait de custom-<nom>.cfg
  settings.rs            CollectionSystemsCustom : nouvel ordre, réécriture
crates/gu-app/src/
  settings.rs            interface (mode, code), kid, screensaver
  modes.rs               (nouveau) code, verrouillage, restriction d'un mode
  esde_sync.rs           flush_collections
  home_default.json      visibleInKidMode
  lib.rs                 module modes
crates/gu-input/src/
  solo.rs                (nouveau) Select et Menu au relâchement
  thread.rs, lib.rs
src-tauri/src/
  state.rs               restriction, modes, collections, genres, écran de veille, verrous d'édition
  commands.rs events.rs main.rs
ui/src/
  lib/api.ts lib/ui.svelte.ts lib/glyphs.ts lib/i18n/{fr,en}.json
  lib/collections.ts     (nouveau) nom affiché, droits d'édition
  lib/filters.ts         (nouveau) préréglages, fusion base + filtre, tris, description
  lib/letters.ts         (nouveau) lettres et sauts
  lib/listctl.ts         (nouveau) contrôle de la liste de la vue active
  lib/menu.ts            (nouveau) entrées du menu rapide
  lib/quickmenu.ts       (nouveau) actions du menu rapide
  lib/code.ts            (nouveau) touches du code
  lib/screensaver.ts     (nouveau) inactivité
  components/OnScreenKeyboard.svelte TextModal.svelte FilterModal.svelte CodeModal.svelte
             LetterJump.svelte Screensaver.svelte              (nouveaux)
  components/ListPage.svelte ChoiceModal.svelte CollectionTile.svelte Hints.svelte
  views/SystemPage.svelte CollectionPage.svelte Favorites.svelte Collections.svelte Search.svelte Home.svelte Game.svelte
  App.svelte main.ts styles/salon.css
docs/verifications/jalon-3.md                     (nouveau)
docs/superpowers/specs/2026-11-11-gameunite-design.md   §20 décisions du jalon 3
README.md                                         collections, modes, écran de veille
```

## Rappels d'environnement

- Dépôt : `C:\Users\Wabfall\Documents\Git\GameUnite`. `cargo` est dans `~/.cargo/bin`, absent du PATH de Git Bash : préfixer `export PATH="$HOME/.cargo/bin:$PATH";` aux commandes Bash.
- Code, identifiants et messages de commit en anglais ; textes de l'interface en français et en anglais ; docs en français.
- Avant chaque commit Rust : `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`. Avant chaque commit d'interface : `npm --prefix ui run check` et `npm --prefix ui test`.
- `cargo test` régénère les types TypeScript dans `ui/src/lib/bindings/` (ts-rs) : les committer avec le code Rust qui les change.
- Branche de travail : `jalon-3` (créée à la tâche 1, depuis `main` après la fusion du jalon 2).

---

### Task 1: Branche, migration 0004 et import des collections ES-DE

**Files:**
- Create: `crates/gu-library/migrations/0004_collections.sql`
- Modify: `crates/gu-library/src/lib.rs` (MIGRATIONS, test de migration)
- Modify: `crates/gu-library/src/import.rs` (`sync_collections`, tests)

- [ ] **Step 1: Créer la branche**

```bash
cd /c/Users/Wabfall/Documents/Git/GameUnite && git checkout main && git pull --ff-only && git log --oneline -1 && git checkout -b jalon-3
```

Expected : le dernier commit de `main` est la fusion du jalon 2 (`Merge branch 'jalon-2'…`). Sinon, s'arrêter : le jalon 2 n'est pas fusionné.

- [ ] **Step 2: Écrire la migration**

`crates/gu-library/migrations/0004_collections.sql` :

```sql
-- Automatic collections can be hidden; any collection can be.
ALTER TABLE collections ADD COLUMN hidden INTEGER NOT NULL DEFAULT 0;

-- 'esde': read from (or already written to) a custom-<name>.cfg.
-- 'gameunite': made or renamed in GameUnite and not written to ES-DE yet; imports leave it alone.
ALTER TABLE collections ADD COLUMN source TEXT NOT NULL DEFAULT 'esde';
UPDATE collections SET source = 'gameunite' WHERE kind <> 'custom';

-- custom-<name>.cfg files to rewrite (the collection exists) or remove (it does not);
-- '' means only the order of CollectionSystemsCustom changed.
CREATE TABLE esde_dirty_collections (name TEXT PRIMARY KEY);

-- Automatic collections (spec §8). ':' cannot appear in an ES-DE collection (file name).
INSERT OR IGNORE INTO collections (name, kind, rules_json, sort_order, source) VALUES
    ('auto:all', 'auto', '{"auto":"all"}', -40, 'gameunite'),
    ('auto:favorites', 'auto', '{"auto":"favorites"}', -30, 'gameunite'),
    ('auto:recent', 'auto', '{"auto":"recent"}', -20, 'gameunite'),
    ('auto:multiplayer', 'auto', '{"auto":"multiplayer"}', -10, 'gameunite');
```

Dans `crates/gu-library/src/lib.rs`, ajouter `include_str!("../migrations/0004_collections.sql"),` à la fin de `MIGRATIONS`. Dans le test `migrating_an_old_database_makes_a_backup`, remplacer l'assertion sur la version par :

```rust
        assert_eq!(lib.schema_version().unwrap(), MIGRATIONS.len() as i64);
```

- [ ] **Step 3: Écrire le test qui échoue**

Dans le module de tests de `crates/gu-library/src/import.rs`, ajouter :

```rust
    fn members(lib: &Library, name: &str) -> Vec<String> {
        let mut v: Vec<String> = lib
            .conn
            .prepare(
                "SELECT g.path FROM collection_games cg JOIN games g ON g.id = cg.game_id \
                 JOIN collections c ON c.id = cg.collection_id WHERE c.name = ?1",
            )
            .unwrap()
            .query_map([name], |r| r.get(0))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        v.sort();
        v
    }

    #[test]
    fn imports_respect_gameunite_collections_pending_writes_and_store_games() {
        let mut lib = Library::open_in_memory().unwrap();
        let col = |name: &str, paths: &[&str]| ImportCollection {
            name: name.into(),
            games: paths
                .iter()
                .map(|p| ("snes".to_string(), p.to_string()))
                .collect(),
        };
        let mut portal = ImportGame::new("steam:400", "Portal", "steam");
        portal.launch_uri = Some("steam://rungameid/400".into());
        let batch = |cols: Vec<ImportCollection>| ImportBatch {
            systems: vec![
                system("snes", vec![game("A.zip", "A"), game("B.zip", "B")]),
                system("pcgames", vec![portal.clone()]),
            ],
            collections: cols,
        };
        lib.apply_import(&batch(vec![col("RPG", &["A.zip"]), col("Pending", &["A.zip"])]), 1)
            .unwrap();
        assert_eq!(
            count(&lib, "SELECT count(*) FROM collections WHERE kind = 'auto'"),
            4,
            "automatic collections come with the schema"
        );

        // Made in GameUnite, a store game added to an ES-DE collection, an edit waiting for ES-DE.
        lib.conn
            .execute_batch(
                "INSERT INTO collections (name, kind, source) VALUES ('Mine', 'custom', 'gameunite');
                 INSERT INTO collection_games (collection_id, game_id, position)
                   SELECT c.id, g.id, 9 FROM collections c, games g WHERE c.name = 'RPG' AND g.path = 'steam:400';
                 INSERT INTO collection_games (collection_id, game_id, position)
                   SELECT c.id, g.id, 1 FROM collections c, games g WHERE c.name = 'Pending' AND g.path = 'B.zip';
                 INSERT INTO esde_dirty_collections (name) VALUES ('Pending');",
            )
            .unwrap();

        lib.apply_import(&batch(vec![col("RPG", &["B.zip"]), col("Mine", &["A.zip"])]), 2)
            .unwrap();
        assert_eq!(members(&lib, "RPG"), vec!["B.zip", "steam:400"], "store game kept");
        assert_eq!(members(&lib, "Mine"), Vec::<String>::new(), "GameUnite's wins");
        assert_eq!(
            members(&lib, "Pending"),
            vec!["A.zip", "B.zip"],
            "absent from ES-DE but waiting to be written: kept as is"
        );
        let order: Vec<String> = lib
            .conn
            .prepare("SELECT name FROM collections WHERE kind = 'custom' ORDER BY sort_order, name")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        assert_eq!(order[0], "RPG", "existing collections keep their place");
    }
```

Dans le test `collections_follow_the_batch`, remplacer `count(&lib, "SELECT count(*) FROM collections")` par `count(&lib, "SELECT count(*) FROM collections WHERE kind = 'custom'")`.

- [ ] **Step 4: Lancer les tests pour les voir échouer**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-library imports_respect`
Expected: FAIL (`Mine` reçoit A.zip, `steam:400` disparaît de RPG, `Pending` est remplacée).

- [ ] **Step 5: Réécrire `sync_collections`**

Dans `crates/gu-library/src/import.rs`, remplacer toute la fonction `sync_collections` par :

```rust
/// ES-DE's custom collections. Only collections that live in ES-DE (`source = 'esde'`) are
/// replaced or removed; those with a write to ES-DE pending are left alone; members ES-DE cannot
/// list (store games) stay. The order is read only when a collection is created.
fn sync_collections(tx: &Transaction, cols: &[ImportCollection]) -> Result<()> {
    let names: HashSet<&str> = cols.iter().map(|c| c.name.as_str()).collect();
    let pending: HashSet<String> = tx
        .prepare("SELECT name FROM esde_dirty_collections")?
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let existing: Vec<(i64, String)> = tx
        .prepare("SELECT id, name FROM collections WHERE kind = 'custom' AND source = 'esde'")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (id, name) in &existing {
        if !names.contains(name.as_str()) && !pending.contains(name) {
            tx.execute("DELETE FROM collections WHERE id = ?1", [id])?;
        }
    }
    let mut next_order: i64 = tx.query_row(
        "SELECT COALESCE(MAX(sort_order), -1) + 1 FROM collections",
        [],
        |r| r.get(0),
    )?;
    let mut find = tx.prepare_cached("SELECT id FROM games WHERE system_id = ?1 AND path = ?2")?;
    let mut add = tx.prepare_cached(
        "INSERT OR IGNORE INTO collection_games (collection_id, game_id, position) VALUES (?1, ?2, ?3)",
    )?;
    for c in cols {
        if pending.contains(&c.name) {
            continue;
        }
        let row: Option<(i64, String, String)> = tx
            .query_row(
                "SELECT id, kind, source FROM collections WHERE name = ?1",
                [&c.name],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;
        let id = match row {
            None => {
                let id = tx.query_row(
                    "INSERT INTO collections (name, kind, sort_order, source) \
                     VALUES (?1, 'custom', ?2, 'esde') RETURNING id",
                    params![c.name, next_order],
                    |r| r.get::<_, i64>(0),
                )?;
                next_order += 1;
                id
            }
            Some((id, kind, source)) if kind == "custom" && source == "esde" => id,
            // A GameUnite collection or filter of the same name wins.
            Some(_) => continue,
        };
        tx.execute(
            "DELETE FROM collection_games WHERE collection_id = ?1 \
             AND game_id IN (SELECT id FROM games WHERE source = 'esde')",
            [id],
        )?;
        for (pos, (system, path)) in c.games.iter().enumerate() {
            if let Some(game) = find
                .query_row(params![system, path], |r| r.get::<_, i64>(0))
                .optional()?
            {
                add.execute(params![id, game, pos as i64])?;
            }
        }
    }
    Ok(())
}
```

- [ ] **Step 6: Lancer les tests**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-library`
Expected: PASS, sauf les tests qui supposaient une seule collection en base : `query::tests::collection_keeps_its_order` (`cols.len() == 1`) et `query::tests::art_game_is_the_best_rated_with_an_illustration` (`collections()[0]`), `home::tests::default_shapes_titles_and_skips` (`rows[3].collections.len() == 1`). Les corriger :

- `collection_keeps_its_order` : `let cols: Vec<_> = lib.collections().unwrap().into_iter().filter(|c| c.kind == "custom").collect();`
- `art_game_is_the_best_rated_with_an_illustration` : `lib.collections().unwrap().into_iter().find(|c| c.name == "Canapé").unwrap().art_game`
- `default_shapes_titles_and_skips` : `assert!(rows[3].collections.iter().any(|c| c.name == "Canapé"));`

Et dans `src-tauri/src/state.rs`, test `imports_and_answers_the_interface` : `assert!(s.collections().unwrap().iter().any(|c| c.name == "Canapé"));`.

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test --workspace`
Expected: PASS. (Les collections automatiques apparaissent déjà dans `collections()`, avec 0 jeu tant que la tâche 3 ne les résout pas : l'interface masque les collections vides.)

- [ ] **Step 7: Commit**

```bash
export PATH="$HOME/.cargo/bin:$PATH"; cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
git add crates/gu-library src-tauri/src/state.rs
git commit -m "feat(library): automatic collections, collection source and ES-DE write queue; imports keep GameUnite's collections"
```

---

### Task 2: Restriction de mode, visibilité commune et nouveaux filtres de `GameQuery`

**Files:**
- Modify: `crates/gu-library/src/lib.rs` (champ `restriction`, `LibraryError::Invalid`)
- Modify: `crates/gu-library/src/query.rs` (`Restriction`, `visible_sql`, `GameQuery`, `filter_sql`, `systems`, `is_visible`)
- Modify: `crates/gu-library/src/search.rs` (`search`, `similar`)
- Modify: `crates/gu-library/src/home.rs` (rangées en mode Enfant)

- [ ] **Step 1: Écrire les tests qui échouent**

Dans le module de tests de `crates/gu-library/src/query.rs` :

```rust
    #[test]
    fn kid_restriction_applies_everywhere() {
        let mut lib = lib();
        lib.conn
            .execute_batch(
                "UPDATE games SET kid_friendly = 1 WHERE path = 'Mario.zip';
                 UPDATE games SET age_rating = 3 WHERE path = 'Bomberman.zip';",
            )
            .unwrap();
        lib.set_restriction(Restriction {
            kid_only: true,
            max_age: None,
        });
        assert_eq!(names(&lib.list_games(&GameQuery::default()).unwrap()), vec!["Mario 64"]);
        assert_eq!(
            lib.systems().unwrap().iter().map(|s| s.game_count).sum::<i64>(),
            1
        );
        assert!(lib.search("zelda", 0, 10).unwrap().is_empty());
        let zelda = lib.game_id("snes", "Zelda.zip").unwrap().unwrap();
        assert!(!lib.is_visible(zelda).unwrap());
        assert!(lib.similar(zelda, 10).unwrap().is_empty());

        lib.set_restriction(Restriction {
            kid_only: true,
            max_age: Some(7),
        });
        assert_eq!(
            names(&lib.list_games(&GameQuery::default()).unwrap()),
            vec!["Bomberman", "Mario 64"],
            "rated 3+, allowed up to 7"
        );

        lib.set_restriction(Restriction::default());
        assert_eq!(lib.count_games(&GameQuery::default()).unwrap(), 3);
        assert!(lib.is_visible(zelda).unwrap());
    }

    #[test]
    fn genres_systems_text_and_media_filters() {
        let lib = lib();
        let q = |f: &dyn Fn(&mut GameQuery)| {
            let mut q = GameQuery::default();
            f(&mut q);
            names(&lib.list_games(&q).unwrap())
                .into_iter()
                .map(String::from)
                .collect::<Vec<_>>()
        };
        assert_eq!(
            q(&|q| q.genres = vec!["aventure".into(), "course".into()]),
            vec!["Zelda"]
        );
        assert_eq!(q(&|q| q.systems = vec!["n64".into()]), vec!["Mario 64"]);
        assert_eq!(q(&|q| q.text = Some("bomb".into())), vec!["Bomberman"]);
        assert_eq!(q(&|q| q.text = Some("  ".into())).len(), 3, "blank text filters nothing");
        assert!(q(&|q| q.with_art = true).is_empty(), "covers only");
        assert!(q(&|q| q.with_video = true).is_empty());
    }
```

Dans le module de tests de `crates/gu-library/src/home.rs` :

```rust
    #[test]
    fn kid_mode_keeps_only_allowed_rows() {
        let mut lib = lib();
        lib.conn.execute("UPDATE games SET kid_friendly = 1", []).unwrap();
        lib.set_restriction(crate::Restriction {
            kid_only: true,
            max_age: None,
        });
        let rows = lib
            .home_rows(
                &spec(r#"{"rows":[{"type":"systems","visibleInKidMode":true},{"type":"random"}]}"#),
                2000,
            )
            .unwrap();
        let kinds: Vec<&str> = rows.iter().map(|r| r.kind.as_str()).collect();
        assert_eq!(kinds, vec!["systems"]);
    }
```

- [ ] **Step 2: Lancer les tests pour les voir échouer**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-library`
Expected: FAIL à la compilation (`Restriction`, `set_restriction`, `genres`… n'existent pas).

- [ ] **Step 3: Restriction et erreur typée dans `lib.rs`**

Dans `crates/gu-library/src/lib.rs` :

1. `pub use query::{…}` exporte aussi `GameFilter, GenreCount, Restriction` (la première existe dès cette tâche, les deux autres arrivent aux tâches 3 et 5 : ajouter chaque nom quand il existe).
2. `LibraryError` gagne une variante :

```rust
    /// A refused edit; the text is a code the interface translates (`error.<code>`).
    #[error("{0}")]
    Invalid(&'static str),
```

3. `Library` gagne un champ et deux méthodes :

```rust
pub struct Library {
    pub(crate) conn: Connection,
    pub(crate) restriction: query::Restriction,
}
```

Dans `open_read_only` et `init`, construire avec `Self { conn, restriction: query::Restriction::default() }` (et `let mut lib = Self { conn, restriction: query::Restriction::default() };` dans `init`). Dans `impl Library` :

```rust
    /// What every query lets through (Kid mode).
    pub fn set_restriction(&mut self, r: query::Restriction) {
        self.restriction = r;
    }

    pub fn restriction(&self) -> query::Restriction {
        self.restriction
    }
```

- [ ] **Step 4: `Restriction`, `visible_sql` et `GameQuery` dans `query.rs`**

Après les `use` de `crates/gu-library/src/query.rs` :

```rust
/// What the current mode lets the interface see (spec §8, Kid mode).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Restriction {
    pub kid_only: bool,
    /// With `kid_only`: games rated for this age or less are allowed too.
    pub max_age: Option<u8>,
}

/// Conditions on `g` every listed game meets: present, allowed by the mode and, unless
/// `include_hidden`, not hidden and on a shown system.
pub(crate) fn visible_sql(r: Restriction, include_hidden: bool) -> String {
    let mut s = String::from("g.missing_since IS NULL");
    if !include_hidden {
        s.push_str(
            " AND g.hidden = 0 AND g.system_id IN (SELECT id FROM systems WHERE hidden = 0)",
        );
    }
    if r.kid_only {
        match r.max_age {
            Some(age) => s.push_str(&format!(
                " AND (g.kid_friendly = 1 OR (g.age_rating IS NOT NULL AND g.age_rating <= {age}))"
            )),
            None => s.push_str(" AND g.kid_friendly = 1"),
        }
    }
    s
}
```

`GameQuery` gagne cinq champs (après `added_since`) :

```rust
    /// Any of these, found inside the genre text (case-insensitive for ASCII).
    pub genres: Vec<String>,
    /// Any of these systems.
    pub systems: Vec<String>,
    /// Full-text search (name, file, developer, publisher, genre, system).
    pub text: Option<String>,
    /// Only games with a fanart or a screenshot.
    pub with_art: bool,
    /// Only games with a video.
    pub with_video: bool,
```

et `Default` les initialise : `genres: Vec::new(), systems: Vec::new(), text: None, with_art: false, with_video: false,`.

Remplacer `impl GameQuery { fn filter_sql … }` par :

```rust
impl GameQuery {
    /// `(join, where, params)` in placeholder order. `custom`: a custom collection to join;
    /// `extra`: one more condition from an automatic collection.
    pub(crate) fn filter_sql(
        &self,
        r: Restriction,
        custom: Option<i64>,
        extra: Option<&str>,
    ) -> (String, String, Vec<Value>) {
        let mut join = String::new();
        let mut conds: Vec<String> = vec![visible_sql(r, self.include_hidden)];
        let mut params = Vec::new();
        if let Some(c) = custom {
            join.push_str(
                " JOIN collection_games cg ON cg.game_id = g.id AND cg.collection_id = ?",
            );
            params.push(Value::Integer(c));
        }
        if let Some(e) = extra {
            conds.push(e.to_string());
        }
        if let Some(s) = &self.system {
            conds.push("g.system_id = ?".into());
            params.push(Value::Text(s.clone()));
        }
        if !self.systems.is_empty() {
            conds.push(format!(
                "g.system_id IN ({})",
                vec!["?"; self.systems.len()].join(", ")
            ));
            params.extend(self.systems.iter().map(|s| Value::Text(s.clone())));
        }
        if self.favorites_only {
            conds.push("COALESCE(u.favorite, 0) = 1".into());
        }
        if self.never_played {
            conds.push("COALESCE(u.play_count, 0) = 0".into());
        }
        if self.played_only {
            conds.push("u.last_played IS NOT NULL".into());
        }
        if let Some(r) = self.min_rating {
            conds.push("g.rating >= ?".into());
            params.push(Value::Real(r as f64));
        }
        if let Some(p) = self.min_players {
            conds.push("g.players_max >= ?".into());
            params.push(Value::Integer(p as i64));
        }
        if let Some(g) = &self.genre {
            conds.push("g.genre LIKE ?".into());
            params.push(Value::Text(format!("%{g}%")));
        }
        if !self.genres.is_empty() {
            conds.push(format!(
                "({})",
                vec!["g.genre LIKE ?"; self.genres.len()].join(" OR ")
            ));
            params.extend(self.genres.iter().map(|g| Value::Text(format!("%{g}%"))));
        }
        if let Some(t) = self.added_since {
            conds.push("g.added_at >= ?".into());
            params.push(Value::Integer(t));
        }
        if let Some(fts) = self.text.as_deref().and_then(crate::search::fts_query) {
            conds.push("g.id IN (SELECT rowid FROM games_fts WHERE games_fts MATCH ?)".into());
            params.push(Value::Text(fts));
        }
        if self.with_art {
            conds.push(
                "EXISTS (SELECT 1 FROM media m WHERE m.game_id = g.id AND m.kind IN ('fanart', 'screenshot'))"
                    .into(),
            );
        }
        if self.with_video {
            conds.push(
                "EXISTS (SELECT 1 FROM media m WHERE m.game_id = g.id AND m.kind = 'video')".into(),
            );
        }
        (join, conds.join(" AND "), params)
    }
}
```

`list_games` et `count_games` appellent provisoirement `q.filter_sql(self.restriction, q.collection, None)` (la tâche 3 les fait passer par la résolution des collections).

`systems()` : construire la requête par `format!` avec `let visible = visible_sql(self.restriction, false);` et, dans les deux sous-requêtes, remplacer la condition `g.hidden = 0 AND g.missing_since IS NULL` par `{visible}` :

```rust
        let visible = visible_sql(self.restriction, false);
        let sql = format!(
            "SELECT s.id, s.name, s.full_name, s.manufacturer, s.year, s.sort_order, s.alt_emulator, \
             (SELECT COUNT(*) FROM games g WHERE g.system_id = s.id AND {visible}), \
             (SELECT g.id FROM games g WHERE g.system_id = s.id AND {visible} \
              AND EXISTS (SELECT 1 FROM media m WHERE m.game_id = g.id AND m.kind IN ('fanart', 'screenshot')) \
              ORDER BY g.rating IS NULL, g.rating DESC, g.sort_name LIMIT 1) \
             FROM systems s WHERE s.hidden = 0 ORDER BY s.sort_order"
        );
        let mut stmt = self.conn.prepare(&sql)?;
```

(garder les colonnes et le reste de la construction de `SystemRow` tels que le jalon 2 les a laissés.)

Nouvelle méthode dans `impl Library` :

```rust
    /// The game is shown by the current mode (present, not hidden, allowed for kids…).
    pub fn is_visible(&self, id: GameId) -> Result<bool> {
        let sql = format!(
            "SELECT EXISTS (SELECT 1 FROM games g WHERE g.id = ?1 AND {})",
            visible_sql(self.restriction, false)
        );
        Ok(self.conn.query_row(&sql, [id], |r| r.get(0))?)
    }
```

- [ ] **Step 5: Recherche, « dans le même esprit » et accueil**

Dans `crates/gu-library/src/search.rs` :

- `search` : construire la requête avec `let visible = crate::query::visible_sql(self.restriction, false);` et remplacer `WHERE games_fts MATCH ?1 AND g.hidden = 0 AND g.missing_since IS NULL \ AND g.system_id IN (SELECT id FROM systems WHERE hidden = 0) \` par `WHERE games_fts MATCH ?1 AND {visible} \`.
- `similar` : même chose pour la requête des candidats : `FROM games g LEFT JOIN game_user u ON u.game_id = g.id WHERE {visible}` (la requête devient un `format!` et `self.conn.prepare(&sql)`).

Dans `crates/gu-library/src/home.rs`, dans la boucle de `home_rows`, avant `if let Some(r) = self.home_row(row, now)?` :

```rust
            if self.restriction.kid_only && !row.visible_in_kid_mode {
                continue;
            }
```

- [ ] **Step 6: Lancer les tests**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-library`
Expected: PASS. `cargo test` réécrit `ui/src/lib/bindings/GameQuery.ts` (cinq champs).

- [ ] **Step 7: Commit**

```bash
export PATH="$HOME/.cargo/bin:$PATH"; cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
git add crates/gu-library ui/src/lib/bindings
git commit -m "feat(library): Kid mode restriction on every query, genre, system, text and media filters"
```

---

### Task 3: Collections automatiques et « filtre » dans les requêtes

**Files:**
- Modify: `crates/gu-library/src/query.rs` (`GameFilter`, résolution, `list_games`, `count_games`, `collections`, `CollectionRow.hidden`)
- Modify: `crates/gu-library/src/home.rs` (rangées `collection` et `collections`)
- Modify: `crates/gu-library/src/lib.rs` (export `GameFilter`)
- Modify: `src-tauri/src/state.rs` (`collections()` provisoire)

- [ ] **Step 1: Écrire le test qui échoue**

Dans le module de tests de `crates/gu-library/src/query.rs` :

```rust
    #[test]
    fn auto_and_filter_collections_resolve() {
        let lib = lib();
        let id = |name: &str| {
            lib.collections(true)
                .unwrap()
                .into_iter()
                .find(|c| c.name == name)
                .unwrap()
                .id
        };
        let list = |c: i64| -> Vec<String> {
            names(
                &lib.list_games(&GameQuery {
                    collection: Some(c),
                    sort: SortBy::Position,
                    ..GameQuery::default()
                })
                .unwrap(),
            )
            .into_iter()
            .map(String::from)
            .collect()
        };
        assert_eq!(list(id("auto:all")), vec!["Bomberman", "Mario 64", "Zelda"]);
        assert_eq!(list(id("auto:favorites")), vec!["Zelda"]);
        assert_eq!(list(id("auto:recent")), vec!["Zelda"]);
        assert_eq!(list(id("auto:multiplayer")), vec!["Bomberman"]);
        lib.conn
            .execute(
                "INSERT INTO collections (name, kind, rules_json, source) VALUES ('Snes', 'filter', ?1, 'gameunite')",
                [r#"{"filter":{"systems":["snes"]},"sort":"ratingDesc"}"#],
            )
            .unwrap();
        assert_eq!(list(id("Snes")), vec!["Zelda", "Bomberman"], "its own sort");
        let by_name = lib
            .list_games(&GameQuery {
                collection: Some(id("Snes")),
                sort: SortBy::Name,
                ..GameQuery::default()
            })
            .unwrap();
        assert_eq!(names(&by_name), vec!["Bomberman", "Zelda"], "the asked sort wins");

        let rows = lib.collections(false).unwrap();
        let all = rows.iter().find(|c| c.name == "auto:all").unwrap();
        assert_eq!((all.kind.as_str(), all.game_count, all.hidden), ("auto", 3, false));
        assert_eq!(rows.iter().find(|c| c.name == "Snes").unwrap().game_count, 2);
        lib.conn
            .execute("UPDATE collections SET hidden = 1 WHERE name = 'auto:all'", [])
            .unwrap();
        assert!(lib.collections(false).unwrap().iter().all(|c| c.name != "auto:all"));
        assert!(lib
            .collections(true)
            .unwrap()
            .iter()
            .any(|c| c.name == "auto:all" && c.hidden));
    }

    #[test]
    fn game_filter_adds_to_a_query() {
        let f: GameFilter = serde_json::from_str(
            r#"{"genres":["RPG"],"systems":["snes"],"minPlayers":2,"minRating":0.8,"favoritesOnly":true,"text":"mana"}"#,
        )
        .unwrap();
        let mut q = GameQuery {
            genres: vec!["Action".into()],
            ..GameQuery::default()
        };
        f.apply(&mut q);
        assert_eq!(q.genres, vec!["Action", "RPG"]);
        assert_eq!(q.systems, vec!["snes"]);
        assert_eq!((q.min_players, q.min_rating), (Some(2), Some(0.8)));
        assert!(q.favorites_only && !q.never_played);
        assert_eq!(q.text.as_deref(), Some("mana"));
        assert!(!f.is_empty() && GameFilter::default().is_empty());
    }
```

- [ ] **Step 2: Lancer les tests pour les voir échouer**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-library auto_and_filter game_filter`
Expected: FAIL à la compilation (`collections(true)`, `GameFilter`, `hidden`).

- [ ] **Step 3: `GameFilter` et résolution d'une collection**

Dans `crates/gu-library/src/query.rs`, après `GameQuery` et son `Default` :

```rust
/// The filter panel's state and the content of a `filter` collection.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(default, rename_all = "camelCase")]
#[ts(export)]
pub struct GameFilter {
    pub genres: Vec<String>,
    pub systems: Vec<String>,
    pub min_players: Option<u8>,
    pub min_rating: Option<f32>,
    pub favorites_only: bool,
    pub never_played: bool,
    pub text: Option<String>,
}

impl GameFilter {
    /// Narrows `q` (the filter never widens a query).
    pub fn apply(&self, q: &mut GameQuery) {
        q.genres.extend(self.genres.iter().cloned());
        q.systems.extend(self.systems.iter().cloned());
        if let Some(p) = self.min_players {
            q.min_players = Some(q.min_players.map_or(p, |x| x.max(p)));
        }
        if let Some(r) = self.min_rating {
            q.min_rating = Some(q.min_rating.map_or(r, |x| x.max(r)));
        }
        q.favorites_only |= self.favorites_only;
        q.never_played |= self.never_played;
        if self.text.as_deref().is_some_and(|t| !t.trim().is_empty()) {
            q.text = self.text.clone();
        }
    }

    pub fn is_empty(&self) -> bool {
        *self == GameFilter::default()
    }
}

/// `collections.rules_json` of an automatic or filter collection.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
struct Rules {
    auto: Option<String>,
    filter: Option<GameFilter>,
    sort: Option<SortBy>,
}

/// "Last played" keeps this many games.
pub const RECENT_MAX: u32 = 50;
/// "Multiplayer" starts at this many players.
pub const MULTIPLAYER_MIN: u8 = 3;

/// A query once its collection is read.
pub(crate) struct Effective {
    pub q: GameQuery,
    /// Custom collection to join.
    pub custom: Option<i64>,
    /// Extra condition of an automatic collection.
    pub extra: Option<String>,
}
```

Dans `impl Library` :

```rust
    /// Rewrites an automatic or filter collection into conditions; a custom one stays a join.
    pub(crate) fn effective(&self, q: &GameQuery) -> Result<Effective> {
        let mut out = q.clone();
        let Some(id) = out.collection.take() else {
            return Ok(Effective { q: out, custom: None, extra: None });
        };
        let row: Option<(String, Option<String>)> = self
            .conn
            .query_row(
                "SELECT kind, rules_json FROM collections WHERE id = ?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let Some((kind, rules)) = row.filter(|(k, _)| k != "custom") else {
            // Custom, or unknown (deleted meanwhile): the join gives its games, or none.
            return Ok(Effective { q: out, custom: Some(id), extra: None });
        };
        let rules: Rules = rules
            .as_deref()
            .and_then(|s| serde_json::from_str(s).ok())
            .unwrap_or_default();
        let mut own_sort = SortBy::Name;
        let mut extra = None;
        if kind == "auto" {
            match rules.auto.as_deref() {
                Some("favorites") => out.favorites_only = true,
                Some("recent") => {
                    own_sort = SortBy::LastPlayedDesc;
                    extra = Some(format!(
                        "g.id IN (SELECT u2.game_id FROM game_user u2 JOIN games g2 ON g2.id = u2.game_id \
                         WHERE u2.last_played IS NOT NULL AND g2.hidden = 0 AND g2.missing_since IS NULL \
                         ORDER BY u2.last_played DESC LIMIT {RECENT_MAX})"
                    ));
                }
                Some("multiplayer") => {
                    out.min_players = Some(out.min_players.unwrap_or(0).max(MULTIPLAYER_MIN))
                }
                _ => {}
            }
        }
        if let Some(f) = &rules.filter {
            f.apply(&mut out);
        }
        if let Some(s) = rules.sort {
            own_sort = s;
        }
        if out.sort == SortBy::Position {
            out.sort = own_sort;
        }
        Ok(Effective { q: out, custom: None, extra })
    }
```

Remplacer `list_games` et `count_games` par :

```rust
    pub fn list_games(&self, q: &GameQuery) -> Result<Vec<GameSummary>> {
        let e = self.effective(q)?;
        let (join, cond, mut params) = e.q.filter_sql(self.restriction, e.custom, e.extra.as_deref());
        let sql = format!(
            "{SUMMARY_SELECT}{join} WHERE {cond} ORDER BY {} LIMIT ? OFFSET ?",
            e.q.sort.order_sql(e.custom.is_some())
        );
        params.push(Value::Integer(q.limit as i64));
        params.push(Value::Integer(q.offset as i64));
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map(params_from_iter(params), summary_from_row)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn count_games(&self, q: &GameQuery) -> Result<i64> {
        let e = self.effective(q)?;
        let (join, cond, params) = e.q.filter_sql(self.restriction, e.custom, e.extra.as_deref());
        let sql = format!(
            "SELECT COUNT(*) FROM games g LEFT JOIN game_user u ON u.game_id = g.id{join} WHERE {cond}"
        );
        Ok(self
            .conn
            .query_row(&sql, params_from_iter(params), |r| r.get(0))?)
    }
```

- [ ] **Step 4: `collections(include_hidden)`**

`CollectionRow` gagne `pub hidden: bool,` (après `group_name`). Remplacer `collections()` par :

```rust
    /// Every collection, automatic ones first; `include_hidden` adds the hidden ones.
    /// Counts and illustrations follow the current mode.
    pub fn collections(&self, include_hidden: bool) -> Result<Vec<CollectionRow>> {
        let sql = format!(
            "SELECT id, name, kind, group_name, hidden FROM collections {} ORDER BY sort_order, name",
            if include_hidden { "" } else { "WHERE hidden = 0" }
        );
        let rows: Vec<(i64, String, String, Option<String>, bool)> = self
            .conn
            .prepare(&sql)?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?
            .collect::<rusqlite::Result<_>>()?;
        rows.into_iter()
            .map(|(id, name, kind, group_name, hidden)| {
                let all = GameQuery {
                    collection: Some(id),
                    ..GameQuery::default()
                };
                let art = GameQuery {
                    collection: Some(id),
                    with_art: true,
                    sort: SortBy::RatingDesc,
                    limit: 1,
                    ..GameQuery::default()
                };
                Ok(CollectionRow {
                    id,
                    name,
                    kind,
                    group_name,
                    hidden,
                    game_count: self.count_games(&all)?,
                    art_game: self.list_games(&art)?.first().map(|g| g.id),
                })
            })
            .collect()
    }
```

Remplacer chaque appel `collections()` par `collections(false)`, sauf dans la rangée `collection` de `crates/gu-library/src/home.rs`, qui trouve sa collection même masquée : `self.collections(true)?.into_iter().find(|c| &c.name == name)`. Dans la même rangée, le tri reste `SortBy::Position` (résolu par la collection). Dans les tests existants de `query.rs` et `home.rs`, `collections()` devient `collections(false)`.

Dans `src-tauri/src/state.rs`, `collections()` appelle provisoirement `locked(&self.lib).collections(false)` (la tâche 10 ajoute le paramètre).

Dans `crates/gu-library/src/lib.rs`, exporter `GameFilter` dans `pub use query::{…}`.

- [ ] **Step 5: Lancer les tests**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test --workspace`
Expected: PASS. `ui/src/lib/bindings/` gagne `GameFilter.ts` et `CollectionRow.ts` a `hidden`.

- [ ] **Step 6: Commit**

```bash
export PATH="$HOME/.cargo/bin:$PATH"; cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
git add crates/gu-library src-tauri/src/state.rs ui/src/lib/bindings
git commit -m "feat(library): automatic and filter collections resolved in queries, hidden collections"
```

---

### Task 4: Édition des collections (gu-library)

**Files:**
- Create: `crates/gu-library/src/collections.rs`
- Modify: `crates/gu-library/src/lib.rs` (module, exports)

- [ ] **Step 1: Écrire les tests qui échouent**

`crates/gu-library/src/collections.rs` :

```rust
//! Editing collections (spec §8). Changes to custom collections are queued for their
//! `custom-<name>.cfg` (written by the ES-DE writer).

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ImportBatch, ImportCollection, ImportGame, ImportSystem, Library};
    use gu_core::SystemInfo;
    use std::path::PathBuf;

    fn lib() -> Library {
        let mut lib = Library::open_in_memory().unwrap();
        let mut steam = ImportGame::new("steam:400", "Portal", "steam");
        steam.launch_uri = Some("steam://rungameid/400".into());
        let sys = |id: &str, games| ImportSystem {
            info: SystemInfo {
                id: id.into(),
                name: id.into(),
                full_name: id.into(),
                manufacturer: None,
                year: None,
                rom_dir: PathBuf::new(),
                extensions: vec![],
                platform_ids: vec![],
                sort_order: 0,
                hidden: false,
            },
            alt_emulator: None,
            games,
        };
        lib.apply_import(
            &ImportBatch {
                systems: vec![
                    sys(
                        "snes",
                        vec![
                            ImportGame::new("A.zip", "A", "esde"),
                            ImportGame::new("B.zip", "B", "esde"),
                        ],
                    ),
                    sys("pcgames", vec![steam]),
                ],
                collections: vec![ImportCollection {
                    name: "RPG".into(),
                    games: vec![("snes".into(), "A.zip".into())],
                }],
            },
            1,
        )
        .unwrap();
        lib.conn.execute("DELETE FROM esde_dirty_collections", []).unwrap();
        lib
    }

    fn game(lib: &Library, path: &str) -> i64 {
        lib.conn
            .query_row("SELECT id FROM games WHERE path = ?1", [path], |r| r.get(0))
            .unwrap()
    }

    fn col(lib: &Library, name: &str) -> i64 {
        lib.conn
            .query_row("SELECT id FROM collections WHERE name = ?1", [name], |r| r.get(0))
            .unwrap()
    }

    fn queue(lib: &Library) -> Vec<String> {
        lib.conn
            .prepare("SELECT name FROM esde_dirty_collections ORDER BY name")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap()
    }

    fn code(r: crate::Result<impl std::fmt::Debug>) -> &'static str {
        match r {
            Err(crate::LibraryError::Invalid(c)) => c,
            other => panic!("expected a refusal, got {other:?}"),
        }
    }

    #[test]
    fn names_are_checked() {
        assert!(valid_collection_name("Jeux du dimanche"));
        assert!(valid_collection_name("Canapé & co"));
        let long = "x".repeat(61);
        for bad in ["", " RPG", "RPG ", "a/b", "a,b", "a:b", "a?", long.as_str()] {
            assert!(!valid_collection_name(bad), "{bad:?}");
        }
        let mut lib = lib();
        assert_eq!(code(lib.create_collection("rpg")), "name_taken");
        assert_eq!(code(lib.create_collection("a|b")), "name_invalid");
    }

    #[test]
    fn create_fill_rename_delete_and_queue() {
        let mut lib = lib();
        let (a, b, portal) = (game(&lib, "A.zip"), game(&lib, "B.zip"), game(&lib, "steam:400"));
        let new = lib.create_collection("Canapé").unwrap();
        lib.set_in_collection(new, b, true).unwrap();
        lib.set_in_collection(new, a, true).unwrap();
        lib.set_in_collection(new, portal, true).unwrap();
        lib.set_in_collection(new, a, true).unwrap();
        assert_eq!(queue(&lib), vec!["Canapé"]);
        let d = lib.esde_dirty_collections().unwrap();
        assert_eq!(
            d.items,
            vec![DirtyCollection {
                name: "Canapé".into(),
                games: Some(vec![
                    ("snes".to_string(), "B.zip".to_string()),
                    ("snes".to_string(), "A.zip".to_string()),
                ]),
                new_to_esde: true,
            }],
            "store games are not written, order kept, no duplicate"
        );
        lib.clear_esde_dirty_collections(&["Canapé".into()]).unwrap();
        assert!(queue(&lib).is_empty());
        let source: String = lib
            .conn
            .query_row("SELECT source FROM collections WHERE id = ?1", [new], |r| r.get(0))
            .unwrap();
        assert_eq!(source, "esde", "written: it lives in ES-DE now");

        lib.set_in_collection(new, a, false).unwrap();
        lib.rename_collection(new, "Salon").unwrap();
        assert_eq!(queue(&lib), vec!["Canapé", "Salon"]);
        let d = lib.esde_dirty_collections().unwrap();
        assert_eq!(d.items[0].games, None, "old file to remove");
        assert!(d.items[1].new_to_esde, "a new name is new to ES-DE");

        lib.rename_collection(new, "SALON").unwrap();
        assert_eq!(code(lib.rename_collection(new, "RPG")), "name_taken");
        lib.delete_collection(new).unwrap();
        assert!(queue(&lib).contains(&"SALON".to_string()));
        assert_eq!(code(lib.set_in_collection(new, a, true)), "not_found");
    }

    #[test]
    fn automatic_and_filter_collections() {
        let mut lib = lib();
        let all = col(&lib, "auto:all");
        let a = game(&lib, "A.zip");
        assert_eq!(code(lib.rename_collection(all, "Tout")), "not_editable");
        assert_eq!(code(lib.delete_collection(all)), "not_editable");
        assert_eq!(code(lib.set_in_collection(all, a, true)), "not_editable");
        lib.set_collection_hidden(all, true).unwrap();
        assert!(lib.collections(false).unwrap().iter().all(|c| c.id != all));

        let f = crate::GameFilter {
            systems: vec!["snes".into()],
            ..crate::GameFilter::default()
        };
        let id = lib.save_filter("Super NES", &f, crate::SortBy::RatingDesc).unwrap();
        let row = lib.collections(false).unwrap().into_iter().find(|c| c.id == id).unwrap();
        assert_eq!((row.kind.as_str(), row.game_count), ("filter", 2));
        lib.rename_collection(id, "SNES").unwrap();
        assert!(queue(&lib).is_empty(), "filters never go to ES-DE");
        assert_eq!(code(lib.set_in_collection(id, a, true)), "not_editable");
    }

    #[test]
    fn order_groups_and_queue() {
        let mut lib = lib();
        let rpg = col(&lib, "RPG");
        let x = lib.create_collection("X").unwrap();
        let y = lib.save_filter("Y", &crate::GameFilter::default(), crate::SortBy::Name).unwrap();
        lib.conn.execute("DELETE FROM esde_dirty_collections", []).unwrap();
        let order = |lib: &Library| -> Vec<String> {
            lib.collections(true)
                .unwrap()
                .into_iter()
                .filter(|c| c.kind != "auto")
                .map(|c| c.name)
                .collect()
        };
        assert_eq!(order(&lib), vec!["RPG", "X", "Y"]);
        lib.move_collection(y, -1).unwrap();
        assert_eq!(order(&lib), vec!["RPG", "Y", "X"]);
        assert!(
            queue(&lib).is_empty(),
            "a filter moved: the order of custom collections is the same"
        );
        lib.move_collection(y, 1).unwrap();
        lib.move_collection(x, -1).unwrap();
        assert_eq!(order(&lib), vec!["X", "RPG", "Y"]);
        assert_eq!(queue(&lib), vec![""], "two custom collections swapped");
        lib.move_collection(x, -1).unwrap();
        assert_eq!(order(&lib)[0], "X", "already first");
        let auto = col(&lib, "auto:all");
        assert_eq!(code(lib.move_collection(auto, 1)), "not_editable");
        let d = lib.esde_dirty_collections().unwrap();
        assert!(d.items.is_empty() && d.order_changed);
        assert_eq!(d.order, vec!["X", "RPG"], "custom collections only");
        let _ = rpg;

        lib.set_collection_group(x, Some("  Soirées ")).unwrap();
        lib.set_collection_group(rpg, Some("Soirées")).unwrap();
        assert_eq!(lib.collection_groups().unwrap(), vec!["Soirées"]);
        lib.set_collection_group(x, Some("")).unwrap();
        let row = lib.collections(true).unwrap().into_iter().find(|c| c.id == x).unwrap();
        assert_eq!(row.group_name, None);
    }
}
```

Dans `crates/gu-library/src/lib.rs` : `pub mod collections;` et `pub use collections::{valid_collection_name, DirtyCollection, DirtyCollections, ORDER_ONLY};`.

- [ ] **Step 2: Lancer les tests pour les voir échouer**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-library collections::`
Expected: FAIL à la compilation.

- [ ] **Step 3: Implémenter**

Au-dessus des tests de `crates/gu-library/src/collections.rs` :

```rust
use crate::query::{GameFilter, SortBy};
use crate::{Library, LibraryError, Result};
use gu_core::GameId;
use rusqlite::{params, OptionalExtension};

/// Queue entry meaning "only the order of `CollectionSystemsCustom` changed".
pub const ORDER_ONLY: &str = "";

/// A name ES-DE can use: a file name (`custom-<name>.cfg`) and an item of a comma-separated list.
pub fn valid_collection_name(name: &str) -> bool {
    !name.is_empty()
        && name.trim() == name
        && name.chars().count() <= 60
        && !name
            .chars()
            .any(|c| c.is_control() || "\\/:*?\"<>|,".contains(c))
}

/// A `custom-<name>.cfg` to write (`games`) or remove (`None`).
#[derive(Debug, Clone, PartialEq)]
pub struct DirtyCollection {
    pub name: String,
    /// `(system, path)` in order; store games are left out (ES-DE cannot list them).
    pub games: Option<Vec<(String, String)>>,
    /// Not in ES-DE yet (made or renamed in GameUnite): to add to `CollectionSystemsCustom`.
    pub new_to_esde: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct DirtyCollections {
    pub items: Vec<DirtyCollection>,
    /// The order alone changed.
    pub order_changed: bool,
    /// Every custom collection, in GameUnite's order.
    pub order: Vec<String>,
}

impl Library {
    /// `(kind, name)` of a collection.
    fn collection_kind(&self, id: i64) -> Result<(String, String)> {
        self.conn
            .query_row(
                "SELECT kind, name FROM collections WHERE id = ?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?
            .ok_or(LibraryError::Invalid("not_found"))
    }

    /// Valid and not used by another collection (case-insensitive, like Windows file names).
    fn check_name(&self, name: &str, except: Option<i64>) -> Result<()> {
        if !valid_collection_name(name) {
            return Err(LibraryError::Invalid("name_invalid"));
        }
        let taken: bool = self.conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM collections WHERE lower(name) = lower(?1) AND id IS NOT ?2)",
            params![name, except],
            |r| r.get(0),
        )?;
        if taken {
            return Err(LibraryError::Invalid("name_taken"));
        }
        Ok(())
    }

    fn next_order(&self) -> Result<i64> {
        Ok(self.conn.query_row(
            "SELECT COALESCE(MAX(sort_order), -1) + 1 FROM collections",
            [],
            |r| r.get(0),
        )?)
    }

    fn queue_collection(&self, name: &str) -> Result<()> {
        self.conn.execute(
            "INSERT OR IGNORE INTO esde_dirty_collections (name) VALUES (?1)",
            [name],
        )?;
        Ok(())
    }

    /// A new, empty custom collection, last in the order.
    pub fn create_collection(&mut self, name: &str) -> Result<i64> {
        self.check_name(name, None)?;
        let order = self.next_order()?;
        let id = self.conn.query_row(
            "INSERT INTO collections (name, kind, sort_order, source) \
             VALUES (?1, 'custom', ?2, 'gameunite') RETURNING id",
            params![name, order],
            |r| r.get(0),
        )?;
        self.queue_collection(name)?;
        Ok(id)
    }

    /// A `filter` collection (never written to ES-DE).
    pub fn save_filter(&mut self, name: &str, filter: &GameFilter, sort: SortBy) -> Result<i64> {
        self.check_name(name, None)?;
        let order = self.next_order()?;
        let rules = serde_json::json!({ "filter": filter, "sort": sort }).to_string();
        Ok(self.conn.query_row(
            "INSERT INTO collections (name, kind, rules_json, sort_order, source) \
             VALUES (?1, 'filter', ?2, ?3, 'gameunite') RETURNING id",
            params![name, rules, order],
            |r| r.get(0),
        )?)
    }

    pub fn rename_collection(&mut self, id: i64, name: &str) -> Result<()> {
        let (kind, old) = self.collection_kind(id)?;
        if kind == "auto" {
            return Err(LibraryError::Invalid("not_editable"));
        }
        if old == name {
            return Ok(());
        }
        self.check_name(name, Some(id))?;
        if kind == "custom" {
            self.conn.execute(
                "UPDATE collections SET name = ?2, source = 'gameunite' WHERE id = ?1",
                params![id, name],
            )?;
            self.queue_collection(&old)?;
            self.queue_collection(name)?;
        } else {
            self.conn.execute(
                "UPDATE collections SET name = ?2 WHERE id = ?1",
                params![id, name],
            )?;
        }
        Ok(())
    }

    pub fn delete_collection(&mut self, id: i64) -> Result<()> {
        let (kind, name) = self.collection_kind(id)?;
        if kind == "auto" {
            return Err(LibraryError::Invalid("not_editable"));
        }
        self.conn.execute("DELETE FROM collections WHERE id = ?1", [id])?;
        if kind == "custom" {
            self.queue_collection(&name)?;
        }
        Ok(())
    }

    /// Adds (last) or removes a game of a custom collection.
    pub fn set_in_collection(&mut self, id: i64, game: GameId, on: bool) -> Result<()> {
        let (kind, name) = self.collection_kind(id)?;
        if kind != "custom" {
            return Err(LibraryError::Invalid("not_editable"));
        }
        if on {
            self.conn.execute(
                "INSERT OR IGNORE INTO collection_games (collection_id, game_id, position) VALUES (?1, ?2, \
                 (SELECT COALESCE(MAX(position), -1) + 1 FROM collection_games WHERE collection_id = ?1))",
                params![id, game],
            )?;
        } else {
            self.conn.execute(
                "DELETE FROM collection_games WHERE collection_id = ?1 AND game_id = ?2",
                params![id, game],
            )?;
        }
        self.queue_collection(&name)
    }

    /// One place up (`delta < 0`) or down among custom and filter collections
    /// (automatic ones stay first).
    pub fn move_collection(&mut self, id: i64, delta: i32) -> Result<()> {
        let mut list: Vec<(i64, String)> = self
            .conn
            .prepare("SELECT id, kind FROM collections WHERE kind <> 'auto' ORDER BY sort_order, name")?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        let Some(i) = list.iter().position(|(c, _)| *c == id) else {
            return Err(LibraryError::Invalid("not_editable"));
        };
        let j = i as i64 + i64::from(delta.signum());
        if j < 0 || j >= list.len() as i64 || delta == 0 {
            return Ok(());
        }
        let j = j as usize;
        let esde_moved = list[i].1 == "custom" && list[j].1 == "custom";
        list.swap(i, j);
        let tx = self.conn.transaction()?;
        for (n, (cid, _)) in list.iter().enumerate() {
            tx.execute(
                "UPDATE collections SET sort_order = ?2 WHERE id = ?1",
                params![cid, n as i64],
            )?;
        }
        tx.commit()?;
        if esde_moved {
            self.queue_collection(ORDER_ONLY)?;
        }
        Ok(())
    }

    /// `None` or a blank name: no group.
    pub fn set_collection_group(&mut self, id: i64, group: Option<&str>) -> Result<()> {
        self.collection_kind(id)?;
        let group = group.map(str::trim).filter(|g| !g.is_empty());
        self.conn.execute(
            "UPDATE collections SET group_name = ?2 WHERE id = ?1",
            params![id, group],
        )?;
        Ok(())
    }

    pub fn set_collection_hidden(&mut self, id: i64, hidden: bool) -> Result<()> {
        self.collection_kind(id)?;
        self.conn.execute(
            "UPDATE collections SET hidden = ?2 WHERE id = ?1",
            params![id, hidden],
        )?;
        Ok(())
    }

    /// Group names in use, sorted.
    pub fn collection_groups(&self) -> Result<Vec<String>> {
        Ok(self
            .conn
            .prepare(
                "SELECT DISTINCT group_name FROM collections WHERE group_name IS NOT NULL ORDER BY 1",
            )?
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?)
    }

    /// Custom collections waiting to be written to ES-DE.
    pub fn esde_dirty_collections(&self) -> Result<DirtyCollections> {
        let names: Vec<String> = self
            .conn
            .prepare("SELECT name FROM esde_dirty_collections ORDER BY name")?
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        let mut out = DirtyCollections::default();
        if names.is_empty() {
            return Ok(out);
        }
        for name in names {
            if name == ORDER_ONLY {
                out.order_changed = true;
                continue;
            }
            let row: Option<(i64, String)> = self
                .conn
                .query_row(
                    "SELECT id, source FROM collections WHERE name = ?1 AND kind = 'custom'",
                    [&name],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?;
            let (games, new_to_esde) = match row {
                None => (None, false),
                Some((id, source)) => {
                    let games: Vec<(String, String)> = self
                        .conn
                        .prepare(
                            "SELECT g.system_id, g.path FROM collection_games cg JOIN games g ON g.id = cg.game_id \
                             WHERE cg.collection_id = ?1 AND g.source = 'esde' ORDER BY cg.position, g.sort_name",
                        )?
                        .query_map([id], |r| Ok((r.get(0)?, r.get(1)?)))?
                        .collect::<rusqlite::Result<_>>()?;
                    (Some(games), source == "gameunite")
                }
            };
            out.items.push(DirtyCollection {
                name,
                games,
                new_to_esde,
            });
        }
        out.order = self
            .conn
            .prepare("SELECT name FROM collections WHERE kind = 'custom' ORDER BY sort_order, name")?
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(out)
    }

    /// Written to ES-DE: out of the queue, and the collections now live in ES-DE.
    pub fn clear_esde_dirty_collections(&mut self, names: &[String]) -> Result<()> {
        let tx = self.conn.transaction()?;
        for n in names {
            tx.execute("DELETE FROM esde_dirty_collections WHERE name = ?1", [n])?;
            tx.execute(
                "UPDATE collections SET source = 'esde' WHERE name = ?1 AND kind = 'custom'",
                [n],
            )?;
        }
        tx.commit()?;
        Ok(())
    }
}
```

- [ ] **Step 4: Lancer les tests**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-library`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
export PATH="$HOME/.cargo/bin:$PATH"; cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
git add crates/gu-library
git commit -m "feat(library): create, rename, delete, fill, order, group and hide collections; saved filters; ES-DE queue"
```

---

### Task 5: Tri sans accents et genres d'une vue

**Files:**
- Modify: `crates/gu-library/src/lib.rs` (`sort_name`, export `GenreCount`)
- Modify: `crates/gu-library/src/query.rs` (`GenreCount`, `genres()`)

- [ ] **Step 1: Écrire les tests qui échouent**

Dans le module de tests de `crates/gu-library/src/lib.rs` :

```rust
    #[test]
    fn sort_names_ignore_case_and_accents() {
        assert_eq!(sort_name("  Écho Night "), "echo night");
        assert_eq!(sort_name("Pokémon Émeraude"), "pokemon emeraude");
        assert_eq!(sort_name("Œil"), "oil");
        let mut v = vec![sort_name("Zelda"), sort_name("Écho"), sort_name("Donkey")];
        v.sort();
        assert_eq!(v, vec!["donkey", "echo", "zelda"]);
    }
```

Dans le module de tests de `crates/gu-library/src/query.rs` :

```rust
    #[test]
    fn genres_of_a_view_with_counts() {
        let lib = lib();
        let g = lib.genres(&GameQuery::default()).unwrap();
        assert_eq!(
            g,
            vec![
                GenreCount { name: "Action".into(), count: 1 },
                GenreCount { name: "Aventure".into(), count: 1 },
            ]
        );
        let none = lib
            .genres(&GameQuery {
                system: Some("n64".into()),
                ..GameQuery::default()
            })
            .unwrap();
        assert!(none.is_empty());
        let still = lib
            .genres(&GameQuery {
                genres: vec!["aventure".into()],
                ..GameQuery::default()
            })
            .unwrap();
        assert_eq!(still.len(), 2, "the chosen genres do not narrow the list of genres");
    }
```

- [ ] **Step 2: Lancer les tests pour les voir échouer**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-library sort_names genres_of`
Expected: FAIL.

- [ ] **Step 3: Implémenter**

Dans `crates/gu-library/src/lib.rs`, remplacer `sort_name` par :

```rust
/// Lower-case name without accents, used for sorting and letter jumps.
pub fn sort_name(name: &str) -> String {
    name.trim().to_lowercase().chars().map(fold).collect()
}

fn fold(c: char) -> char {
    match c {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'æ' => 'a',
        'ç' => 'c',
        'è' | 'é' | 'ê' | 'ë' => 'e',
        'ì' | 'í' | 'î' | 'ï' => 'i',
        'ñ' => 'n',
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'œ' => 'o',
        'ù' | 'ú' | 'û' | 'ü' => 'u',
        'ý' | 'ÿ' => 'y',
        _ => c,
    }
}
```

(`sort_name` est recalculé à chaque import pour les noms non verrouillés : la base existante se met à jour au prochain démarrage.)

Dans `crates/gu-library/src/query.rs` :

```rust
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct GenreCount {
    pub name: String,
    #[ts(type = "number")]
    pub count: i64,
}
```

et dans `impl Library` :

```rust
    /// Genres of the games of a view (its genre filters ignored), most frequent first.
    /// A genre text like `Action / Aventure` counts for both.
    pub fn genres(&self, q: &GameQuery) -> Result<Vec<GenreCount>> {
        let e = self.effective(q)?;
        let mut base = e.q.clone();
        base.genres.clear();
        base.genre = None;
        let (join, cond, params) = base.filter_sql(self.restriction, e.custom, e.extra.as_deref());
        let sql = format!(
            "SELECT g.genre FROM games g LEFT JOIN game_user u ON u.game_id = g.id{join} \
             WHERE {cond} AND g.genre IS NOT NULL"
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let texts: Vec<String> = stmt
            .query_map(params_from_iter(params), |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        let mut counts: std::collections::HashMap<String, GenreCount> = Default::default();
        for text in texts {
            for part in text.split(['/', ',', ';']) {
                let p = part.trim();
                if p.is_empty() {
                    continue;
                }
                counts
                    .entry(p.to_lowercase())
                    .or_insert_with(|| GenreCount { name: p.to_string(), count: 0 })
                    .count += 1;
            }
        }
        let mut out: Vec<GenreCount> = counts.into_values().collect();
        out.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| crate::sort_name(&a.name).cmp(&crate::sort_name(&b.name))));
        Ok(out)
    }
```

Exporter `GenreCount` dans `pub use query::{…}` de `lib.rs`.

- [ ] **Step 4: Lancer les tests**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test --workspace`
Expected: PASS ; `ui/src/lib/bindings/GenreCount.ts` apparaît.

- [ ] **Step 5: Commit**

```bash
export PATH="$HOME/.cargo/bin:$PATH"; cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
git add crates/gu-library ui/src/lib/bindings
git commit -m "feat(library): accent-free sort names, genres of a view with counts"
```

---
### Task 6: Écriture des collections au format ES-DE (gu-esde)

**Files:**
- Modify: `crates/gu-esde/src/collections.rs` (écriture, retrait)
- Modify: `crates/gu-esde/src/settings.rs` (`CollectionSystemsCustom`)

- [ ] **Step 1: Écrire les tests qui échouent**

Dans le module de tests de `crates/gu-esde/src/collections.rs` :

```rust
    #[test]
    fn writes_and_removes_with_a_backup() {
        let dir = tempfile::tempdir().unwrap();
        let games = vec![
            ("snes".to_string(), "A b.zip".to_string()),
            ("n64".to_string(), "sub/C.z64".to_string()),
        ];
        write_collection(dir.path(), "Canapé", &games).unwrap();
        let text = std::fs::read_to_string(dir.path().join("custom-Canapé.cfg")).unwrap();
        assert_eq!(text, "%ROMPATH%/snes/A b.zip\n%ROMPATH%/n64/sub/C.z64\n");
        assert_eq!(parse_collection("Canapé", &text).games, games, "reads back");
        write_collection(dir.path(), "Canapé", &games[..1]).unwrap();
        assert!(dir.path().join("custom-Canapé.cfg.bak-gameunite").is_file());
        remove_collection(dir.path(), "Canapé").unwrap();
        remove_collection(dir.path(), "Absente").unwrap();
        assert!(!dir.path().join("custom-Canapé.cfg").exists());
        let (cols, _) = read_collections(dir.path());
        assert!(cols.is_empty(), "backups are not collections");
    }
```

Dans le module de tests de `crates/gu-esde/src/settings.rs` :

```rust
    #[test]
    fn rewrites_only_the_custom_collections_line() {
        let xml = "<?xml version=\"1.0\"?>\n<bool name=\"ShowHiddenGames\" value=\"false\" />\n\
                   <string name=\"CollectionSystemsCustom\" value=\"A,B\" />\n\
                   <string name=\"ROMDirectory\" value=\"D:\\roms\" />\n";
        let out = with_custom_collections(xml, &["B".into(), "Canapé & co".into()]);
        assert_eq!(out.lines().count(), 4);
        assert!(out.contains("ShowHiddenGames") && out.contains(r"D:\roms"));
        assert_eq!(
            parse_settings(&out).unwrap().custom_collections,
            vec!["B", "Canapé & co"]
        );
        let added = with_custom_collections("<?xml version=\"1.0\"?>\n", &["A".into()]);
        assert_eq!(parse_settings(&added).unwrap().custom_collections, vec!["A"]);
    }

    #[test]
    fn new_order_keeps_hidden_and_unknown_collections() {
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        // ES-DE shows A, B and Z (Z unknown to GameUnite); C exists but ES-DE hides it.
        let cur = s(&["A", "B", "Z"]);
        assert_eq!(
            custom_collections_order(&cur, &s(&["B", "C", "A", "New"]), &s(&["New"]), &s(&[])),
            s(&["B", "A", "New", "Z"])
        );
        assert_eq!(
            custom_collections_order(&cur, &s(&["A", "B"]), &s(&[]), &s(&["B"])),
            s(&["A", "Z"])
        );
        assert_eq!(
            custom_collections_order(&cur, &s(&["a", "B"]), &s(&["a"]), &s(&["A"])),
            s(&["a", "B", "Z"]),
            "a rename that only changes the case"
        );
    }
```

- [ ] **Step 2: Lancer les tests pour les voir échouer**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-esde`
Expected: FAIL à la compilation.

- [ ] **Step 3: Implémenter**

Dans `crates/gu-esde/src/collections.rs`, après `read_collections` :

```rust
pub fn file_name(name: &str) -> String {
    format!("custom-{name}.cfg")
}

/// ES-DE's format: one `%ROMPATH%/<system>/<path>` per line.
pub fn format_collection(games: &[(String, String)]) -> String {
    games
        .iter()
        .map(|(system, path)| format!("%ROMPATH%/{system}/{path}\n"))
        .collect()
}

/// Writes `custom-<name>.cfg` through a temporary file; the previous version is kept as
/// `custom-<name>.cfg.bak-gameunite`.
pub fn write_collection(dir: &Path, name: &str, games: &[(String, String)]) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let file = dir.join(file_name(name));
    let tmp = dir.join(format!("{}.tmp-gameunite", file_name(name)));
    std::fs::write(&tmp, format_collection(games))?;
    if file.exists() {
        std::fs::copy(&file, dir.join(format!("{}.bak-gameunite", file_name(name))))?;
    }
    std::fs::rename(&tmp, &file)
}

/// Removes `custom-<name>.cfg`, kept as `.bak-gameunite`; nothing to do when it is absent.
pub fn remove_collection(dir: &Path, name: &str) -> std::io::Result<()> {
    let file = dir.join(file_name(name));
    if !file.exists() {
        return Ok(());
    }
    std::fs::rename(&file, dir.join(format!("{}.bak-gameunite", file_name(name))))
}
```

Dans `crates/gu-esde/src/settings.rs`, après `parse_settings` :

```rust
fn escape_attr(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// `es_settings.xml` with `CollectionSystemsCustom` set to `names`; every other line is kept.
pub fn with_custom_collections(xml: &str, names: &[String]) -> String {
    let line = format!(
        r#"<string name="CollectionSystemsCustom" value="{}" />"#,
        escape_attr(&names.join(","))
    );
    if let Some(at) = xml.find(r#"name="CollectionSystemsCustom""#) {
        let open = xml[..at].rfind('<').unwrap_or(at);
        if let Some(end) = xml[at..].find("/>") {
            let end = at + end + 2;
            return format!("{}{}{}", &xml[..open], line, &xml[end..]);
        }
    }
    let mut out = xml.to_string();
    if !out.is_empty() && !out.ends_with('\n') {
        out.push('\n');
    }
    out.push_str(&line);
    out.push('\n');
    out
}

/// The next `CollectionSystemsCustom`: what ES-DE shows, minus `removed`, plus `added`, in
/// GameUnite's `order`; shown names GameUnite does not know keep their place at the end, and a
/// collection ES-DE hides (absent from `current`) stays hidden.
pub fn custom_collections_order(
    current: &[String],
    order: &[String],
    added: &[String],
    removed: &[String],
) -> Vec<String> {
    let mut shown: Vec<String> = current
        .iter()
        .filter(|n| !removed.contains(n))
        .cloned()
        .collect();
    for a in added {
        if !shown.contains(a) {
            shown.push(a.clone());
        }
    }
    let mut out: Vec<String> = order.iter().filter(|n| shown.contains(n)).cloned().collect();
    out.extend(shown.into_iter().filter(|n| !order.contains(n)));
    out
}
```

- [ ] **Step 4: Lancer les tests**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-esde`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
export PATH="$HOME/.cargo/bin:$PATH"; cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
git add crates/gu-esde
git commit -m "feat(esde): write and remove custom-*.cfg collections, rewrite CollectionSystemsCustom"
```

---

### Task 7: Écriture des collections avec la file ES-DE (gu-app)

**Files:**
- Modify: `crates/gu-app/src/esde_sync.rs` (`flush_collections`, `FlushReport.collections`)
- Create: `crates/gu-app/tests/collections_sync.rs`
- Modify: `src-tauri/src/state.rs` (`flush_esde`)

- [ ] **Step 1: Écrire le test qui échoue**

`crates/gu-app/tests/collections_sync.rs` :

```rust
use gu_app::esde_sync::flush_collections;
use gu_app::pipeline::{build_batch, load_sources};
use gu_app::settings::Settings;
use gu_library::Library;
use gu_pcgames::PcGame;
use std::path::{Path, PathBuf};

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/esde-basic")
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        let dest = to.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            copy_dir(&e.path(), &dest);
        } else {
            std::fs::copy(e.path(), dest).unwrap();
        }
    }
}

#[test]
fn collections_go_to_es_de_files_and_settings() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path().join("data");
    copy_dir(&fixture().join("data"), &data);
    let settings = Settings {
        esde_data_dir: Some(data.clone()),
        esde_install_dir: Some(fixture().join("app")),
        ..Settings::default()
    };
    let home = tmp.path().join("home");
    std::fs::create_dir_all(&home).unwrap();
    let no_store: Vec<PcGame> = Vec::new();
    let src = load_sources(&settings, &home);
    let (batch, _) = build_batch(&src, &no_store, true);
    let mut lib = Library::open_in_memory().unwrap();
    lib.apply_import(&batch, 1).unwrap();
    let actraiser = lib.game_id("snes", "ActRaiser (France).zip").unwrap().unwrap();

    let soirees = lib.create_collection("Soirées").unwrap();
    lib.set_in_collection(soirees, actraiser, true).unwrap();
    let r = flush_collections(&mut lib, &src, true).unwrap();
    assert!(r.waiting && r.written == 0, "ES-DE is running: nothing written");
    let r = flush_collections(&mut lib, &src, false).unwrap();
    assert_eq!((r.written, r.removed, r.errors.len()), (1, 0, 0), "{:?}", r.errors);
    let cfg = std::fs::read_to_string(data.join("collections/custom-Soirées.cfg")).unwrap();
    assert_eq!(cfg, "%ROMPATH%/snes/ActRaiser (France).zip\n");
    let es = std::fs::read_to_string(data.join("settings/es_settings.xml")).unwrap();
    assert!(es.contains(r#"value="Canapé,Soirées""#), "{es}");
    assert!(data.join("settings/es_settings.xml.bak-gameunite").is_file());
    assert!(lib.esde_dirty_collections().unwrap().items.is_empty());

    let canape = lib
        .collections(true)
        .unwrap()
        .into_iter()
        .find(|c| c.name == "Canapé")
        .unwrap()
        .id;
    lib.rename_collection(canape, "Salon").unwrap();
    flush_collections(&mut lib, &src, false).unwrap();
    assert!(!data.join("collections/custom-Canapé.cfg").exists());
    assert!(data.join("collections/custom-Canapé.cfg.bak-gameunite").is_file());
    let es = std::fs::read_to_string(data.join("settings/es_settings.xml")).unwrap();
    assert!(es.contains(r#"value="Salon,Soirées""#), "{es}");

    // The next import reads the written files back unchanged.
    let src = load_sources(&settings, &home);
    let (batch, _) = build_batch(&src, &no_store, true);
    lib.apply_import(&batch, 2).unwrap();
    let names: Vec<String> = lib
        .collections(true)
        .unwrap()
        .into_iter()
        .filter(|c| c.kind == "custom")
        .map(|c| c.name)
        .collect();
    assert_eq!(names, vec!["Salon", "Soirées"]);
}
```

- [ ] **Step 2: Lancer le test pour le voir échouer**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-app --test collections_sync`
Expected: FAIL à la compilation (`flush_collections` n'existe pas).

- [ ] **Step 3: Implémenter**

Dans `crates/gu-app/src/esde_sync.rs` (fichier du jalon 2), ajouter `pub collections: usize,` à `FlushReport` (fichiers de collections écrits ou retirés), puis :

```rust
#[derive(Debug, Default, PartialEq)]
pub struct CollectionFlush {
    pub written: usize,
    pub removed: usize,
    /// ES-DE is running: nothing was written.
    pub waiting: bool,
    pub errors: Vec<String>,
}

/// Writes the queued custom collections to ES-DE: removals first (a rename that only changes
/// the case must not delete the new file on Windows), then files, then
/// `CollectionSystemsCustom`. Without ES-DE, the queue waits.
pub fn flush_collections(
    lib: &mut Library,
    src: &Sources,
    es_running: bool,
) -> anyhow::Result<CollectionFlush> {
    let dirty = lib.esde_dirty_collections()?;
    let mut report = CollectionFlush::default();
    if dirty.items.is_empty() && !dirty.order_changed {
        return Ok(report);
    }
    let Some(loc) = &src.location else {
        return Ok(report);
    };
    if es_running {
        report.waiting = true;
        return Ok(report);
    }
    let dir = loc.data_dir.join("collections");
    let mut done: Vec<String> = Vec::new();
    let mut added: Vec<String> = Vec::new();
    let mut removed: Vec<String> = Vec::new();
    for item in dirty.items.iter().filter(|i| i.games.is_none()) {
        match gu_esde::collections::remove_collection(&dir, &item.name) {
            Ok(()) => {
                report.removed += 1;
                removed.push(item.name.clone());
                done.push(item.name.clone());
            }
            Err(e) => report.errors.push(format!("{}: {e}", item.name)),
        }
    }
    for item in &dirty.items {
        let Some(games) = &item.games else { continue };
        match gu_esde::collections::write_collection(&dir, &item.name, games) {
            Ok(()) => {
                report.written += 1;
                if item.new_to_esde {
                    added.push(item.name.clone());
                }
                done.push(item.name.clone());
            }
            Err(e) => report.errors.push(format!("{}: {e}", item.name)),
        }
    }
    let file = loc.data_dir.join("settings").join("es_settings.xml");
    match update_collection_order(&file, &dirty.order, &added, &removed) {
        Ok(()) if dirty.order_changed => done.push(gu_library::ORDER_ONLY.to_string()),
        Ok(()) => {}
        Err(e) => report.errors.push(format!("{}: {e:#}", file.display())),
    }
    lib.clear_esde_dirty_collections(&done)?;
    Ok(report)
}

/// `CollectionSystemsCustom` of `es_settings.xml`, rewritten only when it changes.
/// Without the file (ES-DE never started), nothing to do.
fn update_collection_order(
    file: &Path,
    order: &[String],
    added: &[String],
    removed: &[String],
) -> anyhow::Result<()> {
    if !file.is_file() {
        return Ok(());
    }
    let xml = gu_esde::read_to_string(file)?;
    let current = gu_esde::settings::parse_settings(&xml)?.custom_collections;
    let next = gu_esde::settings::custom_collections_order(&current, order, added, removed);
    if next == current {
        return Ok(());
    }
    let tmp = file.with_extension("xml.tmp-gameunite");
    std::fs::write(&tmp, gu_esde::settings::with_custom_collections(&xml, &next))?;
    std::fs::copy(file, file.with_extension("xml.bak-gameunite"))?;
    std::fs::rename(&tmp, file)?;
    Ok(())
}
```

(ajouter `use std::path::Path;` si le fichier ne l'importe pas déjà.)

Dans `src-tauri/src/state.rs`, `flush_esde` écrit aussi les collections : remplacer ses dernières lignes (`let mut lib = locked(&self.lib); esde_sync::flush(&mut lib, &src, running)`) par :

```rust
        let mut lib = locked(&self.lib);
        let mut report = esde_sync::flush(&mut lib, &src, running)?;
        let c = esde_sync::flush_collections(&mut lib, &src, running)?;
        report.collections = c.written + c.removed;
        report.waiting |= c.waiting;
        report.errors.extend(c.errors);
        Ok(report)
```

- [ ] **Step 4: Lancer les tests**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test --workspace`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
export PATH="$HOME/.cargo/bin:$PATH"; cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
git add crates/gu-app src-tauri/src/state.rs
git commit -m "feat(app): custom collections written back to ES-DE with the gamelists"
```

---

### Task 8: Réglages des modes et de l'écran de veille, code et verrouillage (gu-app)

**Files:**
- Modify: `crates/gu-app/src/settings.rs`
- Create: `crates/gu-app/src/modes.rs`
- Modify: `crates/gu-app/src/lib.rs` (`pub mod modes;`)
- Modify: `crates/gu-app/src/home_default.json`, `crates/gu-app/src/home.rs` (test)

- [ ] **Step 1: Écrire les tests qui échouent**

Dans le module de tests de `crates/gu-app/src/settings.rs` :

```rust
    #[test]
    fn modes_kid_and_screensaver_defaults() {
        let s: Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(s.interface.mode, UiMode::Full);
        assert!(s.interface.code.is_empty());
        assert_eq!(s.kid, KidSettings::default());
        assert_eq!(
            (s.screensaver.delay_min, s.screensaver.kind, s.screensaver.source.as_str()),
            (10, ScreensaverKind::Video, "all")
        );
        let s: Settings = serde_json::from_str(
            r#"{"interface":{"mode":"kid","code":["up","up","down","accept"]},
                "kid":{"maxAge":7},"screensaver":{"kind":"slideshow","source":"favorites"}}"#,
        )
        .unwrap();
        assert_eq!(s.interface.mode, UiMode::Kid);
        assert_eq!(s.kid.max_age, Some(7));
        assert_eq!(s.screensaver.delay_min, 10);
        assert_eq!(s.screensaver.kind, ScreensaverKind::Slideshow);
        assert_eq!(UiMode::parse("kiosk"), Some(UiMode::Kiosk));
        assert_eq!(UiMode::Kid.as_str(), "kid");
        assert_eq!(UiMode::parse("x"), None);
    }
```

`crates/gu-app/src/modes.rs` :

```rust
//! Kiosk and Kid modes (spec §8): the 4-button code, its lockout, what a mode lets through.

#[cfg(test)]
mod tests {
    use super::*;

    fn code(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn valid_codes() {
        assert!(valid_code(&code(&["up", "up", "down", "accept"])));
        assert!(valid_code(&code(&["tab_prev", "tab_next", "favorite", "sound"])));
        assert!(!valid_code(&code(&["up", "up", "down"])));
        assert!(!valid_code(&code(&["up", "up", "down", "back"])), "B cancels");
        assert!(!valid_code(&code(&["up", "up", "down", "menu"])));
    }

    #[test]
    fn three_wrong_codes_lock_for_30_seconds() {
        let good = code(&["up", "up", "down", "accept"]);
        let bad = code(&["up", "up", "up", "up"]);
        let mut g = CodeGate::default();
        let t0 = Instant::now();
        assert_eq!(g.check(&good, &bad, t0), CodeCheck::Wrong { left: 2 });
        assert_eq!(g.check(&good, &bad, t0), CodeCheck::Wrong { left: 1 });
        assert_eq!(g.check(&good, &bad, t0), CodeCheck::Locked { seconds: 30 });
        assert_eq!(g.locked_for(t0 + Duration::from_secs(10)), Some(20));
        assert_eq!(
            g.check(&good, &good, t0 + Duration::from_secs(10)),
            CodeCheck::Locked { seconds: 20 },
            "even the right code"
        );
        assert_eq!(g.check(&good, &good, t0 + Duration::from_secs(31)), CodeCheck::Ok);
        assert_eq!(
            g.check(&good, &bad, t0 + Duration::from_secs(32)),
            CodeCheck::Wrong { left: 2 },
            "the counter starts over"
        );
    }

    #[test]
    fn restriction_follows_the_mode() {
        let mut s = Settings::default();
        assert_eq!(restriction(&s), Restriction::default());
        s.interface.mode = UiMode::Kid;
        s.kid.max_age = Some(7);
        assert_eq!(
            restriction(&s),
            Restriction {
                kid_only: true,
                max_age: Some(7)
            }
        );
        s.interface.mode = UiMode::Kiosk;
        assert!(!restriction(&s).kid_only);
    }
}
```

Dans `crates/gu-app/src/lib.rs` : `pub mod modes;`.

Dans le test `default_is_valid_and_generic` de `crates/gu-app/src/home.rs`, ajouter :

```rust
        let kid: Vec<&str> = spec
            .rows
            .iter()
            .filter(|r| r.visible_in_kid_mode)
            .map(|r| r.kind.as_str())
            .collect();
        assert_eq!(
            kid,
            vec!["continue", "favorites", "systems", "top_rated", "collections", "random"]
        );
```

- [ ] **Step 2: Lancer les tests pour les voir échouer**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-app`
Expected: FAIL à la compilation.

- [ ] **Step 3: Réglages**

Dans `crates/gu-app/src/settings.rs`, `Settings` gagne trois champs (après ceux du jalon 2) :

```rust
    pub interface: InterfaceSettings,
    pub kid: KidSettings,
    pub screensaver: ScreensaverSettings,
```

et, après `InputSettings` :

```rust
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum UiMode {
    #[default]
    Full,
    Kiosk,
    Kid,
}

impl UiMode {
    pub fn as_str(self) -> &'static str {
        match self {
            UiMode::Full => "full",
            UiMode::Kiosk => "kiosk",
            UiMode::Kid => "kid",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        [UiMode::Full, UiMode::Kiosk, UiMode::Kid]
            .into_iter()
            .find(|m| m.as_str() == s)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct InterfaceSettings {
    pub mode: UiMode,
    /// Four of `up`, `down`, `left`, `right`, `accept`, `favorite`, `sound`, `tab_prev`, `tab_next`.
    pub code: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct KidSettings {
    /// Games rated for this age or less are allowed too (when the scraper filled the rating).
    pub max_age: Option<u8>,
    /// Collections shown in Kid mode, by name; empty: all.
    pub collections: Vec<String>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ScreensaverKind {
    #[default]
    Video,
    Slideshow,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ScreensaverSettings {
    /// Minutes without any action; 0: never.
    pub delay_min: u32,
    pub kind: ScreensaverKind,
    /// `all`, `favorites` or `collection:<name>`.
    pub source: String,
}

impl Default for ScreensaverSettings {
    fn default() -> Self {
        Self {
            delay_min: 10,
            kind: ScreensaverKind::Video,
            source: "all".into(),
        }
    }
}
```

- [ ] **Step 4: Code et verrouillage**

Au-dessus des tests de `crates/gu-app/src/modes.rs` :

```rust
use crate::settings::{Settings, UiMode};
use gu_library::Restriction;
use std::time::{Duration, Instant};

/// Buttons a code is made of (B cancels the entry; Menu and Select are not used).
pub const CODE_KEYS: [&str; 9] = [
    "up", "down", "left", "right", "accept", "favorite", "sound", "tab_prev", "tab_next",
];
pub const CODE_LEN: usize = 4;
pub const MAX_TRIES: u32 = 3;
pub const LOCKOUT: Duration = Duration::from_secs(30);

pub fn valid_code(code: &[String]) -> bool {
    code.len() == CODE_LEN && code.iter().all(|k| CODE_KEYS.contains(&k.as_str()))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodeCheck {
    Ok,
    Wrong { left: u32 },
    Locked { seconds: u64 },
}

/// Wrong codes and the lockout they cause; kept by the core for the whole session.
#[derive(Debug, Default)]
pub struct CodeGate {
    failures: u32,
    locked_until: Option<Instant>,
}

impl CodeGate {
    /// Seconds left before a code can be entered again (rounded up).
    pub fn locked_for(&self, now: Instant) -> Option<u64> {
        self.locked_until
            .filter(|t| *t > now)
            .map(|t| (t - now).as_secs_f64().ceil() as u64)
    }

    pub fn check(&mut self, expected: &[String], given: &[String], now: Instant) -> CodeCheck {
        if let Some(seconds) = self.locked_for(now) {
            return CodeCheck::Locked { seconds };
        }
        if self.locked_until.take().is_some() {
            self.failures = 0;
        }
        if !expected.is_empty() && expected == given {
            self.failures = 0;
            return CodeCheck::Ok;
        }
        self.failures += 1;
        if self.failures >= MAX_TRIES {
            self.failures = 0;
            self.locked_until = Some(now + LOCKOUT);
            return CodeCheck::Locked {
                seconds: LOCKOUT.as_secs(),
            };
        }
        CodeCheck::Wrong {
            left: MAX_TRIES - self.failures,
        }
    }
}

/// What the library lets through in the configured mode.
pub fn restriction(settings: &Settings) -> Restriction {
    Restriction {
        kid_only: settings.interface.mode == UiMode::Kid,
        max_age: settings.kid.max_age,
    }
}
```

- [ ] **Step 5: Accueil par défaut en mode Enfant**

Remplacer `crates/gu-app/src/home_default.json` par :

```json
{
  "rows": [
    { "type": "continue", "shape": "wide", "limit": 12, "visibleInKidMode": true },
    { "type": "favorites", "shape": "poster", "limit": 18, "visibleInKidMode": true },
    { "type": "because_you_played", "basedOn": 1, "shape": "poster", "excludePlayed": true },
    { "type": "systems", "visibleInKidMode": true },
    { "type": "top_rated", "shape": "wide", "perSystemMax": 2, "limit": 16, "visibleInKidMode": true },
    { "type": "collections", "visibleInKidMode": true },
    { "type": "never_played", "minRating": 0.8, "shape": "wide", "limit": 16 },
    { "type": "recently_added", "days": 14, "limit": 30 },
    { "type": "random", "limit": 12, "reshuffle": "startup", "visibleInKidMode": true }
  ]
}
```

- [ ] **Step 6: Lancer les tests**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-app`
Expected: PASS.

- [ ] **Step 7: Commit**

```bash
export PATH="$HOME/.cargo/bin:$PATH"; cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
git add crates/gu-app
git commit -m "feat(app): Kiosk and Kid modes with a 4-button code and lockout, screensaver settings"
```

---

### Task 9: Select et Menu au relâchement (gu-input)

**Files:**
- Create: `crates/gu-input/src/solo.rs`
- Modify: `crates/gu-input/src/lib.rs`, `crates/gu-input/src/thread.rs`

- [ ] **Step 1: Écrire les tests qui échouent**

`crates/gu-input/src/solo.rs` :

```rust
//! Select (Surprise me) and Menu act when released, and only if nothing else was pressed while
//! they were held (spec §7.3): Moonlight's combos and the exit combo never trigger them.

#[cfg(test)]
mod tests {
    use super::*;

    /// `(select, menu, others)` frames; returns what was emitted.
    fn run(frames: &[(bool, bool, bool)]) -> Vec<Nav> {
        let mut s = SoloButtons::default();
        frames
            .iter()
            .filter_map(|&(sel, menu, others)| s.update(sel, menu, others))
            .collect()
    }

    const N: (bool, bool, bool) = (false, false, false);
    const SEL: (bool, bool, bool) = (true, false, false);
    const MENU: (bool, bool, bool) = (false, true, false);

    #[test]
    fn fires_on_release() {
        assert_eq!(run(&[SEL, SEL, N]), vec![Nav::Select]);
        assert_eq!(run(&[MENU, N]), vec![Nav::Menu]);
        assert_eq!(run(&[SEL]), vec![], "not while held");
    }

    #[test]
    fn another_button_cancels() {
        assert_eq!(run(&[SEL, (true, false, true), SEL, N]), vec![]);
        assert_eq!(run(&[(true, false, true), N]), vec![], "pressed together");
        assert_eq!(run(&[SEL, (true, true, false), N]), vec![], "Select + Start");
        assert_eq!(
            run(&[MENU, (false, true, true), N, MENU, N]),
            vec![Nav::Menu],
            "the next press is clean"
        );
    }
}
```

Dans `crates/gu-input/src/lib.rs` : `pub mod solo;` et `pub use solo::SoloButtons;`.

- [ ] **Step 2: Lancer les tests pour les voir échouer**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-input solo`
Expected: FAIL à la compilation.

- [ ] **Step 3: Implémenter**

Au-dessus des tests de `solo.rs` :

```rust
use crate::Nav;

#[derive(Debug, Default)]
pub struct SoloButtons {
    held: Option<Nav>,
    spoiled: bool,
}

impl SoloButtons {
    /// `select`, `menu`: those buttons now; `others`: any other button or stick direction now.
    pub fn update(&mut self, select: bool, menu: bool, others: bool) -> Option<Nav> {
        let Some(held) = self.held else {
            if select || menu {
                self.held = Some(if select { Nav::Select } else { Nav::Menu });
                self.spoiled = others || (select && menu);
            }
            return None;
        };
        let other_solo = if held == Nav::Select { menu } else { select };
        if others || other_solo {
            self.spoiled = true;
        }
        if select || menu {
            return None;
        }
        self.held = None;
        (!std::mem::take(&mut self.spoiled)).then_some(held)
    }
}
```

- [ ] **Step 4: Brancher dans le fil des manettes**

Dans `crates/gu-input/src/thread.rs` :

1. Ajouter `SoloButtons` à `use crate::{…}`.
2. Avant `loop {` : `let mut solos: HashMap<usize, SoloButtons> = HashMap::new();` (le jalon 2 importe déjà `HashMap`). Dans le traitement de `Disconnected`, à côté de `repeater.forget(…)` : `solos.remove(&usize::from(ev.id));`.
3. Dans `for (id, gp) in gilrs.gamepads()`, `pressed` exclut Select et Start (ils ne passent plus par la répétition) :

```rust
                    let mut pressed: Vec<Nav> = BUTTONS
                        .iter()
                        .filter(|(b, _)| !matches!(b, Button::Select | Button::Start))
                        .filter(|(b, _)| gp.is_pressed(*b))
                        .map(|(_, btn)| nav_for(*btn, kind, nintendo_confirm_east))
                        .collect();
```

4. Après la boucle qui ajoute les directions du stick à `pressed`, avant `for nav in repeater.update(…)` :

```rust
                    let solo = solos.entry(usize::from(id)).or_default();
                    if let Some(nav) = solo.update(
                        gp.is_pressed(Button::Select),
                        gp.is_pressed(Button::Start),
                        !pressed.is_empty(),
                    ) {
                        on_event(InputEvent::Nav(nav));
                    }
```

- [ ] **Step 5: Lancer les tests**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-input`
Expected: PASS.

- [ ] **Step 6: Commit**

```bash
export PATH="$HOME/.cargo/bin:$PATH"; cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
git add crates/gu-input
git commit -m "feat(input): Select and Menu fire on release, only when pressed alone"
```

---
### Task 10: Application Tauri : modes, collections, filtres, écran de veille

**Files:**
- Modify: `src-tauri/src/state.rs`, `src-tauri/src/events.rs`, `src-tauri/src/commands.rs`, `src-tauri/src/main.rs`

- [ ] **Step 1: Écrire les tests qui échouent**

Dans le module de tests de `src-tauri/src/state.rs` :

```rust
    fn keys(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn kid_mode_hides_games_and_locks_editing() {
        use gu_app::settings::UiMode;
        let (_tmp, s) = state();
        let id = actraiser(&s);
        let col = s.create_collection("Essai").unwrap();
        assert!(s.game(id).unwrap().is_some());
        assert_eq!(s.set_mode(UiMode::Kid, None).unwrap(), ModeChange::NewCode);
        let code = keys(&["up", "up", "down", "accept"]);
        assert_eq!(s.set_mode(UiMode::Kid, Some(code.clone())).unwrap(), ModeChange::Ok);
        assert!(s.game(id).unwrap().is_none(), "ActRaiser is not marked for kids");
        assert!(s.search("actraiser", 0, 5).unwrap().is_empty());
        let e = s.set_in_collection(col, id, true).unwrap_err();
        assert_eq!(format!("{e:#}"), "mode_locked");
        assert_eq!(s.set_mode(UiMode::Full, None).unwrap(), ModeChange::CodeRequired);
        let wrong = keys(&["up", "up", "up", "up"]);
        assert_eq!(
            s.set_mode(UiMode::Full, Some(wrong)).unwrap(),
            ModeChange::Wrong { left: 2 }
        );
        assert_eq!(s.set_mode(UiMode::Full, Some(code.clone())).unwrap(), ModeChange::Ok);
        assert!(s.game(id).unwrap().is_some());
        assert_eq!(s.mode_view().mode, "full");
        let saved = load_settings(&s.paths.settings_path()).unwrap();
        assert_eq!(saved.interface.code, code);
        assert_eq!(
            s.set_mode(UiMode::Kiosk, None).unwrap(),
            ModeChange::Ok,
            "a code exists: none is asked to leave Full mode"
        );
    }

    #[test]
    fn collections_filters_and_screensaver_through_the_state() {
        let (_tmp, s) = state();
        let id = actraiser(&s);
        let col = s.create_collection("Essai").unwrap();
        s.set_in_collection(col, id, true).unwrap();
        let rows = s.collections(false).unwrap();
        assert_eq!(rows.iter().find(|c| c.id == col).unwrap().game_count, 1);
        assert!(rows.iter().any(|c| c.name == "auto:all"));
        assert_eq!(
            format!("{:#}", s.create_collection("essai").unwrap_err()),
            "name_taken"
        );
        assert!(!s.genres(&GameQuery::default()).unwrap().is_empty());
        assert!(!s.screensaver().unwrap().video, "no video in the fixture: slideshow");
    }
```

- [ ] **Step 2: Lancer les tests pour les voir échouer**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gameunite`
Expected: FAIL à la compilation.

- [ ] **Step 3: Charges utiles**

Dans `src-tauri/src/events.rs`, `UiSettings` gagne deux champs :

```rust
    /// `full`, `kiosk` or `kid`.
    pub mode: String,
    /// Minutes before the screensaver; 0: never.
    pub screensaver_delay_min: u32,
```

et ajouter :

```rust
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ModeView {
    /// `full`, `kiosk` or `kid`.
    pub mode: String,
    pub has_code: bool,
    /// Code entry blocked for this many seconds (0: free).
    #[ts(type = "number")]
    pub locked_s: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "result", rename_all = "snake_case")]
#[ts(export)]
pub enum ModeChange {
    Ok,
    /// No code yet: send the new one with the same call.
    NewCode,
    /// Leaving Kiosk or Kid mode needs the code.
    CodeRequired,
    Wrong {
        left: u32,
    },
    Locked {
        #[ts(type = "number")]
        seconds: u64,
    },
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Screensaver {
    /// Videos; otherwise a slideshow of illustrations.
    pub video: bool,
    pub games: Vec<gu_library::GameSummary>,
}
```

- [ ] **Step 4: État**

Dans `src-tauri/src/state.rs` :

1. Imports (en plus des existants) : `use crate::events::{ModeChange, ModeView, Screensaver};`, `use gu_app::modes::{self, valid_code, CodeCheck, CodeGate};`, `use gu_app::settings::{save_settings, ScreensaverKind, UiMode};`, `use gu_library::{GameFilter, GenreCount, SortBy};`, `use std::time::Instant;`.
2. `AppState` gagne `gate: Mutex<CodeGate>,`, initialisé par `gate: Mutex::new(CodeGate::default()),` dans `new`. Dans `new`, la bibliothèque prend la restriction du mode :

```rust
        let mut lib = Library::open(&paths.db_path()).context("opening the library")?;
        lib.set_restriction(modes::restriction(&settings));
```

3. `ui_settings` remplit les nouveaux champs : `mode: s.interface.mode.as_str().into(), screensaver_delay_min: s.screensaver.delay_min,`.
4. `game` cache un jeu non autorisé en mode Enfant (les autres modes gardent le comportement du jalon 2, où la ligne de commande lance aussi un jeu masqué) :

```rust
    pub fn game(&self, id: GameId) -> anyhow::Result<Option<GameDetail>> {
        let lib = locked(&self.lib);
        if lib.restriction().kid_only && !lib.is_visible(id)? {
            return Ok(None);
        }
        Ok(lib.game(id)?)
    }
```

5. `collections` prend `include_hidden` et la liste des collections du mode Enfant :

```rust
    pub fn collections(&self, include_hidden: bool) -> anyhow::Result<Vec<CollectionRow>> {
        let s = self.settings();
        let mut rows = locked(&self.lib).collections(include_hidden)?;
        if s.interface.mode == UiMode::Kid && !s.kid.collections.is_empty() {
            rows.retain(|c| s.kid.collections.contains(&c.name));
        }
        Ok(rows)
    }
```

Dans les tests existants, `s.collections()` devient `s.collections(false)`.

6. Au début de `set_game_emulator`, `set_system_emulator` et `set_disc` (jalon 2) : `self.require_full()?;`.
7. Nouvelles méthodes :

```rust
    /// Edits are refused in Kiosk and Kid modes.
    fn require_full(&self) -> anyhow::Result<()> {
        if self.settings().interface.mode != UiMode::Full {
            anyhow::bail!("mode_locked");
        }
        Ok(())
    }

    /// Changes `settings.json` (saved first, then used).
    fn update_settings(&self, f: impl FnOnce(&mut Settings)) -> anyhow::Result<Settings> {
        let mut guard = self.settings.write().unwrap_or_else(|e| e.into_inner());
        let mut next = guard.clone();
        f(&mut next);
        save_settings(&self.paths.settings_path(), &next)?;
        *guard = next.clone();
        Ok(next)
    }

    /// A library edit: refused outside Full mode, then the ES-DE writer is woken.
    fn edit<T>(
        &self,
        f: impl FnOnce(&mut Library) -> gu_library::Result<T>,
    ) -> anyhow::Result<T> {
        self.require_full()?;
        let out = f(&mut locked(&self.lib))?;
        self.wake_esde_writer();
        Ok(out)
    }

    pub fn create_collection(&self, name: &str) -> anyhow::Result<i64> {
        self.edit(|l| l.create_collection(name))
    }

    pub fn rename_collection(&self, id: i64, name: &str) -> anyhow::Result<()> {
        self.edit(|l| l.rename_collection(id, name))
    }

    pub fn delete_collection(&self, id: i64) -> anyhow::Result<()> {
        self.edit(|l| l.delete_collection(id))
    }

    pub fn set_in_collection(&self, id: i64, game: GameId, on: bool) -> anyhow::Result<()> {
        self.edit(|l| l.set_in_collection(id, game, on))
    }

    pub fn move_collection(&self, id: i64, delta: i32) -> anyhow::Result<()> {
        self.edit(|l| l.move_collection(id, delta))
    }

    pub fn set_collection_group(&self, id: i64, group: Option<&str>) -> anyhow::Result<()> {
        self.edit(|l| l.set_collection_group(id, group))
    }

    pub fn set_collection_hidden(&self, id: i64, hidden: bool) -> anyhow::Result<()> {
        self.edit(|l| l.set_collection_hidden(id, hidden))
    }

    pub fn save_filter(
        &self,
        name: &str,
        filter: &GameFilter,
        sort: SortBy,
    ) -> anyhow::Result<i64> {
        self.edit(|l| l.save_filter(name, filter, sort))
    }

    pub fn collection_groups(&self) -> anyhow::Result<Vec<String>> {
        Ok(locked(&self.lib).collection_groups()?)
    }

    pub fn genres(&self, q: &GameQuery) -> anyhow::Result<Vec<GenreCount>> {
        Ok(locked(&self.lib).genres(q)?)
    }

    pub fn mode_view(&self) -> ModeView {
        let s = self.settings();
        ModeView {
            mode: s.interface.mode.as_str().into(),
            has_code: !s.interface.code.is_empty(),
            locked_s: locked(&self.gate).locked_for(Instant::now()).unwrap_or(0),
        }
    }

    /// Leaving Kiosk or Kid mode needs the code; entering one without a code sets it.
    pub fn set_mode(&self, mode: UiMode, code: Option<Vec<String>>) -> anyhow::Result<ModeChange> {
        let s = self.settings();
        if s.interface.mode == mode {
            return Ok(ModeChange::Ok);
        }
        if s.interface.mode != UiMode::Full && !s.interface.code.is_empty() {
            let Some(given) = code.as_deref() else {
                return Ok(ModeChange::CodeRequired);
            };
            match locked(&self.gate).check(&s.interface.code, given, Instant::now()) {
                CodeCheck::Ok => {}
                CodeCheck::Wrong { left } => return Ok(ModeChange::Wrong { left }),
                CodeCheck::Locked { seconds } => return Ok(ModeChange::Locked { seconds }),
            }
        }
        let mut new_code = None;
        if mode != UiMode::Full && s.interface.code.is_empty() {
            match code {
                Some(c) if valid_code(&c) => new_code = Some(c),
                _ => return Ok(ModeChange::NewCode),
            }
        }
        let next = self.update_settings(|st| {
            st.interface.mode = mode;
            if let Some(c) = new_code {
                st.interface.code = c;
            }
        })?;
        locked(&self.lib).set_restriction(modes::restriction(&next));
        tracing::info!("mode: {}", mode.as_str());
        Ok(ModeChange::Ok)
    }

    /// A new code (Full mode only).
    pub fn set_code(&self, code: Vec<String>) -> anyhow::Result<()> {
        self.require_full()?;
        if !valid_code(&code) {
            anyhow::bail!("code_invalid");
        }
        self.update_settings(|s| s.interface.code = code)?;
        Ok(())
    }

    /// 40 games at random from the screensaver's source: with a video when asked (and if
    /// any), else with an illustration.
    pub fn screensaver(&self) -> anyhow::Result<Screensaver> {
        let cfg = self.settings().screensaver;
        let lib = locked(&self.lib);
        let mut q = GameQuery {
            sort: SortBy::Random,
            limit: 40,
            ..GameQuery::default()
        };
        if cfg.source == "favorites" {
            q.favorites_only = true;
        } else if let Some(name) = cfg.source.strip_prefix("collection:") {
            q.collection = lib
                .collections(true)?
                .into_iter()
                .find(|c| c.name == name)
                .map(|c| c.id);
        }
        if cfg.kind == ScreensaverKind::Video {
            let games = lib.list_games(&GameQuery {
                with_video: true,
                ..q.clone()
            })?;
            if !games.is_empty() {
                return Ok(Screensaver { video: true, games });
            }
        }
        let games = lib.list_games(&GameQuery { with_art: true, ..q })?;
        Ok(Screensaver { video: false, games })
    }

    /// `screensaver-start` / `screensaver-end` scripts.
    pub fn screensaver_event(&self, start: bool) {
        let ev = if start {
            gu_events::Event::ScreensaverStart
        } else {
            gu_events::Event::ScreensaverEnd
        };
        for t in self.run_event(ev).toasts() {
            tracing::info!("screensaver script: {t}");
        }
    }
```

- [ ] **Step 5: Commandes**

Dans `src-tauri/src/commands.rs`, imports : `use crate::events::{ModeChange, ModeView, Screensaver};`, `use gu_app::settings::UiMode;`, `use gu_library::{GameFilter, GenreCount, SortBy};`. Remplacer la commande `collections` et ajouter les autres :

```rust
#[tauri::command(async)]
pub fn collections(app: AppHandle, include_hidden: bool) -> CmdResult<Vec<CollectionRow>> {
    app.state::<AppState>()
        .collections(include_hidden)
        .map_err(err)
}

#[tauri::command(async)]
pub fn genres(app: AppHandle, query: GameQuery) -> CmdResult<Vec<GenreCount>> {
    app.state::<AppState>().genres(&query).map_err(err)
}

#[tauri::command(async)]
pub fn create_collection(app: AppHandle, name: String) -> CmdResult<i64> {
    app.state::<AppState>().create_collection(&name).map_err(err)
}

#[tauri::command(async)]
pub fn rename_collection(app: AppHandle, id: i64, name: String) -> CmdResult<()> {
    app.state::<AppState>()
        .rename_collection(id, &name)
        .map_err(err)
}

#[tauri::command(async)]
pub fn delete_collection(app: AppHandle, id: i64) -> CmdResult<()> {
    app.state::<AppState>().delete_collection(id).map_err(err)
}

#[tauri::command(async)]
pub fn set_in_collection(app: AppHandle, collection: i64, game: i64, on: bool) -> CmdResult<()> {
    app.state::<AppState>()
        .set_in_collection(collection, game, on)
        .map_err(err)
}

#[tauri::command(async)]
pub fn move_collection(app: AppHandle, id: i64, delta: i32) -> CmdResult<()> {
    app.state::<AppState>()
        .move_collection(id, delta)
        .map_err(err)
}

#[tauri::command(async)]
pub fn set_collection_group(app: AppHandle, id: i64, group: Option<String>) -> CmdResult<()> {
    app.state::<AppState>()
        .set_collection_group(id, group.as_deref())
        .map_err(err)
}

#[tauri::command(async)]
pub fn set_collection_hidden(app: AppHandle, id: i64, hidden: bool) -> CmdResult<()> {
    app.state::<AppState>()
        .set_collection_hidden(id, hidden)
        .map_err(err)
}

#[tauri::command(async)]
pub fn collection_groups(app: AppHandle) -> CmdResult<Vec<String>> {
    app.state::<AppState>().collection_groups().map_err(err)
}

#[tauri::command(async)]
pub fn save_filter(
    app: AppHandle,
    name: String,
    filter: GameFilter,
    sort: SortBy,
) -> CmdResult<i64> {
    app.state::<AppState>()
        .save_filter(&name, &filter, sort)
        .map_err(err)
}

#[tauri::command(async)]
pub fn mode_state(app: AppHandle) -> ModeView {
    app.state::<AppState>().mode_view()
}

#[tauri::command(async)]
pub fn set_mode(
    app: AppHandle,
    mode: String,
    code: Option<Vec<String>>,
) -> CmdResult<ModeChange> {
    let mode = UiMode::parse(&mode).ok_or_else(|| format!("unknown mode {mode}"))?;
    app.state::<AppState>().set_mode(mode, code).map_err(err)
}

#[tauri::command(async)]
pub fn set_code(app: AppHandle, code: Vec<String>) -> CmdResult<()> {
    app.state::<AppState>().set_code(code).map_err(err)
}

#[tauri::command(async)]
pub fn screensaver(app: AppHandle) -> CmdResult<Screensaver> {
    app.state::<AppState>().screensaver().map_err(err)
}

/// Runs the screensaver scripts; the interface does not wait for them.
#[tauri::command(async)]
pub fn screensaver_event(app: AppHandle, start: bool) {
    app.state::<AppState>().screensaver_event(start);
}
```

Dans `src-tauri/src/main.rs`, ajouter à `generate_handler!` : `commands::genres, commands::create_collection, commands::rename_collection, commands::delete_collection, commands::set_in_collection, commands::move_collection, commands::set_collection_group, commands::set_collection_hidden, commands::collection_groups, commands::save_filter, commands::mode_state, commands::set_mode, commands::set_code, commands::screensaver, commands::screensaver_event`.

- [ ] **Step 6: Lancer les tests**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test --workspace`
Expected: PASS. `ui/src/lib/bindings/` gagne `ModeView.ts`, `ModeChange.ts`, `Screensaver.ts` ; `UiSettings.ts` change. Jusqu'à la tâche 11, l'interface appelle encore `collections` sans `includeHidden` (Tauri refuse l'appel) : ne pas lancer l'application entre les deux.

- [ ] **Step 7: Commit**

```bash
export PATH="$HOME/.cargo/bin:$PATH"; cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
git add src-tauri ui/src/lib/bindings
git commit -m "feat(app): modes, collection editing, genres and screensaver commands; edits locked outside Full mode"
```

---
### Task 11: Interface : appels, textes et utilitaires testés

**Files:**
- Modify: `ui/src/lib/api.ts`, `ui/src/lib/glyphs.ts`, `ui/src/lib/i18n/fr.json`, `ui/src/lib/i18n/en.json`
- Create: `ui/src/lib/collections.ts`, `ui/src/lib/filters.ts`, `ui/src/lib/letters.ts`, `ui/src/lib/code.ts`, `ui/src/lib/menu.ts`, `ui/src/lib/screensaver.ts`, `ui/src/lib/listctl.ts`
- Test: `ui/src/lib/collections.test.ts`, `ui/src/lib/filters.test.ts`, `ui/src/lib/letters.test.ts`, `ui/src/lib/code.test.ts`, `ui/src/lib/menu.test.ts`, `ui/src/lib/screensaver.test.ts`

- [ ] **Step 1: Écrire les tests qui échouent**

`ui/src/lib/collections.test.ts` :

```ts
import { beforeEach, describe, expect, it } from "vitest";
import { collectionName } from "./collections";
import { setLanguage } from "./i18n";

describe("collections", () => {
  beforeEach(() => setLanguage("fr"));
  it("translates automatic collections only", () => {
    expect(collectionName({ kind: "auto", name: "auto:recent" })).toBe("Derniers joués");
    expect(collectionName({ kind: "custom", name: "auto:x" })).toBe("auto:x");
    setLanguage("en");
    expect(collectionName({ kind: "auto", name: "auto:all" })).toBe("All games");
  });
});
```

`ui/src/lib/filters.test.ts` :

```ts
import { beforeEach, describe, expect, it } from "vitest";
import { describeFilter, emptyFilter, mergeQuery, nextSort, presetOf, stars, withPreset } from "./filters";
import { setLanguage } from "./i18n";

describe("filters", () => {
  beforeEach(() => setLanguage("fr"));

  it("narrows the page's query, never widens it", () => {
    const base = { favoritesOnly: true, system: "snes" };
    expect(mergeQuery(base, emptyFilter())).toEqual(base);
    expect(
      mergeQuery(base, withPreset({ genres: ["RPG"], minPlayers: 2, text: "  mana ", neverPlayed: true })),
    ).toEqual({ favoritesOnly: true, system: "snes", genres: ["RPG"], minPlayers: 2, text: "mana", neverPlayed: true });
  });

  it("knows which chip a filter is", () => {
    expect(presetOf(emptyFilter())).toBe("all");
    expect(presetOf(withPreset({ minRating: 0.8 }))).toBe("top");
    expect(presetOf(withPreset({ systems: ["n64"] }))).toBe("sys:n64");
    expect(presetOf(withPreset({ minRating: 0.8, favoritesOnly: true }))).toBeNull();
    expect(presetOf(withPreset({ text: "   " }))).toBe("all");
  });

  it("describes a filter and cycles sorts", () => {
    expect(
      describeFilter(withPreset({ minPlayers: 2, minRating: 0.8, systems: ["snes"] }), (id) => id.toUpperCase()),
    ).toBe("SNES · 2 joueurs et plus · ★ 4 et plus");
    expect(stars(0.9)).toBe("4,5");
    expect(nextSort(["name", "ratingDesc"], "ratingDesc")).toBe("name");
  });
});
```

`ui/src/lib/letters.test.ts` :

```ts
import { describe, expect, it } from "vitest";
import { jumpFrom, letterMarks, letterOf, markAt } from "./letters";

describe("letters", () => {
  it("first letter without accent, # otherwise", () => {
    expect(letterOf("Écho")).toBe("E");
    expect(letterOf(" zelda")).toBe("Z");
    expect(letterOf("1942")).toBe("#");
    expect(letterOf("¡Hola")).toBe("#");
  });

  const marks = letterMarks(["1942", "Aladdin", "Astérix", "Bomberman", "Écho", "Mario", "Metroid", "Zelda"]);

  it("marks the first game of each letter", () => {
    expect(marks).toEqual([
      { letter: "#", index: 0 },
      { letter: "A", index: 1 },
      { letter: "B", index: 3 },
      { letter: "E", index: 4 },
      { letter: "M", index: 5 },
      { letter: "Z", index: 7 },
    ]);
    expect(markAt(marks, 6)?.letter).toBe("M");
  });

  it("jumps to the previous and next letter", () => {
    expect(jumpFrom(marks, 2, 1)).toBe(3);
    expect(jumpFrom(marks, 6, -1)).toBe(4);
    expect(jumpFrom(marks, 7, 1)).toBeNull();
    expect(jumpFrom(marks, 0, -1)).toBeNull();
  });
});
```

`ui/src/lib/code.test.ts` :

```ts
import { describe, expect, it } from "vitest";
import { codeGlyph, codeKeyOf, isCodeKey } from "./code";

describe("code", () => {
  it("shows each key with the pad's glyph", () => {
    expect(codeGlyph("up", "xbox", true)).toBe("↑");
    expect(codeGlyph("accept", "playstation", true)).toBe("✕");
    expect(codeGlyph("tab_next", "nintendo", true)).toBe("R");
    expect(codeGlyph("tab_prev", "keyboard", true)).toBe("⇧Tab");
  });

  it("reads the keyboard", () => {
    expect(codeKeyOf("Enter", false)).toBe("accept");
    expect(codeKeyOf("Tab", true)).toBe("tab_prev");
    expect(codeKeyOf("F", false)).toBe("favorite");
    expect(codeKeyOf("x", false)).toBeNull();
    expect(isCodeKey("back")).toBe(false);
    expect(isCodeKey("sound")).toBe(true);
  });
});
```

`ui/src/lib/menu.test.ts` :

```ts
import { describe, expect, it } from "vitest";
import { menuEntries, type MenuCtx } from "./menu";

const base: MenuCtx = { mode: "full", collectionsTab: false, showHidden: false, hasCode: false };

describe("quick menu", () => {
  it("a game in a list, Full mode", () => {
    expect(menuEntries({ ...base, game: { id: 1, name: "Zelda", collections: 2 }, list: { sort: "name" } })).toEqual([
      "surprise", "filter", "letter", "add_to_collection", "emulator", "screensaver", "mode", "code", "quit",
    ]);
  });

  it("a game on its custom collection's page", () => {
    const e = menuEntries({
      ...base,
      game: { id: 1, name: "Zelda", collections: 1 },
      inCollection: { id: 3, name: "RPG" },
      list: { sort: "position" },
    });
    expect(e).toContain("remove_from_collection");
  });

  it("collections", () => {
    expect(menuEntries({ ...base, collection: { id: 1, kind: "auto", hidden: false }, collectionsTab: true })).toEqual([
      "surprise", "group", "hide", "show_hidden", "screensaver", "mode", "code", "quit",
    ]);
    expect(
      menuEntries({ ...base, collection: { id: 2, kind: "custom", hidden: true }, collectionsTab: true, showHidden: true }),
    ).toEqual([
      "surprise", "rename", "delete", "move_up", "move_down", "group", "unhide", "hide_hidden", "screensaver", "mode", "code", "quit",
    ]);
  });

  it("Kiosk and Kid modes keep only what changes nothing", () => {
    for (const mode of ["kid", "kiosk"] as const) {
      expect(
        menuEntries({
          ...base,
          mode,
          game: { id: 1, name: "Zelda", collections: 0 },
          collection: { id: 2, kind: "custom", hidden: false },
          list: { sort: "name" },
          collectionsTab: true,
        }),
      ).toEqual(["surprise", "filter", "letter", "screensaver", "mode", "quit"]);
    }
  });
});
```

`ui/src/lib/screensaver.test.ts` :

```ts
import { describe, expect, it } from "vitest";
import { Idle, shouldStart } from "./screensaver";

describe("screensaver", () => {
  it("starts after the delay, never while a game runs", () => {
    let now = 0;
    const idle = new Idle(() => now);
    const at = (o: Partial<Parameters<typeof shouldStart>[0]> = {}) =>
      shouldStart({ idleMs: idle.idleMs(), delayMin: 10, playing: false, visible: true, running: false, ...o });
    now = 9 * 60_000;
    expect(at()).toBe(false);
    now = 10 * 60_000;
    expect(at()).toBe(true);
    expect(at({ playing: true })).toBe(false);
    expect(at({ visible: false })).toBe(false);
    expect(at({ running: true })).toBe(false);
    expect(at({ delayMin: 0 })).toBe(false);
    idle.touch();
    expect(idle.idleMs()).toBe(0);
  });
});
```

- [ ] **Step 2: Lancer les tests pour les voir échouer**

Run: `npm --prefix ui test`
Expected: FAIL (modules absents).

- [ ] **Step 3: Utilitaires**

`ui/src/lib/collections.ts` :

```ts
import type { CollectionRow } from "./bindings/CollectionRow";
import { t } from "./i18n";

/** Automatic collections have technical names (`auto:recent`), shown translated. */
export function collectionName(c: Pick<CollectionRow, "kind" | "name">): string {
  return c.kind === "auto" ? t(`collection.${c.name.replace(":", ".")}`) : c.name;
}
```

`ui/src/lib/filters.ts` :

```ts
import type { GameFilter } from "./bindings/GameFilter";
import type { GameQuery } from "./bindings/GameQuery";
import type { SortBy } from "./bindings/SortBy";
import { locale, t } from "./i18n";

export const emptyFilter = (): GameFilter => ({
  genres: [],
  systems: [],
  minPlayers: null,
  minRating: null,
  favoritesOnly: false,
  neverPlayed: false,
  text: null,
});

export const withPreset = (p: Partial<GameFilter>): GameFilter => ({ ...emptyFilter(), ...p });

/** Filter chips of a list. */
export const PRESETS: { id: string; label: string; filter: Partial<GameFilter> }[] = [
  { id: "all", label: "filter.all", filter: {} },
  { id: "fav", label: "filter.favorites", filter: { favoritesOnly: true } },
  { id: "top", label: "filter.top", filter: { minRating: 0.8 } },
  { id: "never", label: "filter.never", filter: { neverPlayed: true } },
];

/** Sorts of a list; a collection page adds `position` in front. */
export const SORTS: SortBy[] = [
  "name",
  "ratingDesc",
  "releaseDesc",
  "lastPlayedDesc",
  "playtimeDesc",
  "playCountDesc",
  "addedDesc",
];

export const PLAYERS: (number | null)[] = [null, 2, 3, 4];
export const RATINGS: (number | null)[] = [null, 0.6, 0.8, 0.9];

function norm(f: GameFilter): string {
  return JSON.stringify({
    ...f,
    genres: [...f.genres].sort(),
    systems: [...f.systems].sort(),
    text: f.text?.trim() || null,
  });
}

/** The chip a filter is (`sys:<id>` for one console alone), or null for a custom filter. */
export function presetOf(f: GameFilter): string | null {
  const key = norm(f);
  const p = PRESETS.find((x) => norm(withPreset(x.filter)) === key);
  if (p) return p.id;
  if (f.systems.length === 1 && norm(withPreset({ systems: f.systems })) === key) return `sys:${f.systems[0]}`;
  return null;
}

/** The page's own query narrowed by the filter (a filter never widens the page). */
export function mergeQuery(base: Partial<GameQuery>, f: GameFilter): Partial<GameQuery> {
  const q: Partial<GameQuery> = { ...base };
  if (f.genres.length) q.genres = [...(base.genres ?? []), ...f.genres];
  if (f.systems.length) q.systems = [...f.systems];
  if (f.minPlayers !== null) q.minPlayers = Math.max(f.minPlayers, base.minPlayers ?? 0);
  if (f.minRating !== null) q.minRating = Math.max(f.minRating, base.minRating ?? 0);
  if (f.favoritesOnly) q.favoritesOnly = true;
  if (f.neverPlayed) q.neverPlayed = true;
  const text = f.text?.trim();
  if (text) q.text = text;
  return q;
}

export const sortLabel = (s: SortBy): string => t(`sort.${s}`);

export function nextSort(sorts: SortBy[], s: SortBy): SortBy {
  return sorts[(sorts.indexOf(s) + 1) % sorts.length];
}

/** 0.8 → "4", 0.9 → "4,5" (stars out of 5). */
export function stars(rating: number): string {
  return (Math.round(rating * 50) / 10).toLocaleString(locale());
}

/** Short text for a page header: "SNES · 2 joueurs et plus · ★ 4 et plus". */
export function describeFilter(f: GameFilter, systemName: (id: string) => string): string {
  const parts: string[] = [];
  const text = f.text?.trim();
  if (text) parts.push(`« ${text} »`);
  if (f.genres.length) parts.push(f.genres.join(", "));
  if (f.systems.length) parts.push(f.systems.map(systemName).join(", "));
  if (f.minPlayers) parts.push(t("filter.players_min", { n: f.minPlayers }));
  if (f.minRating) parts.push(t("filter.rating_min", { n: stars(f.minRating) }));
  if (f.favoritesOnly) parts.push(t("filter.favorites"));
  if (f.neverPlayed) parts.push(t("filter.never"));
  return parts.join(" · ");
}
```

`ui/src/lib/letters.ts` :

```ts
/** First letter without accent, `#` for anything else. */
export function letterOf(name: string): string {
  const c = name.trim().normalize("NFD").replace(/\p{Diacritic}/gu, "").charAt(0).toUpperCase();
  return c >= "A" && c <= "Z" ? c : "#";
}

export type Mark = { letter: string; index: number };

/** First index of each letter, in list order (the list is sorted by name). */
export function letterMarks(names: string[]): Mark[] {
  const out: Mark[] = [];
  names.forEach((n, index) => {
    const letter = letterOf(n);
    if (!out.some((m) => m.letter === letter)) out.push({ letter, index });
  });
  return out;
}

/** The letter the game at `index` is under. */
export function markAt(marks: Mark[], index: number): Mark | null {
  let cur: Mark | null = null;
  for (const m of marks) {
    if (m.index > index) break;
    cur = m;
  }
  return cur;
}

/** First index of the previous or next letter; null at the ends. */
export function jumpFrom(marks: Mark[], index: number, dir: -1 | 1): number | null {
  const cur = markAt(marks, index);
  const i = cur ? marks.indexOf(cur) : -1;
  const next = marks[i + dir];
  return next ? next.index : null;
}
```

`ui/src/lib/code.ts` :

```ts
import type { PadKind } from "./bindings/PadKind";
import { glyph } from "./glyphs";

/** Same list as the core (`gu_app::modes::CODE_KEYS`). */
export const CODE_KEYS = ["up", "down", "left", "right", "accept", "favorite", "sound", "tab_prev", "tab_next"] as const;
export type CodeKey = (typeof CODE_KEYS)[number];

export const isCodeKey = (k: string): k is CodeKey => (CODE_KEYS as readonly string[]).includes(k);

const ARROWS: Partial<Record<CodeKey, string>> = { up: "↑", down: "↓", left: "←", right: "→" };

export function codeGlyph(k: CodeKey, kind: PadKind | "keyboard", confirmEast: boolean): string {
  const arrow = ARROWS[k];
  if (arrow) return arrow;
  if (k === "tab_prev" || k === "tab_next") {
    if (kind === "keyboard") return k === "tab_prev" ? "⇧Tab" : "Tab";
    const [l, r] = glyph(kind, "tabs", confirmEast).split(" ");
    return k === "tab_prev" ? l : (r ?? l);
  }
  return glyph(kind, k, confirmEast);
}

/** Keyboard keys of the code entry. */
export function codeKeyOf(key: string, shift: boolean): CodeKey | null {
  switch (key) {
    case "ArrowUp":
      return "up";
    case "ArrowDown":
      return "down";
    case "ArrowLeft":
      return "left";
    case "ArrowRight":
      return "right";
    case "Enter":
      return "accept";
    case "Tab":
      return shift ? "tab_prev" : "tab_next";
  }
  const k = key.toLowerCase();
  if (k === "f") return "favorite";
  if (k === "m") return "sound";
  return null;
}
```

`ui/src/lib/menu.ts` :

```ts
import type { SortBy } from "./bindings/SortBy";

export type Mode = "full" | "kiosk" | "kid";

export type MenuAction =
  | "surprise"
  | "filter"
  | "letter"
  | "add_to_collection"
  | "remove_from_collection"
  | "emulator"
  | "rename"
  | "delete"
  | "move_up"
  | "move_down"
  | "group"
  | "hide"
  | "unhide"
  | "show_hidden"
  | "hide_hidden"
  | "screensaver"
  | "mode"
  | "code"
  | "quit";

/** What the quick menu is about. */
export type MenuCtx = {
  mode: Mode;
  game?: { id: number; name: string; collections: number };
  /** Custom collection whose page is shown and holds `game`. */
  inCollection?: { id: number; name: string };
  collection?: { id: number; kind: string; hidden: boolean };
  /** A filterable list is shown. */
  list?: { sort: SortBy };
  collectionsTab: boolean;
  showHidden: boolean;
  hasCode: boolean;
};

/** Entries in order; Kiosk and Kid modes keep only those that change nothing (spec §8). */
export function menuEntries(c: MenuCtx): MenuAction[] {
  const full = c.mode === "full";
  const out: MenuAction[] = ["surprise"];
  if (c.list) out.push("filter", "letter");
  if (full && c.game) {
    out.push("add_to_collection");
    if (c.inCollection) out.push("remove_from_collection");
    out.push("emulator");
  }
  if (full && c.collection) {
    if (c.collection.kind !== "auto") out.push("rename", "delete", "move_up", "move_down");
    out.push("group", c.collection.hidden ? "unhide" : "hide");
  }
  if (full && c.collectionsTab) out.push(c.showHidden ? "hide_hidden" : "show_hidden");
  out.push("screensaver", "mode");
  if (full) out.push("code");
  out.push("quit");
  return out;
}
```

`ui/src/lib/screensaver.ts` :

```ts
/** Time since the last action (gamepad, keyboard, mouse, touch). */
export class Idle {
  private last: number;

  constructor(private now: () => number = () => Date.now()) {
    this.last = now();
  }

  touch(): void {
    this.last = this.now();
  }

  idleMs(): number {
    return this.now() - this.last;
  }
}

export function shouldStart(o: {
  idleMs: number;
  delayMin: number;
  playing: boolean;
  visible: boolean;
  running: boolean;
}): boolean {
  return o.delayMin > 0 && !o.playing && o.visible && !o.running && o.idleMs >= o.delayMin * 60_000;
}
```

`ui/src/lib/listctl.ts` :

```ts
import type { GameFilter } from "./bindings/GameFilter";
import type { GameQuery } from "./bindings/GameQuery";
import type { SortBy } from "./bindings/SortBy";

/** What the quick menu, the filter panel and the triggers can do with the list of a view. */
export interface ListCtl {
  readonly base: Partial<GameQuery>;
  readonly filter: GameFilter;
  readonly sort: SortBy;
  readonly sorts: SortBy[];
  readonly count: number;
  setFilter(f: GameFilter): void;
  setSort(s: SortBy): void;
  /** Opens a game at random among those shown. */
  surprise(): void;
  /** Previous / next letter (sorted by name only). */
  jump(dir: -1 | 1): void;
  /** Sorts by name if needed; resolves with the letters present. */
  byName(): Promise<string[]>;
  jumpTo(letter: string): Promise<void>;
}

const lists = new WeakMap<Element, ListCtl>();

export const registerList = (view: Element, c: ListCtl): void => void lists.set(view, c);
export const unregisterList = (view: Element): void => void lists.delete(view);
export const listOf = (view: Element | null): ListCtl | null => (view ? (lists.get(view) ?? null) : null);
```

Dans `ui/src/lib/glyphs.ts` : `Action` devient `"accept" | "back" | "favorite" | "sound" | "tabs" | "menu" | "select" | "letters"` et chaque ligne de `LABELS` gagne trois entrées :

```ts
  xbox: { accept: "A", back: "B", favorite: "Y", sound: "X", tabs: "LB RB", menu: "☰", select: "⧉", letters: "LT RT" },
  playstation: { accept: "✕", back: "○", favorite: "△", sound: "□", tabs: "L1 R1", menu: "Options", select: "Share", letters: "L2 R2" },
  nintendo: { accept: "A", back: "B", favorite: "X", sound: "Y", tabs: "L R", menu: "+", select: "−", letters: "ZL ZR" },
  generic: { accept: "A", back: "B", favorite: "Y", sound: "X", tabs: "LB RB", menu: "Start", select: "Select", letters: "LT RT" },
  keyboard: { accept: "⏎", back: "Esc", favorite: "F", sound: "M", tabs: "Tab", menu: "F10", select: "R", letters: "PgUp PgDn" },
```

- [ ] **Step 4: Appels au cœur**

Dans `ui/src/lib/api.ts`, imports :

```ts
import type { GameFilter } from "./bindings/GameFilter";
import type { GenreCount } from "./bindings/GenreCount";
import type { ModeChange } from "./bindings/ModeChange";
import type { ModeView } from "./bindings/ModeView";
import type { Screensaver } from "./bindings/Screensaver";
import type { SortBy } from "./bindings/SortBy";
```

Remplacer `collections: () => …` par la première ligne ci-dessous et ajouter les autres dans `api` :

```ts
  collections: (includeHidden = false) => invoke<CollectionRow[]>("collections", { includeHidden }),
  genres: (query: Partial<GameQuery>) => invoke<GenreCount[]>("genres", { query }),
  createCollection: (name: string) => invoke<number>("create_collection", { name }),
  renameCollection: (id: number, name: string) => invoke<void>("rename_collection", { id, name }),
  deleteCollection: (id: number) => invoke<void>("delete_collection", { id }),
  setInCollection: (collection: number, game: number, on: boolean) =>
    invoke<void>("set_in_collection", { collection, game, on }),
  moveCollection: (id: number, delta: number) => invoke<void>("move_collection", { id, delta }),
  setCollectionGroup: (id: number, group: string | null) => invoke<void>("set_collection_group", { id, group }),
  setCollectionHidden: (id: number, hidden: boolean) => invoke<void>("set_collection_hidden", { id, hidden }),
  collectionGroups: () => invoke<string[]>("collection_groups"),
  saveFilter: (name: string, filter: GameFilter, sort: SortBy) => invoke<number>("save_filter", { name, filter, sort }),
  modeState: () => invoke<ModeView>("mode_state"),
  setMode: (mode: string, code: string[] | null) => invoke<ModeChange>("set_mode", { mode, code }),
  setCode: (code: string[]) => invoke<void>("set_code", { code }),
  screensaver: () => invoke<Screensaver>("screensaver"),
  screensaverEvent: (start: boolean) => invoke<void>("screensaver_event", { start }),
```

- [ ] **Step 5: Textes**

Ajouter à `ui/src/lib/i18n/fr.json` (les clés déjà ajoutées par le jalon 2, comme `common.cancel`, restent telles quelles) :

```json
  "collection.auto.all": "Tous les jeux",
  "collection.auto.favorites": "Favoris",
  "collection.auto.recent": "Derniers joués",
  "collection.auto.multiplayer": "Multijoueur",
  "collection.new": "Nouvelle collection…",
  "collection.new.title": "Nom de la nouvelle collection",
  "collection.add.title": "Collections de {name}",
  "collection.rename.title": "Nouveau nom de « {name} »",
  "collection.delete.confirm": "Supprimer « {name} » ? Les jeux restent dans la bibliothèque.",
  "collection.delete.yes": "Supprimer",
  "collection.group.title": "Groupe de « {name} »",
  "collection.group.none": "Aucun groupe",
  "collection.group.new": "Nouveau groupe…",
  "collection.group.new.title": "Nom du groupe",
  "toast.col.added": "{name} ajouté à {col}",
  "toast.col.removed": "{name} retiré de {col}",
  "toast.col.renamed": "Collection renommée : {name}",
  "toast.col.deleted": "Collection « {name} » supprimée",
  "toast.col.hidden": "« {name} » masquée",
  "toast.col.shown": "« {name} » affichée",
  "error.name_invalid": "Nom refusé : de 1 à 60 caractères, sans \\ / : * ? \" < > | ni virgule",
  "error.name_taken": "Ce nom est déjà pris",
  "error.not_editable": "Cette collection ne se modifie pas",
  "error.not_found": "Cette collection n'existe plus",
  "error.mode_locked": "Impossible en mode Kiosque ou Enfant",
  "error.code_invalid": "Code invalide",
  "filter.custom": "Filtre perso",
  "filter.more": "Filtrer…",
  "filter.title": "Filtrer et trier",
  "filter.sort": "Tri",
  "filter.genres": "Genres",
  "filter.players": "Joueurs",
  "filter.rating": "Note",
  "filter.systems": "Consoles",
  "filter.other": "Autres",
  "filter.any": "Tous",
  "filter.players_min": "{n} joueurs et plus",
  "filter.rating_min": "★ {n} et plus",
  "filter.text": "Recherche : {text}",
  "filter.text.none": "Rechercher dans la liste…",
  "filter.text.title": "Rechercher dans la liste",
  "filter.clear": "Tout effacer",
  "filter.save": "Enregistrer en filtre perso…",
  "filter.save.title": "Nom du filtre",
  "filter.saved": "Filtre « {name} » ajouté aux collections",
  "filter.label": "Filtre : {desc}",
  "sort.label": "Tri : {sort}",
  "sort.name": "De A à Z",
  "sort.ratingDesc": "Mieux notés",
  "sort.releaseDesc": "Plus récents",
  "sort.lastPlayedDesc": "Derniers joués",
  "sort.playtimeDesc": "Temps de jeu",
  "sort.playCountDesc": "Plus lancés",
  "sort.addedDesc": "Derniers ajouts",
  "sort.position": "Ordre de la collection",
  "letters.need_name": "Trie de A à Z pour sauter de lettre en lettre",
  "surprise": "Surprends-moi",
  "hint.menu": "Options",
  "hint.letters": "Lettres",
  "hint.surprise": "Surprends-moi",
  "menu.title": "Options",
  "menu.surprise": "Surprends-moi",
  "menu.filter": "Filtrer et trier…",
  "menu.letter": "Aller à la lettre…",
  "menu.add_to_collection": "Ajouter à une collection…",
  "menu.remove_from_collection": "Retirer de « {name} »",
  "menu.emulator": "Changer d'émulateur…",
  "menu.rename": "Renommer…",
  "menu.delete": "Supprimer…",
  "menu.move_up": "Monter",
  "menu.move_down": "Descendre",
  "menu.group": "Groupe…",
  "menu.hide": "Masquer la collection",
  "menu.unhide": "Afficher la collection",
  "menu.show_hidden": "Afficher les collections masquées",
  "menu.hide_hidden": "Cacher les collections masquées",
  "menu.screensaver": "Écran de veille",
  "menu.mode": "Mode…",
  "menu.code.set": "Choisir le code…",
  "menu.code.change": "Changer le code…",
  "menu.quit": "Quitter GameUnite",
  "mode.title": "Mode",
  "mode.full": "Complet",
  "mode.kiosk": "Kiosque",
  "mode.kid": "Enfant",
  "mode.full.detail": "Tout est permis",
  "mode.kiosk.detail": "Jouer et parcourir, sans rien modifier",
  "mode.kid.detail": "Seulement les jeux adaptés aux enfants",
  "mode.now.full": "Mode Complet",
  "mode.now.kiosk": "Mode Kiosque activé",
  "mode.now.kid": "Mode Enfant activé",
  "mode.active.full": "Mode Complet",
  "mode.active.kiosk": "Mode Kiosque actif",
  "mode.active.kid": "Mode Enfant actif",
  "code.enter": "Saisis le code pour changer de mode",
  "code.help": "Le code est une suite de 4 boutons ou directions de la manette. Trois erreurs bloquent la saisie 30 secondes.",
  "code.wrong": "Code incorrect · essais restants : {n}",
  "code.locked": "Trop d'erreurs : réessaie dans {s} s",
  "code.new.eyebrow": "Nouveau code",
  "code.new": "Choisis un code de 4 boutons",
  "code.confirm": "Saisis-le une seconde fois",
  "code.mismatch": "Les deux codes diffèrent : rien n'a changé",
  "code.saved": "Code enregistré",
  "text.placeholder": "Tape un nom…",
  "kbd.shift": "Maj",
  "kbd.ok": "Valider",
  "common.cancel": "Annuler",
  "common.close": "Fermer",
  "saver.play": "Jouer · n'importe quel bouton pour revenir",
  "page.empty.filter": "Aucun jeu ne correspond au filtre."
```

et à `ui/src/lib/i18n/en.json` :

```json
  "collection.auto.all": "All games",
  "collection.auto.favorites": "Favorites",
  "collection.auto.recent": "Recently played",
  "collection.auto.multiplayer": "Multiplayer",
  "collection.new": "New collection…",
  "collection.new.title": "Name of the new collection",
  "collection.add.title": "Collections of {name}",
  "collection.rename.title": "New name for “{name}”",
  "collection.delete.confirm": "Delete “{name}”? The games stay in the library.",
  "collection.delete.yes": "Delete",
  "collection.group.title": "Group of “{name}”",
  "collection.group.none": "No group",
  "collection.group.new": "New group…",
  "collection.group.new.title": "Group name",
  "toast.col.added": "{name} added to {col}",
  "toast.col.removed": "{name} removed from {col}",
  "toast.col.renamed": "Collection renamed: {name}",
  "toast.col.deleted": "Collection “{name}” deleted",
  "toast.col.hidden": "“{name}” hidden",
  "toast.col.shown": "“{name}” shown",
  "error.name_invalid": "Name refused: 1 to 60 characters, without \\ / : * ? \" < > | or comma",
  "error.name_taken": "This name is already taken",
  "error.not_editable": "This collection cannot be changed",
  "error.not_found": "This collection no longer exists",
  "error.mode_locked": "Not available in Kiosk or Kid mode",
  "error.code_invalid": "Invalid code",
  "filter.custom": "Custom filter",
  "filter.more": "Filter…",
  "filter.title": "Filter and sort",
  "filter.sort": "Sort",
  "filter.genres": "Genres",
  "filter.players": "Players",
  "filter.rating": "Rating",
  "filter.systems": "Systems",
  "filter.other": "Other",
  "filter.any": "Any",
  "filter.players_min": "{n}+ players",
  "filter.rating_min": "★ {n}+",
  "filter.text": "Search: {text}",
  "filter.text.none": "Search in the list…",
  "filter.text.title": "Search in the list",
  "filter.clear": "Clear all",
  "filter.save": "Save as a custom filter…",
  "filter.save.title": "Filter name",
  "filter.saved": "Filter “{name}” added to collections",
  "filter.label": "Filter: {desc}",
  "sort.label": "Sort: {sort}",
  "sort.name": "A to Z",
  "sort.ratingDesc": "Best rated",
  "sort.releaseDesc": "Newest",
  "sort.lastPlayedDesc": "Last played",
  "sort.playtimeDesc": "Play time",
  "sort.playCountDesc": "Most launched",
  "sort.addedDesc": "Recently added",
  "sort.position": "Collection order",
  "letters.need_name": "Sort A to Z to jump from letter to letter",
  "surprise": "Surprise me",
  "hint.menu": "Options",
  "hint.letters": "Letters",
  "hint.surprise": "Surprise me",
  "menu.title": "Options",
  "menu.surprise": "Surprise me",
  "menu.filter": "Filter and sort…",
  "menu.letter": "Go to letter…",
  "menu.add_to_collection": "Add to a collection…",
  "menu.remove_from_collection": "Remove from “{name}”",
  "menu.emulator": "Change emulator…",
  "menu.rename": "Rename…",
  "menu.delete": "Delete…",
  "menu.move_up": "Move up",
  "menu.move_down": "Move down",
  "menu.group": "Group…",
  "menu.hide": "Hide the collection",
  "menu.unhide": "Show the collection",
  "menu.show_hidden": "Show hidden collections",
  "menu.hide_hidden": "Hide hidden collections",
  "menu.screensaver": "Screensaver",
  "menu.mode": "Mode…",
  "menu.code.set": "Set the code…",
  "menu.code.change": "Change the code…",
  "menu.quit": "Quit GameUnite",
  "mode.title": "Mode",
  "mode.full": "Full",
  "mode.kiosk": "Kiosk",
  "mode.kid": "Kid",
  "mode.full.detail": "Everything allowed",
  "mode.kiosk.detail": "Play and browse, change nothing",
  "mode.kid.detail": "Kid-friendly games only",
  "mode.now.full": "Full mode",
  "mode.now.kiosk": "Kiosk mode on",
  "mode.now.kid": "Kid mode on",
  "mode.active.full": "Full mode",
  "mode.active.kiosk": "Kiosk mode on",
  "mode.active.kid": "Kid mode on",
  "code.enter": "Enter the code to change mode",
  "code.help": "The code is 4 gamepad buttons or directions. Three mistakes block the entry for 30 seconds.",
  "code.wrong": "Wrong code · tries left: {n}",
  "code.locked": "Too many mistakes: try again in {s} s",
  "code.new.eyebrow": "New code",
  "code.new": "Choose a 4-button code",
  "code.confirm": "Enter it once more",
  "code.mismatch": "The two codes differ: nothing changed",
  "code.saved": "Code saved",
  "text.placeholder": "Type a name…",
  "kbd.shift": "Shift",
  "kbd.ok": "OK",
  "common.cancel": "Cancel",
  "common.close": "Close",
  "saver.play": "Play · any button to come back",
  "page.empty.filter": "No game matches the filter."
```

- [ ] **Step 6: Lancer les tests**

Run: `npm --prefix ui run check && npm --prefix ui test`
Expected: PASS (dont `i18n.test.ts` : mêmes clés et mêmes paramètres en français et en anglais).

- [ ] **Step 7: Commit**

```bash
npm --prefix ui run check && npm --prefix ui test
git add ui/src/lib
git commit -m "feat(ui): calls, texts and tested helpers for filters, letters, code, quick menu and screensaver"
```

---

### Task 12: Interface : fenêtres de saisie (texte, code) et clavier à l'écran

**Files:**
- Create: `ui/src/components/OnScreenKeyboard.svelte`, `ui/src/components/TextModal.svelte`, `ui/src/components/CodeModal.svelte`
- Modify: `ui/src/lib/ui.svelte.ts`, `ui/src/lib/focus/engine.ts`, `ui/src/components/ChoiceModal.svelte`, `ui/src/views/Search.svelte`, `ui/src/views/Game.svelte`, `ui/src/App.svelte`, `ui/src/styles/salon.css`

- [ ] **Step 1: État partagé**

Dans `ui/src/lib/ui.svelte.ts` :

1. Imports : `import type { GameSummary } from "./bindings/GameSummary";`, `import { listOf, type ListCtl } from "./listctl";`, `import type { Mode } from "./menu";`, et ajouter `emulatorOptions` à l'import de `./launch`.
2. `Modal` devient :

```ts
export type Modal =
  | {
      kind: "choice";
      title: string;
      options: ChoiceOption[];
      pick: (id: string) => void | Promise<void>;
      /** Option to focus when the dialog opens (a list redrawn after a toggle). */
      keep?: string;
    }
  | { kind: "launch_error"; view: LaunchErrorView }
  | { kind: "text"; title: string; ok: (value: string) => void | Promise<void> }
  | { kind: "filter"; ctl: ListCtl }
  | { kind: "code"; eyebrow: string; title: string; done: (code: string[]) => void | Promise<void> };
```

3. Champs de `Ui` (après ceux du jalon 2) :

```ts
  mode = $state<Mode>("full");
  /** Text typed in the text dialog. */
  text = $state("");
  /** Keys typed in the code dialog. */
  code = $state<string[]>([]);
  /** Collections changed (created, renamed, filled…): the views listing them reload. */
  collectionsVersion = $state(0);
  showHiddenCollections = $state(false);
  /** The focused list is sorted by name: LT / RT jump between letters. */
  letters = $state(false);
  saver = $state<{ video: boolean; games: GameSummary[]; i: number } | null>(null);
  saverDelayMin = 10;
  /** Set by App: gives the focus to an element. */
  focusEl: (el: HTMLElement) => void = () => {};
  /** Set by App: starts the screensaver now. */
  startSaver: () => void = () => {};
```

4. Méthodes :

```ts
  async askText(title: string, value: string, ok: (v: string) => void | Promise<void>): Promise<void> {
    this.text = value;
    await this.openModal({ kind: "text", title, ok });
  }

  async askCode(eyebrow: string, title: string, done: (code: string[]) => void | Promise<void>): Promise<void> {
    this.code = [];
    await this.openModal({ kind: "code", eyebrow, title, done });
  }

  /** A key of the code dialog; the fourth hands the code over. */
  async codeKey(k: string): Promise<void> {
    const m = this.modal;
    if (m?.kind !== "code" || this.code.length >= 4) return;
    this.code = [...this.code, k];
    if (this.code.length < 4) return;
    const code = this.code;
    await new Promise((r) => setTimeout(r, 150));
    await m.done(code);
  }

  /** Yes or no; B closes the dialog and nothing happens. */
  confirm(title: string, yes: string): Promise<boolean> {
    return new Promise((resolve) => {
      void this.openModal({
        kind: "choice",
        title,
        options: [
          { id: "no", label: t("common.cancel") },
          { id: "yes", label: yes },
        ],
        pick: async (id) => {
          await this.closeModal();
          resolve(id === "yes");
        },
      });
    });
  }

  /** A refusal code from the core (`name_taken`…) in words; any other error as it is. */
  errorText(e: unknown): string {
    const s = String(e);
    const text = t(`error.${s}`);
    return text === `error.${s}` ? s : text;
  }

  /** After a mode change: every view is built again from the home. */
  async resetViews(): Promise<void> {
    this.pages = [];
    this.visited = ["home"];
    this.tab = "home";
    this.libraryVersion++;
    this.collectionsVersion++;
    await tick();
    this.afterChange("tab", true);
  }

  /** In a list: a game shown at random; elsewhere: any game of the catalogue. */
  async surprise(view: Element | null): Promise<void> {
    const ctl = listOf(view);
    if (ctl) return ctl.surprise();
    try {
      const [g] = await api.listGames({ sort: "random", limit: 1 });
      if (g) await this.open({ kind: "game", id: g.id });
    } catch (e) {
      this.notify(String(e));
    }
  }

  /** Emulator of a game (game page, quick menu). */
  async pickEmulator(id: number, name: string, after?: () => void | Promise<void>): Promise<void> {
    const choice = await api.emulatorChoice(id).catch(() => null);
    if (!choice) return;
    await this.openModal({
      kind: "choice",
      title: t("choice.emulator.title", { name }),
      options: emulatorOptions(choice),
      pick: async (label) => {
        try {
          await api.setGameEmulator(id, label || null);
          await after?.();
        } catch (e) {
          this.notify(this.errorText(e));
        }
        await this.closeModal();
      },
    });
  }
```

Dans `ui/src/views/Game.svelte`, `pickEmulator` (jalon 2) délègue :

```ts
  async function pickEmulator() {
    if (!g) return;
    const gid = g.id;
    await ui.pickEmulator(gid, g.name, async () => {
      choice = await api.emulatorChoice(gid);
    });
  }
```

- [ ] **Step 2: Composants**

`ui/src/components/OnScreenKeyboard.svelte` :

```svelte
<script lang="ts">
  import { t } from "../lib/i18n";

  let {
    value,
    onchange,
    max = 40,
    shift = false,
    ok,
  }: { value: string; onchange: (v: string) => void; max?: number; shift?: boolean; ok?: () => void } = $props();

  const KEYS = [..."abcdefghijklmnopqrstuvwxyz0123456789"];
  let upper = $state(false);

  function type(k: string) {
    if (k === "⌫") onchange(value.slice(0, -1));
    else if (k === "clear") onchange("");
    else if (k === "shift") upper = !upper;
    else {
      onchange((value + (upper ? k.toUpperCase() : k)).slice(0, max));
      upper = false;
    }
  }

  const label = (k: string) => (shift && !upper ? k : k.toUpperCase());
</script>

<div class="kbd">
  {#each KEYS as k (k)}
    <button class="fx key" data-key={k} tabindex="-1" onclick={() => type(k)}>{label(k)}</button>
  {/each}
  <button class="fx key w4" data-key=" " tabindex="-1" onclick={() => type(" ")}>{t("search.space")}</button>
  <button class="fx key w3" data-key="⌫" tabindex="-1" onclick={() => type("⌫")}>{t("search.delete")}</button>
  <button class="fx key w3" data-key="clear" tabindex="-1" onclick={() => type("clear")}>{t("search.clear")}</button>
  {#if shift}
    <button class="fx key w3" class:on={upper} data-key="shift" tabindex="-1" onclick={() => type("shift")}>⇧ {t("kbd.shift")}</button>
  {/if}
  {#if ok}
    <button class="fx key w3 ok" tabindex="-1" onclick={ok}>{t("kbd.ok")}</button>
  {/if}
</div>
```

Dans `ui/src/views/Search.svelte` : supprimer `KEYS` et `type()`, importer `OnScreenKeyboard` et remplacer tout le bloc `<div class="kbd">…</div>` par :

```svelte
    <OnScreenKeyboard value={ui.query} onchange={(v) => (ui.query = v)} />
```

`ui/src/components/TextModal.svelte` :

```svelte
<script lang="ts">
  import { t } from "../lib/i18n";
  import { ui, type Modal } from "../lib/ui.svelte";
  import OnScreenKeyboard from "./OnScreenKeyboard.svelte";

  let { m }: { m: Extract<Modal, { kind: "text" }> } = $props();
  let busy = false;

  async function ok() {
    if (busy || !ui.text.trim()) return;
    busy = true;
    try {
      await m.ok(ui.text.trim());
    } finally {
      busy = false;
    }
  }
</script>

<div class="panel text-modal" role="dialog" aria-label={m.title}>
  <h2>{m.title}</h2>
  <div class="query">
    {#if ui.text}{ui.text}{:else}<span class="ph">{t("text.placeholder")}</span>{/if}<span class="caret"></span>
  </div>
  <OnScreenKeyboard value={ui.text} onchange={(v) => (ui.text = v)} max={60} shift {ok} />
</div>
```

`ui/src/components/CodeModal.svelte` :

```svelte
<script lang="ts">
  import { codeGlyph, type CodeKey } from "../lib/code";
  import { t } from "../lib/i18n";
  import { ui, type Modal } from "../lib/ui.svelte";

  let { m }: { m: Extract<Modal, { kind: "code" }> } = $props();
  const kind = $derived(ui.pad?.kind ?? "keyboard");
</script>

<div class="panel code-modal" role="dialog" aria-label={m.title}>
  <div class="eyebrow soft">{m.eyebrow}</div>
  <h2>{m.title}</h2>
  <div class="slots">
    {#each [0, 1, 2, 3] as i (i)}
      <span class="slot" class:on={i < ui.code.length}>
        {#if i < ui.code.length}{codeGlyph(ui.code[i] as CodeKey, kind, ui.confirmEast)}{/if}
      </span>
    {/each}
  </div>
  <p>{t("code.help")}</p>
  <!-- Every gamepad button is a code key; B (or Escape) cancels, the mouse can click here. -->
  <button class="chipb" tabindex="-1" onclick={() => ui.closeModal()}>{t("common.cancel")}</button>
</div>
```

Dans `ui/src/components/ChoiceModal.svelte`, le bouton d'une option porte son identifiant : ajouter `data-opt={o.id}` à `<button class="fx opt" …>`.

Dans `ui/src/lib/focus/engine.ts`, au début de `reveal(el)` : une fenêtre (lettres, panneau de filtres) peut dépasser l'écran et défile elle-même :

```ts
    if (el.closest("#modal")) {
      el.scrollIntoView?.({ block: "nearest" });
      return;
    }
```

- [ ] **Step 3: Brancher dans `App.svelte`**

Dans `ui/src/App.svelte` :

1. Imports : `import TextModal from "./components/TextModal.svelte";`, `import CodeModal from "./components/CodeModal.svelte";`, `import { codeKeyOf, isCodeKey } from "./lib/code";`.
2. Après la définition de `engine` : `ui.focusEl = (el) => engine.set(el);`.
3. Dans `ui.afterChange`, la branche `"modal"` devient (le focus d'avant n'est noté que s'il est hors d'une fenêtre : une fenêtre qui en remplace une autre ne l'écrase pas) :

```ts
    if (what === "modal") {
      if (!engine.cur?.closest("#modal")) beforeModal = engine.cur;
      const m = ui.modal;
      const keep =
        m?.kind === "choice" && m.keep !== undefined
          ? document.querySelector<HTMLElement>(`#modal [data-opt="${CSS.escape(m.keep)}"]`)
          : null;
      if (keep) engine.set(keep);
      else engine.focusFirst();
      return;
    }
```

4. Dans `handleNav`, juste après `ui.firstGesture();` (avant la ligne du jalon 2 qui ignore les commandes pendant une fenêtre) :

```ts
    if (ui.modal?.kind === "code") {
      if (n === "back") void ui.closeModal();
      else if (isCodeKey(n)) void ui.codeKey(n);
      return;
    }
```

5. Dans `onKey`, juste après `ui.firstGesture();` (avant le bloc `if (ui.modal) { … }` du jalon 2) :

```ts
    if (ui.modal?.kind === "code") {
      e.preventDefault();
      if (e.key === "Escape" || e.key === "Backspace") void ui.closeModal();
      else {
        const k = codeKeyOf(e.key, e.shiftKey);
        if (k) void ui.codeKey(k);
      }
      return;
    }
    if (ui.modal?.kind === "text" && !DIRS[e.key] && e.key !== "Enter" && e.key !== "Escape") {
      e.preventDefault();
      if (e.key === "Backspace") ui.text = ui.text.slice(0, -1);
      else if (e.key.length === 1) ui.text = (ui.text + e.key).slice(0, 60);
      return;
    }
```

6. Dans le balisage de `#modal`, ajouter après la branche `choice` (et celle de `launch_error`) :

```svelte
    {:else if m.kind === "text"}<TextModal {m} />
    {:else if m.kind === "code"}<CodeModal {m} />
```

(adapter la forme `{#if …}{:else if …}{/if}` du bloc existant.)

7. Ajouter à la fin de `ui/src/styles/salon.css` :

```css
/* Milestone 3: text and code dialogs */
.panel .eyebrow.soft { color: var(--fg-dim); }
.text-modal { width: min(940px, 100%); }
.key.on { background: var(--glass-hi); }
.key.ok { background: var(--glass-hi); }
.code-modal { align-items: center; text-align: center; }
.code-modal .slots { display: flex; gap: 14px; }
.code-modal .slot { width: 64px; height: 64px; border-radius: 14px; display: grid; place-items: center; background: var(--glass-hi); font-family: var(--display); font-weight: 800; font-size: 24px; }
.code-modal .slot.on { background: var(--fg); color: var(--ink); }
```

- [ ] **Step 4: Vérifier**

Run: `npm --prefix ui run check && npm --prefix ui test`
Expected: PASS. À la main (`npm --prefix ui run tauri dev` ou la commande de lancement du jalon 1b) : la recherche fonctionne comme avant (clavier à l'écran inchangé).

- [ ] **Step 5: Commit**

```bash
git add ui/src
git commit -m "feat(ui): text and code dialogs, shared on-screen keyboard, emulator picker in the shared state"
```

---

### Task 13: Interface : listes filtrées par le cœur, tris, saut par lettre, Surprends-moi, panneau de filtres

**Files:**
- Create: `ui/src/components/LetterJump.svelte`, `ui/src/components/FilterModal.svelte`
- Modify: `ui/src/components/ListPage.svelte` (réécrit), `ui/src/views/SystemPage.svelte`, `ui/src/views/CollectionPage.svelte`, `ui/src/views/Favorites.svelte`, `ui/src/components/Hints.svelte`, `ui/src/App.svelte`, `ui/src/styles/salon.css`

- [ ] **Step 1: Réglette et lettre**

`ui/src/components/LetterJump.svelte` :

```svelte
<script lang="ts">
  import type { Mark } from "../lib/letters";

  let { marks, current, big }: { marks: Mark[]; current: string | null; big: string | null } = $props();
</script>

{#if marks.length > 1}
  <div class="ruler" aria-hidden="true">
    {#each marks as m (m.letter)}<span class:on={m.letter === current}>{m.letter}</span>{/each}
  </div>
{/if}
{#if big}
  {#key big}<div class="bigletter" aria-live="polite">{big}</div>{/key}
{/if}
```

- [ ] **Step 2: Réécrire `ListPage.svelte`**

Remplacer tout `ui/src/components/ListPage.svelte` par :

```svelte
<script lang="ts">
  import { tick, untrack, type Snippet } from "svelte";
  import { api } from "../lib/api";
  import type { GameFilter } from "../lib/bindings/GameFilter";
  import type { GameQuery } from "../lib/bindings/GameQuery";
  import type { GameSummary } from "../lib/bindings/GameSummary";
  import type { SortBy } from "../lib/bindings/SortBy";
  import {
    describeFilter,
    emptyFilter,
    mergeQuery,
    nextSort,
    PRESETS,
    presetOf,
    sortLabel,
    withPreset,
  } from "../lib/filters";
  import { plural, t } from "../lib/i18n";
  import { jumpFrom, letterMarks, markAt } from "../lib/letters";
  import { registerList, unregisterList, type ListCtl } from "../lib/listctl";
  import { art } from "../lib/media";
  import { ui } from "../lib/ui.svelte";
  import LetterJump from "./LetterJump.svelte";
  import Poster from "./Poster.svelte";

  let {
    base,
    sorts,
    defaultSort,
    bySystem = false,
    head,
  }: {
    /** What the page is: a system, a collection, the favorites. */
    base: Partial<GameQuery>;
    sorts: SortBy[];
    defaultSort: SortBy;
    /** Favorites: one chip per system instead of the filter presets. */
    bySystem?: boolean;
    /** `(games shown, games of the page)` */
    head: Snippet<[GameSummary[], number]>;
  } = $props();

  const CHUNK = 120;
  const MAX = 10000;
  let list = $state<GameSummary[]>([]);
  let status = $state<"loading" | "ready" | "failed">("loading");
  let filter = $state<GameFilter>(emptyFilter());
  let sort = $state<SortBy>(untrack(() => defaultSort));
  let shown = $state(CHUNK);
  let counts = $state<Record<string, number>>({});
  let systemChips = $state<{ id: string; name: string; n: number }[]>([]);
  let root = $state<HTMLElement>();
  let focusIndex = $state(0);
  let big = $state<string | null>(null);
  let bigTimer: ReturnType<typeof setTimeout> | undefined;
  let loading: Promise<void> = Promise.resolve();

  const presets = $derived(bySystem ? PRESETS.slice(0, 1) : PRESETS);
  const preset = $derived(presetOf(filter));
  const custom = $derived(preset === null);
  const marks = $derived(sort === "name" ? letterMarks(list.map((g) => g.name)) : []);
  const current = $derived(markAt(marks, focusIndex)?.letter ?? null);
  const sysNames = $derived(new Map(list.map((g) => [g.systemId, g.systemName] as const)));
  const total = $derived(counts.all ?? list.length);

  let seq = 0;
  async function fetchList(): Promise<void> {
    const q = {
      ...mergeQuery($state.snapshot(base) as Partial<GameQuery>, $state.snapshot(filter) as GameFilter),
      sort,
      limit: MAX,
    };
    const mine = ++seq;
    status = "loading";
    try {
      const r = await api.listGames(q);
      if (mine !== seq) return;
      list = r;
      shown = CHUNK;
      status = "ready";
    } catch {
      if (mine === seq) status = "failed";
    }
    await tick();
    ui.focusFirstIfNone();
  }

  async function fetchCounts(): Promise<void> {
    const b = $state.snapshot(base) as Partial<GameQuery>;
    const entries = await Promise.all(
      presets.map(
        async (p) => [p.id, await api.countGames(mergeQuery(b, withPreset(p.filter))).catch(() => 0)] as const,
      ),
    );
    counts = Object.fromEntries(entries);
    if (!bySystem) return;
    const all = await api.listGames({ ...b, limit: MAX }).catch(() => [] as GameSummary[]);
    const m = new Map<string, { name: string; n: number }>();
    for (const g of all) m.set(g.systemId, { name: g.systemName, n: (m.get(g.systemId)?.n ?? 0) + 1 });
    systemChips = [...m].sort((a, b) => b[1].n - a[1].n).map(([id, c]) => ({ id, ...c }));
  }

  // A collection page also follows collection edits (a game removed from it…).
  $effect(() => {
    void [base, filter, sort, ui.libraryVersion, base.collection !== undefined ? ui.collectionsVersion : 0];
    untrack(() => (loading = fetchList()));
  });
  $effect(() => {
    void [base, ui.libraryVersion, base.collection !== undefined ? ui.collectionsVersion : 0];
    untrack(() => void fetchCounts());
  });

  function setFilter(f: GameFilter): void {
    filter = f;
  }

  function setSort(s: SortBy): void {
    sort = s;
  }

  function surprise(): void {
    if (!list.length) return;
    const g = list[Math.floor(Math.random() * list.length)];
    void ui.open({ kind: "game", id: g.id });
  }

  function flash(letter: string): void {
    big = letter;
    clearTimeout(bigTimer);
    bigTimer = setTimeout(() => (big = null), 800);
  }

  async function goTo(index: number): Promise<void> {
    shown = Math.max(shown, (Math.floor(index / CHUNK) + 1) * CHUNK);
    await tick();
    const el = root?.querySelector<HTMLElement>(`.grid [data-i="${index}"]`);
    if (el) ui.focusEl(el);
    const m = markAt(marks, index);
    if (m) flash(m.letter);
  }

  function jump(dir: -1 | 1): void {
    if (sort !== "name") {
      ui.notify(t("letters.need_name"));
      return;
    }
    const target = jumpFrom(marks, focusIndex, dir);
    if (target !== null) void goTo(target);
  }

  async function byName(): Promise<string[]> {
    if (sort !== "name") {
      sort = "name";
      await tick();
      await loading;
    }
    return marks.map((m) => m.letter);
  }

  async function jumpTo(letter: string): Promise<void> {
    await byName();
    const m = marks.find((x) => x.letter === letter);
    if (m) await goTo(m.index);
  }

  const ctl: ListCtl = {
    get base() {
      return base;
    },
    get filter() {
      return filter;
    },
    get sort() {
      return sort;
    },
    get sorts() {
      return sorts;
    },
    get count() {
      return list.length;
    },
    setFilter,
    setSort,
    surprise,
    jump,
    byName,
    jumpTo,
  };

  const openFilters = () => void ui.openModal({ kind: "filter", ctl });

  $effect(() => {
    const view = root?.closest(".view");
    if (!view) return;
    registerList(view, ctl);
    return () => unregisterList(view);
  });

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
      ui.letters = sort === "name";
      if (d.i) {
        focusIndex = Number(d.i);
        if (focusIndex > shown - 30) more();
      }
      if (d.g) {
        const g = list.find((x) => x.id === Number(d.g));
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
    <header class="p-head">
      {@render head(list, total)}
      <div class="meta">
        <span>{t("sort.label", { sort: sortLabel(sort) })}</span>
        {#if custom}<span class="dot">{t("filter.label", { desc: describeFilter(filter, (id) => sysNames.get(id) ?? id) })}</span>{/if}
        {#if preset !== "all" && status === "ready"}<span class="dot">{plural("meta.games", list.length)}</span>{/if}
      </div>
    </header>
    <div class="chips">
      {#each presets as p (p.id)}
        {#if p.id === "all" || (counts[p.id] ?? 0) > 0}
          <button class="fx chipb" class:on={preset === p.id} tabindex="-1" onclick={() => setFilter(withPreset(p.filter))}>
            {t(p.label)} <small>{counts[p.id] ?? ""}</small>
          </button>
        {/if}
      {/each}
      {#each systemChips as s (s.id)}
        <button class="fx chipb" class:on={preset === `sys:${s.id}`} tabindex="-1" onclick={() => setFilter(withPreset({ systems: [s.id] }))}>
          {s.name} <small>{s.n}</small>
        </button>
      {/each}
      {#if custom}
        <button class="fx chipb on" tabindex="-1" onclick={openFilters}>{t("filter.custom")} <small>{list.length}</small></button>
      {/if}
      <button class="fx chipb" tabindex="-1" onclick={() => setSort(nextSort(sorts, sort))}>{t("sort.label", { sort: sortLabel(sort) })}</button>
      <button class="fx chipb" tabindex="-1" onclick={openFilters}>{t("filter.more")}</button>
      <button class="fx chipb" tabindex="-1" onclick={surprise}>⚄ {t("surprise")}</button>
    </div>
    {#if status === "failed"}
      <div class="empty">
        {t("error.load")}
        <button class="fx chipb" tabindex="-1" onclick={() => (loading = fetchList())}>{t("error.retry")}</button>
      </div>
    {:else if status === "ready" && list.length}
      <div class="grid posters">
        {#each list.slice(0, shown) as g, i (g.id)}<Poster {g} index={i} />{/each}
      </div>
    {:else if status === "ready"}
      <div class="empty">
        {t(custom ? "page.empty.filter" : "page.empty")}
        {#if custom}<button class="fx chipb" tabindex="-1" onclick={() => setFilter(emptyFilter())}>{t("filter.clear")}</button>{/if}
      </div>
    {/if}
  </div>
  <LetterJump {marks} {current} {big} />
</div>
```

- [ ] **Step 3: Pages**

`ui/src/views/SystemPage.svelte` : ajouter `import { SORTS } from "../lib/filters";`, supprimer `const load = …` et remplacer le bloc `<ListPage {load}>…</ListPage>` par :

```svelte
<ListPage base={{ system: id }} sorts={SORTS} defaultSort="name">
  {#snippet head(_list, total)}
    <h1>{sys?.name ?? id}</h1>
    <div class="meta">
      {#if sys?.manufacturer}<span>{sys.manufacturer}</span>{/if}
      {#if sys?.year}<span class="dot">{sys.year}</span>{/if}
      <span class="dot">{gamesCount(total)}</span>
    </div>
  {/snippet}
</ListPage>
```

`ui/src/views/CollectionPage.svelte` : remplacer tout le fichier par :

```svelte
<script lang="ts">
  import { api } from "../lib/api";
  import type { CollectionRow } from "../lib/bindings/CollectionRow";
  import { collectionName } from "../lib/collections";
  import { SORTS } from "../lib/filters";
  import { gamesCount } from "../lib/format";
  import { plural } from "../lib/i18n";
  import { mediaUrl } from "../lib/media";
  import { ui } from "../lib/ui.svelte";
  import ListPage from "../components/ListPage.svelte";

  let { id }: { id: number } = $props();
  let col = $state<CollectionRow | null>(null);

  $effect(() => {
    const want = id;
    void ui.collectionsVersion;
    void api.collections(true).then((list) => {
      col = list.find((c) => c.id === want) ?? null;
      if (col && col.artGame !== null) ui.backdrop = { url: mediaUrl(col.artGame, "art", "backdrop"), soft: false };
    });
  });
</script>

<ListPage base={{ collection: id }} sorts={["position", ...SORTS]} defaultSort="position">
  {#snippet head(list, total)}
    <h1>{col ? collectionName(col) : ""}</h1>
    <div class="meta">
      <span>{gamesCount(total)}</span>
      <span class="dot">{plural("meta.systems", new Set(list.map((g) => g.systemId)).size)}</span>
    </div>
  {/snippet}
</ListPage>
```

`ui/src/views/Favorites.svelte` : remplacer tout le fichier par :

```svelte
<script lang="ts">
  import { SORTS } from "../lib/filters";
  import { gamesCount } from "../lib/format";
  import { t } from "../lib/i18n";
  import ListPage from "../components/ListPage.svelte";
</script>

<ListPage base={{ favoritesOnly: true }} sorts={SORTS} defaultSort="name" bySystem>
  {#snippet head(_list, total)}
    <h1>{t("page.favorites")}</h1>
    <div class="meta"><span>{gamesCount(total)}</span></div>
  {/snippet}
</ListPage>
```

- [ ] **Step 4: Panneau de filtres**

`ui/src/components/FilterModal.svelte` :

```svelte
<script lang="ts">
  import { api } from "../lib/api";
  import type { GameFilter } from "../lib/bindings/GameFilter";
  import type { GenreCount } from "../lib/bindings/GenreCount";
  import type { SystemRow } from "../lib/bindings/SystemRow";
  import { emptyFilter, mergeQuery, PLAYERS, RATINGS, sortLabel, stars } from "../lib/filters";
  import { plural, t } from "../lib/i18n";
  import { ui, type Modal } from "../lib/ui.svelte";

  let { m }: { m: Extract<Modal, { kind: "filter" }> } = $props();
  const ctl = $derived(m.ctl);
  let genres = $state<GenreCount[]>([]);
  let systems = $state<SystemRow[]>([]);
  let count = $state<number | null>(null);

  const f = $derived(ctl.filter);
  const snap = (): GameFilter => $state.snapshot(ctl.filter) as GameFilter;

  $effect(() => {
    const b = $state.snapshot(ctl.base);
    void api.genres(b).then((g) => (genres = g.slice(0, 24))).catch(() => (genres = []));
    if (!b.system) void api.systems().then((s) => (systems = s.filter((x) => x.gameCount > 0))).catch(() => (systems = []));
  });

  $effect(() => {
    const q = mergeQuery($state.snapshot(ctl.base), $state.snapshot(f) as GameFilter);
    void api.countGames(q).then((n) => (count = n)).catch(() => (count = null));
  });

  const set = (patch: Partial<GameFilter>) => ctl.setFilter({ ...snap(), ...patch });
  const toggle = (list: string[], v: string) => (list.includes(v) ? list.filter((x) => x !== v) : [...list, v]);

  async function editText() {
    const c = ctl;
    await ui.askText(t("filter.text.title"), f.text ?? "", async (v) => {
      c.setFilter({ ...($state.snapshot(c.filter) as GameFilter), text: v || null });
      await ui.openModal({ kind: "filter", ctl: c });
    });
  }

  async function save() {
    const filter = snap();
    const sort = ctl.sort;
    await ui.askText(t("filter.save.title"), "", async (name) => {
      try {
        await api.saveFilter(name, filter, sort);
        ui.collectionsVersion++;
        ui.notify(t("filter.saved", { name }));
        await ui.closeModal();
      } catch (e) {
        ui.notify(ui.errorText(e));
      }
    });
  }
</script>

<div class="panel filter-modal" role="dialog" aria-label={t("filter.title")}>
  <h2>{t("filter.title")}</h2>
  <p>{count === null ? "" : plural("meta.games", count)}</p>

  <section>
    <h3>{t("filter.sort")}</h3>
    <div class="chips">
      {#each ctl.sorts as s (s)}
        <button class="fx chipb" class:on={ctl.sort === s} tabindex="-1" onclick={() => ctl.setSort(s)}>{sortLabel(s)}</button>
      {/each}
    </div>
  </section>

  {#if genres.length}
    <section>
      <h3>{t("filter.genres")}</h3>
      <div class="chips">
        {#each genres as g (g.name)}
          <button class="fx chipb" class:on={f.genres.includes(g.name)} tabindex="-1" onclick={() => set({ genres: toggle(f.genres, g.name) })}>
            {g.name} <small>{g.count}</small>
          </button>
        {/each}
      </div>
    </section>
  {/if}

  <section>
    <h3>{t("filter.players")}</h3>
    <div class="chips">
      {#each PLAYERS as p (p)}
        <button class="fx chipb" class:on={f.minPlayers === p} tabindex="-1" onclick={() => set({ minPlayers: p })}>
          {p === null ? t("filter.any") : t("filter.players_min", { n: p })}
        </button>
      {/each}
    </div>
  </section>

  <section>
    <h3>{t("filter.rating")}</h3>
    <div class="chips">
      {#each RATINGS as r (r)}
        <button class="fx chipb" class:on={f.minRating === r} tabindex="-1" onclick={() => set({ minRating: r })}>
          {r === null ? t("filter.any") : t("filter.rating_min", { n: stars(r) })}
        </button>
      {/each}
    </div>
  </section>

  {#if systems.length}
    <section>
      <h3>{t("filter.systems")}</h3>
      <div class="chips">
        {#each systems as s (s.id)}
          <button class="fx chipb" class:on={f.systems.includes(s.id)} tabindex="-1" onclick={() => set({ systems: toggle(f.systems, s.id) })}>{s.name}</button>
        {/each}
      </div>
    </section>
  {/if}

  <section>
    <h3>{t("filter.other")}</h3>
    <div class="chips">
      <button class="fx chipb" class:on={f.favoritesOnly} tabindex="-1" onclick={() => set({ favoritesOnly: !f.favoritesOnly })}>{t("filter.favorites")}</button>
      <button class="fx chipb" class:on={f.neverPlayed} tabindex="-1" onclick={() => set({ neverPlayed: !f.neverPlayed })}>{t("filter.never")}</button>
      <button class="fx chipb" class:on={!!f.text} tabindex="-1" onclick={editText}>
        {f.text ? t("filter.text", { text: f.text }) : t("filter.text.none")}
      </button>
    </div>
  </section>

  <div class="actions">
    <button class="fx chipb" tabindex="-1" onclick={() => ctl.setFilter(emptyFilter())}>{t("filter.clear")}</button>
    {#if ui.mode === "full"}<button class="fx chipb" tabindex="-1" onclick={save}>{t("filter.save")}</button>{/if}
    <button class="fx chipb" tabindex="-1" onclick={() => ui.closeModal()}>{t("common.close")}</button>
  </div>
</div>
```

- [ ] **Step 5: Gâchettes, Select et clavier dans `App.svelte`**

Dans `ui/src/App.svelte` :

1. Imports : `import FilterModal from "./components/FilterModal.svelte";`, `import { listOf } from "./lib/listctl";`.
2. Dans `onFocus` du moteur, avant `el.dispatchEvent(…)` : `ui.letters = false;` (une liste le remet à vrai dans son propre écouteur).
3. Dans `handleNav`, remplacer `default: break; // page_prev, page_next, menu, select: milestone 3` par :

```ts
      case "page_prev":
        listOf(activeView())?.jump(-1);
        break;
      case "page_next":
        listOf(activeView())?.jump(1);
        break;
      case "select":
        void ui.surprise(activeView());
        break;
      default:
        break; // menu: task 15
```

4. Dans `onKey`, avant la branche `else if (/^[a-z0-9]$/i.test(k) && ui.pages.length === 0)` (une lettre ouvre la recherche), ajouter :

```ts
    } else if (k === "PageUp" || k === "PageDown") {
      e.preventDefault();
      listOf(activeView())?.jump(k === "PageUp" ? -1 : 1);
    } else if (k.toLowerCase() === "r") {
      e.preventDefault();
      void ui.surprise(activeView());
```

(la branche `inSearch && k.length === 1` passe avant : dans la recherche, R s'écrit.)

5. Balisage de `#modal` : `{:else if m.kind === "filter"}<FilterModal {m} />`.

Dans `ui/src/components/Hints.svelte`, avant `if (!ui.pages.length) out.push([g("tabs"), …])` :

```ts
    if (!ui.modal) {
      if (ui.letters) out.push([g("letters"), t("hint.letters")]);
      out.push([g("select"), t("hint.surprise")]);
    }
```

Ajouter à la fin de `ui/src/styles/salon.css` :

```css
/* Milestone 3: lists, letters, filter panel */
.ruler { position: fixed; right: 18px; top: 22vh; bottom: 14vh; z-index: 5; display: flex; flex-direction: column; justify-content: space-between; font-size: 11px; font-weight: 600; color: var(--fg-faint); text-align: center; pointer-events: none; }
.ruler span.on { color: var(--ink); background: var(--fg); border-radius: 5px; padding: 1px 4px; }
.bigletter { position: fixed; left: 50%; top: 50%; z-index: 20; width: 160px; height: 160px; border-radius: 26px; display: grid; place-items: center; background: rgba(28,30,38,.92); font-family: var(--display); font-weight: 800; font-size: 96px; box-shadow: 0 30px 60px rgba(0,0,0,.6); pointer-events: none; animation: bigletter .8s ease forwards; }
@keyframes bigletter { 0% { opacity: 0; transform: translate(-50%, -50%) scale(.9); } 15%, 80% { opacity: 1; transform: translate(-50%, -50%) scale(1); } 100% { opacity: 0; transform: translate(-50%, -50%) scale(1); } }
.filter-modal { width: min(940px, 100%); }
.filter-modal section { display: flex; flex-direction: column; gap: 8px; }
.filter-modal h3 { margin: 0; font-size: 12px; font-weight: 600; letter-spacing: .08em; text-transform: uppercase; color: var(--fg-faint); }
@media (prefers-reduced-motion: reduce) { .bigletter { animation: none; transform: translate(-50%, -50%); } }
```

- [ ] **Step 6: Vérifier**

Run: `npm --prefix ui run check && npm --prefix ui test`
Expected: PASS. À la main : sur une page de console, les pastilles filtrent, « Tri : De A à Z » change de tri à chaque appui, LT / RT sautent de lettre en lettre (lettre en grand, réglette à droite), Select ouvre un jeu au hasard de la liste filtrée, « Filtrer… » ouvre le panneau, chaque choix filtre la liste en direct et le nombre de jeux se met à jour.

- [ ] **Step 7: Commit**

```bash
git add ui/src
git commit -m "feat(ui): lists filtered and sorted by the core, letter jumps, Surprise me, filter panel and saved filters"
```

---

### Task 14: Interface : modes Kiosque et Enfant

**Files:**
- Modify: `ui/src/lib/ui.svelte.ts`, `ui/src/main.ts`

- [ ] **Step 1: Changer de mode**

Dans `ui/src/lib/ui.svelte.ts`, import : `import type { ModeChange } from "./bindings/ModeChange";`. Méthodes de `Ui` :

```ts
  /** Mode picker (quick menu). */
  async changeMode(): Promise<void> {
    const modes: Mode[] = ["full", "kiosk", "kid"];
    await this.openModal({
      kind: "choice",
      title: t("mode.title"),
      options: modes.map((m) => ({ id: m, label: t(`mode.${m}`), detail: t(`mode.${m}.detail`), on: m === this.mode })),
      pick: (m) => this.applyMode(m as Mode, null),
    });
  }

  /** Asks the core; the code dialogs follow its answers. */
  async applyMode(mode: Mode, code: string[] | null): Promise<void> {
    let r: ModeChange;
    try {
      r = await api.setMode(mode, code);
    } catch (e) {
      this.notify(this.errorText(e));
      await this.closeModal();
      return;
    }
    switch (r.result) {
      case "ok":
        await this.closeModal();
        if (mode !== this.mode) {
          this.mode = mode;
          this.notify(t(`mode.now.${mode}`));
          await this.resetViews();
        }
        break;
      case "new_code":
        await this.chooseCode((c) => this.applyMode(mode, c));
        break;
      case "code_required":
        await this.askCode(t(`mode.active.${this.mode}`), t("code.enter"), (c) => this.applyMode(mode, c));
        break;
      case "wrong":
        await this.askCode(t("code.wrong", { n: r.left }), t("code.enter"), (c) => this.applyMode(mode, c));
        break;
      case "locked":
        await this.closeModal();
        this.notify(t("code.locked", { s: r.seconds }));
        break;
    }
  }

  /** A new code typed twice, then `done(code)`. */
  async chooseCode(done: (code: string[]) => void | Promise<void>): Promise<void> {
    await this.askCode(t("code.new.eyebrow"), t("code.new"), async (first) => {
      await this.askCode(t("code.new.eyebrow"), t("code.confirm"), async (second) => {
        if (first.join() === second.join()) {
          await done(first);
        } else {
          this.notify(t("code.mismatch"));
          await this.closeModal();
        }
      });
    });
  }

  /** "Change the code…" (Full mode). */
  async newCode(): Promise<void> {
    await this.chooseCode(async (code) => {
      try {
        await api.setCode(code);
        this.notify(t("code.saved"));
      } catch (e) {
        this.notify(this.errorText(e));
      }
      await this.closeModal();
    });
  }
```

- [ ] **Step 2: Réglages de l'interface au démarrage**

Dans `ui/src/main.ts`, après les réglages du jalon 2 :

```ts
  ui.mode = (settings?.mode as typeof ui.mode | undefined) ?? "full";
  ui.saverDelayMin = settings?.screensaverDelayMin ?? 10;
```

- [ ] **Step 3: Vérifier**

Run: `npm --prefix ui run check && npm --prefix ui test`
Expected: PASS. (Le menu rapide qui ouvre `changeMode` arrive à la tâche 15.)

- [ ] **Step 4: Commit**

```bash
git add ui/src
git commit -m "feat(ui): Kiosk and Kid modes with the code dialogs"
```

---
### Task 15: Interface : menu rapide

**Files:**
- Create: `ui/src/lib/quickmenu.ts`
- Modify: `ui/src/App.svelte`, `ui/src/components/Hints.svelte`

- [ ] **Step 1: Actions du menu**

`ui/src/lib/quickmenu.ts` :

```ts
import { getCurrentWindow } from "@tauri-apps/api/window";
import { api } from "./api";
import type { CollectionRow } from "./bindings/CollectionRow";
import { collectionName } from "./collections";
import { sortLabel } from "./filters";
import { plural, t } from "./i18n";
import type { ChoiceOption } from "./launch";
import { listOf, type ListCtl } from "./listctl";
import { menuEntries, type MenuAction, type MenuCtx } from "./menu";
import { ui } from "./ui.svelte";

/** What has the focus when Menu is pressed. */
export type MenuTarget = {
  game?: { id: number; name: string };
  /** Collection tile with the focus. */
  colId?: number;
  view: HTMLElement | null;
};

export async function openQuickMenu(target: MenuTarget): Promise<void> {
  const ctl = listOf(target.view);
  const [cols, mode, gameDetail] = await Promise.all([
    api.collections(true).catch(() => [] as CollectionRow[]),
    api.modeState().catch(() => null),
    target.game ? api.game(target.game.id).catch(() => null) : Promise.resolve(null),
  ]);
  const top = ui.top;
  const pageCol = top?.kind === "collection" ? cols.find((c) => c.id === top.id) : undefined;
  const focusedCol = target.colId !== undefined ? cols.find((c) => c.id === target.colId) : undefined;
  const gameCols = gameDetail?.collections.map((c) => c.id) ?? [];
  const collection = focusedCol ?? (target.game ? undefined : pageCol);
  const ctx: MenuCtx = {
    mode: ui.mode,
    game: target.game ? { ...target.game, collections: gameCols.length } : undefined,
    inCollection:
      target.game && pageCol?.kind === "custom" && gameCols.includes(pageCol.id)
        ? { id: pageCol.id, name: pageCol.name }
        : undefined,
    collection: collection ? { id: collection.id, kind: collection.kind, hidden: collection.hidden } : undefined,
    list: ctl ? { sort: ctl.sort } : undefined,
    collectionsTab: ui.pages.length === 0 && ui.tab === "collections",
    showHidden: ui.showHiddenCollections,
    hasCode: mode?.hasCode ?? false,
  };
  const title = target.game?.name ?? (collection ? collectionName(collection) : t("menu.title"));
  const options: ChoiceOption[] = menuEntries(ctx).map((id) => ({ id, label: label(id, ctx), detail: hint(id, ctx) }));
  await ui.openModal({ kind: "choice", title, options, pick: (id) => run(id as MenuAction, ctx, ctl, collection) });
}

function label(id: MenuAction, c: MenuCtx): string {
  if (id === "remove_from_collection") return t("menu.remove_from_collection", { name: c.inCollection?.name ?? "" });
  if (id === "code") return t(c.hasCode ? "menu.code.change" : "menu.code.set");
  return t(`menu.${id}`);
}

function hint(id: MenuAction, c: MenuCtx): string | undefined {
  if (id === "filter" && c.list) return sortLabel(c.list.sort);
  if (id === "add_to_collection" && c.game?.collections) return plural("meta.collections", c.game.collections);
  if (id === "mode") return t(`mode.${c.mode}`);
  return undefined;
}

/** An edit of collections: views reload, a message says it worked or why not. */
async function edit(p: Promise<unknown>, ok?: string): Promise<boolean> {
  try {
    await p;
    ui.collectionsVersion++;
    if (ok) ui.notify(ok);
    return true;
  } catch (e) {
    ui.notify(ui.errorText(e));
    return false;
  }
}

async function run(a: MenuAction, c: MenuCtx, ctl: ListCtl | null, col: CollectionRow | undefined): Promise<void> {
  switch (a) {
    case "surprise":
      await ui.closeModal();
      if (ctl) ctl.surprise();
      else await ui.surprise(null);
      return;
    case "filter":
      if (ctl) await ui.openModal({ kind: "filter", ctl });
      return;
    case "letter":
      if (ctl) await pickLetter(ctl);
      return;
    case "add_to_collection":
      if (c.game) await addToCollection(c.game.id, c.game.name);
      return;
    case "remove_from_collection":
      await ui.closeModal();
      if (c.game && c.inCollection) {
        await edit(
          api.setInCollection(c.inCollection.id, c.game.id, false),
          t("toast.col.removed", { name: c.game.name, col: c.inCollection.name }),
        );
      }
      return;
    case "emulator":
      if (c.game) await ui.pickEmulator(c.game.id, c.game.name);
      return;
    case "rename":
      if (col) await rename(col);
      return;
    case "delete":
      if (col) await remove(col);
      return;
    case "move_up":
    case "move_down":
      await ui.closeModal();
      if (col) await edit(api.moveCollection(col.id, a === "move_up" ? -1 : 1));
      return;
    case "group":
      if (col) await pickGroup(col);
      return;
    case "hide":
    case "unhide":
      await ui.closeModal();
      if (col) {
        await edit(
          api.setCollectionHidden(col.id, a === "hide"),
          t(a === "hide" ? "toast.col.hidden" : "toast.col.shown", { name: collectionName(col) }),
        );
      }
      return;
    case "show_hidden":
    case "hide_hidden":
      await ui.closeModal();
      ui.showHiddenCollections = a === "show_hidden";
      return;
    case "screensaver":
      await ui.closeModal();
      ui.startSaver();
      return;
    case "mode":
      await ui.changeMode();
      return;
    case "code":
      await ui.newCode();
      return;
    case "quit":
      await ui.closeModal();
      await getCurrentWindow().close();
      return;
  }
}

async function pickLetter(ctl: ListCtl): Promise<void> {
  const letters = await ctl.byName();
  if (!letters.length) {
    await ui.closeModal();
    return;
  }
  await ui.openModal({
    kind: "choice",
    title: t("menu.letter"),
    options: letters.map((l) => ({ id: l, label: l })),
    pick: async (l) => {
      await ui.closeModal();
      await ctl.jumpTo(l);
    },
  });
}

/** The custom collections, ticked when they hold the game; A adds or removes it. */
async function addToCollection(gameId: number, gameName: string): Promise<void> {
  const show = async (keep?: string): Promise<void> => {
    const [cols, d] = await Promise.all([api.collections(true).catch(() => [] as CollectionRow[]), api.game(gameId)]);
    const inIds = new Set(d?.collections.map((c) => c.id) ?? []);
    await ui.openModal({
      kind: "choice",
      title: t("collection.add.title", { name: gameName }),
      keep,
      options: [
        ...cols
          .filter((c) => c.kind === "custom")
          .map((c) => ({ id: String(c.id), label: c.name, on: inIds.has(c.id) })),
        { id: "new", label: t("collection.new") },
      ],
      pick: async (id) => {
        if (id === "new") {
          await ui.askText(t("collection.new.title"), "", async (name) => {
            try {
              const cid = await api.createCollection(name);
              await api.setInCollection(cid, gameId, true);
              ui.collectionsVersion++;
              ui.notify(t("toast.col.added", { name: gameName, col: name }));
              await show(String(cid));
            } catch (e) {
              ui.notify(ui.errorText(e));
            }
          });
          return;
        }
        const col = cols.find((c) => c.id === Number(id));
        const on = !inIds.has(Number(id));
        const ok = await edit(
          api.setInCollection(Number(id), gameId, on),
          t(on ? "toast.col.added" : "toast.col.removed", { name: gameName, col: col?.name ?? "" }),
        );
        if (ok) await show(id);
      },
    });
  };
  await show();
}

async function rename(col: CollectionRow): Promise<void> {
  await ui.askText(t("collection.rename.title", { name: collectionName(col) }), col.name, async (name) => {
    if (await edit(api.renameCollection(col.id, name), t("toast.col.renamed", { name }))) await ui.closeModal();
  });
}

async function remove(col: CollectionRow): Promise<void> {
  const name = collectionName(col);
  if (!(await ui.confirm(t("collection.delete.confirm", { name }), t("collection.delete.yes")))) return;
  const ok = await edit(api.deleteCollection(col.id), t("toast.col.deleted", { name }));
  const top = ui.top;
  if (ok && top?.kind === "collection" && top.id === col.id) await ui.back();
}

async function pickGroup(col: CollectionRow): Promise<void> {
  const groups = await api.collectionGroups().catch(() => [] as string[]);
  const set = async (g: string | null) => {
    await ui.closeModal();
    await edit(api.setCollectionGroup(col.id, g));
  };
  await ui.openModal({
    kind: "choice",
    title: t("collection.group.title", { name: collectionName(col) }),
    options: [
      { id: "", label: t("collection.group.none"), on: !col.groupName },
      ...groups.map((g) => ({ id: `g:${g}`, label: g, on: col.groupName === g })),
      { id: "new", label: t("collection.group.new") },
    ],
    pick: async (id) => {
      if (id === "new") {
        await ui.askText(t("collection.group.new.title"), "", (g) => set(g));
        return;
      }
      await set(id ? id.slice(2) : null);
    },
  });
}
```

- [ ] **Step 2: Bouton Menu, F10 et indications**

Dans `ui/src/App.svelte` :

1. Import : `import { openQuickMenu } from "./lib/quickmenu";`.
2. Fonction (près de `favKey`) :

```ts
  /** The quick menu is about the focused game or collection, else the game page shown. */
  function openMenu() {
    const cur = engine.cur && engine.inRoots(engine.cur) ? engine.cur : null;
    const view = activeView();
    const page = view?.querySelector<HTMLElement>("[data-gpage]") ?? null;
    const g = cur?.dataset.g ? cur : page;
    void openQuickMenu({
      game: g?.dataset.g ? { id: Number(g.dataset.g), name: g.dataset.name ?? "" } : undefined,
      colId: cur?.dataset.col ? Number(cur.dataset.col) : undefined,
      view,
    });
  }
```

3. Dans `handleNav`, remplacer `default: break; // menu: task 15` par :

```ts
      case "menu":
        openMenu();
        break;
      default:
        break;
```

4. Dans `onKey`, juste après le bloc de `F11` :

```ts
    if (e.key === "F10" || e.key === "ContextMenu") {
      e.preventDefault();
      if (!ui.modal) openMenu();
      return;
    }
```

Dans `ui/src/components/Hints.svelte`, dans le bloc `if (!ui.modal) { … }` ajouté à la tâche 13, en première ligne : `out.push([g("menu"), t("hint.menu")]);`.

- [ ] **Step 3: Vérifier**

Run: `npm --prefix ui run check && npm --prefix ui test`
Expected: PASS. À la main : Menu sur une vignette de jeu ouvre « Options » titré par le jeu ; « Ajouter à une collection… » coche et décoche, « Nouvelle collection… » ouvre le clavier ; sur une vignette de collection : Renommer, Supprimer (avec confirmation), Monter, Descendre, Groupe, Masquer ; Mode… → Enfant demande de choisir un code (deux fois), puis l'accueil ne montre plus que les jeux adaptés ; Mode… → Complet demande le code ; trois erreurs bloquent 30 s.

- [ ] **Step 4: Commit**

```bash
git add ui/src
git commit -m "feat(ui): quick menu with collection editing, mode and code, quit"
```

---

### Task 16: Interface : écran Collections, noms des collections automatiques

**Files:**
- Modify: `ui/src/views/Collections.svelte`, `ui/src/components/CollectionTile.svelte`, `ui/src/views/Home.svelte`, `ui/src/views/Search.svelte`, `ui/src/styles/salon.css`

- [ ] **Step 1: Collections**

Dans `ui/src/views/Collections.svelte` :

1. Import : `import { collectionName } from "../lib/collections";`.
2. `load` lit aussi les collections masquées quand on les affiche, et garde les collections perso et filtres vides (une collection qu'on vient de créer doit se voir) :

```ts
  async function load() {
    try {
      cols = (await api.collections(ui.showHiddenCollections)).filter((c) => c.gameCount > 0 || c.kind !== "auto");
      failed = false;
    } catch {
      failed = true;
    }
    await tick();
    if (ui.tab === "collections") ui.focusFirstIfNone();
  }
  $effect(() => {
    void ui.libraryVersion;
    void ui.collectionsVersion;
    void ui.showHiddenCollections;
    void load();
  });
```

`ui/src/components/CollectionTile.svelte` : importer `collectionName`, remplacer `aria-label={c.name}` et `{c.name}` par `collectionName(c)`, et ajouter `class:dim={c.hidden}` au bouton.

`ui/src/views/Home.svelte` : importer `collectionName` ; dans le héros, `{hero.c.name}` devient `{collectionName(hero.c)}` ; dans l'effet de chargement, ajouter `void ui.collectionsVersion;` à côté de `void ui.libraryVersion;`.

`ui/src/views/Search.svelte` : importer `collectionName` ; dans l'effet qui charge consoles et collections, ajouter `void ui.collectionsVersion;` ; `colHits` filtre sur `norm(collectionName(c))` et `suggestions` reprend `collectionName(c)` au lieu de `c.name`.

Ajouter à la fin de `ui/src/styles/salon.css` :

```css
.tile.dim { opacity: .45; }
```

- [ ] **Step 2: Vérifier**

Run: `npm --prefix ui run check && npm --prefix ui test`
Expected: PASS. À la main : l'onglet Collections montre en tête « Tous les jeux », « Favoris », « Derniers joués », « Multijoueur » (si au moins un jeu), puis les collections dans l'ordre réglé, par groupe ; une collection masquée disparaît, revient en grisé avec « Afficher les collections masquées » ; un filtre enregistré apparaît comme une collection.

- [ ] **Step 3: Commit**

```bash
git add ui/src
git commit -m "feat(ui): automatic collections, hidden and empty collections on the Collections screen"
```

---

### Task 17: Interface : écran de veille

**Files:**
- Create: `ui/src/components/Screensaver.svelte`
- Modify: `ui/src/App.svelte`, `ui/src/styles/salon.css`

- [ ] **Step 1: Composant**

`ui/src/components/Screensaver.svelte` :

```svelte
<script lang="ts">
  import { onMount } from "svelte";
  import { glyph } from "../lib/glyphs";
  import { locale, t } from "../lib/i18n";
  import { mediaUrl } from "../lib/media";
  import { ui } from "../lib/ui.svelte";

  const s = $derived(ui.saver!);
  const g = $derived(s.games[s.i % s.games.length]);
  let clock = $state("");
  let timer: ReturnType<typeof setTimeout> | undefined;

  function next(delay = 0) {
    clearTimeout(timer);
    timer = setTimeout(() => {
      if (ui.saver) ui.saver = { ...ui.saver, i: ui.saver.i + 1 };
    }, delay);
  }

  // A video plays to its end (45 s at most), an illustration stays 8 s.
  $effect(() => {
    void g;
    next(s.video ? 45_000 : 8_000);
    return () => clearTimeout(timer);
  });

  onMount(() => {
    const tick = () => (clock = new Date().toLocaleTimeString(locale(), { hour: "2-digit", minute: "2-digit" }));
    tick();
    const id = setInterval(tick, 15_000);
    return () => clearInterval(id);
  });
</script>

<div class="saver" aria-hidden="true">
  {#key g.id}
    {#if s.video}
      <video class="saver-media" src={mediaUrl(g.id, "video")} autoplay muted playsinline onended={() => next()} onerror={() => next(1000)}></video>
    {:else}
      <img class="saver-media kb" src={mediaUrl(g.id, "art", "backdrop")} alt="" onerror={() => next(1000)} />
    {/if}
  {/key}
  <div class="saver-shade"></div>
  <div class="saver-info">
    <div class="saver-name">{g.name}</div>
    <div class="meta">
      <span class="chip">{g.systemName}</span>
      {#if g.year}<span class="dot">{g.year}</span>{/if}
      {#if g.genre}<span class="dot">{g.genre}</span>{/if}
    </div>
  </div>
  <div class="saver-clock">{clock}</div>
  <div class="saver-hint"><b>{glyph(ui.pad?.kind ?? "keyboard", "accept", ui.confirmEast)}</b>{t("saver.play")}</div>
</div>
```

- [ ] **Step 2: Inactivité dans `App.svelte`**

Dans `ui/src/App.svelte` :

1. Imports : `import Screensaver from "./components/Screensaver.svelte";`, `import { api } from "./lib/api";` (s'il n'y est pas), `import { Idle, shouldStart } from "./lib/screensaver";`.
2. Dans le script :

```ts
  const idle = new Idle();

  async function startSaver() {
    if (ui.saver || ui.session) return;
    try {
      const s = await api.screensaver();
      if (!s.games.length) return;
      ui.preview = null;
      ui.saver = { video: s.video, games: s.games, i: 0 };
      void api.screensaverEvent(true);
    } catch {
      // Nothing to show: the interface stays as it is.
    }
  }

  /** Any action: the idle time starts over; true when it closed the screensaver. */
  function wake(): boolean {
    idle.touch();
    if (!ui.saver) return false;
    ui.saver = null;
    void api.screensaverEvent(false);
    return true;
  }

  ui.startSaver = () => void startSaver();
```

3. Au tout début de `handleNav` (avant `ui.firstGesture();`) :

```ts
    if (ui.saver) {
      const g = ui.saver.games[ui.saver.i % ui.saver.games.length];
      wake();
      if (n === "accept") void ui.launch(g.id, g.name);
      return;
    }
    idle.touch();
```

4. Au début de `onKey`, après le test `if (e.ctrlKey || e.metaKey || e.altKey) return;` :

```ts
    if (ui.saver) {
      e.preventDefault();
      const g = ui.saver.games[ui.saver.i % ui.saver.games.length];
      wake();
      if (e.key === "Enter") void ui.launch(g.id, g.name);
      return;
    }
    idle.touch();
```

5. `onPointerMove` : en tête, une souris qui bouge réveille (au-delà de 8 px, pour ignorer les tremblements) :

```ts
    const moved = Math.hypot(e.clientX - lastPointer.x, e.clientY - lastPointer.y) > 8;
    lastPointer = { x: e.clientX, y: e.clientY };
    if (moved && wake()) return;
```

avec `let lastPointer = { x: 0, y: 0 };` déclaré au-dessus de la fonction. Dans `onClickCapture`, `onWheel` et `onTouchStart`, appeler `wake()` en première ligne (pour `onWheel` : `if (wake()) return;`).

6. Dans `onMount`, après les écouteurs existants :

```ts
    const saverTimer = setInterval(() => {
      if (
        shouldStart({
          idleMs: idle.idleMs(),
          delayMin: ui.saverDelayMin,
          playing: ui.session !== null,
          visible: document.visibilityState === "visible",
          running: ui.saver !== null,
        })
      ) {
        void startSaver();
      }
    }, 5000);
```

et dans la fonction de nettoyage : `clearInterval(saverTimer);`. Dans l'écouteur `events.gameStarted` (jalon 2), appeler `wake();` en première ligne : une partie lancée d'ailleurs (ligne de commande) ferme l'écran de veille.

7. Balisage, après le bloc `#modal` : `{#if ui.saver}<Screensaver />{/if}`.

Ajouter à la fin de `ui/src/styles/salon.css` :

```css
/* Milestone 3: screensaver */
.saver { position: fixed; inset: 0; z-index: 50; background: #000; overflow: hidden; cursor: none; }
.saver-media { position: absolute; inset: 0; width: 100%; height: 100%; object-fit: cover; }
.saver-media.kb { animation: kenburns 8s linear forwards; }
@keyframes kenburns { from { transform: scale(1.02); } to { transform: scale(1.12) translate(-1%, -1%); } }
.saver-shade { position: absolute; inset: 0; background: linear-gradient(0deg, rgba(0,0,0,.75), transparent 40%); }
.saver-info { position: absolute; left: var(--gl); bottom: 6vh; display: flex; flex-direction: column; gap: 10px; max-width: 60vw; }
.saver-name { font-family: var(--display); font-weight: 800; font-size: clamp(28px, 3vw, 54px); letter-spacing: -.02em; }
.saver-clock { position: absolute; top: 4vh; right: var(--gr); font-family: var(--display); font-weight: 600; font-size: 24px; color: var(--fg-dim); font-variant-numeric: tabular-nums; }
.saver-hint { position: absolute; right: var(--gr); bottom: 6vh; display: flex; align-items: center; gap: 8px; font-size: 14px; color: var(--fg-dim); }
.saver-hint b { display: inline-grid; place-items: center; min-width: 26px; height: 26px; padding: 0 6px; border-radius: 13px; border: 1px solid var(--fg-faint); font-size: 12px; }
@media (prefers-reduced-motion: reduce) { .saver-media.kb { animation: none; } }
```

- [ ] **Step 3: Vérifier**

Run: `npm --prefix ui run check && npm --prefix ui test`
Expected: PASS. À la main, avec `"screensaver": {"delayMin": 1}` dans `settings.json` : au bout d'une minute sans rien toucher, l'écran de veille démarre (vidéos s'il y en a, sinon diaporama) ; A lance le jeu affiché ; un autre bouton, une touche ou la souris revient là où l'on était, sans autre effet ; pendant une partie, rien ne démarre ; un script `scripts\screensaver-start\x.bat` est exécuté.

- [ ] **Step 4: Commit**

```bash
git add ui/src
git commit -m "feat(ui): screensaver with videos or slideshow, launches the game shown"
```

---

### Task 18: CI, documentation, vérifications manuelles

**Files:**
- Create: `docs/verifications/jalon-3.md`
- Modify: `docs/superpowers/specs/2026-11-11-gameunite-design.md` (§20), `README.md`

- [ ] **Step 1: Vérifications manuelles**

`docs/verifications/jalon-3.md` :

```markdown
# Jalon 3 — vérifications manuelles

À faire à la manette seule (Xbox, PS4, Pro Controller), en direct puis en streaming Apollo depuis le Mac.

## Listes, filtres, lettres
- [ ] Page d'une console : tri par nom par défaut ; « Tri : … » change de tri à chaque appui ; les pastilles Tous, Favoris, Mieux notés, Jamais lancés filtrent.
- [ ] « Filtrer… » : genres, joueurs, note, consoles (sur Favoris), favoris, jamais lancés, recherche ; la liste suit en direct ; « Tout effacer » revient à Tous.
- [ ] « Enregistrer en filtre perso… » : le filtre apparaît dans Collections ; `{"type":"collection","collection":"<nom>"}` dans `home.json` en fait une rangée.
- [ ] LT / RT sautent de lettre en lettre (Écho sous E, 1942 sous #), lettre en grand, réglette à droite ; hors tri par nom, un message le dit.
- [ ] Menu › « Aller à la lettre… » passe au tri par nom puis saute à la lettre choisie.

## Surprends-moi, menu rapide
- [ ] Select (relâché seul) ouvre un jeu au hasard : de la liste filtrée dans une liste, de tout le catalogue ailleurs ; Select + Start ne le déclenche pas, Start + Select + LB + RB (Moonlight) non plus.
- [ ] Menu (relâché seul) ouvre le menu rapide, titré par le jeu ou la collection qui a le focus ; B le ferme et le focus revient où il était.
- [ ] Clavier : R Surprends-moi, F10 menu, Page précédente / suivante les lettres.

## Collections
- [ ] Ajouter un jeu à une collection, en créer une depuis le menu, en retirer un jeu sur la page de la collection.
- [ ] Renommer, monter, descendre, ranger dans un groupe, supprimer (confirmation).
- [ ] Masquer « Multijoueur », l'afficher à nouveau par « Afficher les collections masquées ».
- [ ] ES-DE fermé : `collections/custom-<nom>.cfg` écrit, ancien en `.bak-gameunite`, `CollectionSystemsCustom` à jour dans `es_settings.xml` ; la collection apparaît dans ES-DE ; une collection qu'ES-DE masquait reste masquée.
- [ ] ES-DE ouvert : rien n'est écrit tant qu'il tourne ; écrit dans la minute après sa fermeture.
- [ ] Un jeu Steam dans une collection reste dans GameUnite après réimport (absent du `.cfg`).

## Écran de veille
- [ ] Avec `"screensaver": {"delayMin": 1}` : démarre après une minute ; vidéos sans son, sinon diaporama ; nom, console, heure.
- [ ] A lance le jeu affiché ; tout autre bouton revient sans autre effet ; jamais pendant une partie ; scripts `screensaver-start` / `screensaver-end`.
- [ ] Menu › « Écran de veille » le lance tout de suite.

## Modes
- [ ] Mode › Enfant la première fois : choix du code (deux fois) ; seuls les jeux « adaptés aux enfants » et les rangées autorisées restent ; la recherche ne trouve rien d'autre.
- [ ] Mode Kiosque : menu réduit (Surprends-moi, filtres, lettre, écran de veille, Mode, Quitter) ; « Changer d'émulateur » de la fiche refusé.
- [ ] Sortir d'un mode demande le code ; B annule ; trois erreurs bloquent 30 s, même en relançant l'interface (F5).
- [ ] `kid.maxAge` dans `settings.json` ajoute les jeux classés jusqu'à cet âge (quand le scraper l'a rempli).

## Affichage
- [ ] 3440 × 1440 et télé 1080p : panneau de filtres et liste des lettres défilent à la manette, réglette lisible.
```

- [ ] **Step 2: Spec**

Ajouter à la fin de `docs/superpowers/specs/2026-11-11-gameunite-design.md` une section `## 20. Décisions prises pendant le jalon 3` qui reprend, en une puce chacune, les décisions de la section « Décisions prises pour ce plan » ci-dessus (collections automatiques et noms `auto:*`, collections filtre, `collections.source` et file `esde_dirty_collections`, ordre de `CollectionSystemsCustom`, noms autorisés, filtres par le cœur et pastilles, saut par lettre, Select et Menu au relâchement, menu rapide par mode, modes et code, écran de veille réglé dans `settings.json` jusqu'au jalon 5), plus ce qui a changé pendant l'exécution.

- [ ] **Step 3: README**

Dans `README.md`, ajouter une section « Collections, filtres et modes » : collections automatiques (masquables), collections perso et filtres (menu rapide, réécriture `custom-*.cfg` et `CollectionSystemsCustom`), rangée d'accueil d'une collection ou d'un filtre par son nom dans `home.json`, réglages `interface.mode` / `interface.code`, `kid.maxAge` / `kid.collections`, `screensaver.delayMin` / `kind` / `source` dans `settings.json`, commandes (Menu, Select, LT / RT ; clavier F10, R, Page précédente / suivante).

- [ ] **Step 4: Tout vérifier**

```bash
export PATH="$HOME/.cargo/bin:$PATH"; cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
npm --prefix ui run check && npm --prefix ui test
git status --short ui/src/lib/bindings
```

Expected : tout passe, aucun type TypeScript non committé (la CI vérifie que `ui/src/lib/bindings/` est à jour).

- [ ] **Step 5: Commit**

```bash
git add docs README.md
git commit -m "docs: milestone 3 decisions, manual checks and README"
```

Puis passer les vérifications manuelles avec Wabfall avant de fusionner `jalon-3` dans `main`.
