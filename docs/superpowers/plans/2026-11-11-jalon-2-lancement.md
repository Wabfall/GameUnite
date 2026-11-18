# Jalon 2 — lancement complet : plan d'implémentation

> **Status:** done, merged into `main` in November 2026. The checkboxes below were not ticked as the work went: they are not open work.

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** GameUnite lance, suit et termine les parties comme ES-DE et mieux : émulateurs alternatifs par jeu et par console, multi-disques, jeux en dossier, jeux PC suivis, temps de jeu, combo de sortie, retour au premier plan, écrans d'erreur et de retour de partie, scripts d'événements, ligne de commande (`--continue`, `--launch`, `--resolve`, `--import`, `--list`) et réécriture des gamelists ES-DE.

**Architecture:** le cœur reste sans Tauri. `gu-launcher` gagne le suivi des processus (objets de tâche Windows, processus sous un dossier d'installation, fermeture des fenêtres) et les journaux d'émulateurs ; une nouvelle crate `gu-events` exécute les scripts ; `gu-esde` sait réécrire un gamelist sans rien perdre ; `gu-library` enregistre sessions, temps de jeu, choix d'émulateur et file d'écriture vers ES-DE ; `gu-app` orchestre une partie (`play.rs`, utilisable sans interface) et la ligne de commande (`cli.rs`). L'application Tauri ne fait qu'assembler : un fil par partie, le combo de sortie venu de `gu-input`, un fil d'écriture ES-DE, l'instance unique, et les écrans Svelte (choix, erreur, fin de session).

**Tech Stack:** Rust 1.95 (MSVC), crate `windows` 0.62 (objets de tâche, ToolHelp, fenêtres, entrées), Tauri 2 + `tauri-plugin-single-instance` 2, ts-rs 10, gilrs 0.11 ; Svelte 5, TypeScript, Vitest.

---

## Critère de fin (spec §13, jalon 2)

Une semaine d'usage sans ES-DE, en direct et en streaming Apollo ; `gameunite --continue` remplace `pc/jouer.py`. Les vérifications manuelles sont dans `docs/verifications/jalon-2.md` (tâche 20).

## Décisions prises pour ce plan

- **Suppression douce** (spec §17, « à faire avant le jalon 2 ») : un jeu absent d'un import reçoit `games.missing_since` au lieu d'être supprimé ; il disparaît de toutes les listes, recherches, rangées et compteurs, garde ses données (favori, temps de jeu, sessions) et réapparaît tel quel si son fichier revient. Il est purgé après `library.purgeMissingAfterDays` jours (30 par défaut). Un renommage détecté au même import (ISO → CHD) rattache toujours les données au nouveau fichier, comme au 1a.
- **Choix d'émulateur** : priorité `choix GameUnite du jeu` > `<altemulator>` ES-DE du jeu > `choix GameUnite de la console` > `<alternativeEmulator>` ES-DE de la console > première commande. Choix du jeu dans `game_user.emulator_override`, de la console dans la nouvelle colonne `systems.emulator_override` (l'import ne la touche pas). Revenir à « Par défaut » efface aussi la valeur ES-DE correspondante (`games.alt_emulator` / `systems.alt_emulator`), réécrite ensuite dans le gamelist : sans ça, « par défaut » ne le serait jamais pour un jeu réglé dans ES-DE. Le choix de la console se fait sur la page de la console (l'écran Réglages arrive au jalon 5) ; celui du jeu sur sa fiche. L'écran d'erreur peut essayer un autre émulateur pour cette fois seulement.
- **Variables** : `%RPCS3_GAMEID%` est laissé tel quel dans la ligne de commande (RPCS3 l'interprète lui-même : `%RPCS3_GAMEID%:<numéro de série>`, commande « RPCS3 Game Serial » d'ES-DE) ; `%GAMEENTRYDIR%` est le dossier de l'entrée du gamelist quand le jeu est un dossier (jeu en dossier, `<folderlink>`), sinon le dossier qui contient le fichier, entre guillemets comme `%GAMEDIR%`. Plus aucune variable « non prise en charge ».
- **Multi-disques** : les disques listés par un `.m3u` (chemins relatifs, `..` compris, sans sortir du dossier du système) ne sont pas importés. Le sélecteur de disque de la fiche enregistre `game_user.disc_choice` (chemin relatif d'un disque) : le jeu est alors lancé sur ce disque au lieu du `.m3u`, pour les émulateurs qui ne lisent pas les playlists.
- **Fiche** : bouton « Jouer » seulement. « Continuer » et « Nouvelle partie » (spec §7.1) supposent de connaître les sauvegardes d'état de chaque émulateur : reportés (noté en spec §19).
- **Suivi des parties** : un émulateur est lancé puis placé dans un objet de tâche Windows (sans `KILL_ON_JOB_CLOSE` : un plantage de GameUnite ne tue pas le jeu) ; la partie dure tant que la tâche contient un processus (les processus lancés par l'émulateur y entrent d'office). Un enfant créé dans les premières millisecondes, avant l'affectation, peut échapper au suivi : accepté (aucun émulateur courant ne le fait). Jeux de boutiques : l'URI est transmise, puis la partie est l'ensemble des processus dont l'exécutable est sous `install_dir` (apparition attendue 3 min au plus). Scrutation toutes les 2 s, drapeau d'arrêt lu toutes les 100 ms. `%RUNINBACKGROUND%` : la partie est suivie mais l'interface n'est ni mise en pause ni réduite.
- **Sortie forcée** : `WM_CLOSE` aux fenêtres visibles des processus de la partie, puis `TerminateJobObject` (ou fin des processus du dossier, pour un jeu PC) après `launch.killAfterS` (6 s) ou `launch.pcKillAfterS` (12 s). Émulateurs qui gèrent eux-mêmes la sortie : `launch.selfExitEmulators` (nom d'exécutable sans extension, en minuscules, comparé par préfixe ; `["retroarch"]` par défaut).
- **Combo de sortie** : détecté dans `gu-input` pour chaque manette, quelle que soit la fenêtre au premier plan (le moteur WGI de gilrs reçoit les manettes en arrière-plan ; vérification manuelle prévue). Select + Start appuyés ensemble deux fois en 3 s, action au second relâchement complet ; un appui fait avec LB ou RB enfoncé ne compte pas. Réglable en v1 : activé ou non (`launch.exitCombo`) ; le remappage arrive au jalon 5.
- **Fermeture rapide** (spec §6.2) : toute fin d'un jeu lancé par commande moins de 3 s après son départ, hors sortie demandée, ouvre l'écran d'erreur (code de sortie, 12 dernières lignes du journal de l'émulateur s'il est connu, émulateurs alternatifs disponibles). Journaux connus : table par défaut (Cemu, RPCS3, Xenia, Dolphin, Eden, Azahar, PCSX2) complétée par `launch.emulatorLogs` (clé = début du nom de l'exécutable, valeurs = chemins candidats avec `%EMUDIR%`, `%APPDATA%`, `%LOCALAPPDATA%`, `%USERPROFILE%`).
- **Temps de jeu** : `play_count` + 1 et `last_played` au lancement (comme ES-DE), durée ajoutée à `playtime_s` à la fin (`launch.trackPlaytime`, vrai par défaut), `last_played` remis à l'heure de fin. Chaque partie est une ligne de `play_sessions`.
- **Retour au premier plan** : la fenêtre est réaffichée, restaurée, puis une pression simulée de la touche Alt (`SendInput`) précède `SetForegroundWindow`, ce qui lève la protection de premier plan de Windows (`launch.returnToFront`, vrai par défaut). Réduction au lancement : `launch.minimizeOnLaunch` (faux par défaut).
- **Scripts d'événements** (`gu-events`) : `<config>\scripts\<événement>\*.{bat,cmd,ps1,py,exe}`, ordre alphabétique (sans casse), sans fenêtre, sortie standard lue ligne à ligne, délai `events.timeoutS` (10 s). `.bat`/`.cmd` lancés directement (la bibliothèque standard de Rust passe par `cmd.exe` en échappant les arguments), `.ps1` par `powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -File`, `.py` par `python` (ou `py` si `python.exe` n'est pas dans le PATH). Événements branchés au jalon 2 : `startup`, `quit`, `game-start`, `game-end`, `library-updated` ; ceux de l'écran de veille arrivent avec lui (jalon 3).
- **Réécriture ES-DE** : file `esde_dirty` (jeux) et `esde_dirty_systems` (consoles) remplie par les favoris, les sessions et les choix d'émulateur ; un fil l'écrit 0,5 s après un changement et toutes les 60 s, jamais pendant qu'`ES-DE.exe` tourne, et à la fermeture. Seuls les jeux de la file sont réécrits (sinon une valeur changée dans ES-DE après le premier import serait écrasée par l'ancienne). Champs gérés : `favorite`, `playcount`, `lastplayed`, `playtime`, `altemulator`, `<alternativeEmulator>` ; un champ à sa valeur par défaut est retiré, comme le fait ES-DE. Les collections perso (`custom-*.cfg`) se réécrivent au jalon 3, avec leur édition. Réglage `esde.writeBack` (vrai par défaut).
- **Ligne de commande** : `gameunite.exe` reconnaît `--import`, `--resolve <jeu>`, `--list <quoi> [--limit N] [--json]` (exécutés sans interface, sortie dans la console parente par `AttachConsole`), `--launch <jeu>` et `--continue` (fenêtre cachée jusqu'à la fin de la partie). Instance unique (`tauri-plugin-single-instance`) : un second `--launch`/`--continue` est transmis à la première instance. `--list` sort des objets `{ id, name, system, launch, cover }` où `launch` est l'argument à passer à `--launch` et `cover` le chemin de la jaquette (pour `pc/apollo-apps.py`). `gameunite-cli` garde ses sous-commandes et partage le même code (`gu_app::cli`).
- **Écrans** : choix (émulateur, disque) et erreur de lancement sont des fenêtres modales : le moteur de focus n'y voit qu'elles, B les ferme et le focus revient où il était. La fin de partie affiche le panneau « Session terminée » (maquette 12) 6 s, rafraîchit l'accueil et place le focus sur le jeu joué.

## Fichiers

```
Cargo.toml                                   + windows 0.62, tauri-plugin-single-instance, gu-events
crates/gu-library/migrations/0003_launch.sql (nouveau) missing_since, emulator_override, files ES-DE
crates/gu-library/src/
  lib.rs                                     migration 0003, module user
  import.rs                                  suppression douce, purge
  query.rs search.rs                         jeux absents exclus ; GameDetail : choix d'émulateur et de disque
  user.rs                                    (nouveau) sessions, choix, file ES-DE, dernier jeu joué
crates/gu-esde/src/
  m3u.rs                                     (nouveau) disques d'une playlist
  xml.rs                                     écriture d'un arbre XML
  gamelist.rs                                format de date ES-DE en écriture
  write.rs                                   (nouveau) réécriture d'un gamelist
crates/gu-launcher/src/
  command.rs                                 %RPCS3_GAMEID%, %GAMEENTRYDIR%, choix ordonné
  platform/{mod.rs,windows.rs,other.rs}      (nouveau) objets de tâche, processus, fenêtres
  process.rs                                 (nouveau) Tracked, processus sous un dossier, ES-DE lancé ?
  watch.rs                                   (nouveau) suivi d'une partie (tâche ou dossier)
  logs.rs                                    (nouveau) journaux d'émulateurs
crates/gu-events/                            (nouvelle crate) scripts d'événements
crates/gu-input/src/combo.rs                 (nouveau) combo de sortie ; thread.rs : InputEvent::ExitCombo
crates/gu-app/src/
  settings.rs                                launch, events, esde, library
  pipeline.rs                                disques masqués, purge
  resolve.rs                                 préparation d'un lancement, choix d'émulateur, disques
  play.rs                                    (nouveau) déroulé d'une partie
  esde_sync.rs                               (nouveau) écriture de la file vers ES-DE
  cli.rs                                     (nouveau) drapeaux de gameunite.exe et commandes console
  main.rs                                    gameunite-cli sur cli.rs
src-tauri/
  Cargo.toml                                 + windows, single-instance, gu-events
  src/main.rs                                ligne de commande, instance unique, événements startup/quit
  src/state.rs                               session, choix, écriture ES-DE, scripts
  src/session.rs                             (nouveau) fil d'une partie, lancement depuis la ligne de commande
  src/foreground.rs                          (nouveau) retour au premier plan
  src/console.rs                             (nouveau) AttachConsole
  src/writer.rs                              (nouveau) fil d'écriture ES-DE
  src/commands.rs src/events.rs src/input.rs nouvelles commandes et événements, combo
ui/src/
  lib/api.ts lib/ui.svelte.ts lib/launch.ts  appels, état (session, modale), vues d'erreur
  lib/i18n/{fr,en}.json                      textes du jalon 2
  components/{ChoiceModal,LaunchError,SessionEnd}.svelte  (nouveaux)
  views/Game.svelte views/SystemPage.svelte  choix d'émulateur et de disque
  App.svelte                                 modales, événements de partie, focus sur le jeu joué
docs/verifications/jalon-2.md                (nouveau) vérifications manuelles
docs/superpowers/specs/2026-11-11-gameunite-design.md  §19 décisions du jalon 2
README.md                                    ligne de commande, scripts d'événements
```

## Rappels d'environnement

- Dépôt : `C:\Users\Wabfall\Documents\Git\GameUnite`. `cargo` est dans `~/.cargo/bin`, absent du PATH de Git Bash : préfixer `export PATH="$HOME/.cargo/bin:$PATH";` aux commandes Bash.
- Code, identifiants et messages de commit en anglais ; textes de l'interface en français et en anglais ; docs en français.
- Avant chaque commit Rust : `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`. Avant chaque commit d'interface : `npm --prefix ui run check` et `npm --prefix ui test`.
- `cargo test` régénère les types TypeScript dans `ui/src/lib/bindings/` (ts-rs) : les committer avec le code Rust qui les change.
- Les tests qui lancent des processus (`cmd.exe`, `ping`) sont marqués `#[cfg(windows)]`.
- Branche de travail : `jalon-2` (créée à la tâche 1).

---

### Task 1: Branche, migration 0003 et suppression douce des jeux absents

**Files:**
- Create: `crates/gu-library/migrations/0003_launch.sql`
- Modify: `crates/gu-library/src/lib.rs` (MIGRATIONS, test de migration)
- Modify: `crates/gu-library/src/import.rs` (mise à jour, jeux absents, FTS, purge, `ImportReport.purged`)
- Modify: `crates/gu-library/src/query.rs` (`filter_sql`, `systems`, `collections`)
- Modify: `crates/gu-library/src/search.rs` (`search`, `similar`)
- Modify: `crates/gu-app/src/settings.rs` (`library.purgeMissingAfterDays`)
- Modify: `crates/gu-app/src/pipeline.rs` (`run_import` purge)

- [ ] **Step 1: Créer la branche**

```bash
cd /c/Users/Wabfall/Documents/Git/GameUnite && git checkout main && git pull --ff-only && git checkout -b jalon-2
```

- [ ] **Step 2: Écrire la migration**

`crates/gu-library/migrations/0003_launch.sql` :

```sql
-- Games absent from the last import: hidden, kept with their data, purged later.
ALTER TABLE games ADD COLUMN missing_since INTEGER;
CREATE INDEX games_missing ON games(missing_since);

-- Emulator chosen in GameUnite for a whole system (never touched by an import).
ALTER TABLE systems ADD COLUMN emulator_override TEXT;

-- Changes waiting to be written back to ES-DE gamelists, by group of fields: only what
-- GameUnite changed is written (a value changed in ES-DE meanwhile is not overwritten).
CREATE TABLE esde_dirty (
    game_id INTEGER NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    field TEXT NOT NULL CHECK (field IN ('favorite', 'play', 'emulator')),
    PRIMARY KEY (game_id, field)
);
CREATE TABLE esde_dirty_systems (
    system_id TEXT PRIMARY KEY REFERENCES systems(id) ON DELETE CASCADE
);
```

Dans `crates/gu-library/src/lib.rs`, ajouter la migration :

```rust
const MIGRATIONS: &[&str] = &[
    include_str!("../migrations/0001_init.sql"),
    include_str!("../migrations/0002_install_dir.sql"),
    include_str!("../migrations/0003_launch.sql"),
];
```

et, dans le test `migrating_an_old_database_makes_a_backup`, remplacer `assert_eq!(lib.schema_version().unwrap(), 2);` par :

```rust
        assert_eq!(lib.schema_version().unwrap(), MIGRATIONS.len() as i64);
```

- [ ] **Step 3: Écrire le test qui échoue**

Dans `crates/gu-library/src/import.rs`, module `tests`, ajouter `use crate::GameQuery;` en tête du module puis :

```rust
    #[test]
    fn absent_games_are_kept_hidden_then_purged() {
        let mut lib = Library::open_in_memory().unwrap();
        let both = ImportBatch {
            systems: vec![system(
                "snes",
                vec![game("Alpha.zip", "Alpha"), game("Bravo.zip", "Bravo")],
            )],
            collections: vec![],
        };
        lib.apply_import(&both, 100).unwrap();
        let bravo = lib.game_id("snes", "Bravo.zip").unwrap().unwrap();
        lib.toggle_favorite(bravo).unwrap();

        let only_alpha = ImportBatch {
            systems: vec![system("snes", vec![game("Alpha.zip", "Alpha")])],
            collections: vec![],
        };
        let r = lib.apply_import(&only_alpha, 200).unwrap();
        assert_eq!(r.removed, 1);
        assert_eq!(
            lib.list_games(&GameQuery::default()).unwrap().len(),
            1,
            "missing games are not listed"
        );
        assert_eq!(
            lib.count_games(&GameQuery {
                include_hidden: true,
                ..GameQuery::default()
            })
            .unwrap(),
            1,
            "not even with hidden games"
        );
        assert!(lib.search("bravo", 0, 10).unwrap().is_empty());
        assert_eq!(lib.systems().unwrap()[0].game_count, 1);

        let r = lib.apply_import(&only_alpha, 300).unwrap();
        assert_eq!(r.removed, 0, "already missing");
        assert_eq!(
            count(&lib, "SELECT missing_since FROM games WHERE path = 'Bravo.zip'"),
            200
        );

        lib.apply_import(&both, 400).unwrap();
        let favs = lib
            .list_games(&GameQuery {
                favorites_only: true,
                ..GameQuery::default()
            })
            .unwrap();
        assert_eq!(favs.len(), 1, "back with its favorite");
        assert_eq!(favs[0].id, bravo);

        lib.apply_import(&only_alpha, 500).unwrap();
        assert_eq!(lib.purge_missing(400).unwrap(), 0, "missing since 500");
        assert_eq!(lib.purge_missing(501).unwrap(), 1);
        assert_eq!(count(&lib, "SELECT count(*) FROM games"), 1);
        assert_eq!(count(&lib, "SELECT count(*) FROM game_user"), 0);
    }
```

Dans le test existant `adds_updates_and_removes`, remplacer :

```rust
        assert_eq!(count(&lib, "SELECT count(*) FROM games"), 1);
```

par :

```rust
        assert_eq!(count(&lib, "SELECT count(*) FROM games"), 2, "B is kept");
        assert_eq!(
            count(&lib, "SELECT count(*) FROM games WHERE missing_since IS NULL"),
            1
        );
```

- [ ] **Step 4: Lancer le test pour le voir échouer**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-library absent_games`
Expected: FAIL à la compilation (`purge_missing` n'existe pas).

- [ ] **Step 5: Implémenter la suppression douce**

Dans `crates/gu-library/src/import.rs` :

1. `ImportReport` gagne le nombre de jeux purgés :

```rust
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ImportReport {
    pub added: usize,
    pub updated: usize,
    /// Games newly missing from their folder (kept, hidden).
    pub removed: usize,
    pub reattached: usize,
    /// Games missing for too long, deleted with their data.
    pub purged: usize,
}
```

2. Dans `update_sql()`, un jeu revu n'est plus absent : remplacer le `format!` final par

```rust
    format!(
        "UPDATE games SET {}, sort_name = CASE WHEN {} THEN sort_name ELSE ?13 END, \
         is_dir = ?14, source = ?15, launch_uri = ?16, alt_emulator = ?17, folderlink = ?18, install_dir = ?20, \
         missing_since = NULL, updated_at = ?19 \
         WHERE id = ?1",
        sets.join(", "),
        locked("name")
    )
```

3. Dans `apply_import`, remplacer la boucle sur les jeux non revus (`for (path, &old_id) in &existing { … }`) par :

```rust
            for (path, &old_id) in &existing {
                if seen.contains(&old_id) {
                    continue;
                }
                let stem = stem_key(path);
                if let Some(pos) = new_games.iter().position(|(_, s)| *s == stem) {
                    let (new_id, _) = new_games.remove(pos);
                    reattach(&tx, old_id, new_id)?;
                    tx.prepare_cached("DELETE FROM games WHERE id = ?1")?
                        .execute([old_id])?;
                    report.reattached += 1;
                    report.removed += 1;
                    continue;
                }
                // Kept with its data: the file may come back (ROM pool changes, unplugged drive).
                report.removed += tx
                    .prepare_cached(
                        "UPDATE games SET missing_since = ?2 WHERE id = ?1 AND missing_since IS NULL",
                    )?
                    .execute(params![old_id, now])?;
            }
```

4. Dans `rebuild_fts`, n'indexer que les jeux présents :

```rust
        let mut stmt = tx.prepare(
            "SELECT g.id, g.name, g.path, COALESCE(g.developer, ''), COALESCE(g.publisher, ''), \
             COALESCE(g.genre, ''), s.name || ' ' || s.full_name \
             FROM games g JOIN systems s ON s.id = g.system_id WHERE g.missing_since IS NULL",
        )?;
```

5. Ajouter dans `impl Library` (après `apply_import`) :

```rust
    /// Deletes games missing since before `before` (Unix seconds), with their data.
    pub fn purge_missing(&mut self, before: i64) -> Result<usize> {
        Ok(self.conn.execute(
            "DELETE FROM games WHERE missing_since IS NOT NULL AND missing_since < ?1",
            [before],
        )?)
    }
```

Dans `crates/gu-library/src/query.rs` :

- `filter_sql` : juste après `let mut conds: Vec<&str> = vec!["1 = 1"];`, ajouter `conds.push("g.missing_since IS NULL");`.
- `systems()` : dans les deux sous-requêtes, remplacer `WHERE g.system_id = s.id AND g.hidden = 0` par `WHERE g.system_id = s.id AND g.hidden = 0 AND g.missing_since IS NULL`.
- `collections()` : dans les deux sous-requêtes, remplacer `WHERE cg.collection_id = c.id AND g.hidden = 0` par `WHERE cg.collection_id = c.id AND g.hidden = 0 AND g.missing_since IS NULL`.

Dans `crates/gu-library/src/search.rs` :

- `search` : remplacer `WHERE games_fts MATCH ?1 AND g.hidden = 0 \` par `WHERE games_fts MATCH ?1 AND g.hidden = 0 AND g.missing_since IS NULL \`.
- `similar` : remplacer `FROM games g LEFT JOIN game_user u ON u.game_id = g.id WHERE g.hidden = 0 \` par `FROM games g LEFT JOIN game_user u ON u.game_id = g.id WHERE g.hidden = 0 AND g.missing_since IS NULL \`.

- [ ] **Step 6: Réglage et purge à l'import**

Dans `crates/gu-app/src/settings.rs`, ajouter le champ à `Settings` (après `input`) :

```rust
    pub library: LibrarySettings,
```

et la structure :

```rust
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct LibrarySettings {
    /// A game missing from its folder is deleted, with its data, after this many days.
    pub purge_missing_after_days: u32,
}

impl Default for LibrarySettings {
    fn default() -> Self {
        Self {
            purge_missing_after_days: 30,
        }
    }
}
```

avec, dans le module de tests de ce fichier :

```rust
    #[test]
    fn library_defaults() {
        let s: Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(s.library.purge_missing_after_days, 30);
    }
```

Dans `crates/gu-app/src/pipeline.rs`, fin de `run_import` :

```rust
    paths.ensure_dirs()?;
    let mut lib = Library::open(&paths.db_path())?;
    let now = chrono::Utc::now().timestamp();
    let mut report = lib.apply_import(&batch, now)?;
    let days = i64::from(settings.library.purge_missing_after_days);
    report.purged = lib.purge_missing(now - days * 86_400)?;
    Ok((report, warnings))
```

- [ ] **Step 7: Lancer les tests**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-library -p gu-app`
Expected: PASS (dont `absent_games_are_kept_hidden_then_purged`, `adds_updates_and_removes`, `library_defaults`).

- [ ] **Step 8: Commit**

```bash
export PATH="$HOME/.cargo/bin:$PATH"; cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
git add -A crates/gu-library crates/gu-app
git commit -m "feat(library): soft delete of missing games, purge after N days"
```

---

### Task 2: Sessions, temps de jeu, choix d'émulateur et de disque, file ES-DE (gu-library)

**Files:**
- Create: `crates/gu-library/src/user.rs`
- Modify: `crates/gu-library/src/lib.rs` (module, exports)
- Modify: `crates/gu-library/src/query.rs` (`GameDetail`, `game()`, `toggle_favorite`)

- [ ] **Step 1: Écrire les tests qui échouent**

Créer `crates/gu-library/src/user.rs` avec seulement le module de tests :

```rust
//! GameUnite's own data: sessions, play time, emulator and disc choices, ES-DE write-back queue.

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ImportBatch, ImportGame, ImportSystem, Library};
    use gu_core::SystemInfo;
    use std::path::PathBuf;

    fn lib() -> (Library, GameId, GameId) {
        let mut lib = Library::open_in_memory().unwrap();
        let mut b = ImportGame::new("B.zip", "Bravo", "esde");
        b.alt_emulator = Some("Snes9x 2010".into());
        let batch = ImportBatch {
            systems: vec![ImportSystem {
                info: SystemInfo {
                    id: "snes".into(),
                    name: "SNES".into(),
                    full_name: "Super Nintendo".into(),
                    manufacturer: None,
                    year: None,
                    rom_dir: PathBuf::from("D:/roms/snes"),
                    extensions: vec![".zip".into()],
                    platform_ids: vec![],
                    sort_order: 0,
                    hidden: false,
                },
                alt_emulator: Some("bsnes".into()),
                games: vec![ImportGame::new("A.zip", "Alpha", "esde"), b],
            }],
            collections: vec![],
        };
        lib.apply_import(&batch, 1).unwrap();
        let a = lib.game_id("snes", "A.zip").unwrap().unwrap();
        let b = lib.game_id("snes", "B.zip").unwrap().unwrap();
        (lib, a, b)
    }

    #[test]
    fn sessions_count_launches_and_play_time() {
        let (mut lib, a, _) = lib();
        let s = lib.session_start(a, Some("Snes9x"), 1_000).unwrap();
        let d = lib.game(a).unwrap().unwrap();
        assert_eq!(d.summary.play_count, 1);
        assert_eq!(d.summary.last_played, Some(1_000));
        let end = lib.session_end(s, 1_090, Some(0), true).unwrap();
        assert_eq!(
            end,
            SessionEnd {
                game_id: a,
                duration_s: 90,
                playtime_s: 90
            }
        );
        let s = lib.session_start(a, None, 2_000).unwrap();
        let end = lib.session_end(s, 2_010, None, false).unwrap();
        assert_eq!(end.playtime_s, 90, "play time not counted");
        let d = lib.game(a).unwrap().unwrap();
        assert_eq!((d.summary.play_count, d.summary.last_played), (2, Some(2_010)));
        assert_eq!(lib.last_played().unwrap(), Some(a));
    }

    #[test]
    fn emulator_choices_and_reset() {
        let (mut lib, a, b) = lib();
        let p = lib.launch_prefs(b).unwrap().unwrap();
        assert_eq!(
            p.emulator_prefs(),
            [None, Some("Snes9x 2010"), None, Some("bsnes")]
        );
        lib.set_game_emulator(b, Some("Snes9x")).unwrap();
        lib.set_system_emulator("snes", Some("Mesen-S")).unwrap();
        let p = lib.launch_prefs(b).unwrap().unwrap();
        assert_eq!(
            p.emulator_prefs(),
            [Some("Snes9x"), Some("Snes9x 2010"), Some("Mesen-S"), Some("bsnes")]
        );
        assert_eq!(
            lib.game(b).unwrap().unwrap().emulator_override.as_deref(),
            Some("Snes9x")
        );
        // "Default" also clears ES-DE's choices.
        lib.set_game_emulator(b, None).unwrap();
        lib.set_system_emulator("snes", None).unwrap();
        let p = lib.launch_prefs(b).unwrap().unwrap();
        assert_eq!(p.emulator_prefs(), [None, None, None, None]);
        assert_eq!(lib.system_emulator("snes").unwrap(), (None, None));

        lib.set_disc_choice(a, Some("discs/A (Disc 2).cue")).unwrap();
        assert_eq!(
            lib.launch_prefs(a).unwrap().unwrap().disc_choice.as_deref(),
            Some("discs/A (Disc 2).cue")
        );
        assert_eq!(
            lib.game(a).unwrap().unwrap().disc_choice.as_deref(),
            Some("discs/A (Disc 2).cue")
        );
    }

    #[test]
    fn esde_queue_lists_and_clears_changes() {
        let (mut lib, a, b) = lib();
        assert_eq!(lib.esde_dirty().unwrap(), EsdeDirty::default());
        lib.toggle_favorite(a).unwrap();
        let s = lib.session_start(b, None, 5_000).unwrap();
        lib.session_end(s, 5_060, Some(0), true).unwrap();
        lib.set_system_emulator("snes", Some("Mesen-S")).unwrap();
        let d = lib.esde_dirty().unwrap();
        assert_eq!(d.games.len(), 2);
        let ga = d.games.iter().find(|g| g.id == a).unwrap();
        assert!(ga.favorite && ga.play_count == 0);
        assert_eq!(ga.fields, vec!["favorite"]);
        let gb = d.games.iter().find(|g| g.id == b).unwrap();
        assert_eq!(gb.fields, vec!["play"]);
        assert_eq!(
            (gb.play_count, gb.playtime_s, gb.last_played),
            (1, 60, Some(5_060))
        );
        assert_eq!(gb.altemulator.as_deref(), Some("Snes9x 2010"), "ES-DE value kept");
        assert_eq!(
            d.systems,
            vec![("snes".to_string(), Some("Mesen-S".to_string()))]
        );
        lib.clear_esde_dirty(&[a, b], &["snes".to_string()]).unwrap();
        assert_eq!(lib.esde_dirty().unwrap(), EsdeDirty::default());
    }

    #[test]
    fn missing_games_are_not_continued() {
        let (mut lib, a, _) = lib();
        let s = lib.session_start(a, None, 10).unwrap();
        lib.session_end(s, 20, None, true).unwrap();
        lib.conn
            .execute("UPDATE games SET missing_since = 30 WHERE id = ?1", [a])
            .unwrap();
        assert_eq!(lib.last_played().unwrap(), None);
    }
}
```

Dans `crates/gu-library/src/lib.rs`, ajouter `pub mod user;` et l'export :

```rust
pub use user::{DirtyGame, EsdeDirty, LaunchPrefs, SessionEnd};
```

- [ ] **Step 2: Lancer les tests pour les voir échouer**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-library user::`
Expected: FAIL à la compilation (`SessionEnd`, `session_start`… n'existent pas).

- [ ] **Step 3: Implémenter `user.rs`**

Au-dessus du module de tests de `crates/gu-library/src/user.rs` :

```rust
use crate::{Library, Result};
use gu_core::GameId;
use rusqlite::{params, OptionalExtension};

/// What launching a game needs from the library.
#[derive(Debug, Clone, PartialEq)]
pub struct LaunchPrefs {
    pub system_id: String,
    pub path: String,
    pub name: String,
    pub is_dir: bool,
    pub folderlink: Option<String>,
    pub launch_uri: Option<String>,
    pub install_dir: Option<String>,
    /// GameUnite's choice for this game.
    pub game_override: Option<String>,
    /// ES-DE's `<altemulator>`.
    pub game_alt: Option<String>,
    /// GameUnite's choice for the system.
    pub system_override: Option<String>,
    /// ES-DE's `<alternativeEmulator>`.
    pub system_alt: Option<String>,
    /// Disc of a `.m3u` game to start instead of the playlist.
    pub disc_choice: Option<String>,
}

impl LaunchPrefs {
    /// Emulator labels in priority order, for `gu_launcher::choose_command`.
    pub fn emulator_prefs(&self) -> [Option<&str>; 4] {
        [
            self.game_override.as_deref(),
            self.game_alt.as_deref(),
            self.system_override.as_deref(),
            self.system_alt.as_deref(),
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SessionEnd {
    pub game_id: GameId,
    pub duration_s: i64,
    /// Total play time of the game after this session.
    pub playtime_s: i64,
}

/// A game whose ES-DE fields must be written back.
#[derive(Debug, Clone, PartialEq)]
pub struct DirtyGame {
    pub id: GameId,
    pub system_id: String,
    pub path: String,
    pub name: String,
    /// A `<folder>` entry in the gamelist (folder game with a `<folderlink>`).
    pub folder: bool,
    pub favorite: bool,
    pub play_count: i64,
    pub playtime_s: i64,
    pub last_played: Option<i64>,
    /// GameUnite's choice, else ES-DE's.
    pub altemulator: Option<String>,
    /// Queued groups of fields, sorted: `emulator`, `favorite`, `play`.
    pub fields: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct EsdeDirty {
    pub games: Vec<DirtyGame>,
    /// `(system, <alternativeEmulator>)`
    pub systems: Vec<(String, Option<String>)>,
}

impl Library {
    pub fn launch_prefs(&self, id: GameId) -> Result<Option<LaunchPrefs>> {
        Ok(self
            .conn
            .query_row(
                "SELECT g.system_id, g.path, g.name, g.is_dir, g.folderlink, g.launch_uri, g.install_dir, \
                 u.emulator_override, g.alt_emulator, s.emulator_override, s.alt_emulator, u.disc_choice \
                 FROM games g JOIN systems s ON s.id = g.system_id \
                 LEFT JOIN game_user u ON u.game_id = g.id WHERE g.id = ?1",
                [id],
                |r| {
                    Ok(LaunchPrefs {
                        system_id: r.get(0)?,
                        path: r.get(1)?,
                        name: r.get(2)?,
                        is_dir: r.get(3)?,
                        folderlink: r.get(4)?,
                        launch_uri: r.get(5)?,
                        install_dir: r.get(6)?,
                        game_override: r.get(7)?,
                        game_alt: r.get(8)?,
                        system_override: r.get(9)?,
                        system_alt: r.get(10)?,
                        disc_choice: r.get(11)?,
                    })
                },
            )
            .optional()?)
    }

    /// `(GameUnite's choice, ES-DE's <alternativeEmulator>)` of a system.
    pub fn system_emulator(&self, system: &str) -> Result<(Option<String>, Option<String>)> {
        Ok(self
            .conn
            .query_row(
                "SELECT emulator_override, alt_emulator FROM systems WHERE id = ?1",
                [system],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?
            .unwrap_or((None, None)))
    }

    /// Queues a group of ES-DE fields (`favorite`, `play`, `emulator`) of a game.
    pub(crate) fn mark_dirty(&self, id: GameId, field: &str) -> Result<()> {
        self.conn.execute(
            "INSERT OR IGNORE INTO esde_dirty (game_id, field) VALUES (?1, ?2)",
            params![id, field],
        )?;
        Ok(())
    }

    /// `Some(label)`: that emulator for this game. `None`: back to the system's choice;
    /// ES-DE's `<altemulator>` is cleared too, or "default" would never be.
    pub fn set_game_emulator(&mut self, id: GameId, label: Option<&str>) -> Result<()> {
        self.conn.execute(
            "INSERT INTO game_user (game_id, emulator_override) VALUES (?1, ?2) \
             ON CONFLICT(game_id) DO UPDATE SET emulator_override = excluded.emulator_override",
            params![id, label],
        )?;
        if label.is_none() {
            self.conn
                .execute("UPDATE games SET alt_emulator = NULL WHERE id = ?1", [id])?;
        }
        self.mark_dirty(id, "emulator")
    }

    /// Same for a whole system (`<alternativeEmulator>` of its gamelist).
    pub fn set_system_emulator(&mut self, system: &str, label: Option<&str>) -> Result<()> {
        self.conn.execute(
            "UPDATE systems SET emulator_override = ?2 WHERE id = ?1",
            params![system, label],
        )?;
        if label.is_none() {
            self.conn
                .execute("UPDATE systems SET alt_emulator = NULL WHERE id = ?1", [system])?;
        }
        self.conn.execute(
            "INSERT OR IGNORE INTO esde_dirty_systems (system_id) VALUES (?1)",
            [system],
        )?;
        Ok(())
    }

    /// Disc (path relative to the system folder) to start instead of the `.m3u`, or `None`.
    pub fn set_disc_choice(&mut self, id: GameId, disc: Option<&str>) -> Result<()> {
        self.conn.execute(
            "INSERT INTO game_user (game_id, disc_choice) VALUES (?1, ?2) \
             ON CONFLICT(game_id) DO UPDATE SET disc_choice = excluded.disc_choice",
            params![id, disc],
        )?;
        Ok(())
    }

    /// Counts a launch (ES-DE counts at launch too) and opens a session. Returns its id.
    pub fn session_start(&mut self, id: GameId, emulator: Option<&str>, now: i64) -> Result<i64> {
        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT INTO game_user (game_id, play_count, last_played) VALUES (?1, 1, ?2) \
             ON CONFLICT(game_id) DO UPDATE SET play_count = play_count + 1, last_played = ?2",
            params![id, now],
        )?;
        tx.execute(
            "INSERT INTO play_sessions (game_id, started_at, emulator) VALUES (?1, ?2, ?3)",
            params![id, now, emulator],
        )?;
        let session = tx.last_insert_rowid();
        tx.execute(
            "INSERT OR IGNORE INTO esde_dirty (game_id, field) VALUES (?1, 'play')",
            [id],
        )?;
        tx.commit()?;
        Ok(session)
    }

    /// Closes a session; its duration is added to the play time when `count_playtime`.
    pub fn session_end(
        &mut self,
        session: i64,
        now: i64,
        exit_code: Option<i32>,
        count_playtime: bool,
    ) -> Result<SessionEnd> {
        let tx = self.conn.transaction()?;
        let (game_id, started): (i64, i64) = tx.query_row(
            "SELECT game_id, started_at FROM play_sessions WHERE id = ?1",
            [session],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        let duration = (now - started).max(0);
        tx.execute(
            "UPDATE play_sessions SET ended_at = ?2, exit_code = ?3 WHERE id = ?1",
            params![session, now, exit_code],
        )?;
        let added = if count_playtime { duration } else { 0 };
        tx.execute(
            "UPDATE game_user SET playtime_s = playtime_s + ?2, last_played = ?3 WHERE game_id = ?1",
            params![game_id, added, now],
        )?;
        tx.execute(
            "INSERT OR IGNORE INTO esde_dirty (game_id, field) VALUES (?1, 'play')",
            [game_id],
        )?;
        let playtime: i64 = tx.query_row(
            "SELECT playtime_s FROM game_user WHERE game_id = ?1",
            [game_id],
            |r| r.get(0),
        )?;
        tx.commit()?;
        Ok(SessionEnd {
            game_id,
            duration_s: duration,
            playtime_s: playtime,
        })
    }

    /// The visible game played last (`--continue`).
    pub fn last_played(&self) -> Result<Option<GameId>> {
        Ok(self
            .conn
            .query_row(
                "SELECT g.id FROM games g JOIN game_user u ON u.game_id = g.id \
                 WHERE u.last_played IS NOT NULL AND g.hidden = 0 AND g.missing_since IS NULL \
                 AND g.system_id IN (SELECT id FROM systems WHERE hidden = 0) \
                 ORDER BY u.last_played DESC LIMIT 1",
                [],
                |r| r.get(0),
            )
            .optional()?)
    }

    /// Changes waiting to be written back to ES-DE.
    pub fn esde_dirty(&self) -> Result<EsdeDirty> {
        let mut stmt = self.conn.prepare(
            "SELECT g.id, g.system_id, g.path, g.name, g.folderlink IS NOT NULL, \
             COALESCE(u.favorite, 0), COALESCE(u.play_count, 0), COALESCE(u.playtime_s, 0), \
             u.last_played, COALESCE(u.emulator_override, g.alt_emulator), \
             (SELECT group_concat(d.field, ',') FROM esde_dirty d WHERE d.game_id = g.id) \
             FROM games g LEFT JOIN game_user u ON u.game_id = g.id \
             WHERE g.id IN (SELECT game_id FROM esde_dirty) ORDER BY g.system_id, g.path",
        )?;
        let games = stmt
            .query_map([], |r| {
                Ok(DirtyGame {
                    id: r.get(0)?,
                    system_id: r.get(1)?,
                    path: r.get(2)?,
                    name: r.get(3)?,
                    folder: r.get(4)?,
                    favorite: r.get(5)?,
                    play_count: r.get(6)?,
                    playtime_s: r.get(7)?,
                    last_played: r.get(8)?,
                    altemulator: r.get(9)?,
                    fields: {
                        let s: String = r.get(10)?;
                        let mut f: Vec<String> = s.split(',').map(String::from).collect();
                        f.sort();
                        f
                    },
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        let mut stmt = self.conn.prepare(
            "SELECT s.id, COALESCE(s.emulator_override, s.alt_emulator) \
             FROM esde_dirty_systems d JOIN systems s ON s.id = d.system_id ORDER BY s.id",
        )?;
        let systems = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(EsdeDirty { games, systems })
    }

    pub fn clear_esde_dirty(&mut self, games: &[GameId], systems: &[String]) -> Result<()> {
        let tx = self.conn.transaction()?;
        for g in games {
            tx.execute("DELETE FROM esde_dirty WHERE game_id = ?1", [g])?;
        }
        for s in systems {
            tx.execute("DELETE FROM esde_dirty_systems WHERE system_id = ?1", [s])?;
        }
        tx.commit()?;
        Ok(())
    }
}
```

- [ ] **Step 4: Fiche et favori**

Dans `crates/gu-library/src/query.rs` :

1. `GameDetail` gagne deux champs (après `install_dir`) :

```rust
    /// Emulator chosen in GameUnite for this game.
    pub emulator_override: Option<String>,
    /// Disc chosen for a `.m3u` game.
    pub disc_choice: Option<String>,
```

2. Dans `game()`, la requête et la construction deviennent :

```rust
        let mut detail = self.conn.query_row(
            "SELECT g.path, g.is_dir, g.description, g.release_date, g.developer, g.publisher, g.players_min, \
             g.launch_uri, g.alt_emulator, g.folderlink, g.install_dir, u.emulator_override, u.disc_choice \
             FROM games g LEFT JOIN game_user u ON u.game_id = g.id WHERE g.id = ?1",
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
                    install_dir: r.get(10)?,
                    emulator_override: r.get(11)?,
                    disc_choice: r.get(12)?,
                    collections: Vec::new(),
                })
            },
        )?;
```

3. `toggle_favorite` met le jeu dans la file ES-DE :

```rust
    /// Returns the new favorite state.
    pub fn toggle_favorite(&mut self, id: GameId) -> Result<bool> {
        let on = self.conn.query_row(
            "INSERT INTO game_user (game_id, favorite) VALUES (?1, 1) \
             ON CONFLICT(game_id) DO UPDATE SET favorite = 1 - favorite RETURNING favorite",
            params![id],
            |r| r.get(0),
        )?;
        self.mark_dirty(id, "favorite")?;
        Ok(on)
    }
```

- [ ] **Step 5: Lancer les tests**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-library`
Expected: PASS. `cargo test` réécrit aussi `ui/src/lib/bindings/GameDetail.ts` (deux champs de plus).

- [ ] **Step 6: Commit**

```bash
export PATH="$HOME/.cargo/bin:$PATH"; cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
git add -A crates/gu-library ui/src/lib/bindings
git commit -m "feat(library): sessions, play time, emulator and disc choices, ES-DE write-back queue"
```

---

### Task 3: Variables restantes et choix ordonné de l'émulateur (gu-launcher)

**Files:**
- Modify: `crates/gu-launcher/src/command.rs`
- Modify: `crates/gu-launcher/src/lib.rs` (`LaunchError::Unsupported` retiré)
- Modify: `crates/gu-launcher/src/spawn.rs` (test : `entry_dir`)
- Modify: `crates/gu-app/src/resolve.rs` (appel provisoire, réécrit à la tâche 12)

- [ ] **Step 1: Écrire les tests qui échouent**

Dans `crates/gu-launcher/src/command.rs`, module `tests` :

1. Ajouter `entry_dir: None,` à `LaunchContext` dans la fonction `ctx` et dans le test `inject_reads_the_commands_file_next_to_the_game`.
2. Remplacer le test `unknown_and_unsupported_variables_fail` par :

```rust
    #[test]
    fn unknown_variables_fail() {
        let rules = parse_find_rules(RULES).unwrap();
        let e = env();
        assert!(
            matches!(resolve("%EMULATOR_RETROARCH% %FOO%", &ctx(&rules, "a.zip"), &e), Err(LaunchError::UnknownVariable(v)) if v == "%FOO%")
        );
        assert!(matches!(
            resolve("%EMULATOR_NOPE% %ROM%", &ctx(&rules, "a.zip"), &e),
            Err(LaunchError::NoRuleForEmulator(_))
        ));
        assert!(matches!(
            resolve(r"x.exe %CORE_RETROARCH%\a.dll", &ctx(&rules, "a.zip"), &e),
            Err(LaunchError::NeedsEmulator(_))
        ));
    }

    #[test]
    fn rpcs3_game_id_stays_for_rpcs3() {
        let rules = parse_find_rules(RULES).unwrap();
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(tmp.path().join("Demon's Souls.ps3"), "BLUS30443\r\n").unwrap();
        let c = LaunchContext {
            rom_root: tmp.path(),
            system_dir: tmp.path(),
            game_path: "Demon's Souls.ps3",
            entry_dir: None,
            espath: Some(Path::new(r"C:\ES")),
            rules: &rules,
        };
        let r = resolve(
            "%EMULATOR_RETROARCH% --no-gui %RPCS3_GAMEID%:%INJECT%=%BASENAME%.ps3",
            &c,
            &env(),
        )
        .unwrap();
        assert_eq!(r.args, "--no-gui %RPCS3_GAMEID%:BLUS30443");
    }

    #[test]
    fn game_entry_dir_is_the_folder_of_a_folder_game() {
        let rules = parse_find_rules(RULES).unwrap();
        let t = "%STARTDIR%=%GAMEENTRYDIR% %EMULATOR_RETROARCH% %ROM%";
        let folder = PathBuf::from(r"D:\roms\snes\Mario Party 10");
        let c = LaunchContext {
            game_path: "Mario Party 10/code/x.rpx",
            entry_dir: Some(&folder),
            ..ctx(&rules, "")
        };
        let r = resolve(t, &c, &env()).unwrap();
        assert_eq!(r.start_dir, Some(folder.clone()));
        let r = resolve(t, &ctx(&rules, "sub/a.zip"), &env()).unwrap();
        assert_eq!(r.start_dir, Some(PathBuf::from(r"D:\roms\snes\sub")));
    }
```

3. Remplacer le test `choose_command_prefers_game_then_system_alternative` par :

```rust
    #[test]
    fn choose_command_takes_the_first_known_label() {
        let cmd = |l: &str| CommandDef {
            label: Some(l.into()),
            template: l.into(),
        };
        let sys = SystemDef {
            name: "psx".into(),
            full_name: "PlayStation".into(),
            path: String::new(),
            extensions: vec![],
            commands: vec![cmd("Beetle PSX"), cmd("Beetle PSX HW"), cmd("DuckStation")],
            platforms: vec![],
        };
        let pick = |prefs: &[Option<&str>]| choose_command(&sys, prefs).unwrap().template.clone();
        assert_eq!(pick(&[]), "Beetle PSX");
        assert_eq!(pick(&[None, None, None, Some("Beetle PSX HW")]), "Beetle PSX HW");
        assert_eq!(
            pick(&[Some("DuckStation"), Some("Beetle PSX HW")]),
            "DuckStation"
        );
        assert_eq!(
            pick(&[Some("Gone"), None, Some("Beetle PSX HW")]),
            "Beetle PSX HW",
            "unknown labels are skipped"
        );
        let empty = SystemDef {
            commands: vec![],
            ..sys.clone()
        };
        assert!(matches!(
            choose_command(&empty, &[]),
            Err(LaunchError::NoCommand(_))
        ));
    }
```

(Si `SystemDef` ne dérive pas `Clone`, l'ajouter à son `derive` dans `crates/gu-esde/src/systems.rs`.)

Dans `crates/gu-launcher/src/spawn.rs`, test `escaped_rom_path_with_specials_launches`, ajouter `entry_dir: None,` au `LaunchContext`.

- [ ] **Step 2: Lancer les tests pour les voir échouer**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-launcher`
Expected: FAIL à la compilation (`entry_dir` inconnu, `choose_command` prend 3 arguments).

- [ ] **Step 3: Implémenter**

Dans `crates/gu-launcher/src/command.rs` :

1. Remplacer `KNOWN` et `UNSUPPORTED` par :

```rust
const KNOWN: [&str; 11] = [
    "%ROM%",
    "%ROMRAW%",
    "%ROMPATH%",
    "%BASENAME%",
    "%FILENAME%",
    "%GAMEDIR%",
    "%GAMEDIRRAW%",
    "%GAMEENTRYDIR%",
    "%EMUDIR%",
    "%ESPATH%",
    // Left as is: RPCS3 reads `%RPCS3_GAMEID%:<serial>` itself.
    "%RPCS3_GAMEID%",
];
```

2. `LaunchContext` gagne (après `game_path`) :

```rust
    /// The gamelist entry when it is a folder (folder game, `<folderlink>`): `%GAMEENTRYDIR%`.
    pub entry_dir: Option<&'a Path>,
```

3. `choose_command` devient :

```rust
/// First label of `prefs` that the system has, else its first command. Callers pass, in order:
/// GameUnite's game choice, ES-DE's `<altemulator>`, GameUnite's system choice,
/// ES-DE's `<alternativeEmulator>`.
pub fn choose_command<'s>(
    sys: &'s SystemDef,
    prefs: &[Option<&str>],
) -> Result<&'s CommandDef, LaunchError> {
    let first = sys
        .commands
        .first()
        .ok_or_else(|| LaunchError::NoCommand(sys.name.clone()))?;
    for label in prefs.iter().flatten() {
        if let Some(c) = sys
            .commands
            .iter()
            .find(|c| c.label.as_deref() == Some(*label))
        {
            return Ok(c);
        }
    }
    Ok(first)
}
```

4. Dans `resolve`, supprimer le bloc `if let Some(u) = UNSUPPORTED.iter()…` ; après `let game_dir = …;`, ajouter :

```rust
    let entry_dir = ctx.entry_dir.map(win).unwrap_or_else(|| game_dir.clone());
```

et dans la fermeture `subst`, juste avant `.replace("%GAMEDIRRAW%", &game_dir)` :

```rust
            .replace("%GAMEENTRYDIR%", &quote(&entry_dir))
```

Dans `crates/gu-launcher/src/lib.rs`, supprimer la variante :

```rust
    #[error("variable {0} is not supported yet (milestone 2)")]
    Unsupported(String),
```

Dans `crates/gu-app/src/resolve.rs` (réécrit à la tâche 12), adapter pour compiler :

```rust
    let cmd = choose_command(def, &[game_alt.as_deref(), sys_alt.as_deref()])?;
```

et ajouter `entry_dir: None,` au `LaunchContext`.

- [ ] **Step 4: Lancer les tests**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-launcher -p gu-app`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
export PATH="$HOME/.cargo/bin:$PATH"; cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
git add -A crates
git commit -m "feat(launcher): %RPCS3_GAMEID%, %GAMEENTRYDIR%, ordered emulator preferences"
```

---

### Task 4: Multi-disques (`.m3u`)

**Files:**
- Create: `crates/gu-esde/src/m3u.rs`
- Modify: `crates/gu-esde/src/lib.rs` (`pub mod m3u;`)
- Modify: `crates/gu-app/src/pipeline.rs` (disques masqués + test)

- [ ] **Step 1: Écrire les tests qui échouent**

`crates/gu-esde/src/m3u.rs` :

```rust
//! Multi-disc playlists: the `.m3u` is the game, its discs are not listed.

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn discs_relative_to_the_playlist() {
        let text = "\u{feff}Game (Disc 1).cue\r\n# comment\n\n  multi\\Game (Disc 2).cue  \n";
        assert_eq!(
            m3u_discs(text, "Game.m3u"),
            vec!["Game (Disc 1).cue", "multi/Game (Disc 2).cue"]
        );
        assert_eq!(
            m3u_discs("../_hidden/multi-disc/A (Disc 1).chd\n./B.chd\n", "rpg/A.m3u"),
            vec!["_hidden/multi-disc/A (Disc 1).chd", "rpg/B.chd"]
        );
    }

    #[test]
    fn absolute_paths_and_escapes_are_skipped() {
        let text = "C:\\Games\\x.cue\n/abs.cue\n../../out.cue\n";
        assert!(m3u_discs(text, "sub/A.m3u").is_empty());
    }

    #[test]
    fn m3u_extension() {
        assert!(is_m3u("FF VII.M3U"));
        assert!(!is_m3u("FF VII (Disc 1).cue"));
    }
}
```

Ajouter `pub mod m3u;` dans `crates/gu-esde/src/lib.rs`.

- [ ] **Step 2: Lancer les tests pour les voir échouer**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-esde m3u`
Expected: FAIL à la compilation (`m3u_discs` absent).

- [ ] **Step 3: Implémenter**

Au-dessus des tests de `m3u.rs` :

```rust
pub fn is_m3u(path: &str) -> bool {
    path.to_lowercase().ends_with(".m3u")
}

/// Discs listed in an `.m3u`, relative to the system folder with `/` separators.
/// `m3u_rel` is the playlist's own path relative to the system folder. Blank lines, comments,
/// absolute paths and paths leaving the system folder are skipped.
pub fn m3u_discs(text: &str, m3u_rel: &str) -> Vec<String> {
    let base: Vec<&str> = match m3u_rel.rsplit_once('/') {
        Some((dir, _)) => dir.split('/').collect(),
        None => Vec::new(),
    };
    text.lines()
        .filter_map(|line| {
            let line = line.trim().trim_start_matches('\u{feff}').trim();
            if line.is_empty() || line.starts_with('#') {
                return None;
            }
            let line = line.replace('\\', "/");
            if line.starts_with('/') || line.as_bytes().get(1) == Some(&b':') {
                return None;
            }
            let mut parts: Vec<&str> = base.clone();
            for seg in line.split('/') {
                match seg {
                    "" | "." => {}
                    ".." => {
                        parts.pop()?;
                    }
                    s => parts.push(s),
                }
            }
            Some(parts.join("/"))
        })
        .collect()
}
```

- [ ] **Step 4: Masquer les disques à l'import**

Dans `crates/gu-app/src/pipeline.rs`, ajouter `use gu_esde::m3u::{is_m3u, m3u_discs};`, puis dans `build_batch` remplacer la construction de `games` (`let games: Vec<ImportGame> = scan_system(…)…collect();`) par :

```rust
        let roms = scan_system(&dir, &def.extensions, &skip, &folder_games);
        // The `.m3u` is the game: the discs it lists are not (spec §6.1).
        let discs: HashSet<String> = roms
            .iter()
            .filter(|r| !r.is_dir && is_m3u(&r.rel_path))
            .filter_map(|r| std::fs::read(dir.join(&r.rel_path)).ok().map(|b| (r, b)))
            .flat_map(|(r, b)| m3u_discs(&String::from_utf8_lossy(&b), &r.rel_path))
            .map(|p| p.to_lowercase())
            .collect();
        let games: Vec<ImportGame> = roms
            .iter()
            .filter(|rom| !discs.contains(&rom.rel_path.to_lowercase()))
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

Test dans le module `tests` de `pipeline.rs` :

```rust
    #[test]
    fn discs_of_a_playlist_are_not_games() {
        let tmp = tempfile::tempdir().unwrap();
        let psx = tmp.path().join("roms/psx");
        std::fs::create_dir_all(psx.join("multi")).unwrap();
        std::fs::create_dir_all(tmp.path().join("data/gamelists")).unwrap();
        std::fs::write(
            psx.join("Final Fantasy VII.m3u"),
            "multi/Final Fantasy VII (Disc 1).cue\nmulti/Final Fantasy VII (Disc 2).cue\n",
        )
        .unwrap();
        for f in [
            "multi/Final Fantasy VII (Disc 1).cue",
            "multi/Final Fantasy VII (Disc 2).cue",
            "Vagrant Story.cue",
        ] {
            std::fs::write(psx.join(f), "").unwrap();
        }
        let src = Sources {
            location: Some(EsdeLocation {
                data_dir: tmp.path().join("data"),
                install_dir: None,
            }),
            esde_settings: EsdeSettings::default(),
            rom_root: tmp.path().join("roms"),
            media_root: tmp.path().join("media"),
            systems: vec![SystemDef {
                name: "psx".into(),
                full_name: "PlayStation".into(),
                path: "%ROMPATH%/psx".into(),
                extensions: vec![".cue".into(), ".m3u".into()],
                commands: Vec::new(),
                platforms: vec!["psx".into()],
            }],
            rules: FindRules::default(),
            warnings: Vec::new(),
        };
        let (batch, _) = build_batch(&src, &[], true);
        let paths: Vec<_> = batch.systems[0].games.iter().map(|g| g.path.as_str()).collect();
        assert_eq!(paths, vec!["Final Fantasy VII.m3u", "Vagrant Story.cue"]);
    }
```

- [ ] **Step 5: Lancer les tests**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-esde -p gu-app`
Expected: PASS.

- [ ] **Step 6: Commit**

```bash
export PATH="$HOME/.cargo/bin:$PATH"; cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
git add -A crates
git commit -m "feat(esde): m3u playlists, discs hidden from the library"
```

---

### Task 5: Processus d'une partie : objets de tâche, liste des processus, fermeture (gu-launcher)

**Files:**
- Modify: `Cargo.toml` (dépendance `windows`)
- Modify: `crates/gu-launcher/Cargo.toml`
- Create: `crates/gu-launcher/src/platform/mod.rs`, `crates/gu-launcher/src/platform/windows.rs`, `crates/gu-launcher/src/platform/other.rs`
- Create: `crates/gu-launcher/src/process.rs`
- Modify: `crates/gu-launcher/src/lib.rs`

- [ ] **Step 1: Dépendances**

Dans `Cargo.toml` (racine), section `[workspace.dependencies]` :

```toml
windows = { version = "0.62", features = [
    "Win32_Foundation",
    "Win32_Security",
    "Win32_System_Console",
    "Win32_System_Diagnostics_ToolHelp",
    "Win32_System_JobObjects",
    "Win32_System_Threading",
    "Win32_UI_Input_KeyboardAndMouse",
    "Win32_UI_WindowsAndMessaging",
] }
```

Dans `crates/gu-launcher/Cargo.toml`, section `[target.'cfg(windows)'.dependencies]`, ajouter `windows.workspace = true`.

- [ ] **Step 2: Écrire les tests qui échouent**

`crates/gu-launcher/src/process.rs`, d'abord les tests seuls :

```rust
//! A game's processes: job object for emulators, install folder for store games.

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use crate::command::Resolved;
    use std::time::{Duration, Instant};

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

    fn until(mut f: impl FnMut() -> bool, max: Duration) -> bool {
        let t = Instant::now();
        while t.elapsed() < max {
            if f() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        false
    }

    #[test]
    fn children_keep_the_game_running_after_the_parent_exits() {
        let mut t = Tracked::spawn(&cmd(r#"/C start "" /B ping -n 3 127.0.0.1"#)).unwrap();
        assert!(until(|| t.exit_code().is_some(), Duration::from_secs(5)));
        assert!(t.running(), "ping is still in the job");
        assert!(until(|| !t.running(), Duration::from_secs(10)));
        assert_eq!(t.exit_code(), Some(0));
    }

    #[test]
    fn kill_ends_the_whole_job() {
        let mut t = Tracked::spawn(&cmd("/C ping -n 30 127.0.0.1")).unwrap();
        assert!(t.running());
        assert!(!t.pids().is_empty());
        t.kill();
        assert!(until(|| !t.running(), Duration::from_secs(5)));
    }

    #[test]
    fn exit_code_of_a_short_process() {
        let mut t = Tracked::spawn(&cmd("/C exit 3")).unwrap();
        assert!(until(|| !t.running(), Duration::from_secs(5)));
        assert_eq!(t.exit_code(), Some(3));
    }

    #[test]
    fn finds_processes_under_a_folder_and_by_name() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("Game Folder");
        std::fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("game.exe");
        std::fs::copy(r"C:\Windows\System32\cmd.exe", &exe).unwrap();
        let mut child = std::process::Command::new(&exe)
            .args(["/C", "ping -n 4 127.0.0.1 >nul"])
            .spawn()
            .unwrap();
        assert!(until(
            || pids_under(tmp.path()).contains(&child.id()),
            Duration::from_secs(5)
        ));
        assert!(is_running("game.exe"));
        assert_eq!(close_windows(&[child.id()]), 0, "no window");
        terminate(&[child.id()]);
        let _ = child.wait();
        assert!(pids_under(tmp.path()).is_empty());
    }
}
```

Dans `crates/gu-launcher/src/lib.rs`, ajouter les modules et exports :

```rust
mod platform;
pub mod process;

pub use process::{close_windows, is_running, pids_under, terminate, Tracked};
```

- [ ] **Step 3: Lancer les tests pour les voir échouer**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-launcher process`
Expected: FAIL à la compilation (`Tracked`, `platform` absents).

- [ ] **Step 4: Implémenter la partie Windows**

`crates/gu-launcher/src/platform/mod.rs` :

```rust
//! What depends on the operating system. Only Windows is implemented in v1 (spec §4.4).

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use self::windows::*;

#[cfg(not(windows))]
mod other;
#[cfg(not(windows))]
pub use other::*;
```

`crates/gu-launcher/src/platform/windows.rs` :

```rust
//! Windows: job objects, process list, closing windows.

use std::io;
use std::os::windows::io::AsRawHandle;
use std::path::PathBuf;
use std::process::Child;
use windows::core::{BOOL, PCWSTR, PWSTR};
use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, LPARAM, WPARAM};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JobObjectBasicProcessIdList,
    QueryInformationJobObject, TerminateJobObject,
};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, TerminateProcess, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowThreadProcessId, IsWindowVisible, PostMessageW, WM_CLOSE,
};

/// A job object holding a game's processes. Without `KILL_ON_JOB_CLOSE`: closing it
/// (or GameUnite crashing) leaves the game running.
pub struct Job(isize);

impl Job {
    pub fn new() -> io::Result<Self> {
        let h = unsafe { CreateJobObjectW(None, PCWSTR::null()) }.map_err(io::Error::other)?;
        Ok(Self(h.0 as isize))
    }

    fn handle(&self) -> HANDLE {
        HANDLE(self.0 as *mut _)
    }

    pub fn assign(&self, child: &Child) -> io::Result<()> {
        unsafe { AssignProcessToJobObject(self.handle(), HANDLE(child.as_raw_handle())) }
            .map_err(io::Error::other)
    }

    /// Processes still alive in the job.
    pub fn pids(&self) -> Vec<u32> {
        #[repr(C)]
        struct List {
            assigned: u32,
            listed: u32,
            ids: [usize; 512],
        }
        let mut list = List {
            assigned: 0,
            listed: 0,
            ids: [0; 512],
        };
        let r = unsafe {
            QueryInformationJobObject(
                Some(self.handle()),
                JobObjectBasicProcessIdList,
                &mut list as *mut List as *mut _,
                std::mem::size_of::<List>() as u32,
                None,
            )
        };
        if r.is_err() && list.listed == 0 {
            return Vec::new();
        }
        list.ids[..(list.listed as usize).min(512)]
            .iter()
            .map(|&p| p as u32)
            .collect()
    }

    pub fn terminate(&self) {
        let _ = unsafe { TerminateJobObject(self.handle(), 1) };
    }
}

impl Drop for Job {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.handle()) };
    }
}

fn snapshot() -> Vec<PROCESSENTRY32W> {
    let mut out = Vec::new();
    let Ok(snap) = (unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }) else {
        return out;
    };
    let mut e: PROCESSENTRY32W = unsafe { std::mem::zeroed() };
    e.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
    let mut ok = unsafe { Process32FirstW(snap, &mut e) }.is_ok();
    while ok {
        out.push(e);
        ok = unsafe { Process32NextW(snap, &mut e) }.is_ok();
    }
    let _ = unsafe { CloseHandle(snap) };
    out
}

/// `(pid, executable file name)` of every process.
pub fn process_names() -> Vec<(u32, String)> {
    snapshot()
        .iter()
        .map(|e| {
            let len = e.szExeFile.iter().position(|&c| c == 0).unwrap_or(e.szExeFile.len());
            (e.th32ProcessID, String::from_utf16_lossy(&e.szExeFile[..len]))
        })
        .collect()
}

fn image_path(pid: u32) -> Option<PathBuf> {
    let h = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?;
    let mut buf = [0u16; 1024];
    let mut len = buf.len() as u32;
    let r = unsafe { QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len) };
    let _ = unsafe { CloseHandle(h) };
    r.ok()?;
    Some(PathBuf::from(String::from_utf16_lossy(&buf[..len as usize])))
}

/// `(pid, full executable path)` of every process this user may query.
pub fn processes() -> Vec<(u32, PathBuf)> {
    snapshot()
        .iter()
        .filter(|e| e.th32ProcessID != 0)
        .filter_map(|e| image_path(e.th32ProcessID).map(|p| (e.th32ProcessID, p)))
        .collect()
}

struct Search {
    pids: Vec<u32>,
    found: Vec<isize>,
}

unsafe extern "system" fn collect_window(hwnd: HWND, lp: LPARAM) -> BOOL {
    let search = unsafe { &mut *(lp.0 as *mut Search) };
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    if search.pids.contains(&pid) && unsafe { IsWindowVisible(hwnd) }.as_bool() {
        search.found.push(hwnd.0 as isize);
    }
    BOOL(1)
}

/// Sends `WM_CLOSE` to the visible top-level windows of `pids`; returns how many.
pub fn close_windows(pids: &[u32]) -> usize {
    let mut search = Search {
        pids: pids.to_vec(),
        found: Vec::new(),
    };
    let _ = unsafe {
        EnumWindows(
            Some(collect_window),
            LPARAM(&mut search as *mut Search as isize),
        )
    };
    for h in &search.found {
        let _ = unsafe { PostMessageW(Some(HWND(*h as *mut _)), WM_CLOSE, WPARAM(0), LPARAM(0)) };
    }
    search.found.len()
}

pub fn terminate(pids: &[u32]) {
    for &pid in pids {
        if let Ok(h) = unsafe { OpenProcess(PROCESS_TERMINATE, false, pid) } {
            let _ = unsafe { TerminateProcess(h, 1) };
            let _ = unsafe { CloseHandle(h) };
        }
    }
}
```

`crates/gu-launcher/src/platform/other.rs` :

```rust
//! Other systems (v2): no job objects nor window handling yet.

use std::io;
use std::path::PathBuf;
use std::process::Child;

pub struct Job;

impl Job {
    pub fn new() -> io::Result<Self> {
        Err(io::Error::new(io::ErrorKind::Unsupported, "job objects are Windows-only"))
    }
    pub fn assign(&self, _child: &Child) -> io::Result<()> {
        Ok(())
    }
    pub fn pids(&self) -> Vec<u32> {
        Vec::new()
    }
    pub fn terminate(&self) {}
}

pub fn process_names() -> Vec<(u32, String)> {
    Vec::new()
}

pub fn processes() -> Vec<(u32, PathBuf)> {
    Vec::new()
}

pub fn close_windows(_pids: &[u32]) -> usize {
    0
}

pub fn terminate(_pids: &[u32]) {}
```

- [ ] **Step 5: Implémenter `process.rs`**

Au-dessus des tests de `crates/gu-launcher/src/process.rs` :

```rust
use crate::command::Resolved;
use crate::platform;
use std::path::{Path, PathBuf};
use std::process::Child;

pub use platform::{close_windows, process_names, processes, terminate};

/// A process with this executable name (`ES-DE.exe`) is running.
pub fn is_running(exe: &str) -> bool {
    process_names()
        .iter()
        .any(|(_, n)| n.eq_ignore_ascii_case(exe))
}

/// Processes whose executable is inside `dir` (store games, spec §6.2).
pub fn pids_under(dir: &Path) -> Vec<u32> {
    let mut prefix = dir.to_string_lossy().replace('/', "\\").to_lowercase();
    if !prefix.ends_with('\\') {
        prefix.push('\\');
    }
    processes()
        .into_iter()
        .filter(|(_, p)| p.to_string_lossy().to_lowercase().starts_with(&prefix))
        .map(|(pid, _)| pid)
        .collect()
}

/// A started command and every process it creates (job object).
pub struct Tracked {
    child: Child,
    job: Option<platform::Job>,
}

impl Tracked {
    /// Starts the command, then puts it in a new job. Without a job (assignment refused),
    /// only the started process is followed.
    pub fn spawn(r: &Resolved) -> std::io::Result<Self> {
        let child = crate::spawn::spawn(r)?;
        let job = platform::Job::new()
            .ok()
            .filter(|j| j.assign(&child).is_ok());
        Ok(Self { child, job })
    }

    pub fn pid(&self) -> u32 {
        self.child.id()
    }

    /// Exit code of the started process once it has ended.
    pub fn exit_code(&mut self) -> Option<i32> {
        match self.child.try_wait() {
            Ok(Some(s)) => s.code(),
            _ => None,
        }
    }

    fn main_alive(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }

    /// Processes of the game still alive.
    pub fn pids(&mut self) -> Vec<u32> {
        let mut v = self.job.as_ref().map(|j| j.pids()).unwrap_or_default();
        if v.is_empty() && self.main_alive() {
            v.push(self.child.id());
        }
        v
    }

    pub fn running(&mut self) -> bool {
        !self.pids().is_empty()
    }

    pub fn kill(&mut self) {
        if let Some(j) = &self.job {
            j.terminate();
        }
        let _ = self.child.kill();
    }
}
```

Note : `Child::try_wait` garde le code de sortie une fois le processus terminé ; l'appeler plusieurs fois est sans risque.

- [ ] **Step 6: Lancer les tests**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-launcher`
Expected: PASS (les 4 tests de `process` en une dizaine de secondes).

- [ ] **Step 7: Commit**

```bash
export PATH="$HOME/.cargo/bin:$PATH"; cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
git add -A Cargo.toml Cargo.lock crates/gu-launcher
git commit -m "feat(launcher): job objects, process list, closing windows"
```

---

### Task 6: Suivi d'une partie (`Watch`)

**Files:**
- Create: `crates/gu-launcher/src/watch.rs`
- Modify: `crates/gu-launcher/src/lib.rs`

- [ ] **Step 1: Écrire les tests qui échouent**

`crates/gu-launcher/src/watch.rs` :

```rust
//! Is the game still running? An emulator through its job, a store game through the
//! processes of its install folder (spec §6.2).

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use std::time::Instant;

    #[test]
    fn store_game_never_seen() {
        let tmp = tempfile::tempdir().unwrap();
        let mut w = Watch::folder(tmp.path().to_path_buf(), Duration::ZERO);
        assert_eq!(w.status(), Status::NeverStarted);
    }

    #[test]
    fn store_game_seen_then_ended() {
        let tmp = tempfile::tempdir().unwrap();
        let exe = tmp.path().join("game.exe");
        std::fs::copy(r"C:\Windows\System32\cmd.exe", &exe).unwrap();
        let mut w = Watch::folder(tmp.path().to_path_buf(), Duration::from_secs(30));
        assert_eq!(w.status(), Status::Running, "still waiting for it");
        let mut child = std::process::Command::new(&exe)
            .args(["/C", "ping -n 3 127.0.0.1 >nul"])
            .spawn()
            .unwrap();
        let t = Instant::now();
        while w.pids().is_empty() && t.elapsed() < Duration::from_secs(5) {
            std::thread::sleep(Duration::from_millis(50));
        }
        assert_eq!(w.status(), Status::Running);
        let _ = child.wait();
        assert_eq!(w.status(), Status::Ended { exit_code: None });
    }
}
```

Dans `crates/gu-launcher/src/lib.rs` : `pub mod watch;` et `pub use watch::{Status, Watch};`.

- [ ] **Step 2: Lancer les tests pour les voir échouer**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-launcher watch`
Expected: FAIL à la compilation.

- [ ] **Step 3: Implémenter**

Au-dessus des tests de `watch.rs` :

```rust
use crate::process::{close_windows, pids_under, terminate, Tracked};
use std::path::PathBuf;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Running,
    Ended { exit_code: Option<i32> },
    /// A store game that never appeared (launcher closed, update, wrong folder).
    NeverStarted,
}

pub enum Watch {
    Process(Tracked),
    Folder {
        dir: PathBuf,
        since: Instant,
        /// How long to wait for the game to appear.
        appear: Duration,
        seen: bool,
    },
}

impl Watch {
    pub fn folder(dir: PathBuf, appear: Duration) -> Self {
        Watch::Folder {
            dir,
            since: Instant::now(),
            appear,
            seen: false,
        }
    }

    pub fn status(&mut self) -> Status {
        match self {
            Watch::Process(t) => {
                if t.running() {
                    Status::Running
                } else {
                    Status::Ended {
                        exit_code: t.exit_code(),
                    }
                }
            }
            Watch::Folder {
                dir,
                since,
                appear,
                seen,
            } => {
                if !pids_under(dir).is_empty() {
                    *seen = true;
                    Status::Running
                } else if *seen {
                    Status::Ended { exit_code: None }
                } else if since.elapsed() >= *appear {
                    Status::NeverStarted
                } else {
                    Status::Running
                }
            }
        }
    }

    pub fn pids(&mut self) -> Vec<u32> {
        match self {
            Watch::Process(t) => t.pids(),
            Watch::Folder { dir, .. } => pids_under(dir),
        }
    }

    /// Asks the game's windows to close; returns how many were asked.
    pub fn close(&mut self) -> usize {
        let pids = self.pids();
        close_windows(&pids)
    }

    pub fn kill(&mut self) {
        match self {
            Watch::Process(t) => t.kill(),
            Watch::Folder { dir, .. } => terminate(&pids_under(dir)),
        }
    }
}
```

- [ ] **Step 4: Lancer les tests**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-launcher`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
export PATH="$HOME/.cargo/bin:$PATH"; cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
git add -A crates/gu-launcher
git commit -m "feat(launcher): game watch through a job or an install folder"
```

---

### Task 7: Journaux d'émulateurs

**Files:**
- Create: `crates/gu-launcher/src/logs.rs`
- Modify: `crates/gu-launcher/src/lib.rs`

- [ ] **Step 1: Écrire les tests qui échouent**

`crates/gu-launcher/src/logs.rs` :

```rust
//! Emulator logs, shown when a game closes at once (spec §6.2).

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tail_keeps_the_last_non_empty_lines() {
        let tmp = tempfile::tempdir().unwrap();
        let f = tmp.path().join("log.txt");
        std::fs::write(&f, "a\n\nb\r\nc\n\n").unwrap();
        assert_eq!(tail(&f, 2), vec!["b", "c"]);
        assert_eq!(tail(&f, 10), vec!["a", "b", "c"]);
        assert!(tail(&tmp.path().join("none.txt"), 3).is_empty());
    }

    #[test]
    fn tail_of_a_big_file_skips_the_cut_line() {
        let tmp = tempfile::tempdir().unwrap();
        let f = tmp.path().join("big.log");
        let mut text = "x".repeat(100_000);
        text.push_str("\nlast line\n");
        std::fs::write(&f, text).unwrap();
        assert_eq!(tail(&f, 3), vec!["last line"]);
    }

    #[test]
    fn finds_the_log_of_the_longest_matching_key() {
        let tmp = tempfile::tempdir().unwrap();
        let emu = tmp.path().join("Cemu.exe");
        std::fs::write(tmp.path().join("log.txt"), "x").unwrap();
        let mut table = default_logs();
        assert_eq!(find_log(&table, &emu), Some(tmp.path().join("log.txt")));
        table.insert("cemu_".into(), vec![r"%EMUDIR%\other.txt".into()]);
        let emu2 = tmp.path().join("cemu_debug.exe");
        assert_eq!(find_log(&table, &emu2), None, "longer key wins, file absent");
        assert_eq!(find_log(&table, &tmp.path().join("unknown.exe")), None);
    }

    #[test]
    fn expands_folders() {
        let p = expand(r"%EMUDIR%\user\log.txt", Path::new(r"C:\Emu"));
        assert_eq!(p, PathBuf::from(r"C:\Emu\user\log.txt"));
        if let Ok(appdata) = std::env::var("APPDATA") {
            assert_eq!(expand(r"%APPDATA%\x.log", Path::new("")), PathBuf::from(format!(r"{appdata}\x.log")));
        }
    }
}
```

Dans `crates/gu-launcher/src/lib.rs` : `pub mod logs;`.

- [ ] **Step 2: Lancer les tests pour les voir échouer**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-launcher logs`
Expected: FAIL à la compilation.

- [ ] **Step 3: Implémenter**

Au-dessus des tests de `logs.rs` :

```rust
use std::collections::BTreeMap;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

/// Log files of common emulators. Key: start of the executable name, lower case;
/// values: candidates, first existing wins. Completed by `launch.emulatorLogs`.
pub fn default_logs() -> BTreeMap<String, Vec<String>> {
    [
        ("azahar", vec![r"%EMUDIR%\user\log\azahar_log.txt", r"%APPDATA%\Azahar\log\azahar_log.txt"]),
        ("cemu", vec![r"%EMUDIR%\log.txt"]),
        ("dolphin", vec![r"%EMUDIR%\User\Logs\dolphin.log", r"%APPDATA%\Dolphin Emulator\Logs\dolphin.log"]),
        ("eden", vec![r"%EMUDIR%\user\log\eden_log.txt", r"%APPDATA%\eden\log\eden_log.txt"]),
        ("pcsx2", vec![r"%EMUDIR%\logs\emulog.txt", r"%USERPROFILE%\Documents\PCSX2\logs\emulog.txt"]),
        ("rpcs3", vec![r"%EMUDIR%\RPCS3.log"]),
        ("xenia", vec![r"%EMUDIR%\xenia.log"]),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v.into_iter().map(String::from).collect()))
    .collect()
}

/// `%EMUDIR%`, `%APPDATA%`, `%LOCALAPPDATA%`, `%USERPROFILE%`.
pub fn expand(template: &str, emudir: &Path) -> PathBuf {
    let mut s = template.replace("%EMUDIR%", &emudir.to_string_lossy());
    for (var, name) in [
        ("%APPDATA%", "APPDATA"),
        ("%LOCALAPPDATA%", "LOCALAPPDATA"),
        ("%USERPROFILE%", "USERPROFILE"),
    ] {
        if s.contains(var) {
            s = s.replace(var, &std::env::var(name).unwrap_or_default());
        }
    }
    PathBuf::from(s)
}

/// The log of an emulator (its executable), from the longest matching key.
pub fn find_log(table: &BTreeMap<String, Vec<String>>, emulator: &Path) -> Option<PathBuf> {
    let stem = emulator.file_stem()?.to_string_lossy().to_lowercase();
    let emudir = emulator.parent()?;
    let (_, candidates) = table
        .iter()
        .filter(|(k, _)| stem.starts_with(k.as_str()))
        .max_by_key(|(k, _)| k.len())?;
    candidates
        .iter()
        .map(|c| expand(c, emudir))
        .find(|p| p.is_file())
}

/// Last `n` non-empty lines, read from the last 64 KiB.
pub fn tail(path: &Path, n: usize) -> Vec<String> {
    let Ok(mut f) = std::fs::File::open(path) else {
        return Vec::new();
    };
    let len = f.metadata().map(|m| m.len()).unwrap_or(0);
    let start = len.saturating_sub(64 * 1024);
    let mut buf = Vec::new();
    if f.seek(SeekFrom::Start(start)).is_err() || f.read_to_end(&mut buf).is_err() {
        return Vec::new();
    }
    let text = String::from_utf8_lossy(&buf);
    let mut lines: Vec<String> = text
        .lines()
        .skip(usize::from(start > 0))
        .map(|l| l.trim_end().to_string())
        .filter(|l| !l.is_empty())
        .collect();
    let cut = lines.len().saturating_sub(n);
    lines.split_off(cut)
}
```

- [ ] **Step 4: Lancer les tests**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-launcher logs`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
export PATH="$HOME/.cargo/bin:$PATH"; cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
git add -A crates/gu-launcher
git commit -m "feat(launcher): emulator log lookup and tail"
```

---

### Task 8: Crate `gu-events` (scripts d'événements)

**Files:**
- Create: `crates/gu-events/Cargo.toml`, `crates/gu-events/src/lib.rs`
- Modify: `Cargo.toml` (`gu-events` dans `[workspace.dependencies]`)

- [ ] **Step 1: Créer la crate et ses tests**

`crates/gu-events/Cargo.toml` :

```toml
[package]
name = "gu-events"
version.workspace = true
edition.workspace = true
license.workspace = true
publish.workspace = true

[dev-dependencies]
tempfile.workspace = true
```

Dans `Cargo.toml` (racine), `[workspace.dependencies]` : `gu-events = { path = "crates/gu-events" }`.

`crates/gu-events/src/lib.rs`, d'abord les tests :

```rust
//! Event scripts, like ES-DE: `scripts/<event>/*`, run in name order, hidden, with a time limit
//! (spec §6.3). A line `gameunite-toast: <message>` on standard output is shown by the interface;
//! a `game-start` script that exits with code 2 cancels the launch.

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    fn write(root: &Path, rel: &str, text: &str) {
        let p = root.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }

    fn zelda() -> GameArgs {
        GameArgs {
            path: r"D:\roms\snes\Zelda.zip".into(),
            name: "Zelda".into(),
            system: "snes".into(),
            system_full: "Super Nintendo".into(),
        }
    }

    #[test]
    fn lists_scripts_in_name_order() {
        let tmp = tempfile::tempdir().unwrap();
        write(tmp.path(), "game-end/B.ps1", "");
        write(tmp.path(), "game-end/a.bat", "");
        write(tmp.path(), "game-end/readme.txt", "");
        let names: Vec<_> = scripts(tmp.path(), Event::GameEnd)
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, vec!["a.bat", "B.ps1"]);
        assert!(scripts(tmp.path(), Event::Startup).is_empty());
    }

    #[test]
    fn toasts_arguments_and_environment() {
        let tmp = tempfile::tempdir().unwrap();
        write(
            tmp.path(),
            "game-end/10-sync.bat",
            "@echo off\r\necho gameunite-toast: %~2 %GU_GAME_ID%\r\necho something else\r\n",
        );
        write(tmp.path(), "game-end/20-ok.cmd", "@exit /b 0\r\n");
        let out = run(
            tmp.path(),
            Event::GameEnd,
            Some(&zelda()),
            &[("GU_GAME_ID".into(), "42".into())],
            Duration::from_secs(20),
        );
        assert_eq!(out.runs.len(), 2);
        assert_eq!(out.toasts(), vec!["Zelda 42"]);
        assert_eq!(out.runs[1].exit_code, Some(0));
        assert_eq!(out.blocked, None);
    }

    #[test]
    fn game_start_code_2_blocks_the_launch() {
        let tmp = tempfile::tempdir().unwrap();
        write(
            tmp.path(),
            "game-start/05-check.bat",
            "@echo gameunite-toast: NAS absent\r\n@exit /b 2\r\n",
        );
        write(tmp.path(), "game-start/10-never.bat", "@exit /b 0\r\n");
        let out = run(tmp.path(), Event::GameStart, Some(&zelda()), &[], Duration::from_secs(20));
        assert_eq!(out.blocked.as_deref(), Some("NAS absent"));
        assert_eq!(out.runs.len(), 1, "later scripts do not run");
        // Code 2 only blocks game-start.
        write(tmp.path(), "game-end/x.bat", "@exit /b 2\r\n");
        let out = run(tmp.path(), Event::GameEnd, Some(&zelda()), &[], Duration::from_secs(20));
        assert_eq!(out.blocked, None);
    }

    #[test]
    fn slow_scripts_are_stopped() {
        let tmp = tempfile::tempdir().unwrap();
        write(tmp.path(), "quit/slow.bat", "@ping -n 6 127.0.0.1 >nul\r\n");
        let t = std::time::Instant::now();
        let out = run(tmp.path(), Event::Quit, None, &[], Duration::from_millis(400));
        assert!(out.runs[0].timed_out);
        assert!(t.elapsed() < Duration::from_secs(3), "{:?}", t.elapsed());
    }

    #[test]
    fn powershell_scripts() {
        let tmp = tempfile::tempdir().unwrap();
        write(tmp.path(), "startup/hello.ps1", "Write-Output 'gameunite-toast: ps ok'\r\n");
        let out = run(tmp.path(), Event::Startup, None, &[], Duration::from_secs(30));
        assert_eq!(out.toasts(), vec!["ps ok"]);
    }
}
```

- [ ] **Step 2: Lancer les tests pour les voir échouer**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-events`
Expected: FAIL à la compilation.

- [ ] **Step 3: Implémenter**

Au-dessus des tests de `crates/gu-events/src/lib.rs` :

```rust
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

pub const TOAST_PREFIX: &str = "gameunite-toast:";
const EXTENSIONS: [&str; 5] = ["bat", "cmd", "ps1", "py", "exe"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    Startup,
    Quit,
    GameStart,
    GameEnd,
    ScreensaverStart,
    ScreensaverEnd,
    LibraryUpdated,
}

impl Event {
    /// Folder name under `scripts\`, as in ES-DE.
    pub fn dir_name(self) -> &'static str {
        match self {
            Event::Startup => "startup",
            Event::Quit => "quit",
            Event::GameStart => "game-start",
            Event::GameEnd => "game-end",
            Event::ScreensaverStart => "screensaver-start",
            Event::ScreensaverEnd => "screensaver-end",
            Event::LibraryUpdated => "library-updated",
        }
    }
}

/// Arguments given to game scripts, in ES-DE's order.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GameArgs {
    pub path: String,
    pub name: String,
    pub system: String,
    pub system_full: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScriptRun {
    pub script: PathBuf,
    pub exit_code: Option<i32>,
    pub timed_out: bool,
    pub toasts: Vec<String>,
    /// Could not start.
    pub error: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Outcome {
    pub runs: Vec<ScriptRun>,
    /// `game-start` only: a script exited with code 2; its messages.
    pub blocked: Option<String>,
}

impl Outcome {
    pub fn toasts(&self) -> Vec<String> {
        self.runs.iter().flat_map(|r| r.toasts.clone()).collect()
    }
}

/// Scripts of an event, by file name (case-insensitive).
pub fn scripts(root: &Path, ev: Event) -> Vec<PathBuf> {
    let Ok(rd) = std::fs::read_dir(root.join(ev.dir_name())) else {
        return Vec::new();
    };
    let mut list: Vec<PathBuf> = rd
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file())
        .filter(|p| {
            p.extension()
                .map(|e| e.to_string_lossy().to_lowercase())
                .is_some_and(|e| EXTENSIONS.contains(&e.as_str()))
        })
        .collect();
    list.sort_by_key(|p| p.file_name().map(|n| n.to_string_lossy().to_lowercase()));
    list
}

fn python() -> &'static str {
    let in_path = std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).any(|d| d.join("python.exe").is_file()))
        .unwrap_or(false);
    if in_path {
        "python"
    } else {
        "py"
    }
}

fn command(script: &Path) -> Command {
    let ext = script
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "ps1" => {
            let mut c = Command::new("powershell.exe");
            c.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"])
                .arg(script);
            c
        }
        "py" => {
            let mut c = Command::new(python());
            c.arg(script);
            c
        }
        // `.bat` and `.cmd`: the standard library runs them through cmd.exe with safe quoting.
        _ => Command::new(script),
    }
}

fn run_one(
    script: &Path,
    game: Option<&GameArgs>,
    env: &[(String, String)],
    timeout: Duration,
) -> ScriptRun {
    let mut run = ScriptRun {
        script: script.to_path_buf(),
        exit_code: None,
        timed_out: false,
        toasts: Vec::new(),
        error: None,
    };
    let mut cmd = command(script);
    if let Some(g) = game {
        cmd.args([&g.path, &g.name, &g.system, &g.system_full]);
    }
    cmd.envs(env.iter().map(|(k, v)| (k.as_str(), v.as_str())))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    if let Some(dir) = script.parent() {
        cmd.current_dir(dir);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            run.error = Some(e.to_string());
            return run;
        }
    };
    // Lines are sent as they come: a process left behind by the script may keep the pipe open.
    let (tx, rx) = mpsc::channel::<String>();
    if let Some(out) = child.stdout.take() {
        std::thread::spawn(move || {
            let mut r = BufReader::new(out);
            let mut buf = Vec::new();
            while r.read_until(b'\n', &mut buf).map(|n| n > 0).unwrap_or(false) {
                let _ = tx.send(String::from_utf8_lossy(&buf).trim_end().to_string());
                buf.clear();
            }
        });
    }
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                run.exit_code = status.code();
                break;
            }
            Ok(None) if started.elapsed() >= timeout => {
                let _ = child.kill();
                let _ = child.wait();
                run.timed_out = true;
                break;
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(25)),
            Err(e) => {
                run.error = Some(e.to_string());
                break;
            }
        }
    }
    let deadline = Instant::now() + Duration::from_millis(200);
    while let Ok(line) = rx.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
        if let Some(msg) = line.trim().strip_prefix(TOAST_PREFIX) {
            let msg = msg.trim();
            if !msg.is_empty() {
                run.toasts.push(msg.to_string());
            }
        }
    }
    run
}

/// Runs the scripts of an event one after the other.
pub fn run(
    root: &Path,
    ev: Event,
    game: Option<&GameArgs>,
    env: &[(String, String)],
    timeout: Duration,
) -> Outcome {
    let mut out = Outcome::default();
    for script in scripts(root, ev) {
        let r = run_one(&script, game, env, timeout);
        let block = ev == Event::GameStart && r.exit_code == Some(2);
        if block {
            out.blocked = Some(r.toasts.join(" · "));
        }
        out.runs.push(r);
        if block {
            break;
        }
    }
    out
}
```

- [ ] **Step 4: Lancer les tests**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-events`
Expected: PASS (les tests PowerShell prennent ~1 s).

- [ ] **Step 5: Commit**

```bash
export PATH="$HOME/.cargo/bin:$PATH"; cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
git add -A Cargo.toml Cargo.lock crates/gu-events
git commit -m "feat(events): gu-events crate, event scripts with toasts, time limit and launch veto"
```

---

### Task 9: Combo de sortie (gu-input)

**Files:**
- Create: `crates/gu-input/src/combo.rs`
- Modify: `crates/gu-input/src/lib.rs`, `crates/gu-input/src/thread.rs`

- [ ] **Step 1: Écrire les tests qui échouent**

`crates/gu-input/src/combo.rs` :

```rust
//! Exit combo (spec §6.2): Select + Start pressed together twice within 3 s; the action fires
//! when both are released the second time. A press made while LB or RB is held does not count
//! (Moonlight's Start + Select + LB + RB).

#[cfg(test)]
mod tests {
    use super::*;

    struct Pad {
        c: ExitCombo,
        t0: Instant,
    }

    impl Pad {
        fn new() -> Self {
            Self {
                c: ExitCombo::new(Duration::from_secs(3)),
                t0: Instant::now(),
            }
        }
        fn at(&mut self, ms: u64, select: bool, start: bool, shoulder: bool) -> bool {
            self.c
                .update(select, start, shoulder, self.t0 + Duration::from_millis(ms))
        }
        /// A full press: both down at `ms`, released 100 ms later.
        fn press(&mut self, ms: u64, shoulder: bool) -> bool {
            assert!(!self.at(ms, true, true, shoulder));
            self.at(ms + 100, false, false, false)
        }
    }

    #[test]
    fn two_presses_within_three_seconds_fire_on_release() {
        let mut p = Pad::new();
        assert!(!p.press(0, false));
        assert!(!p.at(1000, true, true, false), "not on press");
        assert!(!p.at(1050, true, false, false), "one still held");
        assert!(p.at(1100, false, false, false), "fires on full release");
        assert!(!p.press(1500, false), "starts over");
    }

    #[test]
    fn too_slow_counts_as_a_first_press() {
        let mut p = Pad::new();
        assert!(!p.press(0, false));
        assert!(!p.press(4000, false));
        assert!(p.press(5000, false));
    }

    #[test]
    fn shoulder_buttons_cancel() {
        let mut p = Pad::new();
        assert!(!p.press(0, true), "Moonlight combo");
        assert!(!p.press(500, false));
        assert!(p.press(900, false));
        let mut p = Pad::new();
        assert!(!p.press(0, false));
        assert!(!p.at(500, true, true, false));
        assert!(!p.at(550, true, true, true), "LB pressed during the second press");
        assert!(!p.at(600, false, false, false));
    }
}
```

Dans `crates/gu-input/src/lib.rs` : `pub mod combo;` et `pub use combo::ExitCombo;`.

- [ ] **Step 2: Lancer les tests pour les voir échouer**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-input combo`
Expected: FAIL à la compilation.

- [ ] **Step 3: Implémenter**

Au-dessus des tests de `combo.rs` :

```rust
use std::time::{Duration, Instant};

pub struct ExitCombo {
    window: Duration,
    /// Select and Start are (or were, until both are released) held together.
    both: bool,
    /// LB or RB was held during this press.
    tainted: bool,
    first: Option<Instant>,
}

impl Default for ExitCombo {
    fn default() -> Self {
        Self::new(Duration::from_secs(3))
    }
}

impl ExitCombo {
    pub fn new(window: Duration) -> Self {
        Self {
            window,
            both: false,
            tainted: false,
            first: None,
        }
    }

    /// State of one pad now; true when the combo is complete.
    pub fn update(&mut self, select: bool, start: bool, shoulder: bool, now: Instant) -> bool {
        if select && start {
            if !self.both {
                self.both = true;
                self.tainted = shoulder;
            } else if shoulder {
                self.tainted = true;
            }
            return false;
        }
        if !self.both {
            return false;
        }
        if select || start {
            self.tainted |= shoulder;
            return false;
        }
        self.both = false;
        if self.tainted {
            self.first = None;
            return false;
        }
        match self.first {
            Some(t) if now.duration_since(t) <= self.window => {
                self.first = None;
                true
            }
            _ => {
                self.first = Some(now);
                false
            }
        }
    }
}
```

- [ ] **Step 4: Émettre le combo depuis le fil des manettes**

Dans `crates/gu-input/src/thread.rs` :

1. `InputEvent` gagne une variante :

```rust
    /// Select + Start twice: leave the running game. Sent whatever window has the focus.
    ExitCombo,
```

2. Imports : `use crate::{nav_for, pad_kind, Btn, ExitCombo, Nav, PadKind, Repeater};` et `use std::collections::HashMap;`.

3. Avant `loop {`, ajouter `let mut combos: HashMap<usize, ExitCombo> = HashMap::new();`. Dans le traitement de `Disconnected`, à côté de `repeater.forget(usize::from(ev.id));`, ajouter `combos.remove(&usize::from(ev.id));`.

4. Dans la boucle `for (id, gp) in gilrs.gamepads()`, avant `let mut pressed…` :

```rust
                    let combo = combos.entry(usize::from(id)).or_default();
                    if combo.update(
                        gp.is_pressed(Button::Select),
                        gp.is_pressed(Button::Start),
                        gp.is_pressed(Button::LeftTrigger) || gp.is_pressed(Button::RightTrigger),
                        now,
                    ) {
                        on_event(InputEvent::ExitCombo);
                    }
```

- [ ] **Step 5: Lancer les tests**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-input`
Expected: PASS. `cargo build -p gameunite` échoue tant que `src-tauri/src/input.rs` ne traite pas `InputEvent::ExitCombo` : ajouter provisoirement le bras `InputEvent::ExitCombo => {}` dans son `match` (branché à la tâche 15).

- [ ] **Step 6: Commit**

```bash
export PATH="$HOME/.cargo/bin:$PATH"; cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
git add -A crates/gu-input src-tauri/src/input.rs
git commit -m "feat(input): exit combo, Select + Start twice, ignored with LB or RB held"
```

---

### Task 10: Réécriture d'un gamelist (gu-esde)

**Files:**
- Modify: `crates/gu-esde/src/xml.rs` (`write_document`)
- Modify: `crates/gu-esde/src/gamelist.rs` (`format_esde_datetime`)
- Create: `crates/gu-esde/src/write.rs`
- Modify: `crates/gu-esde/src/lib.rs` (`pub mod write;`)

- [ ] **Step 1: Écrire les tests qui échouent**

Dans le module `tests` de `crates/gu-esde/src/xml.rs` :

```rust
    #[test]
    fn writing_an_unchanged_document_gives_it_back() {
        let xml = "<?xml version=\"1.0\"?>\n<gameList>\n\t<game>\n\t\t<path>./A &amp; B.zip</path>\n\t\t<name>Tom &lt;3</name>\n\t\t<image />\n\t\t<sortname>keep me</sortname>\n\t</game>\n</gameList>\n";
        assert_eq!(write_document(&parse_document(xml).unwrap()), xml);
    }
```

Dans le module `tests` de `crates/gu-esde/src/gamelist.rs` :

```rust
    #[test]
    fn datetime_round_trip() {
        let s = format_esde_datetime(1_700_000_000).unwrap();
        assert_eq!(s.len(), 15);
        assert_eq!(esde_datetime(&s), Some(1_700_000_000));
    }
```

`crates/gu-esde/src/write.rs`, d'abord les tests :

```rust
//! Writing a gamelist back (spec §5.4): only the given fields change; entry order, unknown
//! fields and layout are kept.

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gamelist::parse_gamelist;

    const XML: &str = "<?xml version=\"1.0\"?>\n<gameList>\n\t<game>\n\t\t<path>./ActRaiser (France).zip</path>\n\t\t<name>ActRaiser &amp; co</name>\n\t\t<favorite>true</favorite>\n\t\t<playcount>3</playcount>\n\t\t<sortname>keep me</sortname>\n\t</game>\n</gameList>\n";

    fn entry(path: &str, fields: &[(&str, Option<&str>)]) -> EntryPatch {
        EntryPatch {
            path: path.into(),
            folder: false,
            name: "New Game".into(),
            fields: fields
                .iter()
                .map(|(k, v)| (k.to_string(), v.map(String::from)))
                .collect(),
        }
    }

    #[test]
    fn changes_only_the_given_fields() {
        let p = GamelistPatch {
            alternative_emulator: None,
            entries: vec![entry(
                "actraiser (france).zip",
                &[("favorite", None), ("playcount", Some("4")), ("playtime", Some("120"))],
            )],
        };
        assert_eq!(
            patch_gamelist(Some(XML), &p).unwrap(),
            "<?xml version=\"1.0\"?>\n<gameList>\n\t<game>\n\t\t<path>./ActRaiser (France).zip</path>\n\t\t<name>ActRaiser &amp; co</name>\n\t\t<playcount>4</playcount>\n\t\t<sortname>keep me</sortname>\n\t\t<playtime>120</playtime>\n\t</game>\n</gameList>\n"
        );
    }

    #[test]
    fn adds_entries_and_the_system_emulator() {
        let p = GamelistPatch {
            alternative_emulator: Some(Some("Snes9x 2010".into())),
            entries: vec![entry(
                "Sub/New Game.zip",
                &[("favorite", Some("true")), ("playcount", None)],
            )],
        };
        let out = patch_gamelist(Some(XML), &p).unwrap();
        assert!(
            out.contains("<alternativeEmulator>\n\t<label>Snes9x 2010</label>\n</alternativeEmulator>\n<gameList>"),
            "{out}"
        );
        assert!(out.ends_with("\t\t<favorite>true</favorite>\n\t</game>\n</gameList>\n"), "{out}");
        let gl = parse_gamelist(&out).unwrap();
        assert_eq!(gl.alternative_emulator.as_deref(), Some("Snes9x 2010"));
        assert_eq!(gl.entries.len(), 2);
        let n = &gl.entries[1];
        assert_eq!(n.path, "Sub/New Game.zip");
        assert_eq!(n.name.as_deref(), Some("New Game"));
        assert!(n.favorite);

        let cleared = GamelistPatch {
            alternative_emulator: Some(None),
            entries: vec![],
        };
        assert!(!patch_gamelist(Some(&out), &cleared)
            .unwrap()
            .contains("alternativeEmulator"));
    }

    #[test]
    fn creates_a_gamelist_and_folder_entries() {
        let mut e = entry("Mario Party 10", &[("playcount", Some("1"))]);
        e.folder = true;
        let out = patch_gamelist(
            None,
            &GamelistPatch {
                alternative_emulator: None,
                entries: vec![e],
            },
        )
        .unwrap();
        assert_eq!(
            out,
            "<?xml version=\"1.0\"?>\n<gameList>\n\t<folder>\n\t\t<path>./Mario Party 10</path>\n\t\t<name>New Game</name>\n\t\t<playcount>1</playcount>\n\t</folder>\n</gameList>\n"
        );
    }

    #[test]
    fn broken_xml_is_an_error() {
        assert!(patch_gamelist(Some("<gameList><game>"), &GamelistPatch::default()).is_err());
    }
}
```

Dans `crates/gu-esde/src/lib.rs` : `pub mod write;`.

- [ ] **Step 2: Lancer les tests pour les voir échouer**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-esde`
Expected: FAIL à la compilation (`write_document`, `format_esde_datetime`, `patch_gamelist` absents).

- [ ] **Step 3: Écriture XML et date**

Dans `crates/gu-esde/src/xml.rs`, après `parse_document` :

```rust
/// Writes top-level elements back, like ES-DE (pugixml): declaration, one root per line,
/// text kept as is (it holds the original indentation), `<x />` for empty elements.
pub fn write_document(roots: &[Element]) -> String {
    let mut out = String::from("<?xml version=\"1.0\"?>\n");
    for r in roots {
        write_element(r, &mut out);
        out.push('\n');
    }
    out
}

fn write_element(e: &Element, out: &mut String) {
    out.push('<');
    out.push_str(&e.name);
    for (k, v) in &e.attrs {
        out.push(' ');
        out.push_str(k);
        out.push_str("=\"");
        out.push_str(&escape(v, true));
        out.push('"');
    }
    if e.children.is_empty() {
        out.push_str(" />");
        return;
    }
    out.push('>');
    for n in &e.children {
        match n {
            Node::Text(t) => out.push_str(&escape(t, false)),
            Node::Elem(c) => write_element(c, out),
        }
    }
    out.push_str("</");
    out.push_str(&e.name);
    out.push('>');
}

fn escape(s: &str, attr: bool) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' if attr => o.push_str("&quot;"),
            c => o.push(c),
        }
    }
    o
}
```

Dans `crates/gu-esde/src/gamelist.rs`, après `esde_datetime` :

```rust
/// Unix seconds → `20261108T213000`, local time, as ES-DE writes it.
pub fn format_esde_datetime(ts: i64) -> Option<String> {
    use chrono::TimeZone;
    Local
        .timestamp_opt(ts, 0)
        .single()
        .map(|d| d.format("%Y%m%dT%H%M%S").to_string())
}
```

- [ ] **Step 4: Implémenter `write.rs`**

Au-dessus des tests de `crates/gu-esde/src/write.rs` :

```rust
use crate::gamelist::normalize_rel_path;
use crate::xml::{parse_document, write_document, Element, Node};
use crate::EsdeError;

#[derive(Debug, Clone, PartialEq)]
pub struct EntryPatch {
    /// Relative to the system folder, `/` separators.
    pub path: String,
    /// A `<folder>` entry (folder game with a `<folderlink>`), else `<game>`.
    pub folder: bool,
    /// Written only when the entry is new.
    pub name: String,
    /// `(element, value)`; `None` removes the element (ES-DE omits default values).
    pub fields: Vec<(String, Option<String>)>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct GamelistPatch {
    /// `Some(Some(label))` sets `<alternativeEmulator>`, `Some(None)` removes it, `None` keeps it.
    pub alternative_emulator: Option<Option<String>>,
    pub entries: Vec<EntryPatch>,
}

fn is_space(n: &Node) -> bool {
    matches!(n, Node::Text(t) if t.trim().is_empty())
}

fn leaf(name: &str, value: &str) -> Element {
    Element {
        name: name.into(),
        attrs: Vec::new(),
        children: vec![Node::Text(value.into())],
    }
}

/// Whitespace before the first child element (`"\n\t\t"` in ES-DE files).
fn child_indent(e: &Element) -> String {
    let first = e.children.iter().position(|n| matches!(n, Node::Elem(_)));
    match first.and_then(|i| i.checked_sub(1)).map(|i| &e.children[i]) {
        Some(Node::Text(t)) if t.trim().is_empty() => t.clone(),
        _ => "\n\t\t".into(),
    }
}

/// Inserts `el` before the closing whitespace of `parent` (added when missing).
fn insert_child(parent: &mut Element, indent: &str, el: Element, closing: &str) {
    if !parent.children.last().is_some_and(is_space) {
        parent.children.push(Node::Text(closing.into()));
    }
    let at = parent.children.len() - 1;
    parent.children.insert(at, Node::Elem(el));
    parent.children.insert(at, Node::Text(indent.into()));
}

fn set_child(e: &mut Element, name: &str, value: Option<&str>, indent: &str) {
    let pos = e
        .children
        .iter()
        .position(|n| matches!(n, Node::Elem(c) if c.name == name));
    match (pos, value) {
        (Some(i), Some(v)) => {
            if let Node::Elem(c) = &mut e.children[i] {
                c.children = vec![Node::Text(v.into())];
            }
        }
        (None, Some(v)) => {
            let closing = indent.strip_suffix('\t').unwrap_or("\n").to_string();
            insert_child(e, indent, leaf(name, v), &closing);
        }
        (Some(i), None) => {
            e.children.remove(i);
            if i > 0 && is_space(&e.children[i - 1]) {
                e.children.remove(i - 1);
            }
        }
        (None, None) => {}
    }
}

fn entry_path(e: &Element) -> Option<String> {
    (e.name == "game" || e.name == "folder")
        .then(|| e.child_text("path"))
        .flatten()
        .map(|p| normalize_rel_path(&p).to_lowercase())
}

/// Applies `patch` to a gamelist (`None`: the file does not exist yet).
pub fn patch_gamelist(xml: Option<&str>, patch: &GamelistPatch) -> Result<String, EsdeError> {
    let mut roots = match xml {
        Some(x) => parse_document(x).map_err(EsdeError::Xml)?,
        None => Vec::new(),
    };
    if !roots.iter().any(|e| e.name == "gameList") {
        roots.push(Element {
            name: "gameList".into(),
            attrs: Vec::new(),
            children: vec![Node::Text("\n".into())],
        });
    }
    if let Some(alt) = &patch.alternative_emulator {
        roots.retain(|e| e.name != "alternativeEmulator");
        if let Some(label) = alt {
            let at = roots.iter().position(|e| e.name == "gameList").unwrap_or(0);
            roots.insert(
                at,
                Element {
                    name: "alternativeEmulator".into(),
                    attrs: Vec::new(),
                    children: vec![
                        Node::Text("\n\t".into()),
                        Node::Elem(leaf("label", label)),
                        Node::Text("\n".into()),
                    ],
                },
            );
        }
    }
    let list = roots
        .iter_mut()
        .find(|e| e.name == "gameList")
        .ok_or_else(|| EsdeError::Xml("missing <gameList>".into()))?;
    for p in &patch.entries {
        let key = normalize_rel_path(&p.path).to_lowercase();
        let existing = list.children.iter_mut().find_map(|n| match n {
            Node::Elem(e) if entry_path(e).as_deref() == Some(key.as_str()) => Some(e),
            _ => None,
        });
        match existing {
            Some(e) => {
                let indent = child_indent(e);
                for (f, v) in &p.fields {
                    set_child(e, f, v.as_deref(), &indent);
                }
            }
            None => {
                let mut e = Element {
                    name: if p.folder { "folder" } else { "game" }.into(),
                    attrs: Vec::new(),
                    children: vec![Node::Text("\n\t".into())],
                };
                set_child(&mut e, "path", Some(&format!("./{}", p.path)), "\n\t\t");
                set_child(&mut e, "name", Some(&p.name), "\n\t\t");
                for (f, v) in &p.fields {
                    if v.is_some() {
                        set_child(&mut e, f, v.as_deref(), "\n\t\t");
                    }
                }
                insert_child(list, "\n\t", e, "\n");
            }
        }
    }
    Ok(write_document(&roots))
}
```

- [ ] **Step 5: Lancer les tests**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-esde`
Expected: PASS.

- [ ] **Step 6: Commit**

```bash
export PATH="$HOME/.cargo/bin:$PATH"; cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
git add -A crates/gu-esde
git commit -m "feat(esde): gamelist write-back keeping order, unknown fields and layout"
```

---

### Task 11: Écriture de la file vers ES-DE (gu-app)

**Files:**
- Create: `crates/gu-app/src/esde_sync.rs`
- Modify: `crates/gu-app/src/lib.rs` (`pub mod esde_sync;`)
- Modify: `crates/gu-app/src/settings.rs` (`esde.writeBack`)

- [ ] **Step 1: Réglage**

Dans `crates/gu-app/src/settings.rs`, champ de `Settings` (après `library`) :

```rust
    pub esde: EsdeCompat,
```

et :

```rust
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct EsdeCompat {
    /// Write favorites, play counts, play time and emulator choices back to ES-DE gamelists.
    pub write_back: bool,
}

impl Default for EsdeCompat {
    fn default() -> Self {
        Self { write_back: true }
    }
}
```

Test dans ce fichier : dans `library_defaults`, ajouter `assert!(s.esde.write_back);`.

- [ ] **Step 2: Écrire les tests qui échouent**

`crates/gu-app/src/esde_sync.rs`, d'abord les tests :

```rust
//! Writing GameUnite's changes back to ES-DE gamelists (spec §5.4): only queued games and
//! fields, never while ES-DE runs, through a temporary file and a backup.

#[cfg(test)]
mod tests {
    use super::*;
    use gu_core::SystemInfo;
    use gu_esde::detect::EsdeLocation;
    use gu_esde::find_rules::FindRules;
    use gu_esde::gamelist::parse_gamelist;
    use gu_esde::settings::EsdeSettings;
    use gu_library::{EsdeDirty, ImportBatch, ImportGame, ImportSystem, SeedUser};
    use std::path::PathBuf;

    const GAMELIST: &str = "<?xml version=\"1.0\"?>\n<gameList>\n\t<game>\n\t\t<path>./A.zip</path>\n\t\t<name>Alpha</name>\n\t\t<playcount>7</playcount>\n\t\t<sortname>x</sortname>\n\t</game>\n</gameList>\n";

    fn system(id: &str, games: Vec<ImportGame>) -> ImportSystem {
        ImportSystem {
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
        }
    }

    fn setup() -> (tempfile::TempDir, Sources, Library) {
        let tmp = tempfile::tempdir().unwrap();
        let data = tmp.path().join("ES-DE");
        std::fs::create_dir_all(data.join("gamelists/snes")).unwrap();
        std::fs::write(data.join("gamelists/snes/gamelist.xml"), GAMELIST).unwrap();
        let src = Sources {
            location: Some(EsdeLocation {
                data_dir: data,
                install_dir: None,
            }),
            esde_settings: EsdeSettings::default(),
            rom_root: tmp.path().join("roms"),
            media_root: tmp.path().join("media"),
            systems: vec![],
            rules: FindRules::default(),
            warnings: vec![],
        };
        let mut a = ImportGame::new("A.zip", "Alpha", "esde");
        a.seed_user = Some(SeedUser {
            play_count: 7,
            ..SeedUser::default()
        });
        let mut lib = Library::open_in_memory().unwrap();
        lib.apply_import(
            &ImportBatch {
                systems: vec![
                    system("snes", vec![a, ImportGame::new("B.zip", "Bravo", "esde")]),
                    system(PC_SYSTEM, vec![ImportGame::new("steam:1", "Hades", "steam")]),
                ],
                collections: vec![],
            },
            1,
        )
        .unwrap();
        (tmp, src, lib)
    }

    #[test]
    fn writes_only_queued_fields_and_waits_for_es_de() {
        let (tmp, src, mut lib) = setup();
        let a = lib.game_id("snes", "A.zip").unwrap().unwrap();
        let b = lib.game_id("snes", "B.zip").unwrap().unwrap();
        let hades = lib.game_id(PC_SYSTEM, "steam:1").unwrap().unwrap();
        lib.toggle_favorite(a).unwrap();
        let s = lib.session_start(b, None, 1_700_000_000).unwrap();
        lib.session_end(s, 1_700_000_090, Some(0), true).unwrap();
        lib.toggle_favorite(hades).unwrap();
        lib.set_system_emulator("snes", Some("Snes9x 2010")).unwrap();
        let file = tmp.path().join("ES-DE/gamelists/snes/gamelist.xml");

        let r = flush(&mut lib, &src, true).unwrap();
        assert!(r.waiting && r.files == 0);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), GAMELIST);

        let r = flush(&mut lib, &src, false).unwrap();
        assert_eq!((r.files, r.games, r.errors.len()), (1, 2, 0));
        let text = std::fs::read_to_string(&file).unwrap();
        let gl = parse_gamelist(&text).unwrap();
        assert_eq!(gl.alternative_emulator.as_deref(), Some("Snes9x 2010"));
        let ea = gl.entries.iter().find(|e| e.path == "A.zip").unwrap();
        assert!(ea.favorite);
        assert_eq!(ea.playcount, 7, "A's play fields were not queued");
        assert!(text.contains("<sortname>x</sortname>"));
        let eb = gl.entries.iter().find(|e| e.path == "B.zip").unwrap();
        assert_eq!((eb.playcount, eb.playtime_s), (1, 90));
        assert_eq!(eb.lastplayed, Some(1_700_000_090));
        assert_eq!(
            std::fs::read_to_string(file.with_extension("xml.bak-gameunite")).unwrap(),
            GAMELIST
        );
        assert_eq!(lib.esde_dirty().unwrap(), EsdeDirty::default(), "store game dropped");
        assert_eq!(flush(&mut lib, &src, false).unwrap(), FlushReport::default());
    }

    #[test]
    fn unreadable_gamelist_is_left_alone_and_kept_queued() {
        let (tmp, src, mut lib) = setup();
        let file = tmp.path().join("ES-DE/gamelists/snes/gamelist.xml");
        std::fs::write(&file, "<gameList><game>").unwrap();
        let a = lib.game_id("snes", "A.zip").unwrap().unwrap();
        lib.toggle_favorite(a).unwrap();
        let r = flush(&mut lib, &src, false).unwrap();
        assert_eq!(r.errors.len(), 1);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "<gameList><game>");
        assert_eq!(lib.esde_dirty().unwrap().games.len(), 1);
    }
}
```

Dans `crates/gu-app/src/lib.rs` : `pub mod esde_sync;`.

- [ ] **Step 3: Lancer les tests pour les voir échouer**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-app esde_sync`
Expected: FAIL à la compilation.

- [ ] **Step 4: Implémenter**

Au-dessus des tests de `esde_sync.rs` :

```rust
use crate::pipeline::{Sources, PC_SYSTEM};
use gu_esde::gamelist::format_esde_datetime;
use gu_esde::write::{patch_gamelist, EntryPatch, GamelistPatch};
use gu_esde::EsdeError;
use gu_library::{DirtyGame, Library};
use std::collections::BTreeMap;
use std::path::Path;

/// While this process runs, ES-DE owns its gamelists.
pub const ESDE_PROCESS: &str = "ES-DE.exe";

#[derive(Debug, Default, PartialEq)]
pub struct FlushReport {
    pub games: usize,
    pub files: usize,
    /// ES-DE is running: nothing written, the queue waits.
    pub waiting: bool,
    pub errors: Vec<String>,
}

/// Gamelist elements for the queued groups of a game (`favorite`, `play`, `emulator`).
fn fields(g: &DirtyGame) -> Vec<(String, Option<String>)> {
    let has = |f: &str| g.fields.iter().any(|x| x == f);
    let mut out = Vec::new();
    if has("favorite") {
        out.push(("favorite".into(), g.favorite.then(|| "true".to_string())));
    }
    if has("play") {
        out.push(("playcount".into(), (g.play_count > 0).then(|| g.play_count.to_string())));
        out.push(("lastplayed".into(), g.last_played.and_then(format_esde_datetime)));
        out.push(("playtime".into(), (g.playtime_s > 0).then(|| g.playtime_s.to_string())));
    }
    if has("emulator") {
        out.push(("altemulator".into(), g.altemulator.clone()));
    }
    out
}

fn write_patch(file: &Path, patch: &GamelistPatch) -> anyhow::Result<()> {
    let old = match gu_esde::read_to_string(file) {
        Ok(s) => Some(s),
        Err(EsdeError::Io { source, .. }) if source.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(e.into()),
    };
    let text = patch_gamelist(old.as_deref(), patch)?;
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = file.with_extension("xml.tmp-gameunite");
    std::fs::write(&tmp, text)?;
    if old.is_some() {
        std::fs::copy(file, file.with_extension("xml.bak-gameunite"))?;
    }
    std::fs::rename(&tmp, file)?;
    Ok(())
}

/// Writes the queued changes. `es_running`: ES-DE is open, nothing is written.
/// Without ES-DE, or for store games, the queue is simply dropped.
pub fn flush(lib: &mut Library, src: &Sources, es_running: bool) -> anyhow::Result<FlushReport> {
    let dirty = lib.esde_dirty()?;
    let mut report = FlushReport::default();
    if dirty.games.is_empty() && dirty.systems.is_empty() {
        return Ok(report);
    }
    let Some(loc) = &src.location else {
        let ids: Vec<i64> = dirty.games.iter().map(|g| g.id).collect();
        let systems: Vec<String> = dirty.systems.iter().map(|(s, _)| s.clone()).collect();
        lib.clear_esde_dirty(&ids, &systems)?;
        return Ok(report);
    };
    if es_running {
        report.waiting = true;
        return Ok(report);
    }
    let mut per: BTreeMap<String, (GamelistPatch, Vec<i64>, bool)> = BTreeMap::new();
    let mut store = Vec::new();
    for g in &dirty.games {
        if g.system_id == PC_SYSTEM {
            store.push(g.id);
            continue;
        }
        let e = per.entry(g.system_id.clone()).or_default();
        e.0.entries.push(EntryPatch {
            path: g.path.clone(),
            folder: g.folder,
            name: g.name.clone(),
            fields: fields(g),
        });
        e.1.push(g.id);
    }
    for (system, alt) in &dirty.systems {
        let e = per.entry(system.clone()).or_default();
        e.0.alternative_emulator = Some(alt.clone());
        e.2 = true;
    }
    lib.clear_esde_dirty(&store, &[])?;
    for (system, (patch, ids, system_dirty)) in per {
        let file = loc
            .data_dir
            .join("gamelists")
            .join(&system)
            .join("gamelist.xml");
        match write_patch(&file, &patch) {
            Ok(()) => {
                report.files += 1;
                report.games += ids.len();
                let systems = if system_dirty { vec![system] } else { Vec::new() };
                lib.clear_esde_dirty(&ids, &systems)?;
            }
            Err(e) => report.errors.push(format!("{}: {e:#}", file.display())),
        }
    }
    Ok(report)
}
```

`DirtyGame.fields` vient de la tâche 2 (groupes `favorite`, `play`, `emulator`).

- [ ] **Step 5: Lancer les tests**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-app`
Expected: PASS.

- [ ] **Step 6: Commit**

```bash
export PATH="$HOME/.cargo/bin:$PATH"; cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
git add -A crates/gu-app
git commit -m "feat(app): write queued changes back to ES-DE gamelists"
```

---

### Task 12: Réglages de lancement, préparation d'un lancement, choix d'émulateur et disques (gu-app)

**Files:**
- Modify: `crates/gu-app/Cargo.toml` (+ `ts-rs`, `gu-events`)
- Modify: `crates/gu-core/src/paths.rs` (`scripts_dir`)
- Modify: `crates/gu-app/src/settings.rs` (`launch`, `events`)
- Rewrite: `crates/gu-app/src/resolve.rs`
- Create: `crates/gu-app/tests/common/mod.rs`, `crates/gu-app/tests/launch.rs`

- [ ] **Step 1: Dépendances, dossier des scripts, réglages**

`crates/gu-app/Cargo.toml`, `[dependencies]` : ajouter `gu-events.workspace = true` et `ts-rs.workspace = true`.

`crates/gu-core/src/paths.rs`, dans `impl AppPaths` :

```rust
    /// Event scripts, `scripts\<event>\*` (spec §6.3).
    pub fn scripts_dir(&self) -> PathBuf {
        self.config_dir.join("scripts")
    }
```

et dans le test `portable_layout_is_next_to_exe` :

```rust
        assert_eq!(
            p.scripts_dir(),
            Path::new(r"C:\Apps\GameUnite\data\scripts")
        );
```

`crates/gu-app/src/settings.rs` : ajouter `use std::collections::BTreeMap;`, les champs de `Settings` (après `esde`) :

```rust
    pub launch: LaunchSettings,
    pub events: EventSettings,
```

et :

```rust
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct LaunchSettings {
    pub minimize_on_launch: bool,
    /// Videos stopped and gamepads ignored by the interface during a game.
    pub pause_interface: bool,
    pub return_to_front: bool,
    pub track_playtime: bool,
    /// Select + Start twice closes the game.
    pub exit_combo: bool,
    /// Seconds between the close request and the forced stop.
    pub kill_after_s: u64,
    pub pc_kill_after_s: u64,
    /// Executable names (start, lower case) of emulators that handle the exit themselves.
    pub self_exit_emulators: Vec<String>,
    /// Added to the built-in emulator log table (key: start of the executable name).
    pub emulator_logs: BTreeMap<String, Vec<String>>,
}

impl Default for LaunchSettings {
    fn default() -> Self {
        Self {
            minimize_on_launch: false,
            pause_interface: true,
            return_to_front: true,
            track_playtime: true,
            exit_combo: true,
            kill_after_s: 6,
            pc_kill_after_s: 12,
            self_exit_emulators: vec!["retroarch".into()],
            emulator_logs: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct EventSettings {
    /// A script still running after this many seconds is stopped.
    pub timeout_s: u64,
}

impl Default for EventSettings {
    fn default() -> Self {
        Self { timeout_s: 10 }
    }
}
```

Test dans `settings.rs` :

```rust
    #[test]
    fn launch_defaults_and_partial_json() {
        let s: Settings =
            serde_json::from_str(r#"{"launch":{"killAfterS":3},"events":{"timeoutS":5}}"#).unwrap();
        assert_eq!(s.launch.kill_after_s, 3);
        assert_eq!(s.launch.pc_kill_after_s, 12);
        assert!(s.launch.exit_combo && s.launch.return_to_front && !s.launch.minimize_on_launch);
        assert_eq!(s.launch.self_exit_emulators, vec!["retroarch"]);
        assert_eq!(s.events.timeout_s, 5);
    }
```

- [ ] **Step 2: Écrire les tests qui échouent**

`crates/gu-app/tests/common/mod.rs` (une fausse installation ES-DE dont la console `test` a deux commandes : `Shell`, par `cmd.exe`, et `Missing`, sans règle) :

```rust
#![allow(dead_code)]

use gu_app::pipeline::{build_batch, load_sources, Sources};
use gu_app::settings::{PcGamesSettings, Settings};
use gu_core::{AppPaths, GameId};
use gu_library::Library;
use std::sync::Mutex;

pub struct Fake {
    pub tmp: tempfile::TempDir,
    pub settings: Settings,
    pub paths: AppPaths,
    pub src: Sources,
    pub lib: Mutex<Library>,
}

impl Fake {
    pub fn id(&self, path: &str) -> GameId {
        self.lib.lock().unwrap().game_id("test", path).unwrap().unwrap()
    }

    pub fn script(&self, rel: &str, text: &str) {
        let p = self.paths.scripts_dir().join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }
}

/// `command`: the `Shell` command of the `test` system.
pub fn fake_esde(command: &str) -> Fake {
    let tmp = tempfile::tempdir().unwrap();
    let app = tmp.path().join("app");
    let sysdir = app.join("resources/systems/windows");
    std::fs::create_dir_all(&sysdir).unwrap();
    std::fs::write(app.join("ES-DE.exe"), "").unwrap();
    std::fs::write(
        sysdir.join("es_systems.xml"),
        format!(
            r#"<?xml version="1.0"?>
<systemList><system><name>test</name><fullname>Test System</fullname><path>%ROMPATH%\test</path>
<extension>.txt .m3u</extension>
<command label="Shell">{command}</command>
<command label="Missing">%EMULATOR_NOPE% %ROM%</command>
<platform>test</platform><theme>test</theme></system></systemList>"#
        ),
    )
    .unwrap();
    std::fs::write(
        sysdir.join("es_find_rules.xml"),
        r#"<?xml version="1.0"?><ruleList><emulator name="OS-SHELL"><rule type="systempath"><entry>cmd.exe</entry></rule></emulator></ruleList>"#,
    )
    .unwrap();
    let data = tmp.path().join("ES-DE");
    std::fs::create_dir_all(data.join("gamelists")).unwrap();
    let roms = tmp.path().join("roms/test");
    std::fs::create_dir_all(roms.join("discs")).unwrap();
    std::fs::write(roms.join("Game.txt"), "").unwrap();
    std::fs::write(
        roms.join("Multi.m3u"),
        "discs/Multi (Disc 1).txt\ndiscs/Multi (Disc 2).txt\n",
    )
    .unwrap();
    std::fs::write(roms.join("discs/Multi (Disc 1).txt"), "").unwrap();
    std::fs::write(roms.join("discs/Multi (Disc 2).txt"), "").unwrap();
    let settings = Settings {
        esde_data_dir: Some(data),
        esde_install_dir: Some(app),
        rom_dir: Some(tmp.path().join("roms")),
        pc_games: PcGamesSettings {
            steam: false,
            epic: false,
            ubisoft: false,
            ..PcGamesSettings::default()
        },
        ..Settings::default()
    };
    let src = load_sources(&settings, tmp.path());
    let (batch, _) = build_batch(&src, &[], true);
    let mut lib = Library::open_in_memory().unwrap();
    lib.apply_import(&batch, 1).unwrap();
    let paths = AppPaths::portable(&tmp.path().join("gameunite"));
    Fake {
        tmp,
        settings,
        paths,
        src,
        lib: Mutex::new(lib),
    }
}
```

`crates/gu-app/tests/launch.rs` :

```rust
#![cfg(windows)]

mod common;

use common::fake_esde;
use gu_app::play::{FailureKind, LaunchFailure};
use gu_app::resolve::{alternatives, discs, emulator_choice, prepare, system_emulator_choice, Plan};
use gu_launcher::RealEnv;

#[test]
fn emulator_choice_lists_the_system_commands() {
    let f = fake_esde("%HIDEWINDOW% %EMULATOR_OS-SHELL% /C exit 0");
    let id = f.id("Game.txt");
    let lib = f.lib.lock().unwrap();
    let c = emulator_choice(&f.src, &lib, id, &RealEnv).unwrap().unwrap();
    let opts: Vec<_> = c.options.iter().map(|o| (o.label.as_str(), o.available)).collect();
    assert_eq!(opts, vec![("Shell", true), ("Missing", false)]);
    assert_eq!(c.current.as_deref(), Some("Shell"));
    assert_eq!((c.chosen, c.fallback.as_deref()), (None, Some("Shell")));
    let s = system_emulator_choice(&f.src, &lib, "test", &RealEnv).unwrap().unwrap();
    assert_eq!(s.current.as_deref(), Some("Shell"));
}

#[test]
fn a_chosen_emulator_that_is_missing_fails_with_alternatives() {
    let f = fake_esde("%HIDEWINDOW% %EMULATOR_OS-SHELL% /C exit 0");
    let id = f.id("Game.txt");
    let mut lib = f.lib.lock().unwrap();
    lib.set_game_emulator(id, Some("Missing")).unwrap();
    let err = prepare(&f.src, &lib, id, None, &RealEnv).unwrap_err();
    let fail = LaunchFailure::from_error(id, "Game", &err);
    assert_eq!(fail.kind, FailureKind::EmulatorNotFound);
    assert_eq!(alternatives(&f.src, &lib, id, Some("Missing"), &RealEnv), vec!["Shell"]);
    // Once only: the saved choice stays.
    let t = prepare(&f.src, &lib, id, Some("Shell"), &RealEnv).unwrap();
    assert!(matches!(t.plan, Plan::Command(ref r) if r.label.as_deref() == Some("Shell")));
    let c = emulator_choice(&f.src, &lib, id, &RealEnv).unwrap().unwrap();
    assert_eq!(c.chosen.as_deref(), Some("Missing"));
}
```

Et, dans le même fichier :

```rust
#[test]
fn multi_disc_games_and_disc_choice() {
    let f = fake_esde("%HIDEWINDOW% %EMULATOR_OS-SHELL% /C type %ROM%");
    let id = f.id("Multi.m3u");
    let mut lib = f.lib.lock().unwrap();
    assert!(lib.game_id("test", "discs/Multi (Disc 1).txt").unwrap().is_none());
    assert_eq!(
        discs(&f.src, &lib, id).unwrap(),
        vec!["discs/Multi (Disc 1).txt", "discs/Multi (Disc 2).txt"]
    );
    let args = |lib: &gu_library::Library| match prepare(&f.src, lib, id, None, &RealEnv).unwrap().plan {
        Plan::Command(r) => r.args,
        Plan::Store { .. } => panic!("not a store game"),
    };
    assert!(args(&lib).ends_with(r#"Multi.m3u""#));
    lib.set_disc_choice(id, Some("discs/Multi (Disc 2).txt")).unwrap();
    assert!(args(&lib).ends_with(r#"Multi (Disc 2).txt""#), "{}", args(&lib));
}
```

(`LaunchFailure` et `FailureKind` sont créés au Step 4, dans `crates/gu-app/src/play.rs`.)

- [ ] **Step 3: Lancer les tests pour les voir échouer**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-app --test launch`
Expected: FAIL à la compilation (`prepare`, `emulator_choice`, `play` absents).

- [ ] **Step 4: Implémenter `resolve.rs` et les types d'échec**

Réécrire `crates/gu-app/src/resolve.rs` :

```rust
//! From a library game to what starts it (spec §6.1): command with the chosen emulator,
//! disc of a playlist, or store URI.

use crate::pipeline::{system_dir, Sources, PC_SYSTEM};
use anyhow::{anyhow, bail, Context};
use gu_core::GameId;
use gu_esde::m3u::{is_m3u, m3u_discs};
use gu_esde::systems::SystemDef;
use gu_launcher::{choose_command, resolve, HostEnv, LaunchContext, Resolved};
use gu_library::{LaunchPrefs, Library};
use serde::Serialize;
use std::path::{Path, PathBuf};
use ts_rs::TS;

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct EmulatorOption {
    pub label: String,
    pub available: bool,
    /// Program found, or why not.
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct EmulatorChoice {
    pub options: Vec<EmulatorOption>,
    /// Label used now.
    pub current: Option<String>,
    /// GameUnite's own choice at this level (game or system).
    pub chosen: Option<String>,
    /// Label used once this level is back to "default".
    pub fallback: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Plan {
    Command(Resolved),
    Store {
        uri: String,
        install_dir: Option<PathBuf>,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Target {
    pub id: GameId,
    pub name: String,
    pub system_id: String,
    pub system_full: String,
    /// Absolute game path (or the store key), first argument of the event scripts.
    pub script_path: String,
    pub plan: Plan,
}

fn system_def<'a>(src: &'a Sources, system: &str) -> anyhow::Result<&'a SystemDef> {
    src.systems
        .iter()
        .find(|s| s.name == system)
        .ok_or_else(|| anyhow!("unknown system {system}"))
}

fn prefs_of(lib: &Library, id: GameId) -> anyhow::Result<LaunchPrefs> {
    lib.launch_prefs(id)?
        .ok_or_else(|| anyhow!("game {id} is not in the library"))
}

/// Path given to the command, and folder of the gamelist entry when it is a folder.
fn launch_path(p: &LaunchPrefs, dir: &Path) -> (String, Option<PathBuf>) {
    if let Some(link) = &p.folderlink {
        return (format!("{}/{link}", p.path), Some(dir.join(&p.path)));
    }
    if let Some(disc) = p.disc_choice.as_deref().filter(|_| is_m3u(&p.path)) {
        if dir.join(disc).is_file() {
            return (disc.to_string(), None);
        }
    }
    (p.path.clone(), p.is_dir.then(|| dir.join(&p.path)))
}

/// What starts game `id`. `emulator`: a label for this launch only (launch error screen).
pub fn prepare(
    src: &Sources,
    lib: &Library,
    id: GameId,
    emulator: Option<&str>,
    env: &dyn HostEnv,
) -> anyhow::Result<Target> {
    let p = prefs_of(lib, id)?;
    if p.system_id == PC_SYSTEM {
        let uri = p.launch_uri.clone().context("no launch URI")?;
        return Ok(Target {
            id,
            name: p.name.clone(),
            system_id: p.system_id.clone(),
            system_full: "PC".into(),
            script_path: p.path.clone(),
            plan: Plan::Store {
                uri,
                install_dir: p.install_dir.as_ref().map(PathBuf::from),
            },
        });
    }
    let def = system_def(src, &p.system_id)?;
    let mut prefs = vec![emulator];
    prefs.extend(p.emulator_prefs());
    let cmd = choose_command(def, &prefs)?;
    let dir = system_dir(def, &src.rom_root);
    let (game_path, entry_dir) = launch_path(&p, &dir);
    let ctx = LaunchContext {
        rom_root: &src.rom_root,
        system_dir: &dir,
        game_path: &game_path,
        entry_dir: entry_dir.as_deref(),
        espath: src.espath(),
        rules: &src.rules,
    };
    let mut r = resolve(&cmd.template, &ctx, env).with_context(|| {
        format!(
            "{}/{} with \"{}\"",
            p.system_id,
            p.path,
            cmd.label.as_deref().unwrap_or("default")
        )
    })?;
    r.label = cmd.label.clone();
    Ok(Target {
        id,
        name: p.name.clone(),
        system_id: p.system_id.clone(),
        system_full: def.full_name.clone(),
        script_path: dir.join(&p.path).to_string_lossy().into_owned(),
        plan: Plan::Command(r),
    })
}

/// `<system>/<path>` to its command (ROM games only; `gameunite-cli check-systems`).
pub fn resolve_game(
    src: &Sources,
    lib: &Library,
    system: &str,
    path: &str,
    env: &dyn HostEnv,
) -> anyhow::Result<Resolved> {
    let id = lib
        .game_id(system, path)?
        .ok_or_else(|| anyhow!("{system}/{path} is not in the library"))?;
    match prepare(src, lib, id, None, env)?.plan {
        Plan::Command(r) => Ok(r),
        Plan::Store { .. } => bail!("{system}/{path} is a store game"),
    }
}

fn options(src: &Sources, def: &SystemDef, env: &dyn HostEnv) -> Vec<EmulatorOption> {
    let dir = system_dir(def, &src.rom_root);
    let ctx = LaunchContext {
        rom_root: &src.rom_root,
        system_dir: &dir,
        game_path: "game",
        entry_dir: None,
        espath: src.espath(),
        rules: &src.rules,
    };
    def.commands
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let label = c.label.clone().unwrap_or_else(|| format!("#{}", i + 1));
            match resolve(&c.template, &ctx, env) {
                Ok(r) => EmulatorOption {
                    label,
                    available: true,
                    detail: r.program.display().to_string(),
                },
                Err(e) => EmulatorOption {
                    label,
                    available: false,
                    detail: e.to_string(),
                },
            }
        })
        .collect()
}

fn label_of(def: &SystemDef, prefs: &[Option<&str>]) -> Option<String> {
    choose_command(def, prefs).ok().and_then(|c| c.label.clone())
}

/// Emulators for one game; `None` for a store game.
pub fn emulator_choice(
    src: &Sources,
    lib: &Library,
    id: GameId,
    env: &dyn HostEnv,
) -> anyhow::Result<Option<EmulatorChoice>> {
    let p = prefs_of(lib, id)?;
    if p.system_id == PC_SYSTEM {
        return Ok(None);
    }
    let def = system_def(src, &p.system_id)?;
    Ok(Some(EmulatorChoice {
        options: options(src, def, env),
        current: label_of(def, &p.emulator_prefs()),
        chosen: p.game_override.clone(),
        fallback: label_of(def, &[p.system_override.as_deref(), p.system_alt.as_deref()]),
    }))
}

/// Emulators for a whole system; `None` for PC games.
pub fn system_emulator_choice(
    src: &Sources,
    lib: &Library,
    system: &str,
    env: &dyn HostEnv,
) -> anyhow::Result<Option<EmulatorChoice>> {
    if system == PC_SYSTEM {
        return Ok(None);
    }
    let def = system_def(src, system)?;
    let (chosen, alt) = lib.system_emulator(system)?;
    Ok(Some(EmulatorChoice {
        options: options(src, def, env),
        current: label_of(def, &[chosen.as_deref(), alt.as_deref()]),
        chosen,
        fallback: label_of(def, &[]),
    }))
}

/// Other emulators of the game's system found on this PC (launch error screen).
pub fn alternatives(
    src: &Sources,
    lib: &Library,
    id: GameId,
    used: Option<&str>,
    env: &dyn HostEnv,
) -> Vec<String> {
    let Ok(Some(c)) = emulator_choice(src, lib, id, env) else {
        return Vec::new();
    };
    c.options
        .into_iter()
        .filter(|o| o.available && Some(o.label.as_str()) != used)
        .map(|o| o.label)
        .collect()
}

/// Discs of a `.m3u` game, relative to the system folder; empty for other games.
pub fn discs(src: &Sources, lib: &Library, id: GameId) -> anyhow::Result<Vec<String>> {
    let p = prefs_of(lib, id)?;
    if p.system_id == PC_SYSTEM || !is_m3u(&p.path) {
        return Ok(Vec::new());
    }
    let dir = system_dir(system_def(src, &p.system_id)?, &src.rom_root);
    let text = std::fs::read(dir.join(&p.path))
        .map(|b| String::from_utf8_lossy(&b).into_owned())
        .unwrap_or_default();
    Ok(m3u_discs(&text, &p.path))
}
```

Créer `crates/gu-app/src/play.rs` avec, pour l'instant, les types d'échec (le reste vient à la tâche 13) et ajouter `pub mod play;` dans `crates/gu-app/src/lib.rs` :

```rust
//! One game session, from the game-start scripts to the game-end scripts (spec §6.2, §6.3).
//! Used by the interface and by the command line alike; no Tauri here.

use gu_core::GameId;
use gu_launcher::LaunchError;
use serde::Serialize;
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum FailureKind {
    EmulatorNotFound,
    /// A game-start script exited with code 2.
    Blocked,
    /// Another game is running; `message` is its name.
    AlreadyRunning,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LaunchFailure {
    #[ts(type = "number")]
    pub id: GameId,
    pub name: String,
    pub kind: FailureKind,
    pub message: String,
    /// Paths tried for a missing emulator or core.
    pub tried: Vec<String>,
    /// Other emulators found for this system.
    pub alternatives: Vec<String>,
}

impl LaunchFailure {
    pub fn new(id: GameId, name: &str, kind: FailureKind, message: impl Into<String>) -> Self {
        Self {
            id,
            name: name.to_string(),
            kind,
            message: message.into(),
            tried: Vec::new(),
            alternatives: Vec::new(),
        }
    }

    /// From a resolution error: a missing emulator or core gives the paths tried.
    pub fn from_error(id: GameId, name: &str, e: &anyhow::Error) -> Self {
        let mut f = Self::new(id, name, FailureKind::Failed, format!("{e:#}"));
        match e.downcast_ref::<LaunchError>() {
            Some(LaunchError::EmulatorNotFound { tried, .. })
            | Some(LaunchError::CoreNotFound { tried, .. }) => {
                f.kind = FailureKind::EmulatorNotFound;
                f.tried = tried.clone();
            }
            Some(LaunchError::NoRuleForEmulator(_)) | Some(LaunchError::NoRuleForCore(_)) => {
                f.kind = FailureKind::EmulatorNotFound;
            }
            _ => {}
        }
        f
    }
}
```

Dans `crates/gu-app/src/main.rs`, `resolve_game` garde sa signature : rien à changer. Dans `src-tauri/src/state.rs`, `launch_plan` appelle `resolve_game`, qui ne sert plus aux jeux PC : rien à changer non plus (réécrit à la tâche 15).

- [ ] **Step 5: Lancer les tests**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-core -p gu-app`
Expected: PASS (dont `tests/launch.rs` et `tests/pipeline.rs`) ; `ui/src/lib/bindings/` gagne `EmulatorChoice.ts`, `EmulatorOption.ts`, `FailureKind.ts`, `LaunchFailure.ts`.

- [ ] **Step 6: Commit**

```bash
export PATH="$HOME/.cargo/bin:$PATH"; cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
git add -A crates ui/src/lib/bindings
git commit -m "feat(app): launch preparation with emulator choices, discs and launch failures"
```

---

### Task 13: Déroulé d'une partie (`play.rs`)

**Files:**
- Modify: `crates/gu-app/src/play.rs`
- Create: `crates/gu-app/tests/play.rs`

- [ ] **Step 1: Écrire les tests qui échouent**

`crates/gu-app/tests/play.rs` :

```rust
#![cfg(windows)]

mod common;

use common::fake_esde;
use gu_app::play::{start, FailureKind, PlayConfig};
use gu_app::resolve::prepare;
use gu_launcher::RealEnv;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

fn config(f: &common::Fake) -> PlayConfig {
    let mut cfg = PlayConfig::from_settings(&f.settings, &f.paths);
    cfg.poll = Duration::from_millis(200);
    cfg.close_grace = Duration::from_secs(1);
    cfg
}

#[test]
fn quick_exit_gives_code_alternatives_and_script_messages() {
    let f = fake_esde("%HIDEWINDOW% %EMULATOR_OS-SHELL% /C exit 3");
    f.script("game-end/sync.bat", "@echo gameunite-toast: synced %GU_PLAYTIME_S% %~2\r\n");
    let id = f.id("Game.txt");
    let target = prepare(&f.src, &f.lib.lock().unwrap(), id, None, &RealEnv).unwrap();
    let cfg = config(&f);
    let (running, started) = start(&f.lib, &cfg, target).unwrap();
    assert_eq!(started.emulator.as_deref(), Some("Shell"));
    assert!(!started.background);
    let ended = running.wait(&f.lib, &cfg, |used| {
        assert_eq!(used, Some("Shell"));
        vec!["Other".into()]
    });
    assert_eq!(ended.exit_code, Some(3));
    assert!(ended.quick_exit);
    assert_eq!(ended.alternatives, vec!["Other"]);
    assert_eq!(ended.messages, vec![format!("synced {} Game", ended.duration_s)]);
    let d = f.lib.lock().unwrap().game(id).unwrap().unwrap();
    assert_eq!(d.summary.play_count, 1);
}

#[test]
fn stop_request_closes_then_kills() {
    let f = fake_esde("%HIDEWINDOW% %EMULATOR_OS-SHELL% /C ping -n 30 127.0.0.1");
    let id = f.id("Game.txt");
    let target = prepare(&f.src, &f.lib.lock().unwrap(), id, None, &RealEnv).unwrap();
    let cfg = config(&f);
    let (running, _) = start(&f.lib, &cfg, target).unwrap();
    let stop = running.stop_flag();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(500));
        stop.store(true, Ordering::SeqCst);
    });
    let t = Instant::now();
    let ended = running.wait(&f.lib, &cfg, |_| Vec::new());
    assert!(t.elapsed() < Duration::from_secs(6), "{:?}", t.elapsed());
    assert!(!ended.quick_exit, "asked to stop");
}

#[test]
fn game_start_script_can_cancel_the_launch() {
    let f = fake_esde("%HIDEWINDOW% %EMULATOR_OS-SHELL% /C exit 0");
    f.script("game-start/check.bat", "@echo gameunite-toast: no NAS\r\n@exit /b 2\r\n");
    let id = f.id("Game.txt");
    let target = prepare(&f.src, &f.lib.lock().unwrap(), id, None, &RealEnv).unwrap();
    let err = start(&f.lib, &config(&f), target).err().unwrap();
    assert_eq!((err.kind, err.message.as_str()), (FailureKind::Blocked, "no NAS"));
    let d = f.lib.lock().unwrap().game(id).unwrap().unwrap();
    assert_eq!(d.summary.play_count, 0, "not counted");
}
```

- [ ] **Step 2: Lancer les tests pour les voir échouer**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-app --test play`
Expected: FAIL à la compilation (`start`, `PlayConfig` absents).

- [ ] **Step 3: Implémenter**

Dans `crates/gu-app/src/play.rs`, remplacer les imports de la tâche 12 par :

```rust
use crate::resolve::{Plan, Target};
use crate::settings::Settings;
use gu_core::{AppPaths, GameId};
use gu_events::{Event, GameArgs};
use gu_launcher::logs::{default_logs, find_log, tail};
use gu_launcher::{open_uri, LaunchError, Status, Tracked, Watch};
use gu_library::Library;
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use ts_rs::TS;
```

puis, après `impl LaunchFailure` :

```rust
/// Launch settings, read once per game.
#[derive(Debug, Clone)]
pub struct PlayConfig {
    pub scripts_dir: PathBuf,
    pub script_timeout: Duration,
    pub track_playtime: bool,
    /// Lower-case starts of executable names.
    pub self_exit: Vec<String>,
    pub close_grace: Duration,
    pub pc_close_grace: Duration,
    pub logs: BTreeMap<String, Vec<String>>,
    pub quick_exit: Duration,
    pub appear_timeout: Duration,
    pub poll: Duration,
}

impl PlayConfig {
    pub fn from_settings(s: &Settings, paths: &AppPaths) -> Self {
        let mut logs = default_logs();
        logs.extend(s.launch.emulator_logs.clone());
        Self {
            scripts_dir: paths.scripts_dir(),
            script_timeout: Duration::from_secs(s.events.timeout_s),
            track_playtime: s.launch.track_playtime,
            self_exit: s
                .launch
                .self_exit_emulators
                .iter()
                .map(|e| e.to_lowercase())
                .collect(),
            close_grace: Duration::from_secs(s.launch.kill_after_s),
            pc_close_grace: Duration::from_secs(s.launch.pc_kill_after_s),
            logs,
            quick_exit: Duration::from_secs(3),
            appear_timeout: Duration::from_secs(180),
            poll: Duration::from_secs(2),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Started {
    #[ts(type = "number")]
    pub id: GameId,
    pub name: String,
    /// Label of the emulator command; `None` for a store game.
    pub emulator: Option<String>,
    /// `%RUNINBACKGROUND%`: the interface stays active.
    pub background: bool,
    /// Messages of the game-start scripts.
    pub messages: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Ended {
    #[ts(type = "number")]
    pub id: GameId,
    pub name: String,
    pub emulator: Option<String>,
    #[ts(type = "number")]
    pub duration_s: i64,
    /// Total play time of the game.
    #[ts(type = "number")]
    pub playtime_s: i64,
    pub exit_code: Option<i32>,
    /// Closed by itself within 3 s: the launch error screen opens.
    pub quick_exit: bool,
    pub log_tail: Vec<String>,
    pub log_path: Option<String>,
    /// Messages of the game-end scripts.
    pub messages: Vec<String>,
    pub alternatives: Vec<String>,
}

fn locked(lib: &Mutex<Library>) -> MutexGuard<'_, Library> {
    lib.lock().unwrap_or_else(|e| e.into_inner())
}

fn script_env(t: &Target, label: Option<&str>) -> Vec<(String, String)> {
    vec![
        ("GU_GAME_ID".into(), t.id.to_string()),
        ("GU_SYSTEM".into(), t.system_id.clone()),
        ("GU_EMULATOR".into(), label.unwrap_or_default().to_string()),
    ]
}

fn game_args(t: &Target) -> GameArgs {
    GameArgs {
        path: t.script_path.clone(),
        name: t.name.clone(),
        system: t.system_id.clone(),
        system_full: t.system_full.clone(),
    }
}

/// A started game, until `wait` returns.
pub struct Running {
    target: Target,
    watch: Option<Watch>,
    session: i64,
    started: Instant,
    emulator: Option<PathBuf>,
    label: Option<String>,
    stop: Arc<AtomicBool>,
}

/// Runs the game-start scripts, starts the game and opens its session.
pub fn start(
    lib: &Mutex<Library>,
    cfg: &PlayConfig,
    target: Target,
) -> Result<(Running, Started), LaunchFailure> {
    let (id, name) = (target.id, target.name.clone());
    let fail = move |kind, msg: String| LaunchFailure::new(id, &name, kind, msg);
    let (label, emulator, background) = match &target.plan {
        Plan::Command(r) => (r.label.clone(), Some(r.program.clone()), r.run_in_background),
        Plan::Store { .. } => (None, None, false),
    };
    let pre = gu_events::run(
        &cfg.scripts_dir,
        Event::GameStart,
        Some(&game_args(&target)),
        &script_env(&target, label.as_deref()),
        cfg.script_timeout,
    );
    if let Some(msg) = pre.blocked.clone() {
        return Err(fail(FailureKind::Blocked, msg));
    }
    let watch = match &target.plan {
        Plan::Command(r) => Some(Watch::Process(Tracked::spawn(r).map_err(|e| {
            fail(
                FailureKind::Failed,
                format!("starting {}: {e}", r.program.display()),
            )
        })?)),
        Plan::Store { uri, install_dir } => {
            open_uri(uri).map_err(|e| fail(FailureKind::Failed, format!("opening {uri}: {e}")))?;
            install_dir
                .clone()
                .map(|d| Watch::folder(d, cfg.appear_timeout))
        }
    };
    let now = chrono::Utc::now().timestamp();
    let session = locked(lib)
        .session_start(target.id, label.as_deref(), now)
        .map_err(|e| fail(FailureKind::Failed, e.to_string()))?;
    let started = Started {
        id: target.id,
        name: target.name.clone(),
        emulator: label.clone(),
        background,
        messages: pre.toasts(),
    };
    Ok((
        Running {
            target,
            watch,
            session,
            started: Instant::now(),
            emulator,
            label,
            stop: Arc::new(AtomicBool::new(false)),
        },
        started,
    ))
}

impl Running {
    pub fn id(&self) -> GameId {
        self.target.id
    }

    /// Set it (exit combo) to close the game: its windows first, then its processes.
    pub fn stop_flag(&self) -> Arc<AtomicBool> {
        self.stop.clone()
    }

    fn exits_by_itself(&self, cfg: &PlayConfig) -> bool {
        let Some(exe) = &self.emulator else {
            return false;
        };
        let stem = exe
            .file_stem()
            .map(|s| s.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        cfg.self_exit.iter().any(|k| stem.starts_with(k.as_str()))
    }

    /// Waits for the end of the game, records the session and runs the game-end scripts.
    /// `alternatives(used label)` is called only after a quick exit.
    pub fn wait(
        mut self,
        lib: &Mutex<Library>,
        cfg: &PlayConfig,
        alternatives: impl FnOnce(Option<&str>) -> Vec<String>,
    ) -> Ended {
        let grace = match self.target.plan {
            Plan::Store { .. } => cfg.pc_close_grace,
            Plan::Command(_) => cfg.close_grace,
        };
        let self_exit = self.exits_by_itself(cfg);
        let mut stopping: Option<Instant> = None;
        let mut killed = false;
        let mut next_poll = Instant::now();
        let status = loop {
            let Some(watch) = self.watch.as_mut() else {
                break Status::NeverStarted;
            };
            if stopping.is_none() && self.stop.swap(false, Ordering::SeqCst) && !self_exit {
                watch.close();
                stopping = Some(Instant::now());
            }
            if let Some(t) = stopping {
                if !killed && t.elapsed() >= grace {
                    watch.kill();
                    killed = true;
                }
            }
            if Instant::now() >= next_poll {
                match watch.status() {
                    Status::Running => {}
                    s => break s,
                }
                next_poll = Instant::now()
                    + if stopping.is_some() {
                        Duration::from_millis(200)
                    } else {
                        cfg.poll
                    };
            }
            std::thread::sleep(Duration::from_millis(100));
        };
        let exit_code = match status {
            Status::Ended { exit_code } => exit_code,
            _ => None,
        };
        let elapsed = self.started.elapsed();
        let count = cfg.track_playtime && !matches!(status, Status::NeverStarted);
        let totals = locked(lib)
            .session_end(self.session, chrono::Utc::now().timestamp(), exit_code, count)
            .ok();
        let quick = matches!(self.target.plan, Plan::Command(_))
            && stopping.is_none()
            && elapsed < cfg.quick_exit;
        let (log_tail, log_path) = match (&self.emulator, quick) {
            (Some(exe), true) => match find_log(&cfg.logs, exe) {
                Some(p) => (tail(&p, 12), Some(p.to_string_lossy().into_owned())),
                None => (Vec::new(), None),
            },
            _ => (Vec::new(), None),
        };
        let alternatives = if quick {
            alternatives(self.label.as_deref())
        } else {
            Vec::new()
        };
        let duration = totals.map(|t| t.duration_s).unwrap_or(0);
        let mut env = script_env(&self.target, self.label.as_deref());
        env.push(("GU_PLAYTIME_S".into(), duration.to_string()));
        let post = gu_events::run(
            &cfg.scripts_dir,
            Event::GameEnd,
            Some(&game_args(&self.target)),
            &env,
            cfg.script_timeout,
        );
        Ended {
            id: self.target.id,
            name: self.target.name.clone(),
            emulator: self.label.clone(),
            duration_s: duration,
            playtime_s: totals.map(|t| t.playtime_s).unwrap_or(0),
            exit_code,
            quick_exit: quick,
            log_tail,
            log_path,
            messages: post.toasts(),
            alternatives,
        }
    }
}
```

- [ ] **Step 4: Lancer les tests**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-app`
Expected: PASS (`tests/play.rs` en quelques secondes) ; bindings `Started.ts` et `Ended.ts` créés.

- [ ] **Step 5: Commit**

```bash
export PATH="$HOME/.cargo/bin:$PATH"; cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
git add -A crates/gu-app ui/src/lib/bindings
git commit -m "feat(app): game session: scripts, tracking, exit request, play time, quick exit report"
```

---

### Task 14: Ligne de commande partagée (`cli.rs`) et `gameunite-cli`

**Files:**
- Create: `crates/gu-app/src/cli.rs`
- Modify: `crates/gu-app/src/lib.rs` (`pub mod cli;`)
- Rewrite: `crates/gu-app/src/main.rs`
- Create: `crates/gu-app/tests/cli.rs`

- [ ] **Step 1: Écrire les tests qui échouent**

`crates/gu-app/src/cli.rs`, d'abord les tests unitaires :

```rust
//! Command line of `gameunite.exe` (spec §6.4), shared with `gameunite-cli`.

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> anyhow::Result<Option<CliCommand>> {
        parse_flags(&args.iter().map(|s| s.to_string()).collect::<Vec<_>>())
    }

    #[test]
    fn flags() {
        assert_eq!(parse(&[]).unwrap(), None);
        assert_eq!(parse(&["--continue"]).unwrap(), Some(CliCommand::Continue));
        assert_eq!(
            parse(&["--launch", "snes/Super Metroid (Europe).zip"]).unwrap(),
            Some(CliCommand::Launch("snes/Super Metroid (Europe).zip".into()))
        );
        assert_eq!(
            parse(&["--list", "recent", "--json", "--limit", "12"]).unwrap(),
            Some(CliCommand::List {
                what: "recent".into(),
                limit: 12
            })
        );
        assert_eq!(
            parse(&["--list", "favorites"]).unwrap(),
            Some(CliCommand::List {
                what: "favorites".into(),
                limit: 50
            })
        );
        assert!(parse(&["--launch"]).is_err());
        assert!(parse(&["--nope"]).is_err());
        assert!(CliCommand::Import.is_console());
        assert!(!CliCommand::Continue.is_console());
    }

    #[test]
    fn game_arguments() {
        assert_eq!(split_game("steam:1145360").unwrap(), (PC_SYSTEM, "steam:1145360"));
        assert_eq!(split_game("snes/sub/A.zip").unwrap(), ("snes", "sub/A.zip"));
        assert!(split_game("nothing").is_err());
    }
}
```

`crates/gu-app/tests/cli.rs` :

```rust
use gu_app::cli::{run_console, CliCommand};
use gu_app::settings::{PcGamesSettings, Settings};
use gu_core::AppPaths;
use std::path::PathBuf;

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/esde-basic")
}

#[test]
fn import_list_and_resolve_on_the_console() {
    let tmp = tempfile::tempdir().unwrap();
    let paths = AppPaths::portable(tmp.path());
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
    let out = run_console(&CliCommand::Import, &paths, &settings, &home).unwrap();
    assert!(out.contains("added 4"), "{out}");

    let list = CliCommand::List {
        what: "favorites".into(),
        limit: 10,
    };
    let json: serde_json::Value =
        serde_json::from_str(&run_console(&list, &paths, &settings, &home).unwrap()).unwrap();
    assert_eq!(json[0]["name"], "ActRaiser");
    assert_eq!(json[0]["launch"], "snes/ActRaiser (France).zip");
    assert!(json[0]["cover"]
        .as_str()
        .unwrap()
        .ends_with("ActRaiser (France).png"));

    let resolve = CliCommand::Resolve("snes/ActRaiser (France).zip".into());
    let out = run_console(&resolve, &paths, &settings, &home).unwrap();
    assert!(out.contains("retroarch.exe"), "{out}");
    assert!(run_console(&CliCommand::Continue, &paths, &settings, &home).is_err());
}
```

(Le jeu d'essai `esde-basic` compte 4 jeux hors PC : ActRaiser, Super Metroid, Demon's Souls, Super Mario Bros. U. Si l'import en annonce un autre nombre, lire la sortie et ajuster l'assertion au nombre réel de fichiers du jeu d'essai, pas l'inverse.)

Dans `crates/gu-app/src/lib.rs` : `pub mod cli;`.

- [ ] **Step 2: Lancer les tests pour les voir échouer**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-app cli`
Expected: FAIL à la compilation.

- [ ] **Step 3: Implémenter `cli.rs`**

Au-dessus des tests :

```rust
use crate::pipeline::{load_sources, run_import, PC_SYSTEM};
use crate::play::{start, Ended, PlayConfig};
use crate::resolve::{alternatives, prepare};
use crate::settings::Settings;
use anyhow::{anyhow, bail, Context};
use gu_core::{AppPaths, GameId, MediaKind};
use gu_launcher::RealEnv;
use gu_library::{GameQuery, GameSummary, Library, SortBy};
use serde::Serialize;
use std::path::Path;
use std::sync::Mutex;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CliCommand {
    Import,
    Resolve(String),
    List { what: String, limit: u32 },
    Launch(String),
    Continue,
}

impl CliCommand {
    /// Runs without the interface, output on the console.
    pub fn is_console(&self) -> bool {
        !matches!(self, CliCommand::Launch(_) | CliCommand::Continue)
    }
}

fn value(it: &mut std::slice::Iter<'_, String>, flag: &str) -> anyhow::Result<String> {
    it.next()
        .cloned()
        .ok_or_else(|| anyhow!("{flag} needs a value"))
}

/// Flags of `gameunite` (program name excluded). `Ok(None)`: just open the interface.
pub fn parse_flags(args: &[String]) -> anyhow::Result<Option<CliCommand>> {
    let mut cmd = None;
    let mut limit = 50;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--import" => cmd = Some(CliCommand::Import),
            "--continue" => cmd = Some(CliCommand::Continue),
            "--launch" => cmd = Some(CliCommand::Launch(value(&mut it, a)?)),
            "--resolve" => cmd = Some(CliCommand::Resolve(value(&mut it, a)?)),
            "--list" => {
                cmd = Some(CliCommand::List {
                    what: value(&mut it, a)?,
                    limit: 0,
                })
            }
            "--limit" => limit = value(&mut it, a)?.parse().context("--limit")?,
            "--json" => {}
            other if other.starts_with("--") => bail!("unknown option {other}"),
            _ => {}
        }
    }
    if let Some(CliCommand::List { limit: l, .. }) = &mut cmd {
        *l = limit;
    }
    Ok(cmd)
}

/// `<system>/<file>`, or `steam:<appid>`, `epic:<app>`, `ubisoft:<id>`.
pub fn split_game(arg: &str) -> anyhow::Result<(&str, &str)> {
    if let Some((store, _)) = arg.split_once(':') {
        if ["steam", "epic", "ubisoft"].contains(&store) {
            return Ok((PC_SYSTEM, arg));
        }
    }
    arg.split_once('/')
        .ok_or_else(|| anyhow!("expected <system>/<file>, got {arg}"))
}

pub fn game_ref(lib: &Library, arg: &str) -> anyhow::Result<GameId> {
    let (system, path) = split_game(arg)?;
    lib.game_id(system, path)?
        .ok_or_else(|| anyhow!("{arg} is not in the library"))
}

/// The game of `--launch` or `--continue`.
pub fn launch_target(lib: &Library, cmd: &CliCommand) -> anyhow::Result<GameId> {
    match cmd {
        CliCommand::Launch(arg) => game_ref(lib, arg),
        CliCommand::Continue => lib.last_played()?.ok_or_else(|| anyhow!("no game played yet")),
        _ => bail!("not a launch command"),
    }
}

/// One game of `--list`, for outside tools (Apollo tiles).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListItem {
    pub id: GameId,
    pub name: String,
    pub system: String,
    /// Argument for `--launch`.
    pub launch: String,
    pub cover: Option<String>,
}

/// `favorites`, `recent`, `collection:<name>`, `search:<text>`.
pub fn list(lib: &Library, what: &str, limit: u32) -> anyhow::Result<Vec<ListItem>> {
    let games: Vec<GameSummary> = match what.split_once(':') {
        Some(("collection", name)) => {
            let col = lib
                .collections()?
                .into_iter()
                .find(|c| c.name == name)
                .ok_or_else(|| anyhow!("no collection {name}"))?;
            lib.list_games(&GameQuery {
                collection: Some(col.id),
                sort: SortBy::Position,
                limit,
                ..GameQuery::default()
            })?
        }
        Some(("search", text)) => lib.search(text, 0, limit)?,
        _ => match what {
            "favorites" => lib.list_games(&GameQuery {
                favorites_only: true,
                limit,
                ..GameQuery::default()
            })?,
            "recent" => lib.list_games(&GameQuery {
                played_only: true,
                sort: SortBy::LastPlayedDesc,
                limit,
                ..GameQuery::default()
            })?,
            other => bail!("unknown list {other}"),
        },
    };
    games
        .into_iter()
        .map(|g| {
            let d = lib.game(g.id)?.context("game vanished")?;
            let launch = if g.system_id == PC_SYSTEM {
                d.path.clone()
            } else {
                format!("{}/{}", g.system_id, d.path)
            };
            Ok(ListItem {
                id: g.id,
                cover: lib
                    .media_path(g.id, MediaKind::Cover)?
                    .map(|p| p.to_string_lossy().into_owned()),
                name: g.name,
                system: g.system_id,
                launch,
            })
        })
        .collect()
}

/// Output of a console command (`is_console`).
pub fn run_console(
    cmd: &CliCommand,
    paths: &AppPaths,
    settings: &Settings,
    home: &Path,
) -> anyhow::Result<String> {
    match cmd {
        CliCommand::Import => {
            let started = std::time::Instant::now();
            let (r, warnings) = run_import(paths, settings, home)?;
            let mut out: String = warnings.iter().map(|w| format!("warning: {w}\n")).collect();
            out.push_str(&format!(
                "added {} · updated {} · missing {} · reattached {} · purged {} · {:.1} s\n",
                r.added,
                r.updated,
                r.removed,
                r.reattached,
                r.purged,
                started.elapsed().as_secs_f32()
            ));
            Ok(out)
        }
        CliCommand::Resolve(arg) => {
            let lib = Library::open(&paths.db_path())?;
            let src = load_sources(settings, home);
            let id = game_ref(&lib, arg)?;
            let target = prepare(&src, &lib, id, None, &RealEnv)?;
            Ok(serde_json::to_string_pretty(&target)? + "\n")
        }
        CliCommand::List { what, limit } => {
            let lib = Library::open(&paths.db_path())?;
            Ok(serde_json::to_string_pretty(&list(&lib, what, *limit)?)? + "\n")
        }
        CliCommand::Launch(_) | CliCommand::Continue => bail!("this command opens the interface"),
    }
}

/// Plays a game without the interface (`gameunite-cli launch|continue`).
pub fn play_blocking(
    paths: &AppPaths,
    settings: &Settings,
    home: &Path,
    cmd: &CliCommand,
) -> anyhow::Result<Ended> {
    let lib = Mutex::new(Library::open(&paths.db_path())?);
    let src = load_sources(settings, home);
    let cfg = PlayConfig::from_settings(settings, paths);
    let (id, target) = {
        let l = lib.lock().unwrap_or_else(|e| e.into_inner());
        let id = launch_target(&l, cmd)?;
        (id, prepare(&src, &l, id, None, &RealEnv)?)
    };
    let (running, _) =
        start(&lib, &cfg, target).map_err(|f| anyhow!("{}: {}", f.name, f.message))?;
    Ok(running.wait(&lib, &cfg, |used| {
        let l = lib.lock().unwrap_or_else(|e| e.into_inner());
        alternatives(&src, &l, id, used, &RealEnv)
    }))
}
```

- [ ] **Step 4: Réécrire `gameunite-cli`**

`crates/gu-app/src/main.rs` :

```rust
//! `gameunite-cli`: core tools without the interface (same code as `gameunite --…`).

use anyhow::{bail, Context};
use clap::{Parser, Subcommand};
use gu_app::cli::{play_blocking, run_console, CliCommand};
use gu_app::pipeline::{load_sources, PC_SYSTEM};
use gu_app::resolve::resolve_game;
use gu_app::settings::load_settings;
use gu_core::AppPaths;
use gu_launcher::RealEnv;
use gu_library::{GameQuery, Library};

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
    /// Show what would start <system>/<file> or steam:<appid>.
    Resolve { game: String },
    /// Resolve the first game of every system.
    CheckSystems,
    /// Play <system>/<file> (or steam:<appid>…) and wait for the end.
    Launch { game: String },
    /// Play the last played game and wait for the end.
    Continue,
    /// List games as JSON: favorites, recent, collection:<name>, search:<text>.
    List {
        what: String,
        #[arg(long, default_value_t = 50)]
        limit: u32,
    },
    /// Library counts per system and collection.
    Stats,
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    let paths = AppPaths::detect();
    let settings = load_settings(&paths.settings_path())?;
    let home = dirs::home_dir().context("no home folder")?;
    let console = |c: CliCommand| -> anyhow::Result<()> {
        print!("{}", run_console(&c, &paths, &settings, &home)?);
        Ok(())
    };
    match cli.cmd {
        Cmd::Import => console(CliCommand::Import)?,
        Cmd::Resolve { game } => console(CliCommand::Resolve(game))?,
        Cmd::List { what, limit } => console(CliCommand::List { what, limit })?,
        Cmd::Launch { game } => {
            let e = play_blocking(&paths, &settings, &home, &CliCommand::Launch(game))?;
            println!("{}", serde_json::to_string_pretty(&e)?);
        }
        Cmd::Continue => {
            let e = play_blocking(&paths, &settings, &home, &CliCommand::Continue)?;
            println!("{}", serde_json::to_string_pretty(&e)?);
        }
        Cmd::CheckSystems => {
            let lib = Library::open(&paths.db_path())?;
            let src = load_sources(&settings, &home);
            let mut failures = 0;
            for s in lib.systems()?.iter().filter(|s| s.id != PC_SYSTEM) {
                let q = GameQuery {
                    system: Some(s.id.clone()),
                    limit: 1,
                    ..GameQuery::default()
                };
                let Some(first) = lib.list_games(&q)?.into_iter().next() else {
                    continue;
                };
                let detail = lib.game(first.id)?.context("game vanished")?;
                match resolve_game(&src, &lib, &s.id, &detail.path, &RealEnv) {
                    Ok(r) => println!(
                        "OK   {:<12} {:<34} {}",
                        s.id,
                        r.label.unwrap_or_default(),
                        r.program.display()
                    ),
                    Err(e) => {
                        failures += 1;
                        println!("ERR  {:<12} {:#}", s.id, e);
                    }
                }
            }
            if failures > 0 {
                bail!("{failures} system(s) cannot launch");
            }
        }
        Cmd::Stats => {
            let lib = Library::open(&paths.db_path())?;
            let systems = lib.systems()?;
            let total: i64 = systems.iter().map(|s| s.game_count).sum();
            for s in &systems {
                println!("{:<12} {:>5}  {}", s.id, s.game_count, s.name);
            }
            println!(
                "{} systems · {total} games · {} collections",
                systems.len(),
                lib.collections()?.len()
            );
        }
    }
    Ok(())
}
```

`crates/gu-app/Cargo.toml` : vérifier que `serde_json` est bien dans `[dependencies]` (déjà présent) et ajouter `serde_json.workspace = true` en `[dev-dependencies]` s'il n'est pas visible des tests d'intégration (il l'est : les tests d'intégration voient les dépendances normales).

- [ ] **Step 5: Lancer les tests**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-app`
Expected: PASS.

- [ ] **Step 6: Commit**

```bash
export PATH="$HOME/.cargo/bin:$PATH"; cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
git add -A crates/gu-app
git commit -m "feat(app): shared command line (--import, --resolve, --list, --launch, --continue)"
```

---

### Task 15: Parties dans l'application Tauri (état, fil de partie, combo, premier plan, écriture ES-DE)

**Files:**
- Modify: `src-tauri/Cargo.toml` (+ `gu-events`, `windows`)
- Rewrite: `src-tauri/src/state.rs`
- Create: `src-tauri/src/session.rs`, `src-tauri/src/foreground.rs`, `src-tauri/src/writer.rs`
- Modify: `src-tauri/src/events.rs`, `src-tauri/src/commands.rs`, `src-tauri/src/input.rs`, `src-tauri/src/main.rs`
- Modify: `ui/src/lib/api.ts` (type `Started`), delete `ui/src/lib/bindings/GameStarted.ts`

- [ ] **Step 1: Dépendances**

`src-tauri/Cargo.toml` : dans `[dependencies]`, ajouter `gu-events.workspace = true` ; ajouter la section

```toml
[target.'cfg(windows)'.dependencies]
windows.workspace = true
```

- [ ] **Step 2: Écrire les tests qui échouent**

Dans le module `tests` de `src-tauri/src/state.rs`, remplacer le test `launch_plan_resolves_like_es_de` par les deux tests ci-dessous. **Ne jamais appeler `flush_esde` dans ces tests** : `state()` lit le jeu d'essai partagé `tests/fixtures/esde-basic`, qui serait réécrit (l'écriture est testée dans `gu-app` sur une copie temporaire).

```rust
    #[cfg(windows)]
    #[test]
    fn launching_reports_a_broken_or_missing_emulator() {
        let (_tmp, s) = state();
        let id = actraiser(&s);
        // The fixture's retroarch.exe is an empty file: Windows cannot start it.
        let f = s.begin(id, None).err().unwrap();
        assert_eq!(f.kind, FailureKind::Failed, "{}", f.message);
        assert!(f.message.contains("starting"), "{}", f.message);
        // A command whose emulator has no find rule.
        s.set_game_emulator(id, Some("Snes9x (Standalone)")).unwrap();
        let f = s.begin(id, None).err().unwrap();
        assert_eq!(f.kind, FailureKind::EmulatorNotFound);
        assert_eq!(f.alternatives, vec!["Snes9x - Current"]);
        assert!(!s.request_stop(), "nothing runs");
    }

    #[test]
    fn emulator_choices_through_the_state() {
        let (_tmp, s) = state();
        let id = actraiser(&s);
        let c = s.emulator_choice(id).unwrap().unwrap();
        assert_eq!(c.current.as_deref(), Some("Snes9x - Current"));
        assert_eq!(s.system_emulator_choice("snes").unwrap().unwrap().options.len(), 2);
        s.set_system_emulator("snes", Some("Snes9x (Standalone)")).unwrap();
        assert_eq!(
            s.emulator_choice(id).unwrap().unwrap().current.as_deref(),
            Some("Snes9x (Standalone)")
        );
        assert!(s.discs(id).unwrap().is_empty());
        assert!(!s.ui_settings().start_hidden);
    }
```

- [ ] **Step 3: Lancer les tests pour les voir échouer**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gameunite`
Expected: FAIL à la compilation (`begin`, `emulator_choice`… absents).

- [ ] **Step 4: Réécrire l'état**

Dans `src-tauri/src/state.rs`, garder `Want`, `locked`, `new` (complété), `load`, `import_now`, `home_rows`, `list_games`, `count_games`, `game`, `similar`, `systems`, `collections`, `search`, `media_file`, `sources` ; supprimer `LaunchPlan`, `launch_plan` et `launch`. En-tête, structure et méthodes deviennent :

```rust
//! Everything the commands, the media protocol and the game thread share.

use crate::events::UiSettings;
use anyhow::Context;
use gu_app::cli::{launch_target, CliCommand};
use gu_app::esde_sync::{self, FlushReport, ESDE_PROCESS};
use gu_app::home::load_home;
use gu_app::pipeline::{load_sources, run_import, Sources};
use gu_app::play::{self, Ended, FailureKind, LaunchFailure, PlayConfig, Running, Started};
use gu_app::resolve::{self, EmulatorChoice};
use gu_app::settings::{load_settings, Settings};
use gu_core::{AppPaths, GameId, MediaKind};
use gu_events::{Event, Outcome};
use gu_launcher::RealEnv;
use gu_library::{
    CollectionRow, GameDetail, GameQuery, GameSummary, HomeRow, ImportReport, Library, SystemRow,
};
use gu_media::ThumbCache;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex, MutexGuard, RwLock};
use std::time::Duration;

/// What the media protocol asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Want {
    Kind(MediaKind),
    /// First present of fanart, screenshot, title screen, cover.
    Art,
}

/// The game being played.
struct Active {
    name: String,
    stop: Arc<AtomicBool>,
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
    active: Mutex<Option<Active>>,
    last_log: Mutex<Option<PathBuf>>,
    esde_waker: Mutex<Option<mpsc::Sender<()>>>,
    startup: Mutex<Option<CliCommand>>,
    start_hidden: AtomicBool,
}
```

Dans `new`, compléter l'initialisation :

```rust
        Ok(Self {
            thumbs: ThumbCache::new(paths.thumbs_dir()),
            paths,
            home,
            settings: RwLock::new(settings),
            lib: Mutex::new(lib),
            media_lib: Mutex::new(media_lib),
            sources: Mutex::new(None),
            importing: AtomicBool::new(false),
            active: Mutex::new(None),
            last_log: Mutex::new(None),
            esde_waker: Mutex::new(None),
            startup: Mutex::new(None),
            start_hidden: AtomicBool::new(false),
        })
```

`settings()` devient public (`pub fn settings(&self) -> Settings`). `ui_settings` :

```rust
    pub fn ui_settings(&self) -> UiSettings {
        let s = self.settings();
        UiSettings {
            language: s.language,
            nintendo_confirm_east: s.input.nintendo_confirm_east,
            start_hidden: self.start_hidden.load(Ordering::SeqCst),
            pause_interface: s.launch.pause_interface,
        }
    }
```

`toggle_favorite` réveille l'écriture ES-DE :

```rust
    pub fn toggle_favorite(&self, id: GameId) -> anyhow::Result<bool> {
        let on = locked(&self.lib).toggle_favorite(id)?;
        self.wake_esde_writer();
        Ok(on)
    }
```

Nouvelles méthodes (dans `impl AppState`) :

```rust
    pub fn play_config(&self) -> PlayConfig {
        PlayConfig::from_settings(&self.settings(), &self.paths)
    }

    /// Prepares and starts a game; one at a time. `emulator`: for this launch only.
    pub fn begin(
        &self,
        id: GameId,
        emulator: Option<&str>,
    ) -> Result<(Running, Started), LaunchFailure> {
        let name = self
            .game(id)
            .ok()
            .flatten()
            .map(|d| d.summary.name)
            .unwrap_or_default();
        // Held while the game-start scripts run: a second launch waits for the slot.
        let mut active = locked(&self.active);
        if let Some(a) = active.as_ref() {
            return Err(LaunchFailure::new(
                id,
                &name,
                FailureKind::AlreadyRunning,
                a.name.clone(),
            ));
        }
        let src = self.sources();
        let target = {
            let lib = locked(&self.lib);
            resolve::prepare(&src, &lib, id, emulator, &RealEnv).map_err(|e| {
                let mut f = LaunchFailure::from_error(id, &name, &e);
                f.alternatives = resolve::alternatives(&src, &lib, id, None, &RealEnv);
                f
            })?
        };
        let (running, started) = play::start(&self.lib, &self.play_config(), target)?;
        *active = Some(Active {
            name: started.name.clone(),
            stop: running.stop_flag(),
        });
        Ok((running, started))
    }

    /// Waits for the game started by `begin`, then frees the slot and wakes the ES-DE writer.
    pub fn finish(&self, running: Running) -> Ended {
        let src = self.sources();
        let cfg = self.play_config();
        let id = running.id();
        let ended = running.wait(&self.lib, &cfg, |used| {
            let lib = locked(&self.lib);
            resolve::alternatives(&src, &lib, id, used, &RealEnv)
        });
        *locked(&self.last_log) = ended.log_path.as_ref().map(PathBuf::from);
        *locked(&self.active) = None;
        self.wake_esde_writer();
        ended
    }

    /// Exit combo: asks the running game to close. False when no game runs
    /// (or one is still starting).
    pub fn request_stop(&self) -> bool {
        let Ok(active) = self.active.try_lock() else {
            return false;
        };
        match active.as_ref() {
            Some(a) => {
                a.stop.store(true, Ordering::SeqCst);
                true
            }
            None => false,
        }
    }

    pub fn emulator_choice(&self, id: GameId) -> anyhow::Result<Option<EmulatorChoice>> {
        let src = self.sources();
        let lib = locked(&self.lib);
        resolve::emulator_choice(&src, &lib, id, &RealEnv)
    }

    pub fn set_game_emulator(&self, id: GameId, label: Option<&str>) -> anyhow::Result<()> {
        locked(&self.lib).set_game_emulator(id, label)?;
        self.wake_esde_writer();
        Ok(())
    }

    pub fn system_emulator_choice(&self, system: &str) -> anyhow::Result<Option<EmulatorChoice>> {
        let src = self.sources();
        let lib = locked(&self.lib);
        resolve::system_emulator_choice(&src, &lib, system, &RealEnv)
    }

    pub fn set_system_emulator(&self, system: &str, label: Option<&str>) -> anyhow::Result<()> {
        locked(&self.lib).set_system_emulator(system, label)?;
        self.wake_esde_writer();
        Ok(())
    }

    pub fn discs(&self, id: GameId) -> anyhow::Result<Vec<String>> {
        let src = self.sources();
        let lib = locked(&self.lib);
        resolve::discs(&src, &lib, id)
    }

    pub fn set_disc(&self, id: GameId, disc: Option<&str>) -> anyhow::Result<()> {
        Ok(locked(&self.lib).set_disc_choice(id, disc)?)
    }

    /// Log of the last game that closed at once (launch error screen).
    pub fn last_log(&self) -> Option<PathBuf> {
        locked(&self.last_log).clone()
    }

    pub fn set_esde_waker(&self, tx: mpsc::Sender<()>) {
        *locked(&self.esde_waker) = Some(tx);
    }

    pub fn wake_esde_writer(&self) {
        if let Some(tx) = locked(&self.esde_waker).as_ref() {
            let _ = tx.send(());
        }
    }

    /// Writes the queue to ES-DE, unless disabled or ES-DE is running.
    pub fn flush_esde(&self) -> anyhow::Result<FlushReport> {
        if !self.settings().esde.write_back {
            return Ok(FlushReport::default());
        }
        let src = self.sources();
        let running = gu_launcher::is_running(ESDE_PROCESS);
        let mut lib = locked(&self.lib);
        esde_sync::flush(&mut lib, &src, running)
    }

    /// Scripts of an event without a game (startup, quit, library-updated).
    pub fn run_event(&self, ev: Event) -> Outcome {
        let timeout = Duration::from_secs(self.settings().events.timeout_s);
        gu_events::run(&self.paths.scripts_dir(), ev, None, &[], timeout)
    }

    /// The game of `--launch` / `--continue`.
    pub fn launch_id_for(&self, cmd: &CliCommand) -> anyhow::Result<GameId> {
        launch_target(&locked(&self.lib), cmd)
    }

    /// `--launch` / `--continue` given at startup: the window stays hidden until the game ends.
    pub fn set_startup(&self, cmd: Option<CliCommand>) {
        self.start_hidden.store(cmd.is_some(), Ordering::SeqCst);
        *locked(&self.startup) = cmd;
    }

    pub fn take_startup(&self) -> Option<CliCommand> {
        locked(&self.startup).take()
    }
```

- [ ] **Step 5: Événements, commandes, fil de partie**

`src-tauri/src/events.rs` : supprimer la structure `GameStarted` (remplacée par `gu_app::play::Started`) et compléter `UiSettings` :

```rust
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct UiSettings {
    /// `fr`, `en`, or `null` to follow the system.
    pub language: Option<String>,
    pub nintendo_confirm_east: bool,
    /// Started by `--launch` / `--continue`: the window shows when the game ends.
    pub start_hidden: bool,
    pub pause_interface: bool,
}
```

Supprimer `ui/src/lib/bindings/GameStarted.ts` (`git rm`) et, dans `ui/src/lib/api.ts`, remplacer `import type { GameStarted } from "./bindings/GameStarted";` par `import type { Started } from "./bindings/Started";` et `gameStarted: on<GameStarted>("game_started"),` par `gameStarted: on<Started>("game_started"),` (le reste de l'interface vient à la tâche 17).

`src-tauri/src/foreground.rs` :

```rust
//! Bringing GameUnite back in front after a game (spec §6.2).

use tauri::{AppHandle, Manager};

pub fn bring_to_front(app: &AppHandle) {
    let Some(w) = app.get_webview_window("main") else {
        return;
    };
    let _ = w.show();
    let _ = w.unminimize();
    #[cfg(windows)]
    if let Ok(h) = w.hwnd() {
        force_foreground(h.0 as isize);
    }
    let _ = w.set_focus();
}

/// Windows lets only the foreground process change the foreground window; a simulated key
/// press counts as user input and lifts that lock.
#[cfg(windows)]
fn force_foreground(hwnd: isize) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP,
        VK_MENU,
    };
    use windows::Win32::UI::WindowsAndMessaging::{SetForegroundWindow, ShowWindow, SW_RESTORE};
    let key = |flags| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VK_MENU,
                wScan: 0,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    };
    let inputs = [key(KEYBD_EVENT_FLAGS(0)), key(KEYEVENTF_KEYUP)];
    let h = HWND(hwnd as *mut _);
    unsafe {
        let _ = ShowWindow(h, SW_RESTORE);
        SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
        let _ = SetForegroundWindow(h);
    }
}
```

`src-tauri/src/session.rs` :

```rust
//! One game at a time: its thread and the interface events.

use crate::foreground;
use crate::state::AppState;
use gu_app::cli::{parse_flags, CliCommand};
use gu_app::play::{FailureKind, LaunchFailure};
use tauri::{AppHandle, Emitter, Manager};

/// Starts a game, then follows it in its own thread until `game_ended`.
pub fn launch(app: &AppHandle, id: i64, emulator: Option<String>) -> Result<(), LaunchFailure> {
    let state = app.state::<AppState>();
    let (running, started) = state.begin(id, emulator.as_deref())?;
    tracing::info!(
        "game started: {} ({})",
        started.name,
        started.emulator.as_deref().unwrap_or("store")
    );
    if !started.background && state.settings().launch.minimize_on_launch {
        if let Some(w) = app.get_webview_window("main") {
            let _ = w.minimize();
        }
    }
    let _ = app.emit("game_started", &started);
    let handle = app.clone();
    let name = started.name.clone();
    std::thread::Builder::new()
        .name("game".into())
        .spawn(move || {
            let state = handle.state::<AppState>();
            let ended = state.finish(running);
            tracing::info!(
                "game ended: {} after {} s, exit code {:?}",
                ended.name,
                ended.duration_s,
                ended.exit_code
            );
            if state.settings().launch.return_to_front {
                foreground::bring_to_front(&handle);
            } else if let Some(w) = handle.get_webview_window("main") {
                let _ = w.show();
            }
            let _ = handle.emit("game_ended", &ended);
        })
        .map_err(|e| LaunchFailure::new(id, &name, FailureKind::Failed, e.to_string()))?;
    Ok(())
}

/// `--launch` / `--continue`, at startup or from a second instance.
pub fn launch_from_cli(app: &AppHandle, cmd: CliCommand) {
    let id = match app.state::<AppState>().launch_id_for(&cmd) {
        Ok(id) => id,
        Err(e) => {
            tracing::warn!("{e:#}");
            foreground::bring_to_front(app);
            let _ = app.emit("toast", format!("{e:#}"));
            return;
        }
    };
    if let Err(f) = launch(app, id, None) {
        tracing::warn!("launch of {} failed: {}", f.name, f.message);
        foreground::bring_to_front(app);
        let _ = app.emit("launch_failed", &f);
    }
}

/// A second `gameunite` started: its launch request comes here, anything else shows the window.
pub fn on_second_instance(app: &AppHandle, argv: &[String]) {
    match parse_flags(argv.get(1..).unwrap_or_default()) {
        Ok(Some(cmd)) if !cmd.is_console() => {
            let app = app.clone();
            std::thread::spawn(move || launch_from_cli(&app, cmd));
        }
        _ => foreground::bring_to_front(app),
    }
}
```

`src-tauri/src/writer.rs` :

```rust
//! ES-DE write-back thread: 0.5 s after a change, every minute while ES-DE blocks it.

use crate::state::AppState;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::Duration;
use tauri::{AppHandle, Manager};

pub fn start(app: AppHandle) {
    let (tx, rx) = mpsc::channel::<()>();
    app.state::<AppState>().set_esde_waker(tx);
    let spawned = std::thread::Builder::new()
        .name("esde-writer".into())
        .spawn(move || loop {
            if let Err(RecvTimeoutError::Disconnected) = rx.recv_timeout(Duration::from_secs(60)) {
                break;
            }
            // Group close changes (favorite, then session end…).
            std::thread::sleep(Duration::from_millis(500));
            while rx.try_recv().is_ok() {}
            match app.state::<AppState>().flush_esde() {
                Ok(r) if r.files > 0 => tracing::info!("ES-DE: {} game(s) written to {} gamelist(s)", r.games, r.files),
                Ok(r) => {
                    for e in r.errors {
                        tracing::warn!("ES-DE write: {e}");
                    }
                }
                Err(e) => tracing::warn!("ES-DE write: {e:#}"),
            }
        });
    if let Err(e) = spawned {
        tracing::warn!("ES-DE writer not started: {e}");
    }
}
```

`src-tauri/src/commands.rs` : remplacer l'import `use crate::events::{GameStarted, LibraryChanged, UiSettings};` par `use crate::events::{LibraryChanged, UiSettings};`, ajouter

```rust
use gu_app::play::LaunchFailure;
use gu_app::resolve::EmulatorChoice;
use gu_events::Event;
```

remplacer la commande `launch` par :

```rust
#[tauri::command(async)]
pub fn launch(app: AppHandle, id: i64, emulator: Option<String>) -> Result<(), LaunchFailure> {
    crate::session::launch(&app, id, emulator)
}

#[tauri::command(async)]
pub fn emulator_choice(app: AppHandle, id: i64) -> CmdResult<Option<EmulatorChoice>> {
    app.state::<AppState>().emulator_choice(id).map_err(err)
}

#[tauri::command(async)]
pub fn set_game_emulator(app: AppHandle, id: i64, label: Option<String>) -> CmdResult<()> {
    app.state::<AppState>()
        .set_game_emulator(id, label.as_deref())
        .map_err(err)
}

#[tauri::command(async)]
pub fn system_emulator_choice(app: AppHandle, system: String) -> CmdResult<Option<EmulatorChoice>> {
    app.state::<AppState>()
        .system_emulator_choice(&system)
        .map_err(err)
}

#[tauri::command(async)]
pub fn set_system_emulator(app: AppHandle, system: String, label: Option<String>) -> CmdResult<()> {
    app.state::<AppState>()
        .set_system_emulator(&system, label.as_deref())
        .map_err(err)
}

#[tauri::command(async)]
pub fn discs(app: AppHandle, id: i64) -> CmdResult<Vec<String>> {
    app.state::<AppState>().discs(id).map_err(err)
}

#[tauri::command(async)]
pub fn set_disc(app: AppHandle, id: i64, disc: Option<String>) -> CmdResult<()> {
    app.state::<AppState>()
        .set_disc(id, disc.as_deref())
        .map_err(err)
}

/// Opens the log shown on the launch error screen (only that file).
#[tauri::command(async)]
pub fn open_log(app: AppHandle) -> CmdResult<()> {
    let path = app
        .state::<AppState>()
        .last_log()
        .ok_or_else(|| "no log".to_string())?;
    gu_launcher::open_uri(&path.to_string_lossy())
        .map(|_| ())
        .map_err(|e| e.to_string())
}
```

et, dans `start_import`, après le `tracing::info!` du bras `Ok(Some(r))` :

```rust
                let scripts = app.state::<AppState>().run_event(Event::LibraryUpdated);
                for t in scripts.toasts() {
                    let _ = app.emit("toast", t);
                }
```

`src-tauri/src/input.rs` : le bras du combo devient

```rust
        InputEvent::ExitCombo => {
            let state = handle.state::<AppState>();
            if state.settings().launch.exit_combo && state.request_stop() {
                tracing::info!("exit combo: closing the game");
            }
        }
```

`src-tauri/src/main.rs` : déclarer les modules `mod foreground; mod session; mod writer;`, ajouter à `generate_handler!` les commandes `commands::emulator_choice, commands::set_game_emulator, commands::system_emulator_choice, commands::set_system_emulator, commands::discs, commands::set_disc, commands::open_log`, et démarrer le fil d'écriture dans `setup` après `input::start(...)` : `writer::start(app.handle().clone());`.

- [ ] **Step 6: Lancer les tests et construire**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gameunite && cargo build -p gameunite`
Expected: PASS ; `ui/src/lib/bindings/UiSettings.ts` gagne `startHidden` et `pauseInterface`.

- [ ] **Step 7: Commit**

```bash
export PATH="$HOME/.cargo/bin:$PATH"; cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace && npm --prefix ui run check
git add -A src-tauri ui/src/lib
git commit -m "feat(app): game thread, exit combo, return to front, ES-DE writer, emulator and disc commands"
```

---

### Task 16: Ligne de commande de `gameunite.exe`, instance unique, scripts startup/quit

**Files:**
- Modify: `Cargo.toml` (`tauri-plugin-single-instance`)
- Modify: `src-tauri/Cargo.toml`
- Create: `src-tauri/src/console.rs`
- Modify: `src-tauri/src/main.rs`

- [ ] **Step 1: Dépendance**

`Cargo.toml` (racine), `[workspace.dependencies]` : `tauri-plugin-single-instance = "2"`. `src-tauri/Cargo.toml`, `[dependencies]` : `tauri-plugin-single-instance.workspace = true`.

- [ ] **Step 2: Console**

`src-tauri/src/console.rs` :

```rust
//! `gameunite --import|--resolve|--list`: run without the interface, output in the console
//! that started GameUnite (release builds have no console of their own).

use gu_app::cli::{run_console, CliCommand};
use gu_app::settings::load_settings;
use gu_core::AppPaths;

pub fn attach() {
    #[cfg(windows)]
    unsafe {
        use windows::Win32::System::Console::{AttachConsole, ATTACH_PARENT_PROCESS};
        let _ = AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

/// Exit code of the command.
pub fn run(cmd: &CliCommand, paths: &AppPaths) -> i32 {
    let settings = load_settings(&paths.settings_path()).unwrap_or_default();
    let Some(home) = dirs::home_dir() else {
        eprintln!("gameunite: no home folder");
        return 1;
    };
    match run_console(cmd, paths, &settings, &home) {
        Ok(out) => {
            print!("{out}");
            0
        }
        Err(e) => {
            eprintln!("gameunite: {e:#}");
            1
        }
    }
}
```

- [ ] **Step 3: `main.rs`**

Réécrire `src-tauri/src/main.rs` :

```rust
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod console;
mod events;
mod foreground;
mod input;
mod protocol;
mod session;
mod state;
mod writer;

use gu_core::AppPaths;
use gu_events::Event;
use state::AppState;
use tauri::{Emitter, Manager};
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
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cli = match gu_app::cli::parse_flags(&args) {
        Ok(c) => c,
        Err(e) => {
            console::attach();
            eprintln!("gameunite: {e:#}");
            std::process::exit(2);
        }
    };
    let paths = AppPaths::detect();
    let _ = paths.ensure_dirs();
    if let Some(cmd) = cli.as_ref().filter(|c| c.is_console()) {
        console::attach();
        std::process::exit(console::run(cmd, &paths));
    }
    let _log = init_logging(&paths.log_dir);
    tracing::info!("GameUnite {} starting", env!("CARGO_PKG_VERSION"));
    let state = match AppState::load(paths) {
        Ok(s) => s,
        Err(e) => {
            tracing::error!("cannot start: {e:#}");
            eprintln!("GameUnite cannot start: {e:#}");
            std::process::exit(1);
        }
    };
    state.set_startup(cli);
    let app = tauri::Builder::default()
        // First plugin: a second `gameunite` hands its arguments over and exits.
        .plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
            session::on_second_instance(app, &argv)
        }))
        .manage(state)
        .register_asynchronous_uri_scheme_protocol("gu", protocol::handler)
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
            commands::emulator_choice,
            commands::set_game_emulator,
            commands::system_emulator_choice,
            commands::set_system_emulator,
            commands::discs,
            commands::set_disc,
            commands::open_log,
        ])
        .setup(|app| {
            let handle = app.handle().clone();
            commands::start_import(handle.clone());
            input::start(handle.clone());
            writer::start(handle.clone());
            let h = handle.clone();
            std::thread::spawn(move || {
                let out = h.state::<AppState>().run_event(Event::Startup);
                for t in out.toasts() {
                    tracing::info!("startup script: {t}");
                    let _ = h.emit("toast", t);
                }
            });
            if let Some(cmd) = handle.state::<AppState>().take_startup() {
                std::thread::spawn(move || session::launch_from_cli(&handle, cmd));
            }
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building GameUnite");
    app.run(|handle, event| {
        if let tauri::RunEvent::Exit = event {
            let state = handle.state::<AppState>();
            state.run_event(Event::Quit);
            if let Err(e) = state.flush_esde() {
                tracing::warn!("ES-DE write at exit: {e:#}");
            }
        }
    });
}
```

- [ ] **Step 4: Construire et essayer la ligne de commande**

Run:
```bash
export PATH="$HOME/.cargo/bin:$PATH"; cargo build -p gameunite && ./target/debug/gameunite.exe --list favorites --limit 3 && ./target/debug/gameunite.exe --resolve "snes/x.zip"; echo "code $?"
```
Expected: la liste JSON des 3 premiers favoris de la base réelle (champ `launch` présent), puis `gameunite: snes/x.zip is not in the library` et `code 1`. (En version debug, l'exécutable a sa propre console ; en release, la sortie va dans la console parente.)

- [ ] **Step 5: Commit**

```bash
export PATH="$HOME/.cargo/bin:$PATH"; cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
git add -A Cargo.toml Cargo.lock src-tauri
git commit -m "feat(app): gameunite.exe command line, single instance, startup and quit scripts"
```

---

### Task 17: Interface : appels, textes et vues d'erreur

**Files:**
- Modify: `ui/src/lib/api.ts`
- Create: `ui/src/lib/launch.ts`, `ui/src/lib/launch.test.ts`
- Modify: `ui/src/lib/i18n/fr.json`, `ui/src/lib/i18n/en.json`

- [ ] **Step 1: Écrire les tests qui échouent**

`ui/src/lib/launch.test.ts` :

```ts
import { beforeEach, describe, expect, it } from "vitest";
import type { EmulatorChoice } from "./bindings/EmulatorChoice";
import type { Ended } from "./bindings/Ended";
import type { LaunchFailure } from "./bindings/LaunchFailure";
import { setLanguage } from "./i18n";
import { discName, emulatorOptions, exitCode, failureView, isFailure, quickExitView, sessionLines } from "./launch";

const ended = (over: Partial<Ended> = {}): Ended => ({
  id: 7,
  name: "Diamant",
  emulator: "Eden",
  durationS: 1,
  playtimeS: 148200,
  exitCode: -1073741819,
  quickExit: true,
  logTail: ["Device loss detected"],
  logPath: "C:\\eden_log.txt",
  messages: [],
  alternatives: ["Ryujinx"],
  ...over,
});

describe("launch views", () => {
  beforeEach(() => setLanguage("fr"));

  it("shows Windows crash codes in hexadecimal", () => {
    expect(exitCode(-1073741819)).toBe("0xC0000005");
    expect(exitCode(3)).toBe("3");
  });

  it("recognises launch failures", () => {
    const f: LaunchFailure = { id: 1, name: "Zelda", kind: "emulator_not_found", message: "x", tried: ["C:\\a.exe"], alternatives: ["B"] };
    expect(isFailure(f)).toBe(true);
    expect(isFailure("text")).toBe(false);
    const v = failureView(f);
    expect(v.title).toBe("Zelda n'a pas pu démarrer");
    expect(v.lines).toEqual(["C:\\a.exe"]);
    expect(v.alternatives).toEqual(["B"]);
    expect(failureView({ ...f, kind: "blocked", message: "NAS absent" }).text).toBe(
      "Lancement annulé par un script : NAS absent",
    );
  });

  it("describes a quick exit", () => {
    const v = quickExitView(ended());
    expect(v.eyebrow).toBe("Le jeu s'est fermé au bout de 1 s");
    expect(v.text).toBe("Code de sortie 0xC0000005. Dernières lignes de son journal :");
    expect(v.lines).toEqual(["Device loss detected"]);
    expect(v.hasLog).toBe(true);
  });

  it("session lines", () => {
    expect(sessionLines(ended({ durationS: 4320, playtimeS: 148200, messages: ["sauvegarde synchronisée"] }))).toEqual([
      "Session terminée · 1 h 12",
      "Total 41 h 10 · sauvegarde synchronisée",
    ]);
  });

  it("emulator options start with the default", () => {
    const c: EmulatorChoice = {
      options: [
        { label: "Eden", available: true, detail: "" },
        { label: "Ryujinx", available: false, detail: "missing" },
      ],
      current: "Eden",
      chosen: null,
      fallback: "Eden",
    };
    expect(emulatorOptions(c)).toEqual([
      { id: "", label: "Par défaut (Eden)", on: true },
      { id: "Eden", label: "Eden", detail: undefined, disabled: false, on: false },
      { id: "Ryujinx", label: "Ryujinx", detail: "introuvable", disabled: true, on: false },
    ]);
    expect(discName("multi/FF VII (Disc 2).chd")).toBe("FF VII (Disc 2)");
    expect(discName(null)).toBe("Tous (playlist)");
  });
});
```

- [ ] **Step 2: Lancer les tests pour les voir échouer**

Run: `npm --prefix ui test`
Expected: FAIL (`./launch` introuvable).

- [ ] **Step 3: Textes**

Ajouter à `ui/src/lib/i18n/fr.json` :

```json
  "game.emulator": "Émulateur : {name}",
  "game.disc": "Disque : {name}",
  "game.disc.all": "Tous (playlist)",
  "choice.emulator.title": "Émulateur pour {name}",
  "choice.default": "Par défaut ({name})",
  "choice.unavailable": "introuvable",
  "choice.disc.title": "Disque à lancer",
  "launch.failed.title": "{name} n'a pas pu démarrer",
  "launch.not_found": "Émulateur introuvable. Chemins essayés :",
  "launch.blocked": "Lancement annulé par un script : {message}",
  "launch.already": "{name} est déjà en cours.",
  "launch.quick.eyebrow": "Le jeu s'est fermé au bout de {n} s",
  "launch.quick.title": "{name} n'a pas démarré",
  "launch.quick.code": "Code de sortie {code}.",
  "launch.quick.log": "Dernières lignes de son journal :",
  "launch.try": "Essayer avec {name}",
  "launch.retry": "Relancer",
  "launch.open_log": "Ouvrir le journal",
  "launch.close": "Fermer",
  "session.ended": "Session terminée · {d}",
  "session.total": "Total {d}"
```

et à `ui/src/lib/i18n/en.json` :

```json
  "game.emulator": "Emulator: {name}",
  "game.disc": "Disc: {name}",
  "game.disc.all": "All (playlist)",
  "choice.emulator.title": "Emulator for {name}",
  "choice.default": "Default ({name})",
  "choice.unavailable": "not found",
  "choice.disc.title": "Disc to start",
  "launch.failed.title": "{name} could not start",
  "launch.not_found": "Emulator not found. Paths tried:",
  "launch.blocked": "Launch cancelled by a script: {message}",
  "launch.already": "{name} is already running.",
  "launch.quick.eyebrow": "The game closed after {n} s",
  "launch.quick.title": "{name} did not start",
  "launch.quick.code": "Exit code {code}.",
  "launch.quick.log": "Last lines of its log:",
  "launch.try": "Try with {name}",
  "launch.retry": "Try again",
  "launch.open_log": "Open the log",
  "launch.close": "Close",
  "session.ended": "Session over · {d}",
  "session.total": "Total {d}"
```

(insérer avant la dernière accolade, en ajoutant la virgule après l'entrée précédente.)

- [ ] **Step 4: `launch.ts` et appels**

`ui/src/lib/launch.ts` :

```ts
import type { EmulatorChoice } from "./bindings/EmulatorChoice";
import type { Ended } from "./bindings/Ended";
import type { LaunchFailure } from "./bindings/LaunchFailure";
import { duration } from "./format";
import { t } from "./i18n";

/** What the launch error screen shows (maquette 11). */
export type LaunchErrorView = {
  id: number;
  name: string;
  eyebrow: string;
  title: string;
  text: string;
  lines: string[];
  alternatives: string[];
  hasLog: boolean;
};

export type ChoiceOption = { id: string; label: string; detail?: string; disabled?: boolean; on?: boolean };

export function isFailure(e: unknown): e is LaunchFailure {
  return typeof e === "object" && e !== null && "kind" in e && "message" in e && "id" in e;
}

/** Windows crash codes (NTSTATUS) read better in hexadecimal: -1073741819 → 0xC0000005. */
export function exitCode(code: number): string {
  return code < 0 || code > 0xffff ? "0x" + (code >>> 0).toString(16).toUpperCase().padStart(8, "0") : String(code);
}

export function failureView(f: LaunchFailure): LaunchErrorView {
  const text =
    f.kind === "emulator_not_found"
      ? t("launch.not_found")
      : f.kind === "blocked"
        ? t("launch.blocked", { message: f.message })
        : f.message;
  return {
    id: f.id,
    name: f.name,
    eyebrow: "",
    title: t("launch.failed.title", { name: f.name }),
    text,
    lines: f.kind === "emulator_not_found" ? f.tried : [],
    alternatives: f.alternatives,
    hasLog: false,
  };
}

export function quickExitView(e: Ended): LaunchErrorView {
  const parts = [
    e.exitCode === null ? "" : t("launch.quick.code", { code: exitCode(e.exitCode) }),
    e.logTail.length ? t("launch.quick.log") : "",
  ];
  return {
    id: e.id,
    name: e.name,
    eyebrow: t("launch.quick.eyebrow", { n: e.durationS }),
    title: t("launch.quick.title", { name: e.name }),
    text: parts.filter(Boolean).join(" "),
    lines: e.logTail,
    alternatives: e.alternatives,
    hasLog: e.logPath !== null,
  };
}

/** The two lines of the "session over" panel (maquette 12). */
export function sessionLines(e: Ended): [string, string] {
  const second = [e.playtimeS ? t("session.total", { d: duration(e.playtimeS) }) : "", ...e.messages];
  return [t("session.ended", { d: duration(Math.max(e.durationS, 1)) }), second.filter(Boolean).join(" · ")];
}

/** Choices of the emulator picker: "default" first, then each command of the system. */
export function emulatorOptions(c: EmulatorChoice): ChoiceOption[] {
  return [
    { id: "", label: t("choice.default", { name: c.fallback ?? "?" }), on: c.chosen === null },
    ...c.options.map((o) => ({
      id: o.label,
      label: o.label,
      detail: o.available ? undefined : t("choice.unavailable"),
      disabled: !o.available,
      on: o.label === c.chosen,
    })),
  ];
}

/** `multi/FF VII (Disc 2).chd` → `FF VII (Disc 2)`; no disc → the whole playlist. */
export function discName(path: string | null): string {
  if (!path) return t("game.disc.all");
  return (path.split("/").pop() ?? path).replace(/\.[^.]+$/, "");
}
```

`ui/src/lib/api.ts` : ajouter les imports

```ts
import type { EmulatorChoice } from "./bindings/EmulatorChoice";
import type { Ended } from "./bindings/Ended";
import type { LaunchFailure } from "./bindings/LaunchFailure";
```

remplacer `launch: (id: number) => invoke<void>("launch", { id }),` par :

```ts
  /** Rejects with a `LaunchFailure`. `emulator`: for this launch only. */
  launch: (id: number, emulator: string | null = null) => invoke<void>("launch", { id, emulator }),
  emulatorChoice: (id: number) => invoke<EmulatorChoice | null>("emulator_choice", { id }),
  setGameEmulator: (id: number, label: string | null) => invoke<void>("set_game_emulator", { id, label }),
  systemEmulatorChoice: (system: string) => invoke<EmulatorChoice | null>("system_emulator_choice", { system }),
  setSystemEmulator: (system: string, label: string | null) =>
    invoke<void>("set_system_emulator", { system, label }),
  discs: (id: number) => invoke<string[]>("discs", { id }),
  setDisc: (id: number, disc: string | null) => invoke<void>("set_disc", { id, disc }),
  openLog: () => invoke<void>("open_log"),
```

et compléter `events` :

```ts
  gameEnded: on<Ended>("game_ended"),
  launchFailed: on<LaunchFailure>("launch_failed"),
  toast: on<string>("toast"),
```

- [ ] **Step 5: Lancer les tests**

Run: `npm --prefix ui test && npm --prefix ui run check`
Expected: PASS (dont `i18n.test.ts` : mêmes clés et mêmes paramètres en français et en anglais).

- [ ] **Step 6: Commit**

```bash
git add -A ui/src/lib
git commit -m "feat(ui): launch calls, error and session views, milestone 2 texts"
```

---

### Task 18: Interface : fenêtres modales, choix d'émulateur et de disque

**Files:**
- Modify: `ui/src/lib/ui.svelte.ts`
- Create: `ui/src/components/ChoiceModal.svelte`
- Modify: `ui/src/App.svelte`, `ui/src/views/Game.svelte`, `ui/src/views/SystemPage.svelte`, `ui/src/styles/salon.css`

- [ ] **Step 1: État partagé**

Dans `ui/src/lib/ui.svelte.ts` :

1. Imports :

```ts
import type { Ended } from "./bindings/Ended";
import { failureView, isFailure, type ChoiceOption, type LaunchErrorView } from "./launch";
```

2. Types exportés (après `Page`) :

```ts
export type Modal =
  | { kind: "choice"; title: string; options: ChoiceOption[]; pick: (id: string) => void | Promise<void> }
  | { kind: "launch_error"; view: LaunchErrorView };
```

3. Champs de `Ui` (après `focus`) :

```ts
  modal = $state<Modal | null>(null);
  /** Game being played. */
  session = $state<{ id: number; name: string } | null>(null);
  /** Last game ended normally (session panel). */
  ended = $state<Ended | null>(null);
  pauseInterface = true;
  startHidden = false;
```

4. `afterChange` prend aussi les modales, et l'App fournit `focusGame` :

```ts
  /** Set by App: moves the focus once the DOM has changed. */
  afterChange: (what: "tab" | "push" | "pop" | "modal" | "unmodal", focusContent: boolean) => void = () => {};
  /** Set by App: puts the focus on a game of the active view (after a game). */
  focusGame: (id: number) => void = () => {};
```

5. Méthodes :

```ts
  async openModal(m: Modal): Promise<void> {
    this.modal = m;
    await tick();
    this.afterChange("modal", true);
  }

  async closeModal(): Promise<void> {
    if (!this.modal) return;
    this.modal = null;
    await tick();
    this.afterChange("unmodal", true);
  }
```

6. `launch` devient :

```ts
  async launch(id: number, name: string, emulator: string | null = null): Promise<void> {
    this.notify(t("toast.launching", { name }));
    try {
      await api.launch(id, emulator);
    } catch (e) {
      if (!isFailure(e)) this.notify(t("toast.launch_failed", { name, error: String(e) }));
      else if (e.kind === "already_running") this.notify(t("launch.already", { name: e.message }));
      else await this.openModal({ kind: "launch_error", view: failureView(e) });
    }
  }
```

Dans `ui/src/main.ts`, après `ui.confirmEast = …` :

```ts
  ui.pauseInterface = settings?.pauseInterface ?? true;
  ui.startHidden = settings?.startHidden ?? false;
```

- [ ] **Step 2: Fenêtre de choix**

`ui/src/components/ChoiceModal.svelte` :

```svelte
<script lang="ts">
  import type { Modal } from "../lib/ui.svelte";

  let { m }: { m: Extract<Modal, { kind: "choice" }> } = $props();
</script>

<div class="panel" role="dialog" aria-label={m.title}>
  <h2>{m.title}</h2>
  <div class="opts">
    {#each m.options as o (o.id)}
      {#if o.disabled}
        <div class="opt off"><span>{o.label}</span>{#if o.detail}<small>{o.detail}</small>{/if}</div>
      {:else}
        <button class="fx opt" class:on={o.on} tabindex="-1" onclick={() => m.pick(o.id)}>
          <span>{o.label}</span>{#if o.detail}<small>{o.detail}</small>{/if}
        </button>
      {/if}
    {/each}
  </div>
</div>
```

Ajouter à la fin de `ui/src/styles/salon.css` :

```css
/* Milestone 2: dialogs, session panel, paused interface */
.modal-wrap { position: fixed; inset: 0; z-index: 30; display: grid; place-items: center; padding: 16px; background: rgba(11,12,16,.55); backdrop-filter: blur(18px); -webkit-backdrop-filter: blur(18px); }
.panel { width: min(720px, 100%); max-height: calc(100vh - 64px); overflow: auto; padding: 28px; border-radius: 22px; background: rgba(28,30,38,.94); box-shadow: 0 30px 60px rgba(0,0,0,.6), 0 0 0 1px rgba(255,255,255,.07); display: flex; flex-direction: column; gap: 16px; }
.panel h2 { margin: 0; font-family: var(--display); font-weight: 700; font-size: 26px; letter-spacing: -.01em; }
.panel .eyebrow { font-size: 13px; font-weight: 600; letter-spacing: .06em; text-transform: uppercase; color: #ff7a7a; }
.panel p { margin: 0; color: var(--fg-dim); line-height: 1.55; }
.panel pre { margin: 0; padding: 14px 16px; border-radius: 12px; background: rgba(0,0,0,.45); color: var(--fg-dim); font-size: 12px; line-height: 1.6; white-space: pre-wrap; word-break: break-all; }
.panel .actions { display: flex; flex-wrap: wrap; gap: 10px; }
.opts { display: flex; flex-direction: column; gap: 6px; }
.opt { display: flex; justify-content: space-between; align-items: center; gap: 12px; border: 0; border-radius: 12px; padding: 12px 16px; background: var(--glass); color: var(--fg); font: inherit; font-weight: 600; text-align: left; cursor: pointer; outline: none; transition: background .2s, color .2s; }
.opt small { color: var(--fg-faint); font-weight: 500; }
.opt.on::after { content: "✓"; }
.opt.off { opacity: .45; cursor: default; }
.opt.f { background: var(--fg); color: var(--ink); }
.opt.f small { color: rgba(11,12,16,.6); }
.session-end { position: fixed; z-index: 25; top: 24px; left: 50%; transform: translate(-50%, -20px); opacity: 0; transition: opacity .3s, transform .3s; display: flex; align-items: center; gap: 14px; padding: 12px 22px; border-radius: 18px; background: rgba(28,30,38,.94); box-shadow: 0 20px 40px rgba(0,0,0,.5); pointer-events: none; max-width: calc(100vw - 32px); }
.session-end.on { opacity: 1; transform: translate(-50%, 0); }
.session-end img { width: 40px; border-radius: 6px; }
.session-end b { display: block; font-size: 15px; }
.session-end span { font-size: 13px; color: var(--fg-faint); }
body.ingame * { animation-play-state: paused !important; }
```

- [ ] **Step 3: Brancher les modales dans `App.svelte`**

Dans `ui/src/App.svelte` :

1. Imports : `import ChoiceModal from "./components/ChoiceModal.svelte";`.
2. Dans `new FocusEngine({ roots: … })`, au début de `roots` :

```ts
      const modal = document.querySelector<HTMLElement>("#modal .panel");
      if (modal) return [modal];
```

3. Remplacer `ui.afterChange = …` par :

```ts
  let beforeModal: HTMLElement | null = null;
  ui.afterChange = (what, focusContent) => {
    if (what === "modal") {
      beforeModal = engine.cur;
      engine.focusFirst();
      return;
    }
    if (what === "unmodal") {
      const prev = beforeModal;
      beforeModal = null;
      if (prev?.isConnected) engine.set(prev);
      else engine.focusFirst();
      return;
    }
    if (what !== "tab" || focusContent) engine.focusFirst();
  };
```

4. Au début de `back()` :

```ts
    if (ui.modal) {
      await ui.closeModal();
      return;
    }
```

5. Dans `handleNav`, juste après `ui.firstGesture();` :

```ts
    if (ui.modal && !["up", "down", "left", "right", "accept", "back"].includes(n)) return;
```

6. Dans `onKey`, juste après `ui.firstGesture();` :

```ts
    if (ui.modal) {
      if (DIRS[e.key]) {
        e.preventDefault();
        engine.move(DIRS[e.key]);
      } else if (e.key === "Enter" || e.key === " ") {
        e.preventDefault();
        engine.activate();
      } else if (e.key === "Escape" || e.key === "Backspace") {
        e.preventDefault();
        void back();
      }
      return;
    }
```

7. Balisage, après `<Toast />` :

```svelte
{#if ui.modal}
  {@const m = ui.modal}
  <div id="modal" class="modal-wrap">
    {#if m.kind === "choice"}<ChoiceModal {m} />{/if}
  </div>
{/if}
```

(la branche de l'écran d'erreur s'ajoute à la tâche 19.)

- [ ] **Step 4: Fiche de jeu**

Dans `ui/src/views/Game.svelte` :

1. Imports :

```ts
  import type { EmulatorChoice } from "../lib/bindings/EmulatorChoice";
  import { discName, emulatorOptions } from "../lib/launch";
```

2. État : `let choice = $state<EmulatorChoice | null>(null);` et `let discs = $state<string[]>([]);`.
3. Dans `load()`, après `sim = await api.similar(id);` :

```ts
      [choice, discs] = await Promise.all([api.emulatorChoice(id).catch(() => null), api.discs(id).catch(() => [])]);
```

4. Fonctions :

```ts
  async function pickEmulator() {
    if (!choice || !g) return;
    const gid = g.id;
    await ui.openModal({
      kind: "choice",
      title: t("choice.emulator.title", { name: g.name }),
      options: emulatorOptions(choice),
      pick: async (label) => {
        try {
          await api.setGameEmulator(gid, label || null);
          choice = await api.emulatorChoice(gid);
        } catch (e) {
          ui.notify(String(e));
        }
        await ui.closeModal();
      },
    });
  }

  async function pickDisc() {
    if (!d) return;
    const gid = d.summary.id;
    const current = d.discChoice;
    await ui.openModal({
      kind: "choice",
      title: t("choice.disc.title"),
      options: [
        { id: "", label: discName(null), on: !current },
        ...discs.map((x) => ({ id: x, label: discName(x), on: x === current })),
      ],
      pick: async (disc) => {
        try {
          await api.setDisc(gid, disc || null);
          d = await api.game(gid);
        } catch (e) {
          ui.notify(String(e));
        }
        await ui.closeModal();
      },
    });
  }
```

5. Dans `<div class="actions">`, après le bouton Favori :

```svelte
            {#if choice}
              <button class="fx chipb" data-act="emu" tabindex="-1" onclick={pickEmulator}>
                {t("game.emulator", { name: choice.current ?? "?" })}
              </button>
            {/if}
            {#if discs.length}
              <button class="fx chipb" data-act="disc" tabindex="-1" onclick={pickDisc}>
                {t("game.disc", { name: discName(d.discChoice) })}
              </button>
            {/if}
```

- [ ] **Step 5: Page de console**

Dans `ui/src/views/SystemPage.svelte` :

```svelte
<script lang="ts">
  import { api } from "../lib/api";
  import type { EmulatorChoice } from "../lib/bindings/EmulatorChoice";
  import type { SystemRow } from "../lib/bindings/SystemRow";
  import { gamesCount } from "../lib/format";
  import { t } from "../lib/i18n";
  import { emulatorOptions } from "../lib/launch";
  import { mediaUrl } from "../lib/media";
  import { ui } from "../lib/ui.svelte";
  import ListPage from "../components/ListPage.svelte";

  let { id }: { id: string } = $props();
  let sys = $state<SystemRow | null>(null);
  let choice = $state<EmulatorChoice | null>(null);

  $effect(() => {
    const want = id;
    void api.systems().then((list) => {
      sys = list.find((s) => s.id === want) ?? null;
      if (sys && sys.artGame !== null) ui.backdrop = { url: mediaUrl(sys.artGame, "art", "backdrop"), soft: true };
    });
    void api
      .systemEmulatorChoice(want)
      .then((c) => (choice = c))
      .catch(() => (choice = null));
  });

  async function pickEmulator() {
    if (!choice) return;
    const system = id;
    await ui.openModal({
      kind: "choice",
      title: t("choice.emulator.title", { name: sys?.name ?? system }),
      options: emulatorOptions(choice),
      pick: async (label) => {
        try {
          await api.setSystemEmulator(system, label || null);
          choice = await api.systemEmulatorChoice(system);
        } catch (e) {
          ui.notify(String(e));
        }
        await ui.closeModal();
      },
    });
  }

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
    {#if choice}
      <div class="chips">
        <button class="fx chipb" data-act="emu" tabindex="-1" onclick={pickEmulator}>
          {t("game.emulator", { name: choice.current ?? "?" })}
        </button>
      </div>
    {/if}
  {/snippet}
</ListPage>
```

- [ ] **Step 6: Vérifier**

Run: `npm --prefix ui run check && npm --prefix ui test && npm --prefix ui run build`
Expected: PASS, aucun avertissement de svelte-check.

- [ ] **Step 7: Commit**

```bash
git add -A ui/src
git commit -m "feat(ui): modal dialogs, emulator and disc pickers on the game and console pages"
```

---

### Task 19: Interface : écran d'erreur, fin de session, pause et retour sur le jeu joué

**Files:**
- Create: `ui/src/components/LaunchError.svelte`, `ui/src/components/SessionEnd.svelte`
- Modify: `ui/src/App.svelte`

- [ ] **Step 1: Écran d'erreur (maquette 11)**

`ui/src/components/LaunchError.svelte` :

```svelte
<script lang="ts">
  import { api } from "../lib/api";
  import { t } from "../lib/i18n";
  import type { LaunchErrorView } from "../lib/launch";
  import { ui } from "../lib/ui.svelte";

  let { view }: { view: LaunchErrorView } = $props();

  async function again(emulator: string | null) {
    await ui.closeModal();
    await ui.launch(view.id, view.name, emulator);
  }

  function openLog() {
    api.openLog().catch((e) => ui.notify(String(e)));
  }
</script>

<div class="panel" role="alertdialog" aria-label={view.title}>
  {#if view.eyebrow}<div class="eyebrow">{view.eyebrow}</div>{/if}
  <h2>{view.title}</h2>
  {#if view.text}<p>{view.text}</p>{/if}
  {#if view.lines.length}<pre>{view.lines.join("\n")}</pre>{/if}
  <div class="actions">
    {#each view.alternatives as alt (alt)}
      <button class="fx btn" tabindex="-1" onclick={() => again(alt)}>{t("launch.try", { name: alt })}</button>
    {/each}
    <button class="fx btn" tabindex="-1" onclick={() => again(null)}>{t("launch.retry")}</button>
    {#if view.hasLog}
      <button class="fx btn" tabindex="-1" onclick={openLog}>{t("launch.open_log")}</button>
    {/if}
    <button class="fx btn" tabindex="-1" onclick={() => ui.closeModal()}>{t("launch.close")}</button>
  </div>
</div>
```

- [ ] **Step 2: Fin de session (maquette 12)**

`ui/src/components/SessionEnd.svelte` :

```svelte
<script lang="ts">
  import { sessionLines } from "../lib/launch";
  import { mediaUrl } from "../lib/media";
  import { ui } from "../lib/ui.svelte";

  let on = $state(false);
  let coverOk = $state(true);
  let hide: ReturnType<typeof setTimeout> | undefined;

  $effect(() => {
    if (!ui.ended) return;
    coverOk = true;
    on = true;
    clearTimeout(hide);
    hide = setTimeout(() => (on = false), 6000);
  });

  const lines = $derived(ui.ended ? sessionLines(ui.ended) : ["", ""]);
</script>

<div class="session-end" class:on aria-live="polite">
  {#if ui.ended}
    {#if coverOk}
      <img src={mediaUrl(ui.ended.id, "cover", "poster")} alt="" onerror={() => (coverOk = false)} />
    {/if}
    <div><b>{lines[0]}</b>{#if lines[1]}<span>{lines[1]}</span>{/if}</div>
  {/if}
</div>
```

- [ ] **Step 3: Brancher dans `App.svelte`**

1. Imports :

```ts
  import LaunchError from "./components/LaunchError.svelte";
  import SessionEnd from "./components/SessionEnd.svelte";
  import { failureView, quickExitView } from "./lib/launch";
```

2. Après `ui.focusFirstIfNone = …`, le focus sur le jeu joué :

```ts
  ui.focusGame = (id) => {
    if (ui.top?.kind === "game" && ui.top.id === id) return;
    const t0 = performance.now();
    const attempt = () => {
      const el = activeView()?.querySelector<HTMLElement>(`.fx[data-g="${id}"]`);
      if (el) engine.set(el);
      else if (performance.now() - t0 < 2500) requestAnimationFrame(attempt);
    };
    requestAnimationFrame(attempt);
  };
```

3. Dans `onMount`, remplacer `events.gameStarted(() => (ui.inGame = true)),` par :

```ts
      events.gameStarted((s) => {
        ui.session = { id: s.id, name: s.name };
        ui.inGame = !s.background && ui.pauseInterface;
        s.messages.forEach((m) => ui.notify(m));
      }),
      events.gameEnded((e) => {
        ui.session = null;
        ui.inGame = false;
        ui.libraryVersion++;
        if (e.quickExit) {
          void ui.openModal({ kind: "launch_error", view: quickExitView(e) });
        } else {
          ui.ended = e;
          ui.focusGame(e.id);
        }
      }),
      events.launchFailed((f) => void ui.openModal({ kind: "launch_error", view: failureView(f) })),
      events.toast((m) => ui.notify(m)),
```

supprimer les trois lignes de `onWindowFocus` (déclaration, `addEventListener("focus", …)`, `removeEventListener("focus", …)`) : la pause suit désormais la partie, plus le focus de la fenêtre ; et remplacer `void getCurrentWindow().show();` par :

```ts
    // Started by --launch / --continue: the core shows the window when the game ends.
    if (!ui.startHidden) void getCurrentWindow().show();
```

4. Après l'`$effect` de l'aperçu d'accueil :

```ts
  $effect(() => {
    document.body.classList.toggle("ingame", ui.inGame);
  });
```

5. Balisage : la modale devient

```svelte
{#if ui.modal}
  {@const m = ui.modal}
  <div id="modal" class="modal-wrap">
    {#if m.kind === "choice"}<ChoiceModal {m} />{:else}<LaunchError view={m.view} />{/if}
  </div>
{/if}
<SessionEnd />
```

- [ ] **Step 4: Vérifier**

Run: `npm --prefix ui run check && npm --prefix ui test && npm --prefix ui run build`
Expected: PASS.

- [ ] **Step 5: Essai réel**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; npm run tauri dev`
Vérifier à la main : lancer un jeu SNES depuis sa fiche, le quitter par Select + Start deux fois ; GameUnite revient devant, le panneau « Session terminée » s'affiche et la fiche indique un lancement de plus. Puis choisir pour ce jeu « Snes9x (Standalone) » (ou tout émulateur absent) et lancer : l'écran d'erreur liste les chemins essayés et propose l'émulateur par défaut.

- [ ] **Step 6: Commit**

```bash
git add -A ui/src
git commit -m "feat(ui): launch error screen, session panel, paused interface, focus back on the played game"
```

---

### Task 20: CI, documentation, vérifications manuelles

**Files:**
- Create: `docs/verifications/jalon-2.md`
- Modify: `docs/superpowers/specs/2026-11-11-gameunite-design.md` (§17 et nouvelle §19)
- Modify: `README.md`

- [ ] **Step 1: Vérifications manuelles**

`docs/verifications/jalon-2.md` :

```markdown
# Jalon 2 — vérifications manuelles

À faire sur le PC de Wabfall avec `target/release/gameunite.exe` (`npm run tauri build -- --no-bundle`), ES-DE fermé sauf mention contraire.

## Lancement
- [ ] Un jeu de chaque console se lance depuis la fiche avec l'émulateur d'ES-DE (`gameunite --resolve <système>/<fichier>` donne la même commande qu'ES-DE).
- [ ] Émulateur alternatif : choisi sur la fiche d'un jeu, puis sur la page de sa console ; « Par défaut » revient au choix de la console. Après fermeture de GameUnite, ES-DE affiche les mêmes choix (`<altemulator>`, `<alternativeEmulator>`).
- [ ] Jeu multi-disques (`.m3u`) : les disques ne sont pas listés ; « Disque : … » lance le disque choisi.
- [ ] PS3 en dossier `.ps3`, Wii U en dossier (`<folderlink>`), Xbox 360 GOD (Forza Horizon) se lancent.
- [ ] Jeux PC : un Steam, un Epic, un Ubisoft se lancent ; la session dure jusqu'à la fermeture du jeu (pas du lanceur) ; temps de jeu compté.
- [ ] Émulateur introuvable (renommer un exécutable) : écran d'erreur avec les chemins essayés et les autres émulateurs ; « Essayer avec … » lance sans changer le choix enregistré.
- [ ] Fermeture rapide (jeu Switch qui plante, ou ROM corrompue) : code de sortie (hexadécimal pour un plantage), dernières lignes du journal d'Eden/Cemu/RPCS3 quand il existe, « Ouvrir le journal ».

## Pendant et après la partie
- [ ] Select + Start deux fois ferme Dolphin, PCSX2, Eden, Azahar, Cemu, RPCS3, xemu, Xenia (fenêtre, puis arrêt forcé après 6 s) ; ne ferme pas RetroArch ; un jeu PC est fermé (12 s).
- [ ] Le combo avec LB ou RB enfoncé ne fait rien (combo de Moonlight).
- [ ] La manette ne fait pas bouger GameUnite pendant la partie ; les aperçus vidéo sont arrêtés.
- [ ] Fin de partie : GameUnite revient au premier plan (même lancé depuis Big Picture ou avec un autre programme devant), panneau « Session terminée · durée / Total », le jeu est en tête de « Continuer » et a le focus.
- [ ] `launch.minimizeOnLaunch: true` dans `settings.json` : la fenêtre se réduit au lancement et revient à la fin.

## Scripts d'événements
- [ ] `%APPDATA%\GameUnite\scripts\game-start\mode-jeu.bat` appelant `pc/mode-jeu.py debut` et `game-end\…` appelant `fin` : comportement identique aux prep-cmd d'Apollo.
- [ ] Un script `game-end` qui écrit `gameunite-toast: sauvegarde synchronisée` : la ligne apparaît dans le panneau de fin.
- [ ] Un script `game-start` qui sort avec le code 2 empêche le lancement et affiche son message.
- [ ] Un script trop long (> 10 s) est arrêté et noté dans le journal ; GameUnite ne se bloque pas.

## Ligne de commande et streaming
- [ ] `gameunite --continue` relance le dernier jeu, fenêtre cachée ; à la fin, GameUnite s'affiche sur ce jeu.
- [ ] `gameunite --launch steam:<appid>` pendant que GameUnite est ouvert : la première instance lance le jeu.
- [ ] `gameunite --list recent --json` (depuis PowerShell ou Python) : JSON avec `launch` et `cover`.
- [ ] Applications Apollo « GameUnite » (`gameunite.exe`) et « Continuer » (`gameunite.exe --continue`) : depuis le Mac et le téléphone, la manette virtuelle Xbox 360 navigue, lance, et le combo ferme le jeu.

## ES-DE
- [ ] Après une partie et un favori, `gamelists/<système>/gamelist.xml` contient `playcount`, `lastplayed`, `playtime`, `favorite` ; `gamelist.xml.bak-gameunite` existe ; ordre des entrées et champs inconnus inchangés (comparer avec `git diff --no-index`).
- [ ] ES-DE ouvert pendant une partie lancée par GameUnite : rien n'est écrit tant qu'ES-DE tourne, tout l'est dans la minute qui suit sa fermeture.
- [ ] Un jeu retiré du pool (`pc/roms-pool.ps1 remove`) disparaît des listes et revient avec son temps de jeu après `add`.
- [ ] Une semaine d'usage sans ES-DE (critère du jalon).
```

- [ ] **Step 2: Spec**

Dans `docs/superpowers/specs/2026-11-11-gameunite-design.md`, sous « À faire avant le jalon 2 (revue finale du 1a) », préfixer les deux points par « Fait au jalon 2 : ». Ajouter à la fin :

```markdown
## 19. Décisions prises pendant le jalon 2

- Suppression douce : `games.missing_since` ; un jeu absent est masqué partout et garde ses données, purgé après `library.purgeMissingAfterDays` (30) jours.
- Choix d'émulateur : jeu (GameUnite) > `<altemulator>` > console (GameUnite, `systems.emulator_override`) > `<alternativeEmulator>` > première commande ; « Par défaut » efface aussi la valeur ES-DE. Choix de la console sur sa page (Réglages au jalon 5). « Essayer avec » ne change rien d'enregistré.
- `%RPCS3_GAMEID%` laissé tel quel pour RPCS3 ; `%GAMEENTRYDIR%` = dossier de l'entrée pour un jeu en dossier, sinon dossier du fichier.
- Disques d'un `.m3u` non importés ; `game_user.disc_choice` lance un disque précis.
- Fiche : « Jouer » seulement ; « Continuer » / « Nouvelle partie » demandent de connaître les sauvegardes d'état de chaque émulateur : reportés.
- Suivi : objet de tâche Windows sans `KILL_ON_JOB_CLOSE` ; jeux de boutiques suivis par leurs processus sous `install_dir` (3 min pour apparaître) ; scrutation 2 s ; `%RUNINBACKGROUND%` suivi sans pause de l'interface.
- Sortie : `WM_CLOSE` puis arrêt forcé après 6 s (12 s jeu PC) ; RetroArch exclu par défaut (`launch.selfExitEmulators`).
- Combo : dans `gu-input`, toutes manettes, fenêtre au premier plan ou non ; activable seulement (remappage au jalon 5).
- Fermeture en moins de 3 s sans demande : écran d'erreur (code, 12 lignes du journal, alternatives). Table de journaux par défaut + `launch.emulatorLogs`.
- Premier plan : Alt simulé (`SendInput`) puis `SetForegroundWindow`.
- Scripts : `gu-events`, `.bat/.cmd` directs, `.ps1` par PowerShell, `.py` par `python` ou `py` ; startup, quit, game-start, game-end, library-updated (écran de veille au jalon 3).
- Réécriture ES-DE : file par jeu et par groupe de champs (`favorite`, `play`, `emulator`) + par console ; seuls les champs changés par GameUnite sont écrits ; jamais avec `ES-DE.exe` lancé ; collections perso au jalon 3.
- Ligne de commande : `gu_app::cli` partagé par `gameunite.exe` et `gameunite-cli` ; console parente par `AttachConsole` ; instance unique (`tauri-plugin-single-instance`) ; `--list` donne `launch` et `cover`.
```

- [ ] **Step 3: README**

Dans `README.md`, ajouter une section :

```markdown
## Ligne de commande

- `gameunite` : ouvre l'interface (instance unique).
- `gameunite --continue` : relance le dernier jeu joué ; l'interface s'affiche à la fin.
- `gameunite --launch <système>/<fichier>` ou `--launch steam:<appid>` (`epic:…`, `ubisoft:…`).
- `gameunite --resolve <jeu>` : la commande, l'émulateur et la règle, sans lancer.
- `gameunite --import` : import ES-DE et jeux PC sans interface.
- `gameunite --list recent|favorites|collection:<nom>|search:<texte> [--limit N] --json` : pour des outils externes (`launch` = argument de `--launch`, `cover` = jaquette).

Depuis `cmd.exe`, la sortie s'affiche après l'invite (programme fenêtré) : utiliser PowerShell, une redirection ou `start /wait`.

## Scripts d'événements

`%APPDATA%\GameUnite\scripts\<événement>\*.bat|.cmd|.ps1|.py|.exe`, exécutés dans l'ordre alphabétique, sans fenêtre, 10 s au plus (`events.timeoutS`). Événements : `startup`, `quit`, `game-start`, `game-end`, `library-updated`. Arguments des scripts de jeu : chemin du jeu, nom, console, nom complet de la console ; variables `GU_GAME_ID`, `GU_SYSTEM`, `GU_EMULATOR`, `GU_PLAYTIME_S` (fin de partie). Une ligne `gameunite-toast: <message>` s'affiche dans l'interface ; un script `game-start` qui sort avec le code 2 annule le lancement.
```

- [ ] **Step 4: Tout vérifier comme la CI**

Run:
```bash
export PATH="$HOME/.cargo/bin:$PATH"
npm --prefix ui run check && npm --prefix ui test && npm --prefix ui run build
cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
git diff --exit-code -- ui/src/lib/bindings
npm run tauri build -- --no-bundle
```
Expected: tout passe ; aucun type TypeScript à régénérer. La CI (`.github/workflows/ci.yml`) n'a pas besoin de changer : elle tourne sous Windows, où les tests `#[cfg(windows)]` s'exécutent.

- [ ] **Step 5: Commit**

```bash
git add -A docs README.md
git commit -m "docs: milestone 2 decisions, command line, event scripts, manual checks"
```

- [ ] **Step 6: Fin de branche**

Utiliser superpowers:finishing-a-development-branch (revue finale, fusion de `jalon-2` dans `main` après accord de Wabfall).
