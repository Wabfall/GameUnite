# Jalon 5 — personnalisation et diffusion : plan d'implémentation

> **Status:** done, merged into `main` in November 2026. The checkboxes below were not ticked as the work went: they are not open work.

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** tout régler à la manette depuis GameUnite (écran Réglages, éditeur d'accueil, thèmes, densité et marges de sécurité, remappage des commandes, démarrage avec Windows) et le diffuser (installateur NSIS, mise à jour préparée mais désactivée tant que le dépôt est privé).

**Architecture:** `gu-input` apprend les profils de manette (bouton → action, par type de manette), le combo de sortie réglable et un mode « capture » ; son fil lit une configuration modifiable à chaud. `gu-library` exporte le format de `home.json` et le valide, et applique les consoles masquées et leur ordre après chaque import. `gu-app` porte le modèle complet de `settings.json` (exporté en TypeScript), la modification d'un réglage par son chemin (`launch.killAfterS`) avec contrôle de type et de bornes, le démarrage avec Windows (clé `Run`), l'enregistrement de `home.json` et les thèmes (`theme.json`, variables CSS). `src-tauri` expose les commandes, applique les effets (manettes, import, restriction), sert les polices d'un thème par `gu://localhost/theme/…`, surveille `home.json` et branche `tauri-plugin-updater`. L'interface ajoute l'écran Réglages (rubriques décrites par des listes d'éléments testées), l'éditeur d'accueil, l'éditeur des consoles, la capture de bouton ou de touche, et applique thème et affichage par variables CSS.

**Tech Stack:** Rust 1.95 (MSVC), gilrs 0.11, rusqlite, serde, serde_json, ts-rs 10, winreg 0.55, Tauri 2, tauri-plugin-updater 2 ; Svelte 5, TypeScript, Vitest.

---

## Prérequis

**Le jalon 3 est fusionné dans `main`** (fusion `d11d370`, PR #2, le 12/11/2026). Le **jalon 4** (éditeur de fiche, scraper, manuels) **n'est pas un prérequis** : ce plan part de `main` sans lui. Si le jalon 4 a été fusionné avant l'exécution de ce plan, faire aussi la tâche 20 (rubrique Scraper et « Afficher les jeux masqués ») ; sinon, la sauter : elle sera faite à la fin du jalon 4 (le plan du jalon 4 renvoie les réglages du scraper et `library.showHiddenGames` « à l'écran Réglages du jalon 5 »).

Noms existants sur lesquels ce plan s'appuie :

| Où | Nom | Utilisé ici pour |
|---|---|---|
| `gu-app` | `Settings`, `load_settings`, `save_settings`, `UiMode`, `ScreensaverKind` | modèle de `settings.json` |
| `gu-app` | `home::load_home`, `home::default_home`, `pipeline::run_import` | accueil, import |
| `gu-library` | `HomeSpec`, `RowSpec`, `RowFilter`, `Shape`, `Library::apply_import` | format de `home.json`, consoles |
| `gu-input` | `Nav`, `Btn`, `PadKind`, `nav_for`, `ExitCombo`, `SoloButtons`, `Repeater`, `spawn` | manettes |
| `gu-events` | `Event`, `scripts`, `run`, `Outcome`, `ScriptRun` | rubrique Événements |
| `src-tauri` | `AppState::{settings, update_settings, require_full, edit, import_now, wake_esde_writer}`, `commands::start_import`, `protocol::respond`, `input::start` | application |
| `ui` | `ui` (`ui.svelte.ts`), `ChoiceModal`, `TextModal`, `ui.askText`, `ui.confirm`, `ui.errorText`, `ui.openModal`, `ui.closeModal`, `FocusEngine`, `menu.ts`, `quickmenu.ts`, `glyphs.ts`, `code.ts` | interface |

Si un nom a changé, garder le nom réel et adapter l'extrait : le comportement attendu ne change pas.

## Critère de fin (spec §13, jalon 5)

À la manette seule, sans ouvrir un fichier : changer la langue, le délai et le son des aperçus, le délai d'arrêt forcé et le combo de sortie ; masquer une console et en remonter une autre en tête ; réordonner, ajouter, régler et supprimer des rangées d'accueil, puis revenir à l'accueil par défaut ; dupliquer le thème Salon, en changer la couleur d'accent, la taille des vignettes et le flou, et voir l'interface changer aussitôt ; passer en densité « grande », texte à 115 % et 3 % de marges sur la télé ; échanger Y et X sur la manette Xbox et voir les aides suivre ; cocher « Démarrer avec Windows » et retrouver GameUnite au redémarrage. Un `home.json` modifié à la main est relu sans redémarrer. `npm run tauri build` produit un installateur NSIS qui installe GameUnite sans droits d'administrateur. Vérifications manuelles : `docs/verifications/jalon-5.md` (tâche 21).

## Décisions prises pour ce plan

- **Écran Réglages** (spec §11, maquette 5) : une page ouverte par « Réglages… » du menu rapide, en mode Complet seulement (Kiosque et Enfant n'y ont pas accès, spec §8). Rubriques à gauche, réglages à droite ; LB / RB changent de rubrique ; A modifie ; B revient. Chaque réglage est une clé de `settings.json`. Rubriques : Interface, Accueil, Thème et affichage, Commandes, Lancement, Bibliothèque, Écran de veille, Modes et contrôle parental, Événements, À propos (+ Scraper avec le jalon 4).
- **Modifier un réglage** : une seule commande `settings_set(path, value)` ; le chemin suit les noms de `settings.json` (`launch.killAfterS`). Le cœur sérialise les réglages, remplace la valeur (la clé doit exister ; une table comme `input.keyboard` se remplace entière), relit le tout dans les types Rust (valeur de mauvais type : `setting_invalid:<chemin>`), vérifie les bornes (`settings::validate`), enregistre puis applique les effets : manettes (`input.*`), démarrage avec Windows, restriction (`kid.*`), réimport (`library.hiddenSystems`, `library.systemOrder`, `pcGames.*`, `romDir`, `esdeDataDir`, `esdeInstallDir`). `interface.mode` et `interface.code` sont refusés (`setting_locked`) : ils passent par les dialogues de code du jalon 3. Toute modification est refusée hors mode Complet (`mode_locked`). « Réinitialiser les réglages » remet les valeurs par défaut en gardant mode et code.
- **Langue** : changer la langue recharge l'interface (`location.reload()`), les textes n'étant pas réactifs.
- **Aperçus vidéo** (spec §7.4, §11) : `interface.previews` (vrai), `interface.previewDelayMs` (1300 ; la fiche prend le plus petit de ce délai et 800 ms), `interface.previewSound` (`auto` : coupé jusqu'à la première action, comme avant ; `always` ; `never`). Un thème peut couper les vidéos (`videos: false`). « Sons de l'interface » (spec §11) : il n'y en a aucun en v1, le réglage n'est pas créé.
- **Démarrage** : `interface.startFullscreen` (faux) met la fenêtre en plein écran au lancement ; `interface.startWithWindows` (faux) écrit `"<chemin de gameunite.exe>"` dans `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`, valeur `GameUnite`. Au démarrage, la valeur est réécrite si l'exécutable a changé de place (mise à jour, mode portable déplacé) ; décochée, la valeur n'est retirée que si elle désigne cet exécutable.
- **Consoles affichées et ordre** : `library.hiddenSystems` (identifiants) et `library.systemOrder` (identifiants placés en tête, dans cet ordre ; les autres suivent dans l'ordre d'ES-DE). Appliqués par `Library::apply_system_prefs` à la fin de chaque import (l'import remet `hidden = 0` et l'ordre d'ES-DE, puis les préférences passent par-dessus) : une console masquée disparaît avec ses jeux partout (listes, recherche, accueil), comme dans ES-DE. Aucune migration de base (le jalon 4 prend la `0005`). Changer ces réglages relance un import (1 à 2 s).
- **Éditeur d'accueil** (maquette 6) : page ouverte par Réglages › Accueil. Liste des rangées à gauche (titre, type, forme), réglages de la rangée qui a le focus à droite. A sur une rangée la « saisit » : ↑ ↓ la déplacent, A ou B la posent. Y supprime (avec confirmation). « Ajouter une rangée » (12 types), « Revenir à l'accueil par défaut ». Chaque changement est enregistré aussitôt dans `home.json` (sauvegarde `home.json.bak`, la précédente) et l'accueil se met à jour derrière. Le cœur valide (`HomeSpec::check`) : 1 à 30 rangées, type connu, collection, console ou filtre présents selon le type, `limit` 1 à 60, notes 0 à 1. Le fichier écrit n'a que les clés utiles (sans `null`, `false` ni liste vide). `home.json` modifié à la main : relu à chaud (scrutation de sa date toutes les 2 s, événement `home_changed`).
- **Thèmes** (spec §10.2) : dossier `themes/<id>/` avec `theme.json` et, en option, `theme.css` et des polices (`.woff2`, `.woff`, `.ttf`, `.otf`, nom de fichier sans espace). « Salon » est intégré à l'exécutable (`themes/salon/theme.json` du dépôt, `include_str!`) ; les thèmes de l'utilisateur sont dans `<configuration>\themes\`. `theme.json` : nom, version, auteur ; couleurs (fond, surface, verre et son opacité, texte, accent, texte sur l'accent, favori ; `#rgb` ou `#rrggbb`) ; polices d'affichage et de texte (famille et fichier du dossier du thème, jamais téléchargés) ; tailles en pourcentage (vignettes larges, jaquettes, consoles, 50 à 200) ; formes par défaut par type de rangée ; coins en pourcentage (0 à 300) ; flou (0 à 60 px) et assombrissement (0 à 1) du fond ; ancre des rangées (35 à 75 % de la hauteur) ; vidéos ; animations (`normal`, `reduced`). Le cœur traduit le thème en variables CSS (`--ink`, `--ink-rgb`, `--accent`, `--k-tile`…) ; l'interface les pose sur `:root`, ajoute les `@font-face` (servis par `gu://localhost/theme/<fichier>`, seulement depuis le dossier du thème actif) puis `theme.css`. « Dupliquer » copie le thème (et son CSS et ses polices) sous un nouvel identifiant tiré du nom ; seuls les thèmes de l'utilisateur se modifient (couleurs, tailles, coins, flou, assombrissement, vidéos, animations) ou se suppriment (dossier renommé `<id>.deleted-<date>`, jamais effacé). Un thème illisible ou invalide est signalé et remplacé par Salon.
- **Affichage** (spec §10.3) : `display.theme` (`salon`), `display.density` (`auto`, `compact` 0,9, `normal` 1, `large` 1,15 ; `auto` = 0,9 sous 820 px de haut, sinon 1), `display.textScale` (80 à 140 %, 100), `display.overscan` (0 à 5 %, 0). Densité et thème multiplient les largeurs de vignettes ; le texte passe par `--fs` (toutes les tailles de police du CSS deviennent `calc(<taille> * var(--fs))`) ; les marges de sécurité réduisent la zone de l'interface (`#app` en position fixe et `transform`, pour que les éléments fixes s'y placent ; le fond reste dans la zone, le bord est noir).
- **Remappage** (spec §10.4) : un profil par type de manette (`xbox`, `playstation`, `nintendo`, `generic`) dans `input.profiles`, chacun complet (`bouton → action`) ou absent (profil par défaut, avec l'inversion A/B Nintendo). Actions remappables : Ouvrir, Retour, Favori, Son, Onglet précédent / suivant, Lettre précédente / suivante, Menu, Surprends-moi ; boutons : A, B, X, Y (par position), LB, RB, LT, RT, Start, Select, L3, R3 ; la croix et le stick gauche restent la navigation. Assigner une action à un bouton **échange** avec le bouton qui l'avait : rien n'est jamais perdu, Ouvrir et Retour existent toujours. Les boutons des actions Menu et Surprends-moi agissent au relâchement, seuls (règle du jalon 3), quel que soit le bouton choisi. Capture : l'interface met le cœur en mode capture (plus aucune navigation, chaque bouton pressé est envoyé tel quel, `pad_button`), 8 s au plus, Échap annule. Clavier : `input.keyboard` (`action → touches`), remappé dans l'interface (une touche n'a qu'une action) ; Échap, Entrée et les flèches restent toujours actifs.
- **Glyphes** : `input.glyphs` (`auto` = selon la manette branchée, ou forcé `xbox`, `playstation`, `nintendo`, `generic`). Les aides affichent le bouton réellement associé à chaque action (table `action → bouton` envoyée par le cœur, `input_map`).
- **Combo de sortie** (spec §6.2) : `launch.exitCombo` (activé) et `input.exitButtons` (deux boutons distincts parmi les 12, défaut Select + Start) appuyés ensemble deux fois en 3 s ; un appui fait avec LB ou RB (hors boutons du combo) ne compte pas.
- **Lancement** : la rubrique reprend les réglages existants (`launch.*`, `esde.writeBack`) et « Émulateurs par console » (choix de l'émulateur d'une console, commandes du jalon 2). « Dossiers d'émulateurs supplémentaires » (spec §11) : reporté, un `es_find_rules.xml` personnalisé d'ES-DE couvre ce besoin.
- **Bibliothèque** : dossiers ES-DE et des ROMs (saisis au clavier ; vides = détection automatique), consoles affichées et ordre, sources de jeux PC, doublons ES-DE, jeux PC exclus (liste ; « Exclure de GameUnite » dans le menu rapide d'un jeu PC), purge des jeux absents, réimport, fichiers illisibles du dernier import (spec §12).
- **Événements** : scripts trouvés par événement, « Tester » lance les scripts d'un événement (sans jeu, `GU_TEST=1`) et affiche code de sortie, délai dépassé, erreur et messages ; délai maximal ; ouvrir le dossier des scripts.
- **À propos** : version, mode portable, ouvrir les dossiers de configuration et des journaux, rechercher une mise à jour, réinitialiser les réglages.
- **Mise à jour** (spec §13) : `tauri-plugin-updater` branché, clé de signature générée (clé publique dans `tauri.conf.json`, clé privée hors dépôt, dans le gestionnaire de mots de passe), mais `updates.enabled` (faux) et `updates.endpoint` (vide, `https://` obligatoire) : tant que le dépôt est privé, aucune vérification. Une fois activée : vérification au démarrage (message si une version est disponible), « Rechercher une mise à jour » et « Installer et redémarrer » dans À propos. Les artefacts de mise à jour (`createUpdaterArtifacts`) ne sont pas produits tant que la diffusion n'est pas publique.
- **Installateur** : NSIS seulement (spec : « MSI/NSIS de Tauri ») ; installation par utilisateur (`currentUser`, sans droits d'administrateur, ce que MSI ne permet pas), français et anglais, dossier « GameUnite » du menu Démarrer, WebView2 installé s'il manque (amorce téléchargée). La CI construit l'installateur et le publie comme artefact.

## Fichiers

```
Cargo.toml                                       tauri-plugin-updater
themes/salon/theme.json                          (nouveau) thème Salon
crates/gu-input/src/
  map.rs                 Btn : L3, R3, noms ; Nav, PadKind : noms ; nav_for → Option
  profile.rs             (nouveau) Profile, InputConfig, boutons et actions remappables, combo réglable
  thread.rs              configuration à chaud, capture, InputHandle, frame()
  lib.rs
crates/gu-library/src/
  home.rs                types exportés, ROW_TYPES, HomeSpec::check
  systems.rs             (nouveau) apply_system_prefs, all_systems, SystemEntry
  lib.rs
crates/gu-core/src/paths.rs                      themes_dir
crates/gu-events/src/lib.rs                      Event::ALL, Event::parse
crates/gu-app/
  Cargo.toml             gu-input, winreg
  src/settings.rs        modèle complet exporté, validate, input_config
  src/settings_edit.rs   (nouveau) set_path, apply_setting, effects, reset
  src/autostart.rs       (nouveau) clé Run
  src/home.rs            save_home, reset_home
  src/themes.rs          (nouveau) thèmes
  src/pipeline.rs        préférences des consoles après l'import
  src/lib.rs
src-tauri/
  Cargo.toml             tauri-plugin-updater
  tauri.conf.json        installateur, CSP des polices, clé de mise à jour
  src/state.rs           réglages, manettes, consoles, accueil, thèmes, événements, à propos
  src/commands.rs        commandes
  src/events.rs          SettingsChanged, InputMap, PadButton, EventScripts, ScriptReport, About, UpdateInfo
  src/input.rs           configuration et capture
  src/protocol.rs        gu://localhost/theme/<fichier>
  src/watch.rs           (nouveau) home.json relu à chaud
  src/updates.rs         (nouveau) vérification et installation des mises à jour
  src/main.rs
.github/workflows/ci.yml                         installateur en artefact
ui/src/
  styles/salon.css       variables de thème et d'affichage, Réglages, éditeurs, capture
  lib/api.ts lib/ui.svelte.ts lib/media.ts lib/i18n/{fr,en}.json lib/menu.ts lib/quickmenu.ts lib/menu.test.ts
  lib/glyphs.ts lib/glyphs.test.ts lib/code.ts
  lib/theme.ts           (nouveau) application d'un thème
  lib/display.ts         (nouveau) densité, texte, marges
  lib/keymap.ts          (nouveau) clavier remappable
  lib/settings/items.ts  (nouveau) éléments de réglage, valeurs affichées
  lib/settings/sections.ts (nouveau) rubriques
  lib/settings/actions.ts  (nouveau) actions des rubriques
  lib/homeedit.ts        (nouveau) rangées de l'éditeur d'accueil
  components/SettingItems.svelte CaptureModal.svelte EventReport.svelte   (nouveaux)
  views/Settings.svelte HomeEditor.svelte SystemsEditor.svelte           (nouveaux)
  App.svelte main.ts components/Hints.svelte components/Screensaver.svelte components/TextModal.svelte
  views/Home.svelte views/Game.svelte components/Stage.svelte
docs/verifications/jalon-5.md                    (nouveau)
docs/superpowers/specs/2026-11-11-gameunite-design.md   §21 décisions du jalon 5
README.md                                        réglages, thèmes, installateur
```

## Rappels d'environnement

- Dépôt : `C:\Users\Wabfall\Documents\Git\GameUnite`. `cargo` est dans `~/.cargo/bin`, absent du PATH de Git Bash : préfixer `export PATH="$HOME/.cargo/bin:$PATH";` aux commandes Bash.
- **La copie de travail principale peut contenir des modifications d'une autre session** (débogage des manettes, le 12/11/2026 : `Cargo.toml`, `src-tauri/src/input.rs`, `ui/src/components/Hints.svelte`, `ui/src/styles/salon.css`). N'y toucher en aucun cas : travailler dans le worktree `GameUnite-jalon5` (tâche 1).
- Code, identifiants et messages de commit en anglais ; textes de l'interface en français et en anglais ; docs en français.
- Avant chaque commit Rust : `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`. Avant chaque commit d'interface : `npm --prefix ui run check` et `npm --prefix ui test`.
- `cargo test` régénère les types TypeScript dans `ui/src/lib/bindings/` (ts-rs, `TS_RS_EXPORT_DIR` de `.cargo/config.toml`) : les committer avec le code Rust qui les change.
- Aucun test ne touche le registre ni le réseau : `RunKey` a une version en mémoire, la mise à jour n'est pas testée automatiquement.

---

### Task 1: Worktree, profils de manette dans `gu-input`

**Files:**
- Modify: `crates/gu-input/src/map.rs`
- Create: `crates/gu-input/src/profile.rs`
- Modify: `crates/gu-input/src/lib.rs`
- Modify: `crates/gu-input/src/thread.rs` (appel de `nav_for` seulement)

- [ ] **Step 1: Branche de travail**

Ce plan a été écrit dans le worktree `C:\Users\Wabfall\Documents\Git\GameUnite-jalon5` (branche `jalon-5-plan`, partie de `origin/main` le 12/11/2026). Y créer la branche d'implémentation :

```bash
cd /c/Users/Wabfall/Documents/Git/GameUnite-jalon5 && git fetch origin && git status --short && git switch -c jalon-5 && git log --oneline -2
```

Expected : rien de modifié, puis le commit du plan au-dessus de `d11d370 Merge pull request #2 from Wabfall/jalon-3`. Si `origin/main` a avancé depuis (jalon 4 fusionné…), faire `git rebase origin/main` avant de commencer (et voir la tâche 20). Toutes les commandes suivantes se lancent dans ce dossier ; `npm ci` et `npm ci --prefix ui` une fois au début.

- [ ] **Step 2: Noms des boutons, actions et types de manette**

Dans `crates/gu-input/src/map.rs`, remplacer l'en-tête jusqu'à la fin de `nav_for` (garder le module de tests, modifié à l'étape 4) par :

```rust
//! From physical buttons (by position) to navigation commands.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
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
    pub const ALL: [Nav; 14] = [
        Nav::Up,
        Nav::Down,
        Nav::Left,
        Nav::Right,
        Nav::Accept,
        Nav::Back,
        Nav::Favorite,
        Nav::Sound,
        Nav::TabPrev,
        Nav::TabNext,
        Nav::PagePrev,
        Nav::PageNext,
        Nav::Menu,
        Nav::Select,
    ];

    pub fn repeats(self) -> bool {
        matches!(self, Nav::Up | Nav::Down | Nav::Left | Nav::Right)
    }

    /// Name used in `settings.json` and by the interface.
    pub fn as_str(self) -> &'static str {
        match self {
            Nav::Up => "up",
            Nav::Down => "down",
            Nav::Left => "left",
            Nav::Right => "right",
            Nav::Accept => "accept",
            Nav::Back => "back",
            Nav::Favorite => "favorite",
            Nav::Sound => "sound",
            Nav::TabPrev => "tab_prev",
            Nav::TabNext => "tab_next",
            Nav::PagePrev => "page_prev",
            Nav::PageNext => "page_next",
            Nav::Menu => "menu",
            Nav::Select => "select",
        }
    }

    pub fn parse(s: &str) -> Option<Nav> {
        Nav::ALL.into_iter().find(|n| n.as_str() == s)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum PadKind {
    Xbox,
    PlayStation,
    Nintendo,
    Generic,
}

impl PadKind {
    pub const ALL: [PadKind; 4] = [
        PadKind::Xbox,
        PadKind::PlayStation,
        PadKind::Nintendo,
        PadKind::Generic,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            PadKind::Xbox => "xbox",
            PadKind::PlayStation => "playstation",
            PadKind::Nintendo => "nintendo",
            PadKind::Generic => "generic",
        }
    }

    pub fn parse(s: &str) -> Option<PadKind> {
        PadKind::ALL.into_iter().find(|k| k.as_str() == s)
    }
}

/// Buttons by position, whatever is printed on them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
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
    L3,
    R3,
}

impl Btn {
    pub const ALL: [Btn; 16] = [
        Btn::South,
        Btn::East,
        Btn::West,
        Btn::North,
        Btn::Lb,
        Btn::Rb,
        Btn::Lt,
        Btn::Rt,
        Btn::Start,
        Btn::Select,
        Btn::Up,
        Btn::Down,
        Btn::Left,
        Btn::Right,
        Btn::L3,
        Btn::R3,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Btn::South => "south",
            Btn::East => "east",
            Btn::West => "west",
            Btn::North => "north",
            Btn::Lb => "lb",
            Btn::Rb => "rb",
            Btn::Lt => "lt",
            Btn::Rt => "rt",
            Btn::Start => "start",
            Btn::Select => "select",
            Btn::Up => "up",
            Btn::Down => "down",
            Btn::Left => "left",
            Btn::Right => "right",
            Btn::L3 => "l3",
            Btn::R3 => "r3",
        }
    }

    pub fn parse(s: &str) -> Option<Btn> {
        Btn::ALL.into_iter().find(|b| b.as_str() == s)
    }

    /// Cross directions: always navigation, never remapped.
    pub fn direction(self) -> Option<Nav> {
        match self {
            Btn::Up => Some(Nav::Up),
            Btn::Down => Some(Nav::Down),
            Btn::Left => Some(Nav::Left),
            Btn::Right => Some(Nav::Right),
            _ => None,
        }
    }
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
    } else if n.contains("ps3")
        || n.contains("ps4")
        || n.contains("ps5")
        || n.contains("dualsense")
        || n.contains("dualshock")
        || n.contains("playstation")
    {
        PadKind::PlayStation
    } else if n.contains("nintendo") || n.contains("pro controller") || n.contains("joy-con") {
        PadKind::Nintendo
    } else {
        PadKind::Generic
    }
}

/// Default action of a button; L3 and R3 have none.
pub fn nav_for(btn: Btn, kind: PadKind, nintendo_confirm_east: bool) -> Option<Nav> {
    let swap = kind == PadKind::Nintendo && nintendo_confirm_east;
    Some(match btn {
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
        Btn::L3 | Btn::R3 => return None,
    })
}
```

- [ ] **Step 3: Tests de `map.rs`**

Dans le module de tests de `map.rs`, remplacer `nintendo_swaps_confirm_and_back` par :

```rust
    #[test]
    fn nintendo_swaps_confirm_and_back() {
        let n = |b, k, e| nav_for(b, k, e).unwrap();
        assert_eq!(n(Btn::South, PadKind::Xbox, true), Nav::Accept);
        assert_eq!(n(Btn::East, PadKind::Xbox, true), Nav::Back);
        assert_eq!(n(Btn::East, PadKind::Nintendo, true), Nav::Accept);
        assert_eq!(n(Btn::South, PadKind::Nintendo, true), Nav::Back);
        assert_eq!(n(Btn::South, PadKind::Nintendo, false), Nav::Accept);
        assert_eq!(n(Btn::North, PadKind::Nintendo, true), Nav::Favorite);
        assert_eq!(n(Btn::West, PadKind::PlayStation, true), Nav::Sound);
        assert_eq!(n(Btn::Lb, PadKind::Xbox, true), Nav::TabPrev);
        assert_eq!(n(Btn::Rt, PadKind::Xbox, true), Nav::PageNext);
        assert_eq!(n(Btn::Start, PadKind::Xbox, true), Nav::Menu);
        assert_eq!(n(Btn::Up, PadKind::Xbox, true), Nav::Up);
        assert_eq!(nav_for(Btn::L3, PadKind::Xbox, true), None);
    }

    #[test]
    fn names_round_trip() {
        for b in Btn::ALL {
            assert_eq!(Btn::parse(b.as_str()), Some(b));
            assert_eq!(serde_json::to_string(&b).unwrap(), format!("\"{}\"", b.as_str()));
        }
        for n in Nav::ALL {
            assert_eq!(Nav::parse(n.as_str()), Some(n));
            assert_eq!(serde_json::to_string(&n).unwrap(), format!("\"{}\"", n.as_str()));
        }
        for k in PadKind::ALL {
            assert_eq!(PadKind::parse(k.as_str()), Some(k));
            assert_eq!(serde_json::to_string(&k).unwrap(), format!("\"{}\"", k.as_str()));
        }
        assert_eq!(Btn::parse("x"), None);
        assert_eq!(Btn::Left.direction(), Some(Nav::Left));
        assert_eq!(Btn::Start.direction(), None);
    }
```

- [ ] **Step 4: Écrire les tests des profils (ils échouent)**

Créer `crates/gu-input/src/profile.rs` avec seulement le module de tests :

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn stored(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
        pairs.iter().map(|(b, n)| (b.to_string(), n.to_string())).collect()
    }

    #[test]
    fn defaults_follow_positions_and_the_nintendo_swap() {
        let x = Profile::default_for(PadKind::Xbox, true);
        assert_eq!(x.nav(Btn::South), Some(Nav::Accept));
        assert_eq!(x.nav(Btn::Start), Some(Nav::Menu));
        assert_eq!(x.nav(Btn::L3), None);
        let n = Profile::default_for(PadKind::Nintendo, true);
        assert_eq!(n.button_for(Nav::Accept), Some(Btn::East));
        assert_eq!(n.button_for(Nav::Back), Some(Btn::South));
    }

    #[test]
    fn assigning_swaps_with_the_previous_button() {
        let mut p = Profile::default_for(PadKind::Xbox, true);
        p.assign(Btn::West, Nav::Favorite);
        assert_eq!(p.nav(Btn::West), Some(Nav::Favorite));
        assert_eq!(p.nav(Btn::North), Some(Nav::Sound), "Y took X's old action");
        p.assign(Btn::L3, Nav::Accept);
        assert_eq!(p.nav(Btn::L3), Some(Nav::Accept));
        assert_eq!(p.nav(Btn::South), None, "L3 had nothing to give back");
        p.assign(Btn::L3, Nav::Accept);
        assert_eq!(p.nav(Btn::L3), Some(Nav::Accept), "same button: nothing changes");
        assert!(Profile::check(&p.to_stored()).is_ok());
    }

    #[test]
    fn stored_profiles_are_checked() {
        let ok = stored(&[("south", "accept"), ("east", "back"), ("north", "favorite")]);
        assert!(Profile::check(&ok).is_ok());
        let p = Profile::from_stored(PadKind::Xbox, true, Some(&ok));
        assert_eq!(p.nav(Btn::West), None, "a stored profile replaces the default");
        assert_eq!(p.actions()["favorite"], "north");
        assert_eq!(Profile::check(&stored(&[("south", "accept")])), Err("accept_back"));
        assert_eq!(
            Profile::check(&stored(&[("south", "accept"), ("east", "back"), ("up", "menu")])),
            Err("button")
        );
        assert_eq!(
            Profile::check(&stored(&[("south", "accept"), ("east", "back"), ("west", "up")])),
            Err("action")
        );
        assert_eq!(
            Profile::check(&stored(&[("south", "accept"), ("east", "back"), ("west", "accept")])),
            Err("twice")
        );
        let broken = stored(&[("south", "accept")]);
        assert_eq!(
            Profile::from_stored(PadKind::Xbox, true, Some(&broken)),
            Profile::default_for(PadKind::Xbox, true),
            "an invalid profile falls back to the default"
        );
    }

    #[test]
    fn config_has_every_kind_and_the_exit_buttons() {
        let mut profiles = BTreeMap::new();
        profiles.insert(
            "xbox".to_string(),
            stored(&[("north", "accept"), ("east", "back")]),
        );
        let c = InputConfig::new(true, &profiles, &["lb".into(), "rb".into()]);
        assert_eq!(c.profile(PadKind::Xbox).nav(Btn::North), Some(Nav::Accept));
        assert_eq!(c.profile(PadKind::Nintendo).nav(Btn::East), Some(Nav::Accept));
        assert_eq!(c.exit, [Btn::Lb, Btn::Rb]);
        let d = InputConfig::default();
        assert_eq!(d.exit, [Btn::Select, Btn::Start]);
        assert_eq!(check_exit_buttons(&["select".into(), "start".into()]), Ok([Btn::Select, Btn::Start]));
        assert_eq!(check_exit_buttons(&["select".into(), "select".into()]), Err("same"));
        assert_eq!(check_exit_buttons(&["select".into()]), Err("two"));
        assert_eq!(check_exit_buttons(&["up".into(), "start".into()]), Err("button"));
    }
}
```

Dans `crates/gu-input/src/lib.rs` :

```rust
//! Gamepads read by the core: navigation commands with repeat, pad kind for glyphs,
//! remappable profiles and a capture mode for the settings.

pub mod combo;
pub mod map;
pub mod profile;
pub mod repeat;
pub mod solo;
pub mod thread;

pub use combo::ExitCombo;
pub use map::{nav_for, pad_kind, Btn, Nav, PadKind};
pub use profile::{check_exit_buttons, InputConfig, Profile, REMAP_ACTIONS, REMAP_BUTTONS};
pub use repeat::Repeater;
pub use solo::SoloButtons;
pub use thread::{spawn, InputEvent};
```

Dans `crates/gu-input/src/thread.rs`, remplacer `.map(|(_, btn)| nav_for(*btn, kind, nintendo_confirm_east))` par `.filter_map(|(_, btn)| nav_for(*btn, kind, nintendo_confirm_east))` (le fil est réécrit à la tâche 2).

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-input`
Expected: FAIL à la compilation (`Profile`, `InputConfig`, `check_exit_buttons` n'existent pas).

- [ ] **Step 5: Implémenter les profils**

Au-dessus du module de tests de `crates/gu-input/src/profile.rs` :

```rust
//! Gamepad profiles (spec §10.4): which action each button does, per kind of pad.
//! The cross and the left stick always navigate; every other button can be remapped.

use crate::{nav_for, Btn, Nav, PadKind};
use std::collections::{BTreeMap, HashMap};

pub const REMAP_BUTTONS: [Btn; 12] = [
    Btn::South,
    Btn::East,
    Btn::West,
    Btn::North,
    Btn::Lb,
    Btn::Rb,
    Btn::Lt,
    Btn::Rt,
    Btn::Start,
    Btn::Select,
    Btn::L3,
    Btn::R3,
];

pub const REMAP_ACTIONS: [Nav; 10] = [
    Nav::Accept,
    Nav::Back,
    Nav::Favorite,
    Nav::Sound,
    Nav::TabPrev,
    Nav::TabNext,
    Nav::PagePrev,
    Nav::PageNext,
    Nav::Menu,
    Nav::Select,
];

/// Button → action; a button without an entry does nothing, an action has one button at most.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    map: HashMap<Btn, Nav>,
}

impl Profile {
    pub fn default_for(kind: PadKind, confirm_east: bool) -> Self {
        let map = REMAP_BUTTONS
            .iter()
            .filter_map(|&b| nav_for(b, kind, confirm_east).map(|n| (b, n)))
            .collect();
        Self { map }
    }

    /// The stored profile (`button → action` names) when it is valid, else the default.
    pub fn from_stored(
        kind: PadKind,
        confirm_east: bool,
        stored: Option<&BTreeMap<String, String>>,
    ) -> Self {
        match stored {
            Some(m) if Self::check(m).is_ok() => Self {
                map: m
                    .iter()
                    .filter_map(|(b, n)| Some((Btn::parse(b)?, Nav::parse(n)?)))
                    .collect(),
            },
            _ => Self::default_for(kind, confirm_east),
        }
    }

    /// Refusals: `button` (unknown or not remappable), `action` (same), `twice` (an action on
    /// two buttons), `accept_back` (Accept or Back missing).
    pub fn check(m: &BTreeMap<String, String>) -> Result<(), &'static str> {
        let mut seen: Vec<Nav> = Vec::new();
        for (b, n) in m {
            Btn::parse(b)
                .filter(|b| REMAP_BUTTONS.contains(b))
                .ok_or("button")?;
            let n = Nav::parse(n)
                .filter(|n| REMAP_ACTIONS.contains(n))
                .ok_or("action")?;
            if seen.contains(&n) {
                return Err("twice");
            }
            seen.push(n);
        }
        if !seen.contains(&Nav::Accept) || !seen.contains(&Nav::Back) {
            return Err("accept_back");
        }
        Ok(())
    }

    pub fn nav(&self, b: Btn) -> Option<Nav> {
        self.map.get(&b).copied()
    }

    pub fn button_for(&self, n: Nav) -> Option<Btn> {
        self.map.iter().find(|(_, v)| **v == n).map(|(b, _)| *b)
    }

    /// `btn` now does `action`; the button that did it takes `btn`'s old action.
    pub fn assign(&mut self, btn: Btn, action: Nav) {
        let old = self.nav(btn);
        if let Some(prev) = self.button_for(action).filter(|p| *p != btn) {
            match old {
                Some(o) => {
                    self.map.insert(prev, o);
                }
                None => {
                    self.map.remove(&prev);
                }
            }
        }
        self.map.insert(btn, action);
    }

    /// `button → action`, as stored in `settings.json`.
    pub fn to_stored(&self) -> BTreeMap<String, String> {
        self.map
            .iter()
            .map(|(b, n)| (b.as_str().to_string(), n.as_str().to_string()))
            .collect()
    }

    /// `action → button`, for the glyphs of the interface.
    pub fn actions(&self) -> BTreeMap<String, String> {
        self.map
            .iter()
            .map(|(b, n)| (n.as_str().to_string(), b.as_str().to_string()))
            .collect()
    }
}

/// Two distinct remappable buttons: the exit combo (spec §6.2).
pub fn check_exit_buttons(b: &[String]) -> Result<[Btn; 2], &'static str> {
    let [a, c] = b else {
        return Err("two");
    };
    let parse = |s: &String| {
        Btn::parse(s)
            .filter(|x| REMAP_BUTTONS.contains(x))
            .ok_or("button")
    };
    let (a, c) = (parse(a)?, parse(c)?);
    if a == c {
        return Err("same");
    }
    Ok([a, c])
}

/// Everything the gamepad thread needs; changed while it runs.
#[derive(Debug, Clone, PartialEq)]
pub struct InputConfig {
    pub confirm_east: bool,
    profiles: HashMap<PadKind, Profile>,
    pub exit: [Btn; 2],
}

impl Default for InputConfig {
    fn default() -> Self {
        Self::new(true, &BTreeMap::new(), &["select".into(), "start".into()])
    }
}

impl InputConfig {
    pub fn new(
        confirm_east: bool,
        stored: &BTreeMap<String, BTreeMap<String, String>>,
        exit: &[String],
    ) -> Self {
        let profiles = PadKind::ALL
            .iter()
            .map(|&k| {
                (
                    k,
                    Profile::from_stored(k, confirm_east, stored.get(k.as_str())),
                )
            })
            .collect();
        Self {
            confirm_east,
            profiles,
            exit: check_exit_buttons(exit).unwrap_or([Btn::Select, Btn::Start]),
        }
    }

    pub fn profile(&self, kind: PadKind) -> &Profile {
        &self.profiles[&kind]
    }
}

```

- [ ] **Step 6: Lancer les tests**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-input`
Expected: PASS (dont `names_round_trip`, `assigning_swaps_with_the_previous_button`, `config_has_every_kind_and_the_exit_buttons`). `ui/src/lib/bindings/Btn.ts` apparaît.

- [ ] **Step 7: Commit**

```bash
export PATH="$HOME/.cargo/bin:$PATH"; cargo fmt --all && cargo clippy -p gu-input --all-targets -- -D warnings
git add crates/gu-input ui/src/lib/bindings
git commit -m "feat(input): remappable gamepad profiles, button names, exit combo buttons"
```

---

### Task 2: Fil des manettes reconfigurable, mode capture

**Files:**
- Modify: `crates/gu-input/src/thread.rs`
- Modify: `crates/gu-input/src/lib.rs`
- Modify: `src-tauri/src/input.rs` (appel de `spawn` seulement ; terminé à la tâche 9)

- [ ] **Step 1: Écrire le test de `frame` (il échoue)**

À la fin de `crates/gu-input/src/thread.rs` :

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::Profile;

    #[test]
    fn a_frame_maps_buttons_through_the_profile() {
        let mut p = Profile::default_for(PadKind::Xbox, true);
        let f = frame(&[Btn::South, Btn::Up], &[Nav::Up, Nav::Right], &p);
        assert_eq!(f.navs, vec![Nav::Accept, Nav::Up, Nav::Right]);
        assert!(!f.select && !f.menu);
        let f = frame(&[Btn::Start], &[], &p);
        assert!(f.menu && f.navs.is_empty(), "Menu waits for the release");
        p.assign(Btn::R3, Nav::Select);
        let f = frame(&[Btn::R3, Btn::Select], &[], &p);
        assert!(f.select, "R3 now does Surprise me");
        assert!(f.navs.is_empty(), "Select lost its action to R3");
    }
}
```

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-input frame`
Expected: FAIL à la compilation (`frame` n'existe pas).

- [ ] **Step 2: Réécrire le fil**

Remplacer tout le contenu de `crates/gu-input/src/thread.rs` au-dessus du module de tests par :

```rust
//! The gamepad thread: polls gilrs at 60 Hz and reports commands. Its configuration (profiles,
//! exit buttons) changes while it runs; in capture mode it reports raw buttons instead.

use crate::{pad_kind, Btn, ExitCombo, InputConfig, Nav, PadKind, Profile, Repeater, SoloButtons, REMAP_BUTTONS};
use gilrs::{Axis, Button, EventType, Gilrs};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, PartialEq)]
pub enum InputEvent {
    Nav(Nav),
    PadChanged {
        kind: PadKind,
        name: String,
        connected: bool,
    },
    /// The exit buttons pressed together twice: leave the running game. Sent whatever window
    /// has the focus.
    ExitCombo,
    /// Capture mode: a remappable button was pressed.
    Button { btn: Btn, kind: PadKind },
}

const BUTTONS: [(Button, Btn); 16] = [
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
    (Button::LeftThumb, Btn::L3),
    (Button::RightThumb, Btn::R3),
];

const STICK: f32 = 0.6;

/// Changes the running thread.
#[derive(Debug, Clone)]
pub struct InputHandle {
    config: Arc<RwLock<InputConfig>>,
    capture: Arc<AtomicBool>,
}

impl InputHandle {
    pub fn set_config(&self, c: InputConfig) {
        *self.config.write().unwrap_or_else(|e| e.into_inner()) = c;
    }

    /// While on: no navigation, every remappable button pressed is reported as `Button`.
    pub fn set_capture(&self, on: bool) {
        self.capture.store(on, Ordering::SeqCst);
    }
}

/// What one pad means this frame.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Frame {
    pub navs: Vec<Nav>,
    /// A button of Surprise me / of Menu is held (they act on release, alone).
    pub select: bool,
    pub menu: bool,
}

pub(crate) fn frame(held: &[Btn], stick: &[Nav], profile: &Profile) -> Frame {
    let mut f = Frame::default();
    for &b in held {
        match b.direction().or_else(|| profile.nav(b)) {
            Some(Nav::Select) => f.select = true,
            Some(Nav::Menu) => f.menu = true,
            Some(n) if !f.navs.contains(&n) => f.navs.push(n),
            _ => {}
        }
    }
    for &n in stick {
        if !f.navs.contains(&n) {
            f.navs.push(n);
        }
    }
    f
}

/// Starts the thread. Without gamepad support (gilrs fails to start), the thread ends at once
/// and the handle changes nothing.
pub fn spawn(
    config: InputConfig,
    on_event: impl Fn(InputEvent) + Send + 'static,
) -> std::io::Result<InputHandle> {
    let handle = InputHandle {
        config: Arc::new(RwLock::new(config)),
        capture: Arc::new(AtomicBool::new(false)),
    };
    let h = handle.clone();
    std::thread::Builder::new()
        .name("gamepads".into())
        .spawn(move || run(h, on_event))?;
    Ok(handle)
}

fn run(h: InputHandle, on_event: impl Fn(InputEvent)) {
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
    let mut combos: HashMap<usize, ExitCombo> = HashMap::new();
    let mut solos: HashMap<usize, SoloButtons> = HashMap::new();
    let mut before: HashMap<usize, Vec<Btn>> = HashMap::new();
    loop {
        while let Some(ev) = gilrs.next_event() {
            let connected = match ev.event {
                EventType::Connected => true,
                EventType::Disconnected => false,
                _ => continue,
            };
            let id = usize::from(ev.id);
            if !connected {
                repeater.forget(id);
                combos.remove(&id);
                solos.remove(&id);
                before.remove(&id);
            }
            let gp = gilrs.gamepad(ev.id);
            on_event(InputEvent::PadChanged {
                kind: pad_kind(gp.vendor_id(), gp.name()),
                name: gp.name().to_string(),
                connected,
            });
        }
        let cfg = h.config.read().unwrap_or_else(|e| e.into_inner()).clone();
        let capture = h.capture.load(Ordering::SeqCst);
        let now = Instant::now();
        for (gid, gp) in gilrs.gamepads() {
            let id = usize::from(gid);
            let kind = pad_kind(gp.vendor_id(), gp.name());
            let held: Vec<Btn> = BUTTONS
                .iter()
                .filter(|(b, _)| gp.is_pressed(*b))
                .map(|(_, b)| *b)
                .collect();
            let prev = before.insert(id, held.clone()).unwrap_or_default();
            let shoulder = held
                .iter()
                .any(|b| matches!(b, Btn::Lb | Btn::Rb) && !cfg.exit.contains(b));
            let combo = combos.entry(id).or_default();
            if combo.update(
                held.contains(&cfg.exit[0]),
                held.contains(&cfg.exit[1]),
                shoulder,
                now,
            ) {
                on_event(InputEvent::ExitCombo);
            }
            if capture {
                for &btn in held
                    .iter()
                    .filter(|b| !prev.contains(b) && REMAP_BUTTONS.contains(b))
                {
                    on_event(InputEvent::Button { btn, kind });
                }
                let _ = repeater.update(id, &[], now);
                solos.remove(&id);
                continue;
            }
            let x = gp.value(Axis::LeftStickX);
            let y = gp.value(Axis::LeftStickY);
            let stick: Vec<Nav> = [
                (x < -STICK, Nav::Left),
                (x > STICK, Nav::Right),
                (y > STICK, Nav::Up),
                (y < -STICK, Nav::Down),
            ]
            .into_iter()
            .filter(|(on, _)| *on)
            .map(|(_, n)| n)
            .collect();
            let f = frame(&held, &stick, cfg.profile(kind));
            let solo = solos.entry(id).or_default();
            if let Some(nav) = solo.update(f.select, f.menu, !f.navs.is_empty()) {
                on_event(InputEvent::Nav(nav));
            }
            for nav in repeater.update(id, &f.navs, now) {
                on_event(InputEvent::Nav(nav));
            }
        }
        std::thread::sleep(Duration::from_millis(16));
    }
}
```

Dans `crates/gu-input/src/lib.rs`, remplacer la dernière ligne par `pub use thread::{spawn, InputEvent, InputHandle};`.

- [ ] **Step 3: Adapter l'appel dans l'application**

Dans `src-tauri/src/input.rs`, remplacer `let confirm_east = app.state::<AppState>().ui_settings().nintendo_confirm_east;` par :

```rust
    let confirm_east = app.state::<AppState>().ui_settings().nintendo_confirm_east;
    let config = gu_input::InputConfig::new(
        confirm_east,
        &Default::default(),
        &["select".into(), "start".into()],
    );
```

et `gu_input::spawn(confirm_east, move |ev| match ev {` par `gu_input::spawn(config, move |ev| match ev {`, puis ajouter avant l'accolade fermante du `match` :

```rust
        InputEvent::Button { .. } => {}
```

(la configuration réelle et la capture sont branchées à la tâche 9).

- [ ] **Step 4: Lancer les tests**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-input && cargo build -p gameunite`
Expected: PASS ; l'application compile.

- [ ] **Step 5: Commit**

```bash
export PATH="$HOME/.cargo/bin:$PATH"; cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings
git add crates/gu-input src-tauri/src/input.rs
git commit -m "feat(input): live configuration, remapped Menu and Select, configurable exit combo, capture mode"
```

---

### Task 3: Modèle complet de `settings.json`

**Files:**
- Modify: `crates/gu-app/Cargo.toml`
- Modify: `crates/gu-app/src/settings.rs`

- [ ] **Step 1: Dépendances**

Dans `crates/gu-app/Cargo.toml`, ajouter `gu-input.workspace = true` à `[dependencies]` (après `gu-events`) et, après `[dependencies]` :

```toml
[target.'cfg(windows)'.dependencies]
winreg.workspace = true
```

- [ ] **Step 2: Écrire les tests (ils échouent)**

Dans le module de tests de `crates/gu-app/src/settings.rs`, ajouter :

```rust
    #[test]
    fn milestone_5_defaults() {
        let s: Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(s.display.theme, "salon");
        assert_eq!(s.display.density, Density::Auto);
        assert_eq!((s.display.text_scale, s.display.overscan), (100, 0));
        assert!(s.interface.previews && !s.interface.start_fullscreen && !s.interface.start_with_windows);
        assert_eq!(s.interface.preview_delay_ms, 1300);
        assert_eq!(s.interface.preview_sound, PreviewSound::Auto);
        assert_eq!(s.input.glyphs, GlyphStyle::Auto);
        assert_eq!(s.input.exit_buttons, vec!["select", "start"]);
        assert!(s.input.profiles.is_empty() && s.input.keyboard.is_empty());
        assert!(s.library.hidden_systems.is_empty() && s.library.system_order.is_empty());
        assert!(!s.updates.enabled && s.updates.endpoint.is_empty());
        assert_eq!(validate(&s), Ok(()));
    }

    #[test]
    fn validation_refuses_out_of_range_values() {
        let ok = Settings::default();
        let bad = |f: &dyn Fn(&mut Settings), what: &str| {
            let mut s = ok.clone();
            f(&mut s);
            assert_eq!(validate(&s), Err(format!("setting_invalid:{what}")));
        };
        bad(&|s| s.language = Some("de".into()), "language");
        bad(&|s| s.launch.kill_after_s = 0, "launch.killAfterS");
        bad(&|s| s.display.overscan = 6, "display.overscan");
        bad(&|s| s.display.text_scale = 200, "display.textScale");
        bad(&|s| s.display.theme = "../x".into(), "display.theme");
        bad(&|s| s.screensaver.source = "collection:".into(), "screensaver.source");
        bad(&|s| s.input.exit_buttons = vec!["start".into()], "input.exitButtons");
        bad(
            &|s| {
                s.input
                    .profiles
                    .insert("xbox".into(), [("south".to_string(), "accept".to_string())].into());
            },
            "input.profiles",
        );
        bad(
            &|s| {
                s.input.keyboard.insert("jump".into(), vec!["j".into()]);
            },
            "input.keyboard",
        );
        bad(&|s| s.updates.endpoint = "http://x".into(), "updates.endpoint");
    }

    #[test]
    fn input_config_follows_the_settings() {
        let mut s = Settings::default();
        s.input.exit_buttons = vec!["lb".into(), "rb".into()];
        s.input.nintendo_confirm_east = false;
        let c = input_config(&s);
        assert_eq!(c.exit, [gu_input::Btn::Lb, gu_input::Btn::Rb]);
        assert_eq!(
            c.profile(gu_input::PadKind::Nintendo).nav(gu_input::Btn::South),
            Some(gu_input::Nav::Accept)
        );
    }

    #[test]
    fn theme_ids() {
        assert!(valid_theme_id("salon") && valid_theme_id("mon-theme-2"));
        assert!(!valid_theme_id("") && !valid_theme_id("Salon") && !valid_theme_id("a.b"));
        assert!(!valid_theme_id(&"x".repeat(41)));
    }
```

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-app settings`
Expected: FAIL à la compilation.

- [ ] **Step 3: Étendre le modèle**

Dans `crates/gu-app/src/settings.rs` :

1. En-tête : remplacer `//! \`settings.json\` (milestone 1a subset).` par `//! \`settings.json\`: every setting of GameUnite (spec §11), exported to TypeScript.` et ajouter `use ts_rs::TS;` aux `use`.

2. Sur **chaque** struct et enum du fichier (`Settings`, `LibrarySettings`, `EsdeCompat`, `InputSettings`, `PcGamesSettings`, `LaunchSettings`, `EventSettings`, `UiMode`, `InterfaceSettings`, `KidSettings`, `ScreensaverKind`, `ScreensaverSettings`), ajouter `TS` à la liste `derive` et la ligne `#[ts(export)]` sous les attributs `serde`.

3. Dans `Settings`, annoter les trois chemins et ajouter les nouvelles rubriques :

```rust
pub struct Settings {
    #[ts(type = "string | null")]
    pub esde_data_dir: Option<PathBuf>,
    #[ts(type = "string | null")]
    pub esde_install_dir: Option<PathBuf>,
    #[ts(type = "string | null")]
    pub rom_dir: Option<PathBuf>,
    pub pc_games: PcGamesSettings,
    /// `fr` or `en`; `None` follows the system language.
    pub language: Option<String>,
    pub input: InputSettings,
    pub library: LibrarySettings,
    pub esde: EsdeCompat,
    pub launch: LaunchSettings,
    pub events: EventSettings,
    pub interface: InterfaceSettings,
    pub kid: KidSettings,
    pub screensaver: ScreensaverSettings,
    pub display: DisplaySettings,
    pub updates: UpdateSettings,
}
```

4. Dans `LaunchSettings`, ajouter `#[ts(type = "number")]` au-dessus de `kill_after_s` et de `pc_kill_after_s` ; dans `EventSettings`, au-dessus de `timeout_s` (ts-rs écrit `bigint` pour un `u64` sinon).

5. Remplacer `LibrarySettings` et son `Default` par :

```rust
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(default, rename_all = "camelCase")]
#[ts(export)]
pub struct LibrarySettings {
    /// A game missing from its folder is deleted, with its data, after this many days.
    pub purge_missing_after_days: u32,
    /// Consoles not shown, games included.
    pub hidden_systems: Vec<String>,
    /// Consoles shown first, in this order; the others follow in ES-DE's order.
    pub system_order: Vec<String>,
}

impl Default for LibrarySettings {
    fn default() -> Self {
        Self {
            purge_missing_after_days: 30,
            hidden_systems: Vec::new(),
            system_order: Vec::new(),
        }
    }
}
```

6. Remplacer `InputSettings` et son `Default` par :

```rust
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum GlyphStyle {
    /// From the gamepad plugged in.
    #[default]
    Auto,
    Xbox,
    Playstation,
    Nintendo,
    Generic,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(default, rename_all = "camelCase")]
#[ts(export)]
pub struct InputSettings {
    /// Nintendo pads: the right button (A) confirms and the bottom one (B) goes back.
    pub nintendo_confirm_east: bool,
    pub glyphs: GlyphStyle,
    /// Pad kind (`xbox`…) → whole profile `button → action`; absent: the default.
    pub profiles: BTreeMap<String, BTreeMap<String, String>>,
    /// Action → keys (`Enter`, `Shift+Tab`, `f`…); absent: the default keys.
    pub keyboard: BTreeMap<String, Vec<String>>,
    /// Pressed together twice within 3 s: leave the game.
    pub exit_buttons: Vec<String>,
}

impl Default for InputSettings {
    fn default() -> Self {
        Self {
            nintendo_confirm_east: true,
            glyphs: GlyphStyle::Auto,
            profiles: BTreeMap::new(),
            keyboard: BTreeMap::new(),
            exit_buttons: vec!["select".into(), "start".into()],
        }
    }
}
```

7. Remplacer `InterfaceSettings` (qui dérivait `Default`) par :

```rust
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum PreviewSound {
    /// Muted until the first action (WebView rule), then on.
    #[default]
    Auto,
    Always,
    Never,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(default, rename_all = "camelCase")]
#[ts(export)]
pub struct InterfaceSettings {
    pub mode: UiMode,
    /// Four of `up`, `down`, `left`, `right`, `accept`, `favorite`, `sound`, `tab_prev`, `tab_next`.
    pub code: Vec<String>,
    pub start_fullscreen: bool,
    pub start_with_windows: bool,
    /// Preview videos on the home and the game page.
    pub previews: bool,
    pub preview_delay_ms: u32,
    pub preview_sound: PreviewSound,
}

impl Default for InterfaceSettings {
    fn default() -> Self {
        Self {
            mode: UiMode::Full,
            code: Vec::new(),
            start_fullscreen: false,
            start_with_windows: false,
            previews: true,
            preview_delay_ms: 1300,
            preview_sound: PreviewSound::Auto,
        }
    }
}
```

8. Après `ScreensaverSettings` et son `Default`, ajouter :

```rust
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum Density {
    /// Compact under 820 px of height, normal otherwise.
    #[default]
    Auto,
    Compact,
    Normal,
    Large,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(default, rename_all = "camelCase")]
#[ts(export)]
pub struct DisplaySettings {
    /// `salon` or a folder of `<configuration>\themes\`.
    pub theme: String,
    pub density: Density,
    /// Percent, 80 to 140.
    pub text_scale: u32,
    /// Safe margins for TVs that crop the picture, percent, 0 to 5.
    pub overscan: u32,
}

impl Default for DisplaySettings {
    fn default() -> Self {
        Self {
            theme: "salon".into(),
            density: Density::Auto,
            text_scale: 100,
            overscan: 0,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(default, rename_all = "camelCase")]
#[ts(export)]
pub struct UpdateSettings {
    /// Off while the repository is private (spec §13).
    pub enabled: bool,
    /// `https://…/latest.json` of the updater; empty: none.
    pub endpoint: String,
}

/// Actions of the remappable keyboard (`input.keyboard`).
pub const KEY_ACTIONS: [&str; 11] = [
    "accept",
    "back",
    "favorite",
    "sound",
    "tab_prev",
    "tab_next",
    "page_prev",
    "page_next",
    "menu",
    "select",
    "fullscreen",
];

/// A theme folder name: 1 to 40 of `a-z`, `0-9`, `-`.
pub fn valid_theme_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 40
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// Values out of range: `setting_invalid:<path>` with the path of `settings.json`.
pub fn validate(s: &Settings) -> Result<(), String> {
    let bad = |what: &str| Err(format!("setting_invalid:{what}"));
    if s.language.as_deref().is_some_and(|l| l != "fr" && l != "en") {
        return bad("language");
    }
    if !(1..=120).contains(&s.launch.kill_after_s) {
        return bad("launch.killAfterS");
    }
    if !(1..=300).contains(&s.launch.pc_kill_after_s) {
        return bad("launch.pcKillAfterS");
    }
    if !(1..=600).contains(&s.events.timeout_s) {
        return bad("events.timeoutS");
    }
    if !(1..=3650).contains(&s.library.purge_missing_after_days) {
        return bad("library.purgeMissingAfterDays");
    }
    if s.screensaver.delay_min > 240 {
        return bad("screensaver.delayMin");
    }
    let src = s.screensaver.source.as_str();
    if !(src == "all"
        || src == "favorites"
        || src
            .strip_prefix("collection:")
            .is_some_and(|n| !n.trim().is_empty()))
    {
        return bad("screensaver.source");
    }
    if s.kid.max_age.is_some_and(|a| a > 18) {
        return bad("kid.maxAge");
    }
    if s.interface.preview_delay_ms > 10_000 {
        return bad("interface.previewDelayMs");
    }
    if !valid_theme_id(&s.display.theme) {
        return bad("display.theme");
    }
    if !(80..=140).contains(&s.display.text_scale) {
        return bad("display.textScale");
    }
    if s.display.overscan > 5 {
        return bad("display.overscan");
    }
    if gu_input::check_exit_buttons(&s.input.exit_buttons).is_err() {
        return bad("input.exitButtons");
    }
    if s.input.profiles.iter().any(|(kind, p)| {
        gu_input::PadKind::parse(kind).is_none() || gu_input::Profile::check(p).is_err()
    }) {
        return bad("input.profiles");
    }
    let mut keys: Vec<&String> = Vec::new();
    for (action, list) in &s.input.keyboard {
        if !KEY_ACTIONS.contains(&action.as_str()) || list.iter().any(|k| k.is_empty() || keys.contains(&k)) {
            return bad("input.keyboard");
        }
        keys.extend(list);
    }
    if !s.updates.endpoint.is_empty() && !s.updates.endpoint.starts_with("https://") {
        return bad("updates.endpoint");
    }
    Ok(())
}

/// What the gamepad thread needs from the settings.
pub fn input_config(s: &Settings) -> gu_input::InputConfig {
    gu_input::InputConfig::new(
        s.input.nintendo_confirm_east,
        &s.input.profiles,
        &s.input.exit_buttons,
    )
}
```

- [ ] **Step 4: Lancer les tests**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-app`
Expected: PASS (les tests existants de `settings.rs` aussi). Les fichiers `Settings.ts`, `DisplaySettings.ts`, `Density.ts`… apparaissent dans `ui/src/lib/bindings/` ; vérifier que `Settings.ts` donne `killAfterS: number` et `esdeDataDir: string | null`.

- [ ] **Step 5: Commit**

```bash
export PATH="$HOME/.cargo/bin:$PATH"; cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings
git add crates/gu-app ui/src/lib/bindings Cargo.lock
git commit -m "feat(app): full settings model exported to TypeScript, display, previews, input and update settings, validation"
```

---

### Task 4: Modifier un réglage par son chemin

**Files:**
- Create: `crates/gu-app/src/settings_edit.rs`
- Modify: `crates/gu-app/src/lib.rs`

- [ ] **Step 1: Écrire les tests (ils échouent)**

Créer `crates/gu-app/src/settings_edit.rs` avec seulement :

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::UiMode;
    use serde_json::json;

    #[test]
    fn sets_a_value_by_path_with_its_effects() {
        let cur = Settings::default();
        let (s, fx) = apply_setting(&cur, "launch.killAfterS", json!(10)).unwrap();
        assert_eq!(s.launch.kill_after_s, 10);
        assert!(fx.is_empty());
        let (s, fx) = apply_setting(&cur, "input.exitButtons", json!(["lb", "rb"])).unwrap();
        assert_eq!(s.input.exit_buttons, vec!["lb", "rb"]);
        assert_eq!(fx, vec![Effect::Input]);
        let (_, fx) = apply_setting(&cur, "library.hiddenSystems", json!(["nes"])).unwrap();
        assert_eq!(fx, vec![Effect::Reimport]);
        let (_, fx) = apply_setting(&cur, "pcGames.steam", json!(false)).unwrap();
        assert_eq!(fx, vec![Effect::Reimport]);
        let (s, fx) = apply_setting(&cur, "romDir", json!("D:\\Games\\roms")).unwrap();
        assert_eq!(s.rom_dir.unwrap().to_string_lossy(), "D:\\Games\\roms");
        assert_eq!(fx, vec![Effect::Reimport]);
        let (_, fx) = apply_setting(&cur, "interface.startWithWindows", json!(true)).unwrap();
        assert_eq!(fx, vec![Effect::Autostart]);
        let (_, fx) = apply_setting(&cur, "kid.maxAge", json!(7)).unwrap();
        assert_eq!(fx, vec![Effect::Restriction]);
        let (s, _) = apply_setting(&cur, "language", json!(null)).unwrap();
        assert_eq!(s.language, None);
    }

    #[test]
    fn refuses_unknown_paths_wrong_types_and_locked_settings() {
        let cur = Settings::default();
        let e = |p: &str, v| apply_setting(&cur, p, v).unwrap_err();
        assert_eq!(e("launch.nope", json!(1)), "setting_unknown");
        assert_eq!(e("launch..killAfterS", json!(1)), "setting_unknown");
        assert_eq!(e("launch.killAfterS.x", json!(1)), "setting_unknown");
        assert_eq!(e("launch.killAfterS", json!("six")), "setting_invalid:launch.killAfterS");
        assert_eq!(e("display.density", json!("huge")), "setting_invalid:display.density");
        assert_eq!(e("display.overscan", json!(9)), "setting_invalid:display.overscan");
        assert_eq!(e("interface.mode", json!("full")), "setting_locked");
        assert_eq!(e("interface.code", json!([])), "setting_locked");
    }

    #[test]
    fn reset_keeps_the_mode_and_its_code() {
        let mut cur = Settings::default();
        cur.interface.mode = UiMode::Kid;
        cur.interface.code = vec!["up".into(), "up".into(), "down".into(), "accept".into()];
        cur.launch.kill_after_s = 30;
        let s = reset(&cur);
        assert_eq!(s.launch.kill_after_s, 6);
        assert_eq!(s.interface.mode, UiMode::Kid);
        assert_eq!(s.interface.code, cur.interface.code);
    }
}
```

Dans `crates/gu-app/src/lib.rs`, ajouter `pub mod settings_edit;` (ordre alphabétique, après `pub mod settings;`).

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-app settings_edit`
Expected: FAIL à la compilation.

- [ ] **Step 2: Implémenter**

Au-dessus du module de tests :

```rust
//! One setting changed by its path in `settings.json` (`launch.killAfterS`): checked by the
//! Rust types and `validate`, with what the application must redo afterwards.

use crate::settings::{validate, Settings};
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    /// Gamepad profiles, exit buttons, Nintendo swap.
    Input,
    /// The `Run` value of "Start with Windows".
    Autostart,
    /// Sources or consoles changed: import again.
    Reimport,
    /// Kid mode rules.
    Restriction,
}

/// Changed only through the code dialogs (spec §8).
const LOCKED: [&str; 2] = ["interface.mode", "interface.code"];

/// Path (or prefix ending with `.`) → effect.
const EFFECTS: [(&str, Effect); 9] = [
    ("input.", Effect::Input),
    ("interface.startWithWindows", Effect::Autostart),
    ("library.hiddenSystems", Effect::Reimport),
    ("library.systemOrder", Effect::Reimport),
    ("pcGames.", Effect::Reimport),
    ("romDir", Effect::Reimport),
    ("esdeDataDir", Effect::Reimport),
    ("esdeInstallDir", Effect::Reimport),
    ("kid.", Effect::Restriction),
];

fn under(path: &str, p: &str) -> bool {
    if p.ends_with('.') {
        path.starts_with(p)
    } else {
        path == p || path.starts_with(&format!("{p}."))
    }
}

pub fn effects(path: &str) -> Vec<Effect> {
    EFFECTS
        .iter()
        .filter(|(p, _)| under(path, p))
        .map(|(_, e)| *e)
        .collect()
}

/// Replaces the value at `path` (keys separated by dots). Every key must already exist: a
/// table such as `input.keyboard` is replaced whole.
pub fn set_path(root: &mut Value, path: &str, value: Value) -> Result<(), &'static str> {
    let keys: Vec<&str> = path.split('.').collect();
    if keys.iter().any(|k| k.is_empty()) {
        return Err("setting_unknown");
    }
    let (last, parents) = keys.split_last().ok_or("setting_unknown")?;
    let mut cur = root;
    for k in parents {
        cur = cur.get_mut(*k).ok_or("setting_unknown")?;
    }
    let obj = cur.as_object_mut().ok_or("setting_unknown")?;
    if !obj.contains_key(*last) {
        return Err("setting_unknown");
    }
    obj.insert((*last).to_string(), value);
    Ok(())
}

/// The settings with one value changed, and what to redo. Refusals: `setting_locked`,
/// `setting_unknown`, `setting_invalid:<path>`.
pub fn apply_setting(
    cur: &Settings,
    path: &str,
    value: Value,
) -> Result<(Settings, Vec<Effect>), String> {
    if LOCKED.iter().any(|l| under(path, l)) {
        return Err("setting_locked".into());
    }
    let mut json = serde_json::to_value(cur).map_err(|e| e.to_string())?;
    set_path(&mut json, path, value).map_err(String::from)?;
    let next: Settings =
        serde_json::from_value(json).map_err(|_| format!("setting_invalid:{path}"))?;
    validate(&next)?;
    Ok((next, effects(path)))
}

/// Default settings, keeping the mode and its code (a reset never leaves Kiosk or Kid mode).
pub fn reset(cur: &Settings) -> Settings {
    let mut s = Settings::default();
    s.interface.mode = cur.interface.mode;
    s.interface.code = cur.interface.code.clone();
    s
}

```

- [ ] **Step 3: Lancer les tests**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-app settings_edit`
Expected: PASS.

- [ ] **Step 4: Commit**

```bash
export PATH="$HOME/.cargo/bin:$PATH"; cargo fmt --all && cargo clippy -p gu-app --all-targets -- -D warnings
git add crates/gu-app
git commit -m "feat(app): change one setting by its path, with type checks, bounds and effects; reset"
```

---

### Task 5: Démarrer avec Windows

**Files:**
- Create: `crates/gu-app/src/autostart.rs`
- Modify: `crates/gu-app/src/lib.rs`

- [ ] **Step 1: Écrire les tests (ils échouent)**

Créer `crates/gu-app/src/autostart.rs` avec seulement :

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::path::Path;

    #[derive(Default)]
    struct MemKey(RefCell<Option<String>>);

    impl RunKey for MemKey {
        fn get(&self) -> Option<String> {
            self.0.borrow().clone()
        }
        fn set(&self, command: &str) -> std::io::Result<()> {
            *self.0.borrow_mut() = Some(command.to_string());
            Ok(())
        }
        fn remove(&self) -> std::io::Result<()> {
            *self.0.borrow_mut() = None;
            Ok(())
        }
    }

    #[test]
    fn follows_the_setting_and_the_executable() {
        let key = MemKey::default();
        let exe = Path::new(r"C:\Apps\GameUnite\gameunite.exe");
        assert!(sync(&key, true, exe).unwrap());
        assert_eq!(key.get().as_deref(), Some(r#""C:\Apps\GameUnite\gameunite.exe""#));
        assert!(!sync(&key, true, exe).unwrap(), "already there");
        let moved = Path::new(r"D:\GameUnite\gameunite.exe");
        assert!(sync(&key, true, moved).unwrap(), "rewritten after a move");
        assert!(!sync(&key, false, exe).unwrap(), "another executable's entry is left alone");
        assert!(sync(&key, false, moved).unwrap());
        assert_eq!(key.get(), None);
        assert!(!sync(&key, false, moved).unwrap());
    }
}
```

Dans `crates/gu-app/src/lib.rs`, ajouter `pub mod autostart;` en tête de la liste des modules.

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-app autostart`
Expected: FAIL à la compilation.

- [ ] **Step 2: Implémenter**

Au-dessus du module de tests :

```rust
//! "Start with Windows" (spec §11): the value `GameUnite` of the user's `Run` key.

use std::path::Path;

pub const VALUE_NAME: &str = "GameUnite";

pub trait RunKey {
    fn get(&self) -> Option<String>;
    fn set(&self, command: &str) -> std::io::Result<()>;
    fn remove(&self) -> std::io::Result<()>;
}

pub fn command_line(exe: &Path) -> String {
    format!("\"{}\"", exe.display())
}

/// Makes the value follow the setting; true when something was written. Off, an entry that
/// starts another executable (another copy of GameUnite) is left alone.
pub fn sync(key: &dyn RunKey, want: bool, exe: &Path) -> std::io::Result<bool> {
    let cmd = command_line(exe);
    let cur = key.get();
    if want {
        if cur.as_deref() == Some(cmd.as_str()) {
            return Ok(false);
        }
        key.set(&cmd)?;
        return Ok(true);
    }
    match cur {
        Some(c) if c.eq_ignore_ascii_case(&cmd) => {
            key.remove()?;
            Ok(true)
        }
        _ => Ok(false),
    }
}

/// `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.
#[cfg(windows)]
pub struct UserRunKey;

#[cfg(windows)]
impl UserRunKey {
    const PATH: &'static str = r"Software\Microsoft\Windows\CurrentVersion\Run";

    fn open(write: bool) -> std::io::Result<winreg::RegKey> {
        use winreg::enums::{HKEY_CURRENT_USER, KEY_READ};
        let hkcu = winreg::RegKey::predef(HKEY_CURRENT_USER);
        if write {
            hkcu.create_subkey(Self::PATH).map(|(k, _)| k)
        } else {
            hkcu.open_subkey_with_flags(Self::PATH, KEY_READ)
        }
    }
}

#[cfg(windows)]
impl RunKey for UserRunKey {
    fn get(&self) -> Option<String> {
        Self::open(false).ok()?.get_value(VALUE_NAME).ok()
    }

    fn set(&self, command: &str) -> std::io::Result<()> {
        Self::open(true)?.set_value(VALUE_NAME, &command.to_string())
    }

    fn remove(&self) -> std::io::Result<()> {
        match Self::open(true)?.delete_value(VALUE_NAME) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            r => r,
        }
    }
}

```

- [ ] **Step 3: Lancer les tests**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-app autostart`
Expected: PASS.

- [ ] **Step 4: Commit**

```bash
export PATH="$HOME/.cargo/bin:$PATH"; cargo fmt --all && cargo clippy -p gu-app --all-targets -- -D warnings
git add crates/gu-app Cargo.lock
git commit -m "feat(app): start with Windows through the user's Run key"
```

---

### Task 6: Consoles affichées et leur ordre

**Files:**
- Create: `crates/gu-library/src/systems.rs`
- Modify: `crates/gu-library/src/lib.rs`
- Modify: `crates/gu-app/src/pipeline.rs`

- [ ] **Step 1: Écrire les tests (ils échouent)**

Créer `crates/gu-library/src/systems.rs` avec seulement :

```rust
#[cfg(test)]
mod tests {
    use crate::{GameQuery, ImportBatch, ImportGame, ImportSystem, Library};
    use gu_core::SystemInfo;
    use std::path::PathBuf;

    fn sys(id: &str, order: i64, games: &[&str]) -> ImportSystem {
        ImportSystem {
            info: SystemInfo {
                id: id.into(),
                name: id.to_uppercase(),
                full_name: format!("Console {id}"),
                manufacturer: Some("Maker".into()),
                year: None,
                rom_dir: PathBuf::new(),
                extensions: vec![],
                platform_ids: vec![],
                sort_order: order,
                hidden: false,
            },
            alt_emulator: None,
            games: games.iter().map(|p| ImportGame::new(*p, *p, "esde")).collect(),
        }
    }

    fn import(lib: &mut Library) {
        lib.apply_import(
            &ImportBatch {
                systems: vec![
                    sys("nes", 0, &["Mario.nes"]),
                    sys("snes", 1, &["Zelda.sfc", "Mana.sfc"]),
                    sys("md", 2, &["Sonic.md"]),
                ],
                collections: vec![],
            },
            1000,
        )
        .unwrap();
    }

    fn shown(lib: &Library) -> Vec<String> {
        lib.systems().unwrap().into_iter().map(|s| s.id).collect()
    }

    #[test]
    fn hidden_consoles_and_order_survive_each_import() {
        let mut lib = Library::open_in_memory().unwrap();
        import(&mut lib);
        assert_eq!(shown(&lib), vec!["nes", "snes", "md"]);
        let hidden = vec!["nes".to_string()];
        let order = vec!["md".to_string(), "snes".to_string()];
        lib.apply_system_prefs(&hidden, &order).unwrap();
        assert_eq!(shown(&lib), vec!["md", "snes"]);
        assert_eq!(
            lib.count_games(&GameQuery::default()).unwrap(),
            3,
            "the hidden console's game is hidden too"
        );
        import(&mut lib);
        assert_eq!(shown(&lib), vec!["nes", "snes", "md"], "the import puts ES-DE back");
        lib.apply_system_prefs(&hidden, &order).unwrap();
        assert_eq!(shown(&lib), vec!["md", "snes"]);
        let all = lib.all_systems().unwrap();
        let ids: Vec<(&str, bool, i64)> = all
            .iter()
            .map(|s| (s.id.as_str(), s.hidden, s.game_count))
            .collect();
        assert_eq!(ids, vec![("md", false, 1), ("snes", false, 2), ("nes", true, 1)]);
        assert_eq!(all[0].full_name, "Console md");
    }
}
```

Dans `crates/gu-library/src/lib.rs`, ajouter `pub mod systems;` après `pub mod search;`, et `pub use systems::SystemEntry;` après la ligne `pub use query::{…};`.

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-library systems`
Expected: FAIL à la compilation.

- [ ] **Step 2: Implémenter**

Au-dessus du module de tests :

```rust
//! Consoles shown and their order (Settings › Library). The import puts ES-DE's order back and
//! shows every console with games; these preferences are applied right after it.

use crate::{Library, Result};
use serde::Serialize;
use ts_rs::TS;

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SystemEntry {
    pub id: String,
    pub full_name: String,
    pub manufacturer: Option<String>,
    #[ts(type = "number")]
    pub game_count: i64,
    pub hidden: bool,
}

impl Library {
    /// `hidden`: consoles not shown, their games neither; `order`: these first, in this order.
    pub fn apply_system_prefs(&mut self, hidden: &[String], order: &[String]) -> Result<()> {
        let tx = self.conn.transaction()?;
        for id in hidden {
            tx.execute("UPDATE systems SET hidden = 1 WHERE id = ?1", [id])?;
        }
        let n = order.len() as i64;
        for (i, id) in order.iter().enumerate() {
            tx.execute(
                "UPDATE systems SET sort_order = ?1 WHERE id = ?2",
                rusqlite::params![i as i64 - n, id],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Consoles with games on disk, hidden ones included, in display order.
    pub fn all_systems(&self) -> Result<Vec<SystemEntry>> {
        let mut stmt = self.conn.prepare(
            "SELECT s.id, s.full_name, s.manufacturer, \
             (SELECT COUNT(*) FROM games g WHERE g.system_id = s.id AND g.missing_since IS NULL), \
             s.hidden FROM systems s \
             WHERE EXISTS (SELECT 1 FROM games g WHERE g.system_id = s.id AND g.missing_since IS NULL) \
             ORDER BY s.hidden, s.sort_order, s.id",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(SystemEntry {
                id: r.get(0)?,
                full_name: r.get(1)?,
                manufacturer: r.get(2)?,
                game_count: r.get(3)?,
                hidden: r.get(4)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}

```

(Les consoles masquées viennent en fin de liste : l'éditeur montre d'abord ce qui est affiché.)

- [ ] **Step 3: Appliquer après chaque import**

Dans `crates/gu-app/src/pipeline.rs`, fonction `run_import`, après `let mut report = lib.apply_import(&batch, now)?;` :

```rust
    lib.apply_system_prefs(
        &settings.library.hidden_systems,
        &settings.library.system_order,
    )?;
```

- [ ] **Step 4: Lancer les tests**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-library systems && cargo test -p gu-app`
Expected: PASS ; `ui/src/lib/bindings/SystemEntry.ts` apparaît.

- [ ] **Step 5: Commit**

```bash
export PATH="$HOME/.cargo/bin:$PATH"; cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings
git add crates/gu-library crates/gu-app ui/src/lib/bindings
git commit -m "feat(library): hidden consoles and console order applied after each import"
```

---

### Task 7: Format de `home.json` exporté, validé, enregistré

**Files:**
- Modify: `crates/gu-library/src/home.rs`
- Modify: `crates/gu-library/src/lib.rs`
- Modify: `crates/gu-app/src/home.rs`

- [ ] **Step 1: Écrire les tests (ils échouent)**

Dans le module de tests de `crates/gu-library/src/home.rs` :

```rust
    #[test]
    fn spec_check_refuses_broken_rows() {
        assert_eq!(spec(r#"{"rows":[{"type":"favorites"}]}"#).check(), Ok(()));
        assert_eq!(spec(r#"{"rows":[]}"#).check(), Err("home_empty".into()));
        assert_eq!(spec(r#"{"rows":[{"type":"x"}]}"#).check(), Err("row_type:0".into()));
        assert_eq!(
            spec(r#"{"rows":[{"type":"favorites"},{"type":"collection"}]}"#).check(),
            Err("row_collection:1".into())
        );
        assert_eq!(spec(r#"{"rows":[{"type":"system","system":""}]}"#).check(), Err("row_system:0".into()));
        assert_eq!(spec(r#"{"rows":[{"type":"filter"}]}"#).check(), Err("row_filter:0".into()));
        assert_eq!(spec(r#"{"rows":[{"type":"random","limit":0}]}"#).check(), Err("row_limit:0".into()));
        assert_eq!(
            spec(r#"{"rows":[{"type":"filter","filter":{"minRating":4}}]}"#).check(),
            Err("row_rating:0".into())
        );
        let many = format!(r#"{{"rows":[{}]}}"#, vec![r#"{"type":"random"}"#; 31].join(","));
        assert_eq!(spec(&many).check(), Err("home_too_many".into()));
        assert_eq!(ROW_TYPES.len(), 12);
    }
```

Dans le module de tests de `crates/gu-app/src/home.rs` :

```rust
    #[test]
    fn saves_compact_json_with_a_backup_and_resets() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("home.json");
        let mut spec = default_home();
        spec.rows.truncate(2);
        save_home(&p, &spec).unwrap();
        let text = std::fs::read_to_string(&p).unwrap();
        assert!(!text.contains("null") && !text.contains("false"), "{text}");
        assert!(text.contains("\"type\": \"continue\""));
        assert_eq!(load_home(&p).0, spec);
        spec.rows.truncate(1);
        save_home(&p, &spec).unwrap();
        let bak: gu_library::HomeSpec =
            serde_json::from_str(&std::fs::read_to_string(p.with_extension("json.bak")).unwrap())
                .unwrap();
        assert_eq!(bak.rows.len(), 2, "the previous file is kept");
        spec.rows.clear();
        assert_eq!(save_home(&p, &spec), Err("home_empty".into()));
        assert_eq!(load_home(&p).0.rows.len(), 1, "a refused spec writes nothing");
        reset_home(&p).unwrap();
        assert!(!p.exists());
        assert_eq!(load_home(&p).0, default_home());
        reset_home(&p).unwrap();
    }
```

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-library home && cargo test -p gu-app home`
Expected: FAIL à la compilation.

- [ ] **Step 2: Types exportés et validation**

Dans `crates/gu-library/src/home.rs` :

1. Ajouter `TS` aux `derive` de `RowFilter`, `RowSpec` et `HomeSpec`, et `#[ts(export)]` sous leurs attributs `serde`.
2. Après la définition de `HomeSpec`, ajouter :

```rust
/// Row types understood by `home_rows` (spec §10.1).
pub const ROW_TYPES: [&str; 12] = [
    "continue",
    "favorites",
    "because_you_played",
    "systems",
    "top_rated",
    "collection",
    "collections",
    "never_played",
    "random",
    "filter",
    "system",
    "recently_added",
];

pub const MAX_ROWS: usize = 30;

impl HomeSpec {
    /// Refusals: `home_empty`, `home_too_many`, then `<code>:<row index>` with `row_type`,
    /// `row_collection`, `row_system`, `row_filter`, `row_limit` (1 to 60), `row_rating` (0 to 1).
    pub fn check(&self) -> std::result::Result<(), String> {
        if self.rows.is_empty() {
            return Err("home_empty".into());
        }
        if self.rows.len() > MAX_ROWS {
            return Err("home_too_many".into());
        }
        for (i, r) in self.rows.iter().enumerate() {
            let e = |code: &str| Err(format!("{code}:{i}"));
            if !ROW_TYPES.contains(&r.kind.as_str()) {
                return e("row_type");
            }
            let blank = |v: &Option<String>| v.as_deref().is_none_or(|s| s.trim().is_empty());
            match r.kind.as_str() {
                "collection" if blank(&r.collection) => return e("row_collection"),
                "system" if blank(&r.system) => return e("row_system"),
                "filter" if r.filter.is_none() => return e("row_filter"),
                _ => {}
            }
            if r.limit.is_some_and(|l| !(1..=60).contains(&l)) {
                return e("row_limit");
            }
            let out = |x: Option<f32>| x.is_some_and(|v| !(0.0..=1.0).contains(&v));
            if out(r.min_rating) || out(r.filter.as_ref().and_then(|f| f.min_rating)) {
                return e("row_rating");
            }
        }
        Ok(())
    }
}
```

3. Dans `crates/gu-library/src/lib.rs`, remplacer `pub use home::{HomeRow, HomeSpec, RowFilter, RowSpec, Shape};` par `pub use home::{HomeRow, HomeSpec, RowFilter, RowSpec, Shape, MAX_ROWS, ROW_TYPES};`.

- [ ] **Step 3: Enregistrer et réinitialiser**

Dans `crates/gu-app/src/home.rs`, après `load_home` :

```rust
/// Writes `home.json` with only the useful keys (no `null`, `false` nor empty list); the
/// previous file is kept as `home.json.bak`. Refusals: the codes of `HomeSpec::check`.
pub fn save_home(path: &Path, spec: &HomeSpec) -> Result<(), String> {
    spec.check()?;
    let mut v = serde_json::to_value(spec).map_err(|e| e.to_string())?;
    compact(&mut v);
    let text = serde_json::to_string_pretty(&v).map_err(|e| e.to_string())? + "\n";
    backup(path).map_err(|e| e.to_string())?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, text)
        .and_then(|_| std::fs::rename(&tmp, path))
        .map_err(|e| e.to_string())
}

/// Back to the built-in home: the file goes to `home.json.bak`.
pub fn reset_home(path: &Path) -> std::io::Result<()> {
    if path.is_file() {
        backup(path)?;
        std::fs::remove_file(path)?;
    }
    Ok(())
}

fn backup(path: &Path) -> std::io::Result<()> {
    if path.is_file() {
        std::fs::copy(path, path.with_extension("json.bak"))?;
    }
    Ok(())
}

fn compact(v: &mut serde_json::Value) {
    use serde_json::Value;
    match v {
        Value::Object(m) => {
            m.retain(|_, x| {
                !(x.is_null() || *x == Value::Bool(false) || x.as_array().is_some_and(|a| a.is_empty()))
            });
            m.values_mut().for_each(compact);
        }
        Value::Array(a) => a.iter_mut().for_each(compact),
        _ => {}
    }
}
```

- [ ] **Step 4: Lancer les tests**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-library home && cargo test -p gu-app home`
Expected: PASS ; `HomeSpec.ts`, `RowSpec.ts`, `RowFilter.ts` apparaissent (`RowSpec` a un champ `type: string`).

- [ ] **Step 5: Commit**

```bash
export PATH="$HOME/.cargo/bin:$PATH"; cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings
git add crates/gu-library crates/gu-app ui/src/lib/bindings
git commit -m "feat(home): home.json types exported and checked, compact save with a backup, reset"
```

---

### Task 8: Thèmes

**Files:**
- Create: `themes/salon/theme.json`
- Modify: `crates/gu-core/src/paths.rs`
- Create: `crates/gu-app/src/themes.rs`
- Modify: `crates/gu-app/src/lib.rs`

- [ ] **Step 1: Le thème Salon**

Créer `themes/salon/theme.json` (valeurs actuelles de `salon.css`) :

```json
{
  "name": "Salon",
  "version": "1.0",
  "author": "GameUnite",
  "colors": {
    "background": "#0b0c10",
    "surface": "#15171d",
    "glass": "#2a2c36",
    "glassOpacity": 0.55,
    "text": "#f4f5f7",
    "accent": "#f4f5f7",
    "accentText": "#0b0c10",
    "favorite": "#ff5a6e"
  },
  "fonts": { "display": null, "text": null },
  "sizes": { "tile": 100, "poster": 100, "system": 100 },
  "shapes": {},
  "radius": 100,
  "backdrop": { "blur": 18, "dim": 0.75 },
  "anchor": 55,
  "videos": true,
  "animations": "normal"
}
```

- [ ] **Step 2: Dossier des thèmes**

Dans `crates/gu-core/src/paths.rs`, après `scripts_dir` :

```rust
    /// The user's themes, `themes\<id>\theme.json` (spec §10.2).
    pub fn themes_dir(&self) -> PathBuf {
        self.config_dir.join("themes")
    }
```

et dans le test `portable_layout_is_next_to_exe` :

```rust
        assert_eq!(p.themes_dir(), Path::new(r"C:\Apps\GameUnite\data\themes"));
```

- [ ] **Step 3: Écrire les tests (ils échouent)**

Créer `crates/gu-app/src/themes.rs` avec seulement :

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn salon_is_built_in_and_matches_the_defaults() {
        let t: Theme = serde_json::from_str(SALON_JSON).unwrap();
        assert_eq!(t, Theme::default());
        assert_eq!(check(&t, None), Ok(()));
        let tmp = tempfile::tempdir().unwrap();
        let v = load(tmp.path(), "salon");
        assert!(v.builtin && v.warning.is_none());
        assert_eq!(v.vars["--ink"], "#0b0c10");
        assert_eq!(v.vars["--ink-rgb"], "11, 12, 16");
        assert_eq!(v.vars["--glass"], "rgba(42, 44, 54, 0.55)");
        assert_eq!(v.vars["--fg-dim"], "rgba(244, 245, 247, .64)");
        assert_eq!(v.vars["--k-tile"], "1");
        assert_eq!(v.vars["--anchor-base"], "55vh");
        assert!(!v.vars.contains_key("--display"), "no theme font: the CSS default");
        assert_eq!(list(tmp.path()), vec![ThemeEntry { id: "salon".into(), name: "Salon".into(), builtin: true }]);
    }

    #[test]
    fn colors_and_ids() {
        assert_eq!(rgb("#fff"), Some((255, 255, 255)));
        assert_eq!(rgb("#0b0c10"), Some((11, 12, 16)));
        assert_eq!(rgb("0b0c10"), None);
        assert_eq!(rgb("#+b0c10"), None);
        assert_eq!(slug("Mon thème  Bleu!"), "mon-theme-bleu");
        assert_eq!(slug("…"), "theme");
    }

    #[test]
    fn duplicate_change_and_delete() {
        let tmp = tempfile::tempdir().unwrap();
        let d = tmp.path();
        let id = duplicate(d, "salon", "Mon thème").unwrap();
        assert_eq!(id, "mon-theme");
        assert_eq!(duplicate(d, "salon", "Mon thème").unwrap(), "mon-theme-2");
        assert_eq!(duplicate(d, "salon", "  ").unwrap_err(), "theme_name_invalid");
        let v = set_value(d, &id, "colors.accent", json!("#ff8800")).unwrap();
        assert_eq!((v.name.as_str(), v.builtin), ("Mon thème", false));
        assert_eq!(v.vars["--accent"], "#ff8800");
        assert_eq!(set_value(d, &id, "colors.accent", json!("orange")).unwrap_err(), "theme_invalid:colors.accent");
        assert_eq!(set_value(d, &id, "sizes.tile", json!(500)).unwrap_err(), "theme_invalid:sizes.tile");
        assert_eq!(set_value(d, &id, "nope", json!(1)).unwrap_err(), "setting_unknown");
        assert_eq!(set_value(d, "salon", "radius", json!(50)).unwrap_err(), "theme_builtin");
        std::fs::write(d.join(&id).join("theme.css"), ".tile { outline: 1px solid red; }").unwrap();
        std::fs::write(d.join(&id).join("Titre.woff2"), b"font").unwrap();
        set_value(d, &id, "fonts.display", json!({"family": "Titre", "file": "Titre.woff2"})).unwrap();
        let copy = duplicate(d, &id, "Copie").unwrap();
        let v = load(d, &copy);
        assert!(v.css.unwrap().contains("outline"), "the CSS is copied");
        assert_eq!(v.fonts, vec![FontFace { family: "Titre".into(), file: "Titre.woff2".into() }]);
        assert!(v.vars["--display"].starts_with("\"Titre\""));
        assert_eq!(file(d, &copy, "Titre.woff2"), Some(d.join(&copy).join("Titre.woff2")));
        assert_eq!(file(d, &copy, "../mon-theme/theme.json"), None);
        assert_eq!(file(d, "salon", "Titre.woff2"), None);
        let names: Vec<String> = list(d).into_iter().map(|e| e.id).collect();
        assert_eq!(names, vec!["copie", "mon-theme", "mon-theme-2", "salon"]);
        delete(d, &copy).unwrap();
        assert!(!list(d).iter().any(|e| e.id == "copie"));
        assert_eq!(delete(d, "salon").unwrap_err(), "theme_builtin");
    }

    #[test]
    fn a_broken_theme_falls_back_to_salon() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("casse");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("theme.json"), r#"{"colors":{"accent":"rouge"}}"#).unwrap();
        let v = load(tmp.path(), "casse");
        assert_eq!(v.id, "salon");
        assert!(v.warning.unwrap().contains("casse"));
        let v = load(tmp.path(), "absent");
        assert_eq!(v.id, "salon");
        assert!(v.warning.is_some());
    }
}
```

Dans `crates/gu-app/src/lib.rs`, ajouter `pub mod themes;` (ordre alphabétique) et dans `crates/gu-app/Cargo.toml`, `[dependencies]`, `gu-library.workspace = true` est déjà là (pour `Shape`).

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-app themes`
Expected: FAIL à la compilation.

- [ ] **Step 4: Implémenter**

Au-dessus du module de tests de `crates/gu-app/src/themes.rs` :

```rust
//! Themes (spec §10.2): a folder with `theme.json`, and optionally `theme.css` and font files.
//! "Salon" is built in; the user's themes are in `<configuration>\themes\`. Built-in themes are
//! never changed; a broken theme is reported and replaced by Salon.

use crate::settings::valid_theme_id;
use crate::settings_edit::set_path;
use gu_library::{Shape, ROW_TYPES};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use ts_rs::TS;

pub const SALON: &str = "salon";
pub const SALON_JSON: &str = include_str!("../../../themes/salon/theme.json");
const FONT_EXTENSIONS: [&str; 4] = ["woff2", "woff", "ttf", "otf"];
const MAX_CSS: u64 = 256 * 1024;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(default, rename_all = "camelCase")]
#[ts(export)]
pub struct ThemeColors {
    pub background: String,
    pub surface: String,
    pub glass: String,
    pub glass_opacity: f64,
    pub text: String,
    pub accent: String,
    pub accent_text: String,
    pub favorite: String,
}

impl Default for ThemeColors {
    fn default() -> Self {
        Self {
            background: "#0b0c10".into(),
            surface: "#15171d".into(),
            glass: "#2a2c36".into(),
            glass_opacity: 0.55,
            text: "#f4f5f7".into(),
            accent: "#f4f5f7".into(),
            accent_text: "#0b0c10".into(),
            favorite: "#ff5a6e".into(),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(default, rename_all = "camelCase")]
#[ts(export)]
pub struct ThemeFont {
    pub family: String,
    /// A file of the theme's folder.
    pub file: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(default, rename_all = "camelCase")]
#[ts(export)]
pub struct ThemeFonts {
    pub display: Option<ThemeFont>,
    pub text: Option<ThemeFont>,
}

/// Percent of the default width.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(default, rename_all = "camelCase")]
#[ts(export)]
pub struct ThemeSizes {
    pub tile: u32,
    pub poster: u32,
    pub system: u32,
}

impl Default for ThemeSizes {
    fn default() -> Self {
        Self {
            tile: 100,
            poster: 100,
            system: 100,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(default, rename_all = "camelCase")]
#[ts(export)]
pub struct ThemeBackdrop {
    /// Pixels of blur of a cover shown as background.
    pub blur: u32,
    /// Brightness of that blurred cover, 0 to 1.
    pub dim: f64,
}

impl Default for ThemeBackdrop {
    fn default() -> Self {
        Self { blur: 18, dim: 0.75 }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum Animations {
    #[default]
    Normal,
    Reduced,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(default, rename_all = "camelCase")]
#[ts(export)]
pub struct Theme {
    pub name: String,
    pub version: String,
    pub author: String,
    pub colors: ThemeColors,
    pub fonts: ThemeFonts,
    pub sizes: ThemeSizes,
    /// Row type → default shape of its tiles.
    pub shapes: BTreeMap<String, Shape>,
    /// Percent of the default corner radius.
    pub radius: u32,
    pub backdrop: ThemeBackdrop,
    /// Height of the focused home row, percent of the window.
    pub anchor: u32,
    pub videos: bool,
    pub animations: Animations,
}

impl Default for Theme {
    fn default() -> Self {
        Self {
            name: "Salon".into(),
            version: "1.0".into(),
            author: "GameUnite".into(),
            colors: ThemeColors::default(),
            fonts: ThemeFonts::default(),
            sizes: ThemeSizes::default(),
            shapes: BTreeMap::new(),
            radius: 100,
            backdrop: ThemeBackdrop::default(),
            anchor: 55,
            videos: true,
            animations: Animations::Normal,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ThemeEntry {
    pub id: String,
    pub name: String,
    pub builtin: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FontFace {
    pub family: String,
    /// Served by `gu://localhost/theme/<file>`.
    pub file: String,
}

/// The active theme as the interface applies it.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ThemeView {
    pub id: String,
    pub name: String,
    pub builtin: bool,
    /// CSS variables set on `:root`.
    pub vars: BTreeMap<String, String>,
    pub fonts: Vec<FontFace>,
    /// `theme.css`, loaded after the base theme.
    pub css: Option<String>,
    pub videos: bool,
    pub reduced_motion: bool,
    pub theme: Theme,
    /// The theme asked for could not be used (Salon is shown instead).
    pub warning: Option<String>,
}

pub fn rgb(hex: &str) -> Option<(u8, u8, u8)> {
    let h = hex.strip_prefix('#')?;
    if !h.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let full: String = match h.len() {
        3 => h.chars().flat_map(|c| [c, c]).collect(),
        6 => h.to_string(),
        _ => return None,
    };
    let v = u32::from_str_radix(&full, 16).ok()?;
    Some(((v >> 16) as u8, (v >> 8) as u8, v as u8))
}

/// A folder name from a theme name: lower case, accents dropped, `-` between words.
pub fn slug(name: &str) -> String {
    let mut out = String::new();
    for c in name.to_lowercase().chars() {
        let c = match c {
            'à' | 'â' | 'ä' | 'á' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' | 'í' => 'i',
            'ô' | 'ö' | 'ó' => 'o',
            'ù' | 'û' | 'ü' | 'ú' => 'u',
            'ç' => 'c',
            c => c,
        };
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            out.push(c);
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    let mut s: String = out.trim_end_matches('-').chars().take(34).collect();
    s = s.trim_end_matches('-').to_string();
    if s.is_empty() {
        "theme".into()
    } else {
        s
    }
}

fn safe_file(name: &str) -> bool {
    !name.is_empty()
        && !name.contains(['/', '\\', ':'])
        && name != "."
        && name != ".."
        && !name.starts_with('.')
}

/// Refusals: `theme_invalid:<path>`.
pub fn check(t: &Theme, dir: Option<&Path>) -> Result<(), String> {
    let bad = |what: &str| Err(format!("theme_invalid:{what}"));
    let c = &t.colors;
    for (k, v) in [
        ("background", &c.background),
        ("surface", &c.surface),
        ("glass", &c.glass),
        ("text", &c.text),
        ("accent", &c.accent),
        ("accentText", &c.accent_text),
        ("favorite", &c.favorite),
    ] {
        if rgb(v).is_none() {
            return bad(&format!("colors.{k}"));
        }
    }
    if !(0.0..=1.0).contains(&c.glass_opacity) {
        return bad("colors.glassOpacity");
    }
    for (k, v) in [("tile", t.sizes.tile), ("poster", t.sizes.poster), ("system", t.sizes.system)] {
        if !(50..=200).contains(&v) {
            return bad(&format!("sizes.{k}"));
        }
    }
    if t.radius > 300 {
        return bad("radius");
    }
    if t.backdrop.blur > 60 {
        return bad("backdrop.blur");
    }
    if !(0.0..=1.0).contains(&t.backdrop.dim) {
        return bad("backdrop.dim");
    }
    if !(35..=75).contains(&t.anchor) {
        return bad("anchor");
    }
    if t.shapes.keys().any(|k| !ROW_TYPES.contains(&k.as_str())) {
        return bad("shapes");
    }
    for (k, f) in [("display", &t.fonts.display), ("text", &t.fonts.text)] {
        let Some(f) = f else { continue };
        let ext_ok = Path::new(&f.file)
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| FONT_EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()));
        let family_ok = !f.family.trim().is_empty() && !f.family.contains(['"', ';', '{', '}', '\\']);
        let present = dir.is_none_or(|d| d.join(&f.file).is_file());
        if !safe_file(&f.file) || f.file.contains([' ', '%', '#', '?']) || !ext_ok || !family_ok || !present {
            return bad(&format!("fonts.{k}"));
        }
    }
    Ok(())
}

fn triplet(hex: &str) -> String {
    let (r, g, b) = rgb(hex).unwrap_or((0, 0, 0));
    format!("{r}, {g}, {b}")
}

fn ratio(percent: u32) -> String {
    format!("{}", percent as f64 / 100.0)
}

/// The theme as CSS variables (the names `salon.css` uses).
pub fn css_vars(t: &Theme) -> BTreeMap<String, String> {
    let c = &t.colors;
    let mut v = BTreeMap::new();
    let mut put = |k: &str, val: String| {
        v.insert(k.to_string(), val);
    };
    put("--ink", c.background.clone());
    put("--ink-rgb", triplet(&c.background));
    put("--ink-2", c.surface.clone());
    put("--glass", format!("rgba({}, {})", triplet(&c.glass), c.glass_opacity));
    put("--fg", c.text.clone());
    put("--fg-rgb", triplet(&c.text));
    put("--glass-hi", format!("rgba({}, .16)", triplet(&c.text)));
    put("--fg-dim", format!("rgba({}, .64)", triplet(&c.text)));
    put("--fg-faint", format!("rgba({}, .38)", triplet(&c.text)));
    put("--accent", c.accent.clone());
    put("--on-accent", c.accent_text.clone());
    put("--heart", c.favorite.clone());
    put("--k-tile", ratio(t.sizes.tile));
    put("--k-poster", ratio(t.sizes.poster));
    put("--k-sys", ratio(t.sizes.system));
    put("--rk", ratio(t.radius));
    put("--bg-blur", format!("{}px", t.backdrop.blur));
    put("--bg-dim", format!("{}", t.backdrop.dim));
    put("--anchor-base", format!("{}vh", t.anchor));
    if let Some(f) = &t.fonts.display {
        put("--display", format!("\"{}\", \"Inter Tight\", system-ui, sans-serif", f.family));
    }
    if let Some(f) = &t.fonts.text {
        put("--text", format!("\"{}\", \"Inter\", system-ui, sans-serif", f.family));
    }
    v
}

fn view(id: &str, builtin: bool, t: Theme, css: Option<String>, warning: Option<String>) -> ThemeView {
    ThemeView {
        id: id.to_string(),
        name: t.name.clone(),
        builtin,
        vars: css_vars(&t),
        fonts: [&t.fonts.display, &t.fonts.text]
            .into_iter()
            .flatten()
            .map(|f| FontFace {
                family: f.family.clone(),
                file: f.file.clone(),
            })
            .collect(),
        css,
        videos: t.videos,
        reduced_motion: t.animations == Animations::Reduced,
        theme: t,
        warning,
    }
}

fn salon() -> Theme {
    serde_json::from_str(SALON_JSON).expect("built-in theme.json is valid")
}

fn read_user(themes_dir: &Path, id: &str) -> Result<(Theme, Option<String>), String> {
    if !valid_id(id) {
        return Err(format!("theme_invalid:{id}"));
    }
    let dir = themes_dir.join(id);
    let text = std::fs::read_to_string(dir.join("theme.json")).map_err(|e| format!("{id}: {e}"))?;
    let t: Theme = serde_json::from_str(&text).map_err(|e| format!("{id}: {e}"))?;
    check(&t, Some(&dir)).map_err(|e| format!("{id}: {e}"))?;
    let css_path = dir.join("theme.css");
    let css = match std::fs::metadata(&css_path) {
        Ok(m) if m.len() <= MAX_CSS => std::fs::read_to_string(&css_path).ok(),
        _ => None,
    };
    Ok((t, css))
}

/// A user theme folder name (`salon` is built in).
pub fn valid_id(id: &str) -> bool {
    valid_theme_id(id) && id != SALON
}

/// The theme asked for, or Salon with a warning.
pub fn load(themes_dir: &Path, id: &str) -> ThemeView {
    if id == SALON {
        return view(SALON, true, salon(), None, None);
    }
    match read_user(themes_dir, id) {
        Ok((t, css)) => view(id, false, t, css, None),
        Err(e) => view(SALON, true, salon(), None, Some(format!("theme_invalid:{e}"))),
    }
}

/// Salon, then the user's themes with a readable `theme.json`, by id.
pub fn list(themes_dir: &Path) -> Vec<ThemeEntry> {
    let mut out = Vec::new();
    if let Ok(rd) = std::fs::read_dir(themes_dir) {
        for e in rd.flatten() {
            let id = e.file_name().to_string_lossy().into_owned();
            if let Ok((t, _)) = read_user(themes_dir, &id) {
                out.push(ThemeEntry { id, name: t.name, builtin: false });
            }
        }
    }
    out.push(ThemeEntry {
        id: SALON.into(),
        name: salon().name,
        builtin: true,
    });
    out.sort_by(|a, b| a.id.cmp(&b.id));
    out
}

fn write_theme(dir: &Path, t: &Theme) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let text = serde_json::to_string_pretty(t).map_err(|e| e.to_string())? + "\n";
    let tmp = dir.join("theme.json.tmp");
    std::fs::write(&tmp, text)
        .and_then(|_| std::fs::rename(&tmp, dir.join("theme.json")))
        .map_err(|e| e.to_string())
}

/// A copy of `from` named `name` (its CSS and fonts too); returns the new id.
/// Refusals: `theme_name_invalid`, `theme_invalid:<…>`.
pub fn duplicate(themes_dir: &Path, from: &str, name: &str) -> Result<String, String> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 40 {
        return Err("theme_name_invalid".into());
    }
    let (mut t, src_dir) = if from == SALON {
        (salon(), None)
    } else {
        let (t, _) = read_user(themes_dir, from).map_err(|e| format!("theme_invalid:{e}"))?;
        (t, Some(themes_dir.join(from)))
    };
    let base = slug(name);
    let mut id = base.clone();
    let mut n = 2;
    while id == SALON || themes_dir.join(&id).exists() {
        id = format!("{base}-{n}");
        n += 1;
    }
    t.name = name.to_string();
    t.author = String::new();
    let dir = themes_dir.join(&id);
    if let Some(src) = src_dir {
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        for e in std::fs::read_dir(&src).map_err(|e| e.to_string())?.flatten() {
            let f = e.file_name().to_string_lossy().into_owned();
            let ext = Path::new(&f).extension().and_then(|x| x.to_str()).unwrap_or("").to_ascii_lowercase();
            if f == "theme.css" || FONT_EXTENSIONS.contains(&ext.as_str()) {
                std::fs::copy(e.path(), dir.join(&f)).map_err(|e| e.to_string())?;
            }
        }
    }
    write_theme(&dir, &t)?;
    Ok(id)
}

/// Changes one value of a user theme (`colors.accent`, `sizes.tile`…).
/// Refusals: `theme_builtin`, `setting_unknown`, `theme_invalid:<path>`.
pub fn set_value(
    themes_dir: &Path,
    id: &str,
    path: &str,
    value: serde_json::Value,
) -> Result<ThemeView, String> {
    if !valid_id(id) {
        return Err("theme_builtin".into());
    }
    let dir = themes_dir.join(id);
    let (t, _) = read_user(themes_dir, id).map_err(|e| format!("theme_invalid:{e}"))?;
    let mut json = serde_json::to_value(&t).map_err(|e| e.to_string())?;
    set_path(&mut json, path, value).map_err(String::from)?;
    let next: Theme = serde_json::from_value(json).map_err(|_| format!("theme_invalid:{path}"))?;
    check(&next, Some(&dir))?;
    write_theme(&dir, &next)?;
    Ok(load(themes_dir, id))
}

/// The folder is renamed `<id>.deleted-<date>` (never erased); Salon cannot be deleted.
pub fn delete(themes_dir: &Path, id: &str) -> Result<(), String> {
    if !valid_id(id) {
        return Err("theme_builtin".into());
    }
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
    std::fs::rename(themes_dir.join(id), themes_dir.join(format!("{id}.deleted-{stamp}")))
        .map_err(|e| e.to_string())
}

/// A file of the active user theme, for the media protocol.
pub fn file(themes_dir: &Path, id: &str, name: &str) -> Option<PathBuf> {
    if !valid_id(id) || !safe_file(name) {
        return None;
    }
    let p = themes_dir.join(id).join(name);
    p.is_file().then_some(p)
}

```

Note : `fonts.display` posé à l'étape de test par `set_value` exige que le fichier existe déjà dans le dossier (le test l'écrit avant).

- [ ] **Step 5: Lancer les tests**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-app themes && cargo test -p gu-core`
Expected: PASS ; `Theme.ts`, `ThemeView.ts`, `ThemeEntry.ts`, `FontFace.ts` apparaissent.

- [ ] **Step 6: Commit**

```bash
export PATH="$HOME/.cargo/bin:$PATH"; cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings
git add themes crates/gu-core crates/gu-app ui/src/lib/bindings
git commit -m "feat(app): themes with theme.json, CSS variables, fonts and CSS; duplicate, change, delete"
```

---

### Task 9: Application : réglages, manettes, consoles, accueil, thèmes, événements

**Files:**
- Modify: `crates/gu-events/src/lib.rs`
- Modify: `src-tauri/src/events.rs`
- Modify: `src-tauri/src/state.rs`
- Modify: `src-tauri/src/commands.rs`
- Modify: `src-tauri/src/input.rs`
- Modify: `src-tauri/src/main.rs`

- [ ] **Step 1: Liste des événements**

Dans `crates/gu-events/src/lib.rs`, dans `impl Event`, avant `dir_name` :

```rust
    pub const ALL: [Event; 7] = [
        Event::Startup,
        Event::Quit,
        Event::GameStart,
        Event::GameEnd,
        Event::ScreensaverStart,
        Event::ScreensaverEnd,
        Event::LibraryUpdated,
    ];

    pub fn parse(s: &str) -> Option<Event> {
        Event::ALL.into_iter().find(|e| e.dir_name() == s)
    }
```

- [ ] **Step 2: Écrire les tests de l'état (ils échouent)**

Dans le module de tests de `src-tauri/src/state.rs`, ajouter `use serde_json::json;` en tête du module, puis :

```rust
    #[test]
    fn settings_change_by_path_and_hidden_consoles() {
        let (_tmp, s) = state();
        let r = s.settings_set("launch.killAfterS", json!(9)).unwrap();
        assert_eq!(r.settings.launch.kill_after_s, 9);
        assert!(!r.reimport);
        assert_eq!(load_settings(&s.paths.settings_path()).unwrap().launch.kill_after_s, 9);
        assert_eq!(
            format!("{:#}", s.settings_set("interface.mode", json!("kid")).unwrap_err()),
            "setting_locked"
        );
        let r = s.settings_set("library.hiddenSystems", json!(["snes"])).unwrap();
        assert!(r.reimport);
        s.import_now().unwrap();
        assert!(!s.systems().unwrap().iter().any(|x| x.id == "snes"));
        assert!(s.search("actraiser", 0, 5).unwrap().is_empty(), "its games are hidden too");
        assert!(s.system_list().unwrap().iter().any(|x| x.id == "snes" && x.hidden));
        let r = s.settings_reset().unwrap();
        assert_eq!(r.settings.launch.kill_after_s, 6);
        assert!(r.reimport);
    }

    #[test]
    fn remapping_a_pad_swaps_buttons() {
        let (_tmp, s) = state();
        let m = s.remap_pad("xbox", "favorite", "west").unwrap();
        assert_eq!(m.profiles["xbox"]["favorite"], "west");
        assert_eq!(m.profiles["xbox"]["sound"], "north");
        assert_eq!(m.customized, vec!["xbox"]);
        let m = s.reset_pad("xbox").unwrap();
        assert_eq!(m.profiles["xbox"]["favorite"], "north");
        assert!(m.customized.is_empty());
        assert!(s.remap_pad("xbox", "up", "west").is_err());
        assert!(s.remap_pad("ps9", "favorite", "west").is_err());
    }

    #[test]
    fn home_spec_themes_events_and_about() {
        let (_tmp, s) = state();
        let mut spec = s.home_spec();
        spec.rows.truncate(2);
        s.set_home_spec(&spec).unwrap();
        assert_eq!(s.home_spec().rows.len(), 2);
        spec.rows.clear();
        assert_eq!(format!("{:#}", s.set_home_spec(&spec).unwrap_err()), "home_empty");
        s.reset_home().unwrap();
        assert_eq!(s.home_spec(), gu_app::home::default_home());
        let id = s.duplicate_theme("salon", "Mon thème").unwrap();
        assert_eq!(id, "mon-theme");
        s.settings_set("display.theme", json!(id)).unwrap();
        let v = s.set_theme_value(&id, "colors.accent", json!("#ff8800")).unwrap();
        assert_eq!(v.vars["--accent"], "#ff8800");
        assert_eq!(s.theme_view().id, "mon-theme");
        assert!(s.themes().iter().any(|t| t.id == "mon-theme"));
        s.delete_theme(&id).unwrap();
        assert_eq!(s.settings().display.theme, "salon");
        assert!(s.event_scripts().iter().any(|e| e.event == "game-start"));
        assert!(s.test_event("game-start").unwrap().is_empty(), "no script in the fixture");
        assert!(s.test_event("nope").is_err());
        assert_eq!(s.about().version, env!("CARGO_PKG_VERSION"));
        assert!(!s.about().updates_ready);
        assert!(s.folder("themes").unwrap().is_dir());
        assert!(s.folder("x").is_err());
    }

    #[test]
    fn theme_shapes_fill_the_rows_without_one() {
        let (_tmp, s) = state();
        let id = s.duplicate_theme("salon", "Larges").unwrap();
        s.set_theme_value(&id, "shapes", json!({"favorites": "wide"})).unwrap();
        s.settings_set("display.theme", json!(id)).unwrap();
        let fav = s.home_rows().unwrap().into_iter().find(|r| r.kind == "favorites");
        if let Some(r) = fav {
            assert_eq!(r.shape, gu_library::Shape::Poster, "home.json gives poster explicitly");
        }
        let mut spec = s.home_spec();
        spec.rows.retain(|r| r.kind == "favorites" || r.kind == "systems");
        for r in &mut spec.rows {
            r.shape = None;
        }
        s.set_home_spec(&spec).unwrap();
        if let Some(r) = s.home_rows().unwrap().into_iter().find(|r| r.kind == "favorites") {
            assert_eq!(r.shape, gu_library::Shape::Wide);
        }
    }

    #[test]
    fn theme_fonts_through_the_media_protocol() {
        use crate::protocol::respond;
        use tauri::http::{Request, StatusCode};
        let (_tmp, s) = state();
        let id = s.duplicate_theme("salon", "Police").unwrap();
        std::fs::write(s.paths.themes_dir().join(&id).join("titre.woff2"), b"font").unwrap();
        s.settings_set("display.theme", json!(id)).unwrap();
        let get = |u: &str| respond(&s, &Request::builder().uri(u).body(Vec::new()).unwrap());
        assert_eq!(get("gu://localhost/theme/titre.woff2").status(), StatusCode::OK);
        assert_eq!(get("gu://localhost/theme/..%2Fsettings.json").status(), StatusCode::NOT_FOUND);
        assert_eq!(get("gu://localhost/theme/absent.woff2").status(), StatusCode::NOT_FOUND);
    }
```

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gameunite`
Expected: FAIL à la compilation.

- [ ] **Step 3: Charges utiles**

À la fin de `src-tauri/src/events.rs` :

```rust
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SettingsChanged {
    pub settings: gu_app::settings::Settings,
    /// An import was started (sources or consoles changed).
    pub reimport: bool,
}

/// Pad kind → action → button, for the glyphs and the Controls section.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct InputMap {
    pub profiles: std::collections::BTreeMap<String, std::collections::BTreeMap<String, String>>,
    /// Kinds with a profile of their own.
    pub customized: Vec<String>,
}

/// Capture mode: a button pressed.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PadButton {
    pub btn: gu_input::Btn,
    pub kind: PadKind,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct EventScripts {
    /// Folder name: `game-start`…
    pub event: String,
    pub scripts: Vec<String>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ScriptReport {
    pub script: String,
    pub exit_code: Option<i32>,
    pub timed_out: bool,
    pub error: Option<String>,
    pub toasts: Vec<String>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct About {
    pub version: String,
    pub config_dir: String,
    pub log_dir: String,
    pub portable: bool,
    /// Updates switched on with an endpoint.
    pub updates_ready: bool,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct UpdateInfo {
    pub version: String,
    pub notes: Option<String>,
}
```

- [ ] **Step 4: État de l'application**

Dans `src-tauri/src/state.rs` :

1. `use` : remplacer `use crate::events::{ModeChange, ModeView, Screensaver, UiSettings};` par

```rust
use crate::events::{
    About, EventScripts, InputMap, ModeChange, ModeView, Screensaver, ScriptReport,
    SettingsChanged, UiSettings,
};
```

remplacer `use anyhow::Context;` par `use anyhow::{anyhow, bail, Context};`, remplacer `use gu_app::home::load_home;` par `use gu_app::home::{load_home, reset_home, save_home};`, remplacer la ligne `use gu_app::settings::{…};` par

```rust
use gu_app::settings::{
    input_config, load_settings, save_settings, ScreensaverKind, Settings, UiMode,
};
use gu_app::settings_edit::{apply_setting, reset, Effect};
use gu_app::themes::{self, ThemeEntry, ThemeView};
use gu_input::{Btn, InputHandle, Nav, PadKind, REMAP_ACTIONS, REMAP_BUTTONS};
```

et ajouter `HomeSpec, SystemEntry` à la liste importée de `gu_library`.

2. Champs de `AppState` (après `gate`) :

```rust
    input: Mutex<Option<InputHandle>>,
    /// Unreadable files of the last import (Settings › Library).
    warnings: Mutex<Vec<String>>,
```

et dans `AppState::new`, après `gate: Mutex::new(CodeGate::default()),` :

```rust
            input: Mutex::new(None),
            warnings: Mutex::new(Vec::new()),
```

3. Dans `import_now`, remplacer la boucle `for w in warnings { … }` par :

```rust
        for w in &warnings {
            tracing::warn!("import: {w}");
        }
        *locked(&self.warnings) = warnings;
```

4. Dans `home_rows`, remplacer `let (spec, warning) = load_home(&self.paths.home_path());` par :

```rust
        let (mut spec, warning) = load_home(&self.paths.home_path());
        let shapes = self.theme_view().theme.shapes;
        for r in &mut spec.rows {
            if r.shape.is_none() {
                r.shape = shapes.get(&r.kind).copied();
            }
        }
```

5. Rendre `require_full` public au crate (`pub(crate) fn require_full`), puis ajouter, avant `/// Log of the last game…` :

```rust
    pub fn set_input(&self, h: InputHandle) {
        *locked(&self.input) = Some(h);
    }

    fn apply_input(&self) {
        if let Some(h) = locked(&self.input).as_ref() {
            h.set_config(input_config(&self.settings()));
        }
    }

    /// Settings › Controls: buttons are reported instead of navigating.
    pub fn set_capture(&self, on: bool) {
        if let Some(h) = locked(&self.input).as_ref() {
            h.set_capture(on);
        }
    }

    pub fn input_map(&self) -> InputMap {
        let s = self.settings();
        let cfg = input_config(&s);
        InputMap {
            profiles: PadKind::ALL
                .iter()
                .map(|k| (k.as_str().to_string(), cfg.profile(*k).actions()))
                .collect(),
            customized: s.input.profiles.keys().cloned().collect(),
        }
    }

    /// "Start with Windows" follows the setting; also at startup (the executable may have moved).
    pub fn sync_autostart(&self) {
        #[cfg(windows)]
        {
            let want = self.settings().interface.start_with_windows;
            let r = std::env::current_exe().and_then(|exe| {
                gu_app::autostart::sync(&gu_app::autostart::UserRunKey, want, &exe)
            });
            if let Err(e) = r {
                tracing::warn!("start with Windows: {e}");
            }
        }
    }

    /// Redoes what a change needs; true when an import must run.
    fn apply_effects(&self, effects: &[Effect]) -> bool {
        let mut reimport = false;
        for e in effects {
            match e {
                Effect::Input => self.apply_input(),
                Effect::Autostart => self.sync_autostart(),
                Effect::Restriction => {
                    locked(&self.lib).set_restriction(modes::restriction(&self.settings()))
                }
                Effect::Reimport => {
                    *locked(&self.sources) = None;
                    reimport = true;
                }
            }
        }
        reimport
    }

    /// One setting by its path in `settings.json` (Full mode only).
    pub fn settings_set(
        &self,
        path: &str,
        value: serde_json::Value,
    ) -> anyhow::Result<SettingsChanged> {
        self.require_full()?;
        let (next, effects) =
            apply_setting(&self.settings(), path, value).map_err(anyhow::Error::msg)?;
        let saved = self.update_settings(|s| *s = next)?;
        let reimport = self.apply_effects(&effects);
        tracing::info!("setting {path} changed");
        Ok(SettingsChanged {
            settings: saved,
            reimport,
        })
    }

    /// Default settings, mode and code kept.
    pub fn settings_reset(&self) -> anyhow::Result<SettingsChanged> {
        self.require_full()?;
        let saved = self.update_settings(|s| {
            let r = reset(s);
            *s = r;
        })?;
        let reimport = self.apply_effects(&[
            Effect::Input,
            Effect::Autostart,
            Effect::Restriction,
            Effect::Reimport,
        ]);
        Ok(SettingsChanged {
            settings: saved,
            reimport,
        })
    }

    /// `btn` now does `action` on this kind of pad (swapped with the button that did it).
    pub fn remap_pad(&self, kind: &str, action: &str, btn: &str) -> anyhow::Result<InputMap> {
        let invalid = || anyhow!("setting_invalid:input.profiles");
        let k = PadKind::parse(kind).ok_or_else(invalid)?;
        let n = Nav::parse(action)
            .filter(|n| REMAP_ACTIONS.contains(n))
            .ok_or_else(invalid)?;
        let b = Btn::parse(btn)
            .filter(|b| REMAP_BUTTONS.contains(b))
            .ok_or_else(invalid)?;
        let s = self.settings();
        let mut p = input_config(&s).profile(k).clone();
        p.assign(b, n);
        let mut profiles = s.input.profiles;
        profiles.insert(kind.to_string(), p.to_stored());
        self.settings_set("input.profiles", serde_json::to_value(profiles)?)?;
        Ok(self.input_map())
    }

    /// Back to the default profile of this kind of pad.
    pub fn reset_pad(&self, kind: &str) -> anyhow::Result<InputMap> {
        let mut profiles = self.settings().input.profiles;
        profiles.remove(kind);
        self.settings_set("input.profiles", serde_json::to_value(profiles)?)?;
        Ok(self.input_map())
    }

    pub fn system_list(&self) -> anyhow::Result<Vec<SystemEntry>> {
        Ok(locked(&self.lib).all_systems()?)
    }

    /// `home.json` as used (the default when absent or broken).
    pub fn home_spec(&self) -> HomeSpec {
        load_home(&self.paths.home_path()).0
    }

    pub fn set_home_spec(&self, spec: &HomeSpec) -> anyhow::Result<()> {
        self.require_full()?;
        save_home(&self.paths.home_path(), spec).map_err(anyhow::Error::msg)
    }

    pub fn reset_home(&self) -> anyhow::Result<()> {
        self.require_full()?;
        Ok(reset_home(&self.paths.home_path())?)
    }

    pub fn themes(&self) -> Vec<ThemeEntry> {
        themes::list(&self.paths.themes_dir())
    }

    pub fn theme_view(&self) -> ThemeView {
        themes::load(&self.paths.themes_dir(), &self.settings().display.theme)
    }

    pub fn duplicate_theme(&self, from: &str, name: &str) -> anyhow::Result<String> {
        self.require_full()?;
        themes::duplicate(&self.paths.themes_dir(), from, name).map_err(anyhow::Error::msg)
    }

    pub fn set_theme_value(
        &self,
        id: &str,
        path: &str,
        value: serde_json::Value,
    ) -> anyhow::Result<ThemeView> {
        self.require_full()?;
        themes::set_value(&self.paths.themes_dir(), id, path, value).map_err(anyhow::Error::msg)
    }

    /// The active theme deleted: back to Salon.
    pub fn delete_theme(&self, id: &str) -> anyhow::Result<()> {
        self.require_full()?;
        themes::delete(&self.paths.themes_dir(), id).map_err(anyhow::Error::msg)?;
        if self.settings().display.theme == id {
            self.update_settings(|s| s.display.theme = themes::SALON.into())?;
        }
        Ok(())
    }

    /// A file of the active theme (fonts), for the media protocol.
    pub fn theme_file(&self, name: &str) -> Option<PathBuf> {
        themes::file(&self.paths.themes_dir(), &self.settings().display.theme, name)
    }

    pub fn event_scripts(&self) -> Vec<EventScripts> {
        let root = self.paths.scripts_dir();
        Event::ALL
            .iter()
            .map(|e| EventScripts {
                event: e.dir_name().into(),
                scripts: gu_events::scripts(&root, *e)
                    .iter()
                    .filter_map(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
                    .collect(),
            })
            .collect()
    }

    /// Runs the scripts of an event now, without a game (`GU_TEST=1`).
    pub fn test_event(&self, name: &str) -> anyhow::Result<Vec<ScriptReport>> {
        self.require_full()?;
        let ev = Event::parse(name).ok_or_else(|| anyhow!("unknown event {name}"))?;
        let timeout = Duration::from_secs(self.settings().events.timeout_s);
        let env = [("GU_TEST".to_string(), "1".to_string())];
        let out = gu_events::run(&self.paths.scripts_dir(), ev, None, &env, timeout);
        Ok(out
            .runs
            .into_iter()
            .map(|r| ScriptReport {
                script: r
                    .script
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                exit_code: r.exit_code,
                timed_out: r.timed_out,
                error: r.error,
                toasts: r.toasts,
            })
            .collect())
    }

    pub fn about(&self) -> About {
        let u = self.settings().updates;
        About {
            version: env!("CARGO_PKG_VERSION").into(),
            config_dir: self.paths.config_dir.display().to_string(),
            log_dir: self.paths.log_dir.display().to_string(),
            portable: self.paths.portable,
            updates_ready: u.enabled && !u.endpoint.is_empty(),
        }
    }

    /// `config`, `logs`, `scripts` or `themes`, created when missing.
    pub fn folder(&self, which: &str) -> anyhow::Result<PathBuf> {
        let p = match which {
            "config" => self.paths.config_dir.clone(),
            "logs" => self.paths.log_dir.clone(),
            "scripts" => self.paths.scripts_dir(),
            "themes" => self.paths.themes_dir(),
            _ => bail!("unknown folder {which}"),
        };
        std::fs::create_dir_all(&p)?;
        Ok(p)
    }

    pub fn import_warnings(&self) -> Vec<String> {
        locked(&self.warnings).clone()
    }
```

`Event` est déjà importé (`use gu_events::{Event, Outcome};`).

- [ ] **Step 5: Commandes**

Dans `src-tauri/src/commands.rs`, compléter les `use` :

```rust
use crate::events::{
    About, EventScripts, InputMap, LibraryChanged, ModeChange, ModeView, Screensaver,
    ScriptReport, SettingsChanged, UiSettings, UpdateInfo,
};
use gu_app::settings::Settings;
use gu_app::themes::{ThemeEntry, ThemeView};
```

(en gardant les autres) et ajouter `HomeSpec, SystemEntry` à l'import de `gu_library`. Puis, avant `#[tauri::command(async)] pub fn reimport` :

```rust
#[tauri::command(async)]
pub fn settings_get(app: AppHandle) -> Settings {
    app.state::<AppState>().settings()
}

/// One setting by its path; starts an import when the sources or consoles changed.
#[tauri::command(async)]
pub fn settings_set(
    app: AppHandle,
    path: String,
    value: serde_json::Value,
) -> CmdResult<SettingsChanged> {
    let r = app.state::<AppState>().settings_set(&path, value).map_err(err)?;
    if r.reimport {
        start_import(app.clone());
    }
    Ok(r)
}

#[tauri::command(async)]
pub fn settings_reset(app: AppHandle) -> CmdResult<SettingsChanged> {
    let r = app.state::<AppState>().settings_reset().map_err(err)?;
    if r.reimport {
        start_import(app.clone());
    }
    Ok(r)
}

#[tauri::command(async)]
pub fn input_map(app: AppHandle) -> InputMap {
    app.state::<AppState>().input_map()
}

#[tauri::command(async)]
pub fn input_capture(app: AppHandle, on: bool) {
    app.state::<AppState>().set_capture(on);
}

#[tauri::command(async)]
pub fn remap_pad(app: AppHandle, kind: String, action: String, btn: String) -> CmdResult<InputMap> {
    app.state::<AppState>()
        .remap_pad(&kind, &action, &btn)
        .map_err(err)
}

#[tauri::command(async)]
pub fn reset_pad(app: AppHandle, kind: String) -> CmdResult<InputMap> {
    app.state::<AppState>().reset_pad(&kind).map_err(err)
}

#[tauri::command(async)]
pub fn system_list(app: AppHandle) -> CmdResult<Vec<SystemEntry>> {
    app.state::<AppState>().system_list().map_err(err)
}

#[tauri::command(async)]
pub fn home_spec(app: AppHandle) -> HomeSpec {
    app.state::<AppState>().home_spec()
}

#[tauri::command(async)]
pub fn set_home_spec(app: AppHandle, spec: HomeSpec) -> CmdResult<()> {
    app.state::<AppState>().set_home_spec(&spec).map_err(err)
}

#[tauri::command(async)]
pub fn reset_home(app: AppHandle) -> CmdResult<()> {
    app.state::<AppState>().reset_home().map_err(err)
}

#[tauri::command(async)]
pub fn themes(app: AppHandle) -> Vec<ThemeEntry> {
    app.state::<AppState>().themes()
}

#[tauri::command(async)]
pub fn theme(app: AppHandle) -> ThemeView {
    app.state::<AppState>().theme_view()
}

#[tauri::command(async)]
pub fn duplicate_theme(app: AppHandle, from: String, name: String) -> CmdResult<String> {
    app.state::<AppState>()
        .duplicate_theme(&from, &name)
        .map_err(err)
}

#[tauri::command(async)]
pub fn set_theme_value(
    app: AppHandle,
    id: String,
    path: String,
    value: serde_json::Value,
) -> CmdResult<ThemeView> {
    app.state::<AppState>()
        .set_theme_value(&id, &path, value)
        .map_err(err)
}

#[tauri::command(async)]
pub fn delete_theme(app: AppHandle, id: String) -> CmdResult<()> {
    app.state::<AppState>().delete_theme(&id).map_err(err)
}

#[tauri::command(async)]
pub fn event_scripts(app: AppHandle) -> Vec<EventScripts> {
    app.state::<AppState>().event_scripts()
}

#[tauri::command(async)]
pub fn test_event(app: AppHandle, event: String) -> CmdResult<Vec<ScriptReport>> {
    app.state::<AppState>().test_event(&event).map_err(err)
}

#[tauri::command(async)]
pub fn about(app: AppHandle) -> About {
    app.state::<AppState>().about()
}

#[tauri::command(async)]
pub fn open_folder(app: AppHandle, which: String) -> CmdResult<()> {
    let p = app.state::<AppState>().folder(&which).map_err(err)?;
    gu_launcher::open_uri(&p.to_string_lossy())
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub fn import_warnings(app: AppHandle) -> Vec<String> {
    app.state::<AppState>().import_warnings()
}

#[tauri::command]
pub async fn check_update(app: AppHandle) -> CmdResult<Option<UpdateInfo>> {
    crate::updates::check(&app).await
}

#[tauri::command]
pub async fn install_update(app: AppHandle) -> CmdResult<()> {
    crate::updates::install(&app).await
}
```

Créer `src-tauri/src/updates.rs` provisoire (remplacé à la tâche 11) :

```rust
//! Updates (spec §13): switched on at task 11.

use crate::events::UpdateInfo;
use tauri::AppHandle;

pub async fn check(_app: &AppHandle) -> Result<Option<UpdateInfo>, String> {
    Err("updates_off".into())
}

pub async fn install(_app: &AppHandle) -> Result<(), String> {
    Err("updates_off".into())
}
```

et `serde_json.workspace = true` existe déjà dans `src-tauri/Cargo.toml`.

- [ ] **Step 6: Manettes : configuration réelle et capture**

Remplacer la fonction `start` de `src-tauri/src/input.rs` par :

```rust
pub fn start(app: AppHandle) {
    let state = app.state::<AppState>();
    let config = gu_app::settings::input_config(&state.settings());
    let handle = app.clone();
    let started = gu_input::spawn(config, move |ev| match ev {
        InputEvent::Nav(nav) => {
            if focused(&handle) {
                let _ = handle.emit("nav", nav);
            }
        }
        InputEvent::ExitCombo => {
            let state = handle.state::<AppState>();
            if state.settings().launch.exit_combo && state.request_stop() {
                tracing::info!("exit combo: closing the game");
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
        InputEvent::Button { btn, kind } => {
            let _ = handle.emit("pad_button", PadButton { btn, kind });
        }
    });
    match started {
        Ok(h) => state.set_input(h),
        Err(e) => tracing::warn!("gamepads unavailable: {e}"),
    }
}
```

et `use crate::events::{PadButton, PadChanged};` en tête.

- [ ] **Step 7: Enregistrer les commandes, démarrage**

Dans `src-tauri/src/main.rs` : ajouter `mod updates;` à la liste des modules, puis dans `generate_handler![…]`, après `commands::open_log,` :

```rust
            commands::settings_get,
            commands::settings_set,
            commands::settings_reset,
            commands::input_map,
            commands::input_capture,
            commands::remap_pad,
            commands::reset_pad,
            commands::system_list,
            commands::home_spec,
            commands::set_home_spec,
            commands::reset_home,
            commands::themes,
            commands::theme,
            commands::duplicate_theme,
            commands::set_theme_value,
            commands::delete_theme,
            commands::event_scripts,
            commands::test_event,
            commands::about,
            commands::open_folder,
            commands::import_warnings,
            commands::check_update,
            commands::install_update,
```

et dans `.setup(|app| { … })`, après `writer::start(handle.clone());` :

```rust
            let state = handle.state::<AppState>();
            state.sync_autostart();
            if state.settings().interface.start_fullscreen {
                if let Some(w) = handle.get_webview_window("main") {
                    let _ = w.set_fullscreen(true);
                }
            }
```

- [ ] **Step 8: Lancer les tests**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gameunite`
Expected: tous les tests passent **sauf** `theme_fonts_through_the_media_protocol` (la route `theme/` vient à la tâche 10) : le marquer `#[ignore]` le temps de cette tâche, ou faire les tâches 9 et 10 avant de lancer ce test.

- [ ] **Step 9: Commit**

```bash
export PATH="$HOME/.cargo/bin:$PATH"; cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings
git add crates/gu-events src-tauri ui/src/lib/bindings
git commit -m "feat(app): settings, pad remapping and capture, consoles, home, themes, events and about commands"
```

---

### Task 10: Polices du thème par le protocole, `home.json` relu à chaud

**Files:**
- Modify: `src-tauri/src/protocol.rs`
- Create: `src-tauri/src/watch.rs`
- Modify: `src-tauri/src/main.rs`
- Modify: `src-tauri/tauri.conf.json`

- [ ] **Step 1: Route `theme/`**

Dans `src-tauri/src/protocol.rs`, au début de `respond`, après `let uri = req.uri();` :

```rust
    // Files of the active theme (fonts): only that folder, only plain names.
    if let Some(name) = uri.path().strip_prefix("/theme/") {
        return match state.theme_file(name) {
            Some(p) => serve_file(&p, None),
            None => status(StatusCode::NOT_FOUND),
        };
    }
```

(`..%2Fsettings.json` arrive tel quel, avec `%2F` : `safe_file` le refuse car il commence par un point.)

Retirer le `#[ignore]` éventuel de `theme_fonts_through_the_media_protocol`.

- [ ] **Step 2: Surveillance de `home.json`**

Créer `src-tauri/src/watch.rs` :

```rust
//! `home.json` edited by hand is read again without a restart (spec §10.1): its date is
//! checked every 2 s and `home_changed` tells the interface.

use crate::state::AppState;
use std::path::Path;
use std::time::{Duration, SystemTime};
use tauri::{AppHandle, Emitter, Manager};

fn stamp(p: &Path) -> Option<SystemTime> {
    std::fs::metadata(p).and_then(|m| m.modified()).ok()
}

pub fn start(app: AppHandle) {
    let path = app.state::<AppState>().paths.home_path();
    let spawned = std::thread::Builder::new()
        .name("home-watch".into())
        .spawn(move || {
            let mut last = stamp(&path);
            loop {
                std::thread::sleep(Duration::from_secs(2));
                let now = stamp(&path);
                if now != last {
                    last = now;
                    let _ = app.emit("home_changed", ());
                }
            }
        });
    if let Err(e) = spawned {
        tracing::warn!("home.json watch: {e}");
    }
}
```

Dans `src-tauri/src/main.rs` : `mod watch;` et, dans `setup`, après `writer::start(handle.clone());`, `watch::start(handle.clone());`.

- [ ] **Step 3: Autoriser les polices dans la WebView**

Dans `src-tauri/tauri.conf.json`, remplacer `font-src 'self' data:` par `font-src 'self' data: http://gu.localhost gu:` dans la `csp`.

- [ ] **Step 4: Lancer les tests**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gameunite`
Expected: PASS (dont `theme_fonts_through_the_media_protocol`).

- [ ] **Step 5: Commit**

```bash
export PATH="$HOME/.cargo/bin:$PATH"; cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings
git add src-tauri
git commit -m "feat(app): theme fonts served from the active theme, home.json watched"
```

---

### Task 11: Mise à jour, installateur, CI

**Files:**
- Modify: `Cargo.toml`, `src-tauri/Cargo.toml`
- Modify: `src-tauri/src/updates.rs`, `src-tauri/src/main.rs`
- Modify: `src-tauri/tauri.conf.json`
- Modify: `.github/workflows/ci.yml`

- [ ] **Step 1: Dépendance**

Dans `Cargo.toml`, `[workspace.dependencies]`, après `tauri-plugin-single-instance = "2"` : `tauri-plugin-updater = "2"`. Dans `src-tauri/Cargo.toml`, `[dependencies]`, après `tauri-plugin-single-instance.workspace = true` : `tauri-plugin-updater.workspace = true`.

- [ ] **Step 2: Clé de signature**

```bash
mkdir -p "$USERPROFILE/.tauri" && npm run tauri signer generate -- --ci -w "$USERPROFILE/.tauri/gameunite.key" && cat "$USERPROFILE/.tauri/gameunite.key.pub"
```

Expected : deux fichiers dans `%USERPROFILE%\.tauri\` ; la dernière ligne affichée est la clé publique (une longue chaîne base64). **La clé privée ne va jamais dans le dépôt.** Demander à Wabfall de la ranger dans le gestionnaire de mots de passe (« GameUnite → clé de signature des mises à jour ») par le presse-papiers (`clip < "$USERPROFILE/.tauri/gameunite.key"`), puis de confirmer avant de continuer.

- [ ] **Step 3: Configuration Tauri**

Dans `src-tauri/tauri.conf.json` :

1. remplacer le bloc `"bundle": { … }` par :

```json
  "bundle": {
    "active": true,
    "targets": ["nsis"],
    "publisher": "GameUnite",
    "copyright": "© 2026 Wabfall",
    "category": "Game",
    "shortDescription": "Interface de salon pour lancer ses jeux à la manette",
    "icon": ["icons/32x32.png", "icons/128x128.png", "icons/128x128@2x.png", "icons/icon.ico"],
    "windows": {
      "webviewInstallMode": { "type": "downloadBootstrapper" },
      "nsis": {
        "installMode": "currentUser",
        "languages": ["French", "English"],
        "displayLanguageSelector": false,
        "startMenuFolder": "GameUnite"
      }
    }
  },
  "plugins": {
    "updater": {
      "pubkey": "<CLÉ PUBLIQUE DE L'ÉTAPE 2>",
      "endpoints": [],
      "windows": { "installMode": "passive" }
    }
  }
```

en remplaçant `<CLÉ PUBLIQUE DE L'ÉTAPE 2>` par la chaîne affichée à l'étape 2. `createUpdaterArtifacts` reste absent (faux) : la construction ne demande pas la clé privée.

- [ ] **Step 4: Vérification et installation des mises à jour**

Remplacer `src-tauri/src/updates.rs` par :

```rust
//! Updates (spec §13): `tauri-plugin-updater`, off until `updates.enabled` and an `https://`
//! endpoint are set (the repository is private). Signature checked with the public key of
//! `tauri.conf.json`.

use crate::events::UpdateInfo;
use crate::state::AppState;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_updater::{Update, UpdaterExt};

async fn find(app: &AppHandle) -> Result<Option<Update>, String> {
    let u = app.state::<AppState>().settings().updates;
    if !u.enabled || u.endpoint.is_empty() {
        return Err("updates_off".into());
    }
    let url = tauri::Url::parse(&u.endpoint)
        .map_err(|_| "setting_invalid:updates.endpoint".to_string())?;
    let updater = app
        .updater_builder()
        .endpoints(vec![url])
        .map_err(|e| e.to_string())?
        .build()
        .map_err(|e| e.to_string())?;
    updater.check().await.map_err(|e| e.to_string())
}

pub async fn check(app: &AppHandle) -> Result<Option<UpdateInfo>, String> {
    Ok(find(app).await?.map(|u| UpdateInfo {
        version: u.version.clone(),
        notes: u.body.clone(),
    }))
}

/// Downloads, installs (NSIS, passive) and restarts.
pub async fn install(app: &AppHandle) -> Result<(), String> {
    let Some(u) = find(app).await? else {
        return Err("update_none".into());
    };
    u.download_and_install(|_, _| {}, || {})
        .await
        .map_err(|e| e.to_string())?;
    tracing::info!("update {} installed, restarting", u.version);
    app.restart()
}

/// At startup, when switched on: `update_available` if a version is waiting.
pub fn check_at_startup(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        match check(&app).await {
            Ok(Some(info)) => {
                let _ = app.emit("update_available", info);
            }
            Ok(None) => {}
            Err(e) if e == "updates_off" => {}
            Err(e) => tracing::warn!("update check: {e}"),
        }
    });
}
```

(Si `endpoints` ne renvoie pas de `Result` dans la version de `tauri-plugin-updater` installée, retirer son `.map_err(|e| e.to_string())?`.)

Dans `src-tauri/src/main.rs` : après le plugin `single_instance`, `.plugin(tauri_plugin_updater::Builder::new().build())` ; dans `setup`, après `watch::start(handle.clone());`, `updates::check_at_startup(handle.clone());`.

- [ ] **Step 5: CI**

Dans `.github/workflows/ci.yml`, remplacer la dernière ligne `- run: npm run tauri build -- --no-bundle` par :

```yaml
      - run: npm run tauri build
      - uses: actions/upload-artifact@v4
        with:
          name: gameunite-setup
          path: target/release/bundle/nsis/*.exe
          if-no-files-found: error
```

- [ ] **Step 6: Construire l'installateur**

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gameunite && npm run tauri build && ls target/release/bundle/nsis/`
Expected : tests PASS ; `GameUnite_0.1.0_x64-setup.exe` présent.

- [ ] **Step 7: Commit**

```bash
export PATH="$HOME/.cargo/bin:$PATH"; cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings
git add Cargo.toml Cargo.lock src-tauri .github/workflows/ci.yml
git commit -m "feat(app): per-user NSIS installer, updater wired but off, installer built by CI"
```

---

### Task 12: Interface : appels, thème et affichage appliqués

**Files:**
- Modify: `ui/src/lib/api.ts`, `ui/src/lib/media.ts`
- Create: `ui/src/lib/theme.ts`, `ui/src/lib/theme.test.ts`
- Create: `ui/src/lib/display.ts`, `ui/src/lib/display.test.ts`
- Modify: `ui/src/lib/ui.svelte.ts`, `ui/src/main.ts`, `ui/src/App.svelte`
- Modify: `ui/src/styles/salon.css`
- Modify: `ui/src/lib/i18n/fr.json`, `ui/src/lib/i18n/en.json`

- [ ] **Step 1: Appels du cœur**

Dans `ui/src/lib/api.ts`, ajouter les imports de types :

```ts
import type { About } from "./bindings/About";
import type { EventScripts } from "./bindings/EventScripts";
import type { HomeSpec } from "./bindings/HomeSpec";
import type { InputMap } from "./bindings/InputMap";
import type { PadButton } from "./bindings/PadButton";
import type { ScriptReport } from "./bindings/ScriptReport";
import type { Settings } from "./bindings/Settings";
import type { SettingsChanged } from "./bindings/SettingsChanged";
import type { SystemEntry } from "./bindings/SystemEntry";
import type { ThemeEntry } from "./bindings/ThemeEntry";
import type { ThemeView } from "./bindings/ThemeView";
import type { UpdateInfo } from "./bindings/UpdateInfo";
```

dans l'objet `api`, après `reimport` :

```ts
  settings: () => invoke<Settings>("settings_get"),
  /** One setting by its path in settings.json (`launch.killAfterS`). */
  setSetting: (path: string, value: unknown) => invoke<SettingsChanged>("settings_set", { path, value }),
  resetSettings: () => invoke<SettingsChanged>("settings_reset"),
  inputMap: () => invoke<InputMap>("input_map"),
  inputCapture: (on: boolean) => invoke<void>("input_capture", { on }),
  remapPad: (kind: string, action: string, btn: string) => invoke<InputMap>("remap_pad", { kind, action, btn }),
  resetPad: (kind: string) => invoke<InputMap>("reset_pad", { kind }),
  systemList: () => invoke<SystemEntry[]>("system_list"),
  homeSpec: () => invoke<HomeSpec>("home_spec"),
  setHomeSpec: (spec: HomeSpec) => invoke<void>("set_home_spec", { spec }),
  resetHome: () => invoke<void>("reset_home"),
  themes: () => invoke<ThemeEntry[]>("themes"),
  theme: () => invoke<ThemeView>("theme"),
  duplicateTheme: (from: string, name: string) => invoke<string>("duplicate_theme", { from, name }),
  setThemeValue: (id: string, path: string, value: unknown) =>
    invoke<ThemeView>("set_theme_value", { id, path, value }),
  deleteTheme: (id: string) => invoke<void>("delete_theme", { id }),
  eventScripts: () => invoke<EventScripts[]>("event_scripts"),
  testEvent: (event: string) => invoke<ScriptReport[]>("test_event", { event }),
  about: () => invoke<About>("about"),
  openFolder: (which: "config" | "logs" | "scripts" | "themes") => invoke<void>("open_folder", { which }),
  importWarnings: () => invoke<string[]>("import_warnings"),
  checkUpdate: () => invoke<UpdateInfo | null>("check_update"),
  installUpdate: () => invoke<void>("install_update"),
```

et dans `events`, après `toast` :

```ts
  padButton: on<PadButton>("pad_button"),
  homeChanged: on<null>("home_changed"),
  updateAvailable: on<UpdateInfo>("update_available"),
```

Dans `ui/src/lib/media.ts`, exporter la base : remplacer `const BASE =` par `export const MEDIA_BASE =` et `${BASE}` par `${MEDIA_BASE}`.

- [ ] **Step 2: Écrire les tests (ils échouent)**

Créer `ui/src/lib/theme.test.ts` :

```ts
import { describe, expect, it } from "vitest";
import type { ThemeView } from "./bindings/ThemeView";
import { applyTheme, fontFaces } from "./theme";

const view = (over: Partial<ThemeView> = {}): ThemeView =>
  ({
    id: "bleu",
    name: "Bleu",
    builtin: false,
    vars: { "--accent": "#4da3ff", "--k-tile": "1.15" },
    fonts: [{ family: "Titre", file: "titre.woff2" }],
    css: ".tile { outline: 0; }",
    videos: true,
    reducedMotion: false,
    theme: {} as ThemeView["theme"],
    warning: null,
    ...over,
  }) as ThemeView;

describe("theme", () => {
  it("writes font faces served by the media protocol", () => {
    expect(fontFaces(view(), "http://gu.localhost/")).toBe(
      '@font-face { font-family: "Titre"; src: url("http://gu.localhost/theme/titre.woff2"); font-display: swap; }',
    );
  });

  it("applies variables, fonts and CSS, and removes the previous theme's", () => {
    applyTheme(view());
    const root = document.documentElement;
    expect(root.style.getPropertyValue("--accent")).toBe("#4da3ff");
    expect(document.getElementById("gu-theme-css")?.textContent).toContain("outline");
    expect(document.getElementById("gu-theme-fonts")?.textContent).toContain("Titre");
    applyTheme(view({ vars: { "--accent": "#fff" }, fonts: [], css: null, reducedMotion: true }));
    expect(root.style.getPropertyValue("--k-tile")).toBe("");
    expect(document.getElementById("gu-theme-css")?.textContent).toBe("");
    expect(document.body.classList.contains("reduced")).toBe(true);
  });
});
```

Créer `ui/src/lib/display.test.ts` :

```ts
import { describe, expect, it } from "vitest";
import { densityScale, displayVars } from "./display";

describe("display", () => {
  it("density: automatic by height, or chosen", () => {
    expect(densityScale("auto", 700)).toBe(0.9);
    expect(densityScale("auto", 1440)).toBe(1);
    expect(densityScale("large", 700)).toBe(1.15);
    expect(densityScale("compact", 2160)).toBe(0.9);
  });

  it("text scale and safe margins", () => {
    expect(displayVars({ theme: "salon", density: "normal", textScale: 115, overscan: 3 }, 1920, 1080)).toEqual({
      "--k": "1",
      "--fs": "1.15",
      "--os-x": "58px",
      "--os-y": "32px",
    });
    expect(displayVars({ theme: "salon", density: "auto", textScale: 100, overscan: 9 }, 1000, 1000)["--os-x"]).toBe(
      "50px",
    );
  });
});
```

Run: `npm --prefix ui test`
Expected: FAIL (modules `./theme` et `./display` absents).

- [ ] **Step 3: Implémenter**

Créer `ui/src/lib/theme.ts` :

```ts
import type { ThemeView } from "./bindings/ThemeView";
import { MEDIA_BASE } from "./media";

/** `@font-face` rules of the theme's fonts, served from the active theme's folder. */
export function fontFaces(view: Pick<ThemeView, "fonts">, base = MEDIA_BASE): string {
  return view.fonts
    .map((f) => `@font-face { font-family: "${f.family}"; src: url("${base}theme/${f.file}"); font-display: swap; }`)
    .join("\n");
}

let applied: string[] = [];

function style(doc: Document, id: string, text: string): void {
  let el = doc.getElementById(id) as HTMLStyleElement | null;
  if (!el) {
    el = doc.createElement("style");
    el.id = id;
    doc.head.appendChild(el);
  }
  el.textContent = text;
}

/** Variables on `:root`, then the fonts, then `theme.css` (after the base CSS); the previous
 * theme's variables are removed first. */
export function applyTheme(view: ThemeView, doc: Document = document): void {
  const root = doc.documentElement;
  for (const k of applied) root.style.removeProperty(k);
  applied = [];
  for (const [k, v] of Object.entries(view.vars)) {
    if (v === undefined) continue;
    root.style.setProperty(k, v);
    applied.push(k);
  }
  style(doc, "gu-theme-fonts", fontFaces(view));
  style(doc, "gu-theme-css", view.css ?? "");
  doc.body.classList.toggle("reduced", view.reducedMotion);
}
```

Créer `ui/src/lib/display.ts` :

```ts
import type { Density } from "./bindings/Density";
import type { DisplaySettings } from "./bindings/DisplaySettings";

const SCALE: Record<Exclude<Density, "auto">, number> = { compact: 0.9, normal: 1, large: 1.15 };

/** Tile size factor; `auto`: compact under 820 px of height (spec §10.3). */
export function densityScale(d: Density, height: number): number {
  if (d === "auto") return height < 820 ? SCALE.compact : SCALE.normal;
  return SCALE[d];
}

export function displayVars(d: DisplaySettings, w: number, h: number): Record<string, string> {
  const os = Math.max(0, Math.min(5, d.overscan)) / 100;
  return {
    "--k": String(densityScale(d.density, h)),
    "--fs": String(d.textScale / 100),
    "--os-x": `${Math.round(w * os)}px`,
    "--os-y": `${Math.round(h * os)}px`,
  };
}

export function applyDisplay(d: DisplaySettings, win: Window = window): void {
  const doc = win.document;
  for (const [k, v] of Object.entries(displayVars(d, win.innerWidth, win.innerHeight))) {
    doc.documentElement.style.setProperty(k, v);
  }
  doc.body.classList.toggle("overscan", d.overscan > 0);
}
```

- [ ] **Step 4: Variables CSS du thème et de l'affichage**

Dans `ui/src`, lancer ces remplacements mécaniques sur `styles/salon.css` :

```bash
cd ui/src/styles
perl -0pi -e 's/rgba\(11,\s*12,\s*16,\s*/rgba(var(--ink-rgb), /g; s/rgba\(244,\s*245,\s*247,\s*/rgba(var(--fg-rgb), /g' salon.css
perl -0pi -e 's/background: var\(--fg\); color: var\(--ink\);/background: var(--accent); color: var(--on-accent);/g' salon.css
perl -0pi -e 's/font-size:\s*(clamp\([^;}]*\)|\d+(?:\.\d+)?px)/font-size: calc($1 * var(--fs))/g' salon.css
perl -0pi -e 's/border-radius:\s*(\d+(?:\.\d+)?)px(?=\s*[;}])/border-radius: calc($1px * var(--rk))/g' salon.css
perl -0pi -e 's/filter: blur\(18px\) saturate\(1\.3\) brightness\(\.75\)/filter: blur(var(--bg-blur)) saturate(1.3) brightness(var(--bg-dim))/' salon.css
grep -c 'var(--fs)' salon.css; grep -c 'var(--ink-rgb)' salon.css; grep -n 'var(--accent)' salon.css | head
cd -
```

Expected : plusieurs dizaines de `var(--fs)` et de `var(--ink-rgb)`, six règles `.f` en `var(--accent)` (onglet, « voir tout », pastille, touche, bouton, option).

Puis, dans le bloc `:root` en tête du fichier, remplacer les lignes `--tile-w`, `--poster-w`, `--sys-w` et `--anchor` par :

```css
  --ink-rgb: 11, 12, 16;
  --fg-rgb: 244, 245, 247;
  --accent: var(--fg);
  --on-accent: var(--ink);
  /* density (display) × size of the theme */
  --k: 1;
  --k-tile: 1;
  --k-poster: 1;
  --k-sys: 1;
  --fs: 1;
  --rk: 1;
  --bg-blur: 18px;
  --bg-dim: .75;
  --anchor-base: 55vh;
  --os-x: 0px;
  --os-y: 0px;
  --tile-w: calc(clamp(210px, 21vw, 380px) * var(--k) * var(--k-tile));
  --poster-w: calc(clamp(112px, 10.2vw, 190px) * var(--k) * var(--k-poster));
  --sys-w: calc(clamp(132px, 12vw, 220px) * var(--k) * var(--k-sys));
  --anchor: var(--anchor-base);
```

et à la fin du fichier :

```css
/* ---------- jalon 5 : affichage, thème ---------- */
/* Safe margins: the interface keeps out of the edges a TV crops; `transform` makes the fixed
   elements of the views place themselves inside #app. */
body.overscan #app { position: fixed; inset: var(--os-y) var(--os-x); transform: translateZ(0); overflow: hidden; }
body.reduced *, body.reduced *::before, body.reduced *::after { transition-duration: .01ms !important; animation-duration: .01ms !important; }
```

- [ ] **Step 5: État partagé**

Dans `ui/src/lib/ui.svelte.ts` :

1. Imports :

```ts
import type { InputMap } from "./bindings/InputMap";
import type { Nav } from "./bindings/Nav";
import type { PreviewSound } from "./bindings/PreviewSound";
import type { Settings } from "./bindings/Settings";
import type { ThemeView } from "./bindings/ThemeView";
import { applyDisplay } from "./display";
import { applyTheme } from "./theme";
```

2. Champs, après `saverDelayMin = 10;` :

```ts
  /** settings.json as the core has it (null until read). */
  settings = $state<Settings | null>(null);
  inputMap = $state<InputMap | null>(null);
  theme = $state<ThemeView | null>(null);
  /** home.json changed (editor or by hand): the home reloads. */
  homeVersion = $state(0);
  /** Lists of the settings screen to read again (themes, collections…). */
  settingsVersion = $state(0);
  /** Set by a view that takes some commands for itself (home editor); true: handled. */
  navHook: ((n: Nav) => boolean) | null = null;
```

3. Méthodes, avant `firstGesture()` :

```ts
  /** Preview videos: the setting and the theme both allow them. */
  get previewsOn(): boolean {
    return (this.settings?.interface.previews ?? true) && (this.theme?.videos ?? true);
  }

  get previewDelay(): number {
    return this.settings?.interface.previewDelayMs ?? 1300;
  }

  /** Settings read from the core: what the interface uses at once. */
  applySettings(s: Settings): void {
    const before = this.settings;
    this.settings = s;
    this.confirmEast = s.input.nintendoConfirmEast;
    this.pauseInterface = s.launch.pauseInterface;
    this.saverDelayMin = s.screensaver.delayMin;
    applyDisplay(s.display);
    if (!before || before.interface.previewSound !== s.interface.previewSound) this.initSound(s.interface.previewSound);
  }

  /** `always` / `never` decide now; `auto` waits for the first action (WebView rule). */
  initSound(policy: PreviewSound): void {
    if (policy === "auto") {
      this.soundChosen = false;
      return;
    }
    this.soundChosen = true;
    this.sound = policy === "always";
  }

  async reloadTheme(): Promise<void> {
    try {
      const v = await api.theme();
      applyTheme(v);
      this.theme = v;
      if (v.warning) this.notify(t("theme.broken"));
      this.homeVersion++;
    } catch (e) {
      this.notify(this.errorText(e));
    }
  }

  /** One setting; the interface follows at once. False when refused (the reason is shown). */
  async setSetting(path: string, value: unknown): Promise<boolean> {
    try {
      const r = await api.setSetting(path, value);
      this.applySettings(r.settings);
      if (r.reimport) this.importing = true;
      if (path.startsWith("input.")) this.inputMap = await api.inputMap();
      if (path === "display.theme") await this.reloadTheme();
      if (path === "language") location.reload();
      return true;
    } catch (e) {
      this.notify(this.errorText(e));
      return false;
    }
  }
```

4. Remplacer `errorText` par (les codes `setting_invalid:launch.killAfterS`, `row_collection:2`… prennent le texte de leur préfixe) :

```ts
  /** A refusal code from the core (`name_taken`, `setting_invalid:<path>`…) in words; any
   * other error as it is. */
  errorText(e: unknown): string {
    const s = String(e);
    for (const k of [s, s.split(":")[0]]) {
      const text = t(`error.${k}`);
      if (text !== `error.${k}`) return text;
    }
    return s;
  }
```

- [ ] **Step 6: Démarrage**

Remplacer `start` dans `ui/src/main.ts` par :

```ts
async function start(): Promise<void> {
  const [settings, full, theme, map] = await Promise.all([
    api.uiSettings().catch(() => null),
    api.settings().catch(() => null),
    api.theme().catch(() => null),
    api.inputMap().catch(() => null),
  ]);
  setLanguage(settings?.language);
  ui.confirmEast = settings?.nintendoConfirmEast ?? true;
  ui.pauseInterface = settings?.pauseInterface ?? true;
  ui.startHidden = settings?.startHidden ?? false;
  ui.mode = (settings?.mode as typeof ui.mode | undefined) ?? "full";
  ui.saverDelayMin = settings?.screensaverDelayMin ?? 10;
  if (full) ui.applySettings(full);
  if (theme) {
    applyTheme(theme);
    ui.theme = theme;
  }
  if (map) ui.inputMap = map;
  mount(App, { target: document.getElementById("app")! });
  if (theme?.warning) ui.notify(t("theme.broken"));
  window.addEventListener("resize", () => {
    if (ui.settings) applyDisplay(ui.settings.display);
  });
}
```

avec `import { applyDisplay } from "./lib/display";`, `import { applyTheme } from "./lib/theme";` et `t` ajouté à l'import de `./lib/i18n`.

Dans `ui/src/App.svelte`, dans `onMount`, ajouter à la liste `unlisten` :

```ts
      events.homeChanged(() => ui.homeVersion++),
      events.updateAvailable((u) => ui.notify(t("update.available", { v: u.version }))),
```

Dans `ui/src/views/Home.svelte`, dans l'effet « On start and after each import », ajouter `void ui.homeVersion;`.

- [ ] **Step 7: Textes**

Ajouter à la fin de `ui/src/lib/i18n/fr.json` (virgule après la dernière entrée existante) :

```json
  "theme.broken": "Thème illisible : Salon est utilisé à la place",
  "update.available": "GameUnite {v} est disponible (Réglages › À propos)",
  "error.setting_invalid": "Valeur refusée",
  "error.setting_unknown": "Réglage inconnu",
  "error.setting_locked": "Ce réglage se change par Mode… et le code",
  "error.theme_invalid": "Thème invalide",
  "error.theme_builtin": "Les thèmes fournis ne se modifient pas : duplique-le d'abord",
  "error.theme_name_invalid": "Nom de thème refusé (1 à 40 caractères)",
  "error.updates_off": "Mises à jour désactivées",
  "error.update_none": "GameUnite est à jour"
```

et à `en.json` :

```json
  "theme.broken": "Unreadable theme: Salon is used instead",
  "update.available": "GameUnite {v} is available (Settings › About)",
  "error.setting_invalid": "Value refused",
  "error.setting_unknown": "Unknown setting",
  "error.setting_locked": "This setting changes through Mode… and the code",
  "error.theme_invalid": "Invalid theme",
  "error.theme_builtin": "Built-in themes cannot be changed: duplicate it first",
  "error.theme_name_invalid": "Theme name refused (1 to 40 characters)",
  "error.updates_off": "Updates are switched off",
  "error.update_none": "GameUnite is up to date"
```

- [ ] **Step 8: Vérifier**

Run: `npm --prefix ui run check && npm --prefix ui test && npm --prefix ui run build`
Expected: PASS. Puis `npm run tauri dev` : l'interface est identique à avant (Salon = valeurs d'origine) ; dans les outils de développement (F12), `document.documentElement.style` montre `--accent`, `--k`, `--fs`.

- [ ] **Step 9: Commit**

```bash
git add ui
git commit -m "feat(ui): settings, theme and display applied as CSS variables; core calls for milestone 5"
```

---

### Task 13: Interface : clavier remappable, glyphes du bouton réel

**Files:**
- Create: `ui/src/lib/keymap.ts`, `ui/src/lib/keymap.test.ts`
- Modify: `ui/src/lib/glyphs.ts`, `ui/src/lib/glyphs.test.ts`, `ui/src/lib/code.ts`, `ui/src/lib/code.test.ts`
- Modify: `ui/src/lib/ui.svelte.ts`, `ui/src/App.svelte`
- Modify: `ui/src/components/Hints.svelte`, `ui/src/components/Screensaver.svelte`, `ui/src/components/CodeModal.svelte`

- [ ] **Step 1: Écrire les tests (ils échouent)**

Créer `ui/src/lib/keymap.test.ts` :

```ts
import { describe, expect, it } from "vitest";
import { actionOf, assignKey, keyMap, keyName } from "./keymap";

describe("keymap", () => {
  it("names keys", () => {
    expect(keyName({ key: "f", shiftKey: false })).toBe("F");
    expect(keyName({ key: " ", shiftKey: false })).toBe("Space");
    expect(keyName({ key: "Tab", shiftKey: true })).toBe("Shift+Tab");
    expect(keyName({ key: "F10", shiftKey: false })).toBe("F10");
  });

  it("defaults, then the settings", () => {
    const m = keyMap(undefined);
    expect(actionOf(m, "F")).toBe("favorite");
    expect(actionOf(m, "Shift+Tab")).toBe("tab_prev");
    expect(actionOf(m, "X")).toBeNull();
    const custom = keyMap({ favorite: ["G"] });
    expect(actionOf(custom, "G")).toBe("favorite");
    expect(actionOf(custom, "F")).toBeNull();
  });

  it("a key does one action: assigning takes it from the others", () => {
    const stored = assignKey(keyMap(undefined), "favorite", "R");
    const m = keyMap(stored);
    expect(m.favorite).toEqual(["R"]);
    expect(m.select).toEqual([]);
    expect(actionOf(m, "R")).toBe("favorite");
  });
});
```

Remplacer `ui/src/lib/glyphs.test.ts` par :

```ts
import { expect, it } from "vitest";
import type { PadKind } from "./bindings/PadKind";
import { defaultActions, glyph, type GlyphCtx } from "./glyphs";
import { keyMap } from "./keymap";

const ctx = (kind: PadKind | "keyboard", over: Partial<GlyphCtx> = {}): GlyphCtx => ({
  kind,
  labels: kind === "keyboard" ? "xbox" : kind,
  actions: kind === "keyboard" ? {} : defaultActions(kind, true),
  keys: keyMap(undefined),
  ...over,
});

it("labels buttons by pad", () => {
  expect(glyph(ctx("xbox"), "accept")).toBe("A");
  expect(glyph(ctx("playstation"), "accept")).toBe("✕");
  expect(glyph(ctx("playstation"), "favorite")).toBe("△");
  expect(glyph(ctx("nintendo"), "accept")).toBe("A");
  expect(glyph(ctx("nintendo"), "back")).toBe("B");
  expect(glyph(ctx("nintendo", { actions: defaultActions("nintendo", false) }), "accept")).toBe("B");
  expect(glyph(ctx("keyboard"), "back")).toBe("Esc");
  expect(glyph(ctx("xbox"), "tabs")).toBe("LB RB");
  expect(glyph(ctx("keyboard"), "letters")).toBe("PgUp PgDn");
});

it("follows remapping and the glyph style", () => {
  expect(glyph(ctx("xbox", { actions: { ...defaultActions("xbox", true), favorite: "west" } }), "favorite")).toBe("X");
  expect(glyph(ctx("xbox", { labels: "playstation" }), "accept")).toBe("✕");
  expect(glyph(ctx("keyboard", { keys: { ...keyMap(undefined), favorite: ["G"] } }), "favorite")).toBe("G");
});
```

Dans `ui/src/lib/code.test.ts`, remplacer le premier `it` par :

```ts
  it("shows each key with the pad's glyph", () => {
    const pad = (kind: "xbox" | "playstation" | "nintendo") => ({
      kind,
      labels: kind,
      actions: defaultActions(kind, true),
      keys: keyMap(undefined),
    });
    expect(codeGlyph("up", pad("xbox"))).toBe("↑");
    expect(codeGlyph("accept", pad("playstation"))).toBe("✕");
    expect(codeGlyph("tab_next", pad("nintendo"))).toBe("R");
    expect(codeGlyph("tab_prev", { kind: "keyboard", labels: "xbox", actions: {}, keys: keyMap(undefined) })).toBe("⇧Tab");
  });
```

avec `import { defaultActions } from "./glyphs";` et `import { keyMap } from "./keymap";`.

Run: `npm --prefix ui test`
Expected: FAIL.

- [ ] **Step 2: Clavier**

Créer `ui/src/lib/keymap.ts` :

```ts
import type { Nav } from "./bindings/Nav";

/** Same list as the core (`gu_app::settings::KEY_ACTIONS`). */
export const KEY_ACTIONS = [
  "accept",
  "back",
  "favorite",
  "sound",
  "tab_prev",
  "tab_next",
  "page_prev",
  "page_next",
  "menu",
  "select",
  "fullscreen",
] as const;
export type KeyAction = (typeof KEY_ACTIONS)[number];
export type KeyMap = Record<KeyAction, string[]>;

export const DEFAULT_KEYS: KeyMap = {
  accept: ["Enter", "Space"],
  back: ["Escape", "Backspace"],
  favorite: ["F"],
  sound: ["M"],
  tab_prev: ["Shift+Tab"],
  tab_next: ["Tab"],
  page_prev: ["PageUp"],
  page_next: ["PageDown"],
  menu: ["F10", "ContextMenu"],
  select: ["R"],
  fullscreen: ["F11"],
};

/** Always active whatever the settings: the dialogs and the lists rely on them. */
export const FIXED: Record<string, Nav> = {
  ArrowUp: "up",
  ArrowDown: "down",
  ArrowLeft: "left",
  ArrowRight: "right",
  Enter: "accept",
  Escape: "back",
};

/** `F`, `Space`, `Shift+Tab`, `F10`… (letters in capitals; Shift counts only with Tab). */
export function keyName(e: { key: string; shiftKey: boolean }): string {
  const k = e.key === " " ? "Space" : e.key.length === 1 ? e.key.toUpperCase() : e.key;
  return e.shiftKey && k === "Tab" ? "Shift+Tab" : k;
}

/** The settings' keys (`input.keyboard`, whole map once changed) over the defaults. */
export function keyMap(stored: { [k in string]?: string[] } | undefined): KeyMap {
  const m = { ...DEFAULT_KEYS };
  for (const a of KEY_ACTIONS) {
    const s = stored?.[a];
    if (s) m[a] = s;
  }
  return m;
}

export function actionOf(map: KeyMap, name: string): KeyAction | null {
  return KEY_ACTIONS.find((a) => map[a].includes(name)) ?? null;
}

/** `key` now does `action` alone; returns the whole map to store in `input.keyboard`. */
export function assignKey(current: KeyMap, action: KeyAction, key: string): KeyMap {
  const out = {} as KeyMap;
  for (const a of KEY_ACTIONS) out[a] = a === action ? [key] : current[a].filter((k) => k !== key);
  return out;
}

const PRETTY: Record<string, string> = {
  Enter: "⏎",
  Escape: "Esc",
  "Shift+Tab": "⇧Tab",
  PageUp: "PgUp",
  PageDown: "PgDn",
  Space: "␣",
  ContextMenu: "☰",
  Backspace: "⌫",
};

export const prettyKey = (k: string): string => PRETTY[k] ?? k;
```

- [ ] **Step 3: Glyphes**

Remplacer `ui/src/lib/glyphs.ts` par :

```ts
import type { Btn } from "./bindings/Btn";
import type { PadKind } from "./bindings/PadKind";
import { prettyKey, type KeyAction, type KeyMap } from "./keymap";

export type Action = "accept" | "back" | "favorite" | "sound" | "tabs" | "menu" | "select" | "letters";

/** What is printed on each button (by position) of each kind of pad. */
const BUTTONS: Record<PadKind, Partial<Record<Btn, string>>> = {
  xbox: { south: "A", east: "B", west: "X", north: "Y", lb: "LB", rb: "RB", lt: "LT", rt: "RT", start: "☰", select: "⧉", l3: "L3", r3: "R3" },
  playstation: { south: "✕", east: "○", west: "□", north: "△", lb: "L1", rb: "R1", lt: "L2", rt: "R2", start: "Options", select: "Share", l3: "L3", r3: "R3" },
  nintendo: { south: "B", east: "A", west: "Y", north: "X", lb: "L", rb: "R", lt: "ZL", rt: "ZR", start: "+", select: "−", l3: "L3", r3: "R3" },
  generic: { south: "A", east: "B", west: "X", north: "Y", lb: "LB", rb: "RB", lt: "LT", rt: "RT", start: "Start", select: "Select", l3: "L3", r3: "R3" },
};

export const buttonLabel = (labels: PadKind, btn: Btn): string => BUTTONS[labels][btn] ?? btn;

/** Default profile (same as `gu_input::Profile::default_for`): action → button. */
export function defaultActions(kind: PadKind, confirmEast: boolean): Record<string, Btn> {
  const swap = kind === "nintendo" && confirmEast;
  return {
    accept: swap ? "east" : "south",
    back: swap ? "south" : "east",
    favorite: "north",
    sound: "west",
    tab_prev: "lb",
    tab_next: "rb",
    page_prev: "lt",
    page_next: "rt",
    menu: "start",
    select: "select",
  };
}

/** `kind`: the device; `labels`: whose button names to print; `actions`: action → button. */
export type GlyphCtx = {
  kind: PadKind | "keyboard";
  labels: PadKind;
  actions: { [a in string]?: string };
  keys: KeyMap;
};

const PAIRS: Partial<Record<Action, [string, string]>> = {
  tabs: ["tab_prev", "tab_next"],
  letters: ["page_prev", "page_next"],
};

/** Label of the button (or key) doing `action` now. */
export function glyph(c: GlyphCtx, action: Action): string {
  const ids = PAIRS[action] ?? [action];
  if (c.kind === "keyboard") return ids.map((a) => prettyKey(c.keys[a as KeyAction]?.[0] ?? "—")).join(" ");
  return ids
    .map((a) => {
      const b = c.actions[a];
      return b ? buttonLabel(c.labels, b as Btn) : "—";
    })
    .join(" ");
}
```

Dans `ui/src/lib/code.ts`, remplacer l'import de `glyphs` et `codeGlyph` par :

```ts
import type { Btn } from "./bindings/Btn";
import { buttonLabel, glyph, type Action, type GlyphCtx } from "./glyphs";
```

```ts
export function codeGlyph(k: CodeKey, c: GlyphCtx): string {
  const arrow = ARROWS[k];
  if (arrow) return arrow;
  if (k === "tab_prev" || k === "tab_next") {
    if (c.kind === "keyboard") return k === "tab_prev" ? "⇧Tab" : "Tab";
    const b = c.actions[k];
    return b ? buttonLabel(c.labels, b as Btn) : "—";
  }
  return glyph(c, k as Action);
}
```

(supprimer l'import devenu inutile de `PadKind` s'il ne sert plus).

- [ ] **Step 4: Contexte des glyphes dans l'état partagé**

Dans `ui/src/lib/ui.svelte.ts`, importer `import { defaultActions, type GlyphCtx } from "./glyphs";` et `import { keyMap } from "./keymap";`, puis ajouter après `previewDelay` :

```ts
  /** What the hints print: the pad plugged in (or the keyboard), its remapped buttons, the
   * glyph style chosen. */
  get glyphs(): GlyphCtx {
    const kind = this.pad?.kind ?? "keyboard";
    const style = this.settings?.input.glyphs ?? "auto";
    const labels = style === "auto" ? (kind === "keyboard" ? "xbox" : kind) : style;
    const actions = kind === "keyboard" ? {} : (this.inputMap?.profiles[kind] ?? defaultActions(kind, this.confirmEast));
    return { kind, labels, actions, keys: keyMap(this.settings?.input.keyboard) };
  }
```

Dans `ui/src/components/Hints.svelte`, remplacer `const kind = …` et la ligne `const g = …` par :

```ts
    const g = (a: Parameters<typeof glyph>[1]) => glyph(ui.glyphs, a);
```

(dans le `$derived.by`). Dans `ui/src/components/Screensaver.svelte`, remplacer `glyph(ui.pad?.kind ?? "keyboard", "accept", ui.confirmEast)` par `glyph(ui.glyphs, "accept")`. Dans `ui/src/components/CodeModal.svelte`, supprimer `const kind = …` et remplacer l'appel par `codeGlyph(ui.code[i] as CodeKey, ui.glyphs)`.

- [ ] **Step 5: Clavier et crochet de navigation dans `App.svelte`**

Dans `ui/src/App.svelte`, ajouter `import { FIXED, actionOf, keyMap, keyName } from "./lib/keymap";`.

1. Dans `handleNav`, après `ui.firstGesture();` :

```ts
    if (ui.modal?.kind === "capture") return;
```

et, juste après le bloc `if (ui.modal?.kind === "code") { … }` :

```ts
    if (!ui.modal && ui.navHook?.(n)) return;
```

2. Remplacer toute la fonction `onKey` par :

```ts
  function onKey(e: KeyboardEvent) {
    if (e.ctrlKey || e.metaKey || e.altKey) return;
    if (ui.modal?.kind === "capture") {
      e.preventDefault();
      if (ui.captureKey) ui.captureKey(e);
      else if (e.key === "Escape") void ui.closeModal();
      return;
    }
    if (ui.saver) {
      e.preventDefault();
      const g = ui.saver.games[ui.saver.i % ui.saver.games.length];
      wake();
      if (e.key === "Enter") void ui.launch(g.id, g.name);
      return;
    }
    idle.touch();
    const action: string | null = FIXED[e.key] ?? actionOf(keyMap(ui.settings?.input.keyboard), keyName(e));
    if (action === "fullscreen") {
      e.preventDefault();
      void toggleFullscreen();
      return;
    }
    if (action === "menu") {
      e.preventDefault();
      if (!ui.modal) openMenu();
      return;
    }
    ui.firstGesture();
    if (ui.modal?.kind === "code") {
      e.preventDefault();
      if (e.key === "Escape" || e.key === "Backspace") void ui.closeModal();
      else {
        const k = codeKeyOf(e.key, e.shiftKey);
        if (k) void ui.codeKey(k);
      }
      return;
    }
    const m = ui.modal;
    if (m?.kind === "text" && !DIRS[e.key] && e.key !== "Enter" && e.key !== "Escape") {
      e.preventDefault();
      if (e.key === "Backspace") ui.text = ui.text.slice(0, -1);
      else if (e.key.length === 1) ui.text = (ui.text + e.key).slice(0, m.max ?? 60);
      return;
    }
    if (m) {
      if (DIRS[e.key]) {
        e.preventDefault();
        engine.move(DIRS[e.key]);
      } else if (action === "accept" || action === "back") {
        e.preventDefault();
        handleNav(action);
      }
      return;
    }
    const inSearch = ui.tab === "search" && ui.pages.length === 0;
    if (inSearch && e.key === "Backspace") {
      e.preventDefault();
      ui.query = ui.query.slice(0, -1);
      return;
    }
    if (inSearch && e.key.length === 1) {
      e.preventDefault();
      ui.query = (ui.query + e.key.toLowerCase()).slice(0, 40);
      return;
    }
    if (action) {
      e.preventDefault();
      handleNav(action as Nav);
      return;
    }
    if (/^[a-z0-9]$/i.test(e.key) && ui.pages.length === 0) {
      // A letter typed anywhere opens the search (spec §7.1).
      e.preventDefault();
      ui.query = e.key.toLowerCase();
      void ui.switchTab("search", true);
    }
  }
```

3. Dans `ui/src/lib/ui.svelte.ts` : ajouter au type `Modal` la variante

```ts
  | { kind: "capture"; title: string; target: "pad" | "key"; done: (value: string) => void | Promise<void> }
```

et changer la variante `text` en `{ kind: "text"; title: string; max?: number; ok: (value: string) => void | Promise<void> }` ; ajouter le champ `captureKey: ((e: KeyboardEvent) => void) | null = null;` après `navHook`, et remplacer `askText` par :

```ts
  async askText(title: string, value: string, ok: (v: string) => void | Promise<void>, max = 60): Promise<void> {
    this.text = value;
    await this.openModal({ kind: "text", title, ok, max });
  }
```

Dans `ui/src/components/TextModal.svelte`, remplacer `max={60}` par `max={m.max ?? 60}`.

- [ ] **Step 6: Vérifier**

Run: `npm --prefix ui run check && npm --prefix ui test`
Expected: PASS. `npm run tauri dev` : F, M, R, Tab, Page précédente / suivante, F10 et F11 font comme avant ; les aides montrent les mêmes glyphes qu'avant.

- [ ] **Step 7: Commit**

```bash
git add ui
git commit -m "feat(ui): remappable keyboard, glyphs of the button really mapped, navigation hook, capture dialog type"
```

---

### Task 14: Interface : écran Réglages (Interface, Écran de veille)

**Files:**
- Create: `ui/src/lib/settings/items.ts`, `ui/src/lib/settings/items.test.ts`
- Create: `ui/src/lib/settings/actions.ts`
- Create: `ui/src/lib/settings/sections.ts`, `ui/src/lib/settings/sections.test.ts`
- Create: `ui/src/components/SettingItems.svelte`, `ui/src/components/ReportModal.svelte`
- Create: `ui/src/views/Settings.svelte`
- Modify: `ui/src/lib/ui.svelte.ts`, `ui/src/App.svelte`, `ui/src/components/Hints.svelte`, `ui/src/styles/salon.css`
- Modify: `ui/src/lib/i18n/fr.json`, `ui/src/lib/i18n/en.json`

- [ ] **Step 1: Écrire les tests (ils échouent)**

Créer `ui/src/lib/settings/items.test.ts` :

```ts
import { describe, expect, it } from "vitest";
import { choiceOptions, getPath, valueText, type Item } from "./items";

const s = { launch: { killAfterS: 6 }, language: null, interface: { previews: true } };

describe("setting items", () => {
  it("reads values by path", () => {
    expect(getPath(s, "launch.killAfterS")).toBe(6);
    expect(getPath(s, "launch.nope")).toBeUndefined();
    expect(getPath(s, "language")).toBeNull();
  });

  it("shows the current value and ticks the current choice", () => {
    const toggle: Item = { kind: "toggle", id: "p", label: "Aperçus", path: "interface.previews" };
    expect(valueText(toggle, s, "Oui", "Non")).toBe("Oui");
    const choice: Item = {
      kind: "choice",
      id: "k",
      label: "Délai",
      path: "launch.killAfterS",
      options: [
        { value: 3, label: "3 s" },
        { value: 6, label: "6 s" },
      ],
    };
    expect(valueText(choice, s, "Oui", "Non")).toBe("6 s");
    if (choice.kind !== "choice") throw new Error();
    expect(choiceOptions(choice, s).map((o) => o.on)).toEqual([false, true]);
    const lang: Item = { kind: "choice", id: "l", label: "Langue", path: "language", options: [{ value: null, label: "Système" }] };
    expect(valueText(lang, s, "", "")).toBe("Système");
  });
});
```

Créer `ui/src/lib/settings/sections.test.ts` :

```ts
import { beforeEach, describe, expect, it } from "vitest";
import { setLanguage } from "../i18n";
import type { Actions } from "./actions";
import { emptyContext, sectionItems } from "./sections";
import type { Settings } from "../bindings/Settings";

/** Every action does nothing: only the shape of the sections is tested. */
export const noActions = new Proxy({}, { get: () => () => undefined }) as Actions;

export const settings = {
  language: null,
  interface: { mode: "full", code: [], startFullscreen: false, startWithWindows: false, previews: true, previewDelayMs: 1300, previewSound: "auto" },
  screensaver: { delayMin: 10, kind: "video", source: "all" },
} as unknown as Settings;

describe("settings sections", () => {
  beforeEach(() => setLanguage("fr"));

  it("Interface: language, mode, start, previews", () => {
    const items = sectionItems("interface", settings, emptyContext(), noActions);
    expect(items.map((i) => i.id)).toEqual([
      "language", "mode", "code", "sep1", "startFullscreen", "startWithWindows", "sep2", "previews", "previewDelay", "previewSound",
    ]);
    const lang = items[0];
    if (lang.kind !== "choice") throw new Error();
    expect(lang.path).toBe("language");
    expect(lang.options.map((o) => o.value)).toEqual([null, "fr", "en"]);
  });

  it("Screensaver: the collections are sources", () => {
    const ctx = { ...emptyContext(), collections: [{ id: 1, name: "Canapé", kind: "custom", hidden: false }] } as ReturnType<typeof emptyContext>;
    const src = sectionItems("saver", settings, ctx, noActions).find((i) => i.id === "source");
    if (src?.kind !== "choice") throw new Error();
    expect(src.options.map((o) => o.value)).toEqual(["all", "favorites", "collection:Canapé"]);
  });
});
```

Run: `npm --prefix ui test`
Expected: FAIL.

- [ ] **Step 2: Éléments de réglage**

Créer `ui/src/lib/settings/items.ts` :

```ts
import type { ChoiceOption } from "../launch";

/** Sections of the settings screen (spec §11), in order. */
export const SECTIONS = ["interface", "home", "theme", "controls", "launch", "library", "saver", "parental", "events", "about"] as const;
export type SectionId = (typeof SECTIONS)[number];

export type Opt = { value: unknown; label: string; detail?: string };

/** One line of a settings list. `toggle` and `choice` change a key of settings.json; `action`
 * runs something (sub-page, dialog); `info` only shows. */
export type Item =
  | { kind: "toggle"; id: string; label: string; path: string; detail?: string }
  | { kind: "choice"; id: string; label: string; path: string; options: Opt[]; title?: string }
  | { kind: "action"; id: string; label: string; value?: string; danger?: boolean; run: () => void | Promise<void> }
  | { kind: "info"; id: string; label: string; value: string }
  | { kind: "sep"; id: string };

export function getPath(obj: unknown, path: string): unknown {
  return path
    .split(".")
    .reduce<unknown>((o, k) => (o !== null && typeof o === "object" ? (o as Record<string, unknown>)[k] : undefined), obj);
}

const same = (a: unknown, b: unknown) => JSON.stringify(a ?? null) === JSON.stringify(b ?? null);

/** Text on the right of a line. */
export function valueText(item: Item, s: unknown, on: string, off: string): string {
  switch (item.kind) {
    case "toggle":
      return getPath(s, item.path) ? on : off;
    case "choice": {
      const v = getPath(s, item.path);
      return item.options.find((o) => same(o.value, v))?.label ?? String(v ?? "");
    }
    case "action":
      return item.value ?? "";
    case "info":
      return item.value;
    default:
      return "";
  }
}

/** The options of a choice, the current one ticked; ids are indexes. */
export function choiceOptions(item: Extract<Item, { kind: "choice" }>, s: unknown): ChoiceOption[] {
  const v = getPath(s, item.path);
  return item.options.map((o, i) => ({ id: String(i), label: o.label, detail: o.detail, on: same(o.value, v) }));
}

/** `1300` → `1,3 s` in French. */
export function seconds(ms: number, locale: string): string {
  return `${(ms / 1000).toLocaleString(locale, { maximumFractionDigits: 1 })} s`;
}
```

- [ ] **Step 3: Actions des rubriques**

Créer `ui/src/lib/settings/actions.ts` (complété par les tâches suivantes) :

```ts
import { api } from "../api";
import { t } from "../i18n";
import { ui } from "../ui.svelte";

/** What the lines of the settings screen do besides changing a value. */
export const actions = {
  changeMode: () => ui.changeMode(),
  newCode: () => ui.newCode(),
  startSaver: () => ui.startSaver(),
  /** A dialog with lines of text (scripts report, unreadable files). */
  report: (title: string, text: string, lines: string[]) => ui.openModal({ kind: "report", title, text, lines }),
  openFolder: async (which: "config" | "logs" | "scripts" | "themes") => {
    try {
      await api.openFolder(which);
    } catch (e) {
      ui.notify(ui.errorText(e));
    }
  },
  notify: (text: string) => ui.notify(text),
  t,
};

export type Actions = typeof actions;
```

- [ ] **Step 4: Rubriques Interface et Écran de veille**

Créer `ui/src/lib/settings/sections.ts` :

```ts
import { api } from "../api";
import type { About } from "../bindings/About";
import type { CollectionRow } from "../bindings/CollectionRow";
import type { EventScripts } from "../bindings/EventScripts";
import type { HomeSpec } from "../bindings/HomeSpec";
import type { Settings } from "../bindings/Settings";
import type { SystemEntry } from "../bindings/SystemEntry";
import type { ThemeEntry } from "../bindings/ThemeEntry";
import { collectionName } from "../collections";
import { locale, t } from "../i18n";
import type { Actions } from "./actions";
import { seconds, type Item, type SectionId } from "./items";

/** What the sections show besides settings.json, read when the screen opens. */
export type SectionCtx = {
  themes: ThemeEntry[];
  systems: SystemEntry[];
  collections: CollectionRow[];
  scripts: EventScripts[];
  about: About | null;
  warnings: string[];
  home: HomeSpec | null;
  /** A code exists (Kiosk and Kid modes). */
  hasCode: boolean;
};

export const emptyContext = (): SectionCtx => ({
  themes: [],
  systems: [],
  collections: [],
  scripts: [],
  about: null,
  warnings: [],
  home: null,
  hasCode: false,
});

export async function loadContext(): Promise<SectionCtx> {
  const [themes, systems, collections, scripts, about, warnings, home, mode] = await Promise.all([
    api.themes().catch(() => []),
    api.systemList().catch(() => []),
    api.collections(true).catch(() => []),
    api.eventScripts().catch(() => []),
    api.about().catch(() => null),
    api.importWarnings().catch(() => []),
    api.homeSpec().catch(() => null),
    api.modeState().catch(() => null),
  ]);
  return { themes, systems, collections, scripts, about, warnings, home, hasCode: mode?.hasCode ?? false };
}

const toggle = (id: string, label: string, path: string): Item => ({ kind: "toggle", id, label, path });

function interfaceItems(s: Settings, c: SectionCtx, a: Actions): Item[] {
  const loc = locale();
  return [
    {
      kind: "choice",
      id: "language",
      label: t("set.language"),
      path: "language",
      options: [
        { value: null, label: t("set.language.system") },
        { value: "fr", label: "Français" },
        { value: "en", label: "English" },
      ],
    },
    { kind: "action", id: "mode", label: t("set.mode"), value: t(`mode.${s.interface.mode}`), run: a.changeMode },
    { kind: "action", id: "code", label: t(c.hasCode ? "menu.code.change" : "menu.code.set"), run: a.newCode },
    { kind: "sep", id: "sep1" },
    toggle("startFullscreen", t("set.startFullscreen"), "interface.startFullscreen"),
    toggle("startWithWindows", t("set.startWithWindows"), "interface.startWithWindows"),
    { kind: "sep", id: "sep2" },
    toggle("previews", t("set.previews"), "interface.previews"),
    {
      kind: "choice",
      id: "previewDelay",
      label: t("set.previewDelay"),
      path: "interface.previewDelayMs",
      options: [800, 1300, 2000, 3000].map((ms) => ({ value: ms, label: seconds(ms, loc) })),
    },
    {
      kind: "choice",
      id: "previewSound",
      label: t("set.previewSound"),
      path: "interface.previewSound",
      options: (["auto", "always", "never"] as const).map((v) => ({ value: v, label: t(`set.previewSound.${v}`) })),
    },
  ];
}

function saverItems(_s: Settings, c: SectionCtx, a: Actions): Item[] {
  const cols = c.collections.filter((x) => !x.hidden);
  return [
    {
      kind: "choice",
      id: "delay",
      label: t("set.saver.delay"),
      path: "screensaver.delayMin",
      options: [0, 5, 10, 15, 30, 60].map((n) => ({ value: n, label: n ? t("set.minutes", { n }) : t("set.never") })),
    },
    {
      kind: "choice",
      id: "kind",
      label: t("set.saver.kind"),
      path: "screensaver.kind",
      options: (["video", "slideshow"] as const).map((v) => ({ value: v, label: t(`set.saver.kind.${v}`) })),
    },
    {
      kind: "choice",
      id: "source",
      label: t("set.saver.source"),
      path: "screensaver.source",
      options: [
        { value: "all", label: t("set.saver.source.all") },
        { value: "favorites", label: t("set.saver.source.favorites") },
        ...cols.map((x) => ({ value: `collection:${x.name}`, label: collectionName(x) })),
      ],
    },
    { kind: "action", id: "start", label: t("menu.screensaver"), run: a.startSaver },
  ];
}

type Builder = (s: Settings, c: SectionCtx, a: Actions) => Item[];

/** Filled section by section (tasks 14 to 18). */
const BUILDERS: Partial<Record<SectionId, Builder>> = {
  interface: interfaceItems,
  saver: saverItems,
};

export function sectionItems(id: SectionId, s: Settings, c: SectionCtx, a: Actions): Item[] {
  return BUILDERS[id]?.(s, c, a) ?? [];
}
```

(Le paramètre `_s` inutilisé de `saverItems` garde la même signature que les autres rubriques.)

- [ ] **Step 5: Composants**

Créer `ui/src/components/SettingItems.svelte` :

```svelte
<script lang="ts">
  import { t } from "../lib/i18n";
  import { choiceOptions, getPath, valueText, type Item } from "../lib/settings/items";
  import { ui } from "../lib/ui.svelte";

  let { items, source }: { items: Item[]; source?: unknown } = $props();
  /** Where toggles and choices read their value: settings.json unless told otherwise. */
  const data = $derived(source ?? ui.settings);

  async function activate(it: Item) {
    if (it.kind === "toggle") {
      await ui.setSetting(it.path, !getPath(data, it.path));
    } else if (it.kind === "choice") {
      await ui.openModal({
        kind: "choice",
        title: it.title ?? it.label,
        options: choiceOptions(it, data),
        pick: async (id) => {
          await ui.closeModal();
          await ui.setSetting(it.path, it.options[Number(id)].value);
        },
      });
    } else if (it.kind === "action") {
      await it.run();
    }
  }
</script>

<div class="set-items">
  {#each items as it (it.id)}
    {#if it.kind === "sep"}
      <div class="set-sep"></div>
    {:else if it.kind === "info"}
      <div class="set-item info"><span>{it.label}</span><small>{it.value}</small></div>
    {:else}
      <button
        class="fx set-item"
        class:danger={it.kind === "action" && it.danger}
        data-item={it.id}
        tabindex="-1"
        onclick={() => activate(it)}
      >
        <span>{it.label}</span>
        {#if it.kind === "toggle"}
          <i class="toggle" class:on={!!getPath(data, it.path)}></i>
        {:else}
          <small>{valueText(it, data, t("common.on"), t("common.off"))}</small>
        {/if}
      </button>
    {/if}
  {/each}
</div>
```

Créer `ui/src/components/ReportModal.svelte` :

```svelte
<script lang="ts">
  import { t } from "../lib/i18n";
  import { ui, type Modal } from "../lib/ui.svelte";

  let { m }: { m: Extract<Modal, { kind: "report" }> } = $props();
</script>

<div class="panel" role="dialog" aria-label={m.title}>
  <h2>{m.title}</h2>
  {#if m.text}<p>{m.text}</p>{/if}
  {#if m.lines.length}<pre>{m.lines.join("\n")}</pre>{/if}
  <div class="actions">
    <button class="fx btn" tabindex="-1" onclick={() => ui.closeModal()}>{t("common.close")}</button>
  </div>
</div>
```

Créer `ui/src/views/Settings.svelte` :

```svelte
<script lang="ts">
  import { tick } from "svelte";
  import { t } from "../lib/i18n";
  import { actions } from "../lib/settings/actions";
  import { SECTIONS, type SectionId } from "../lib/settings/items";
  import { emptyContext, loadContext, sectionItems, type SectionCtx } from "../lib/settings/sections";
  import { ui } from "../lib/ui.svelte";
  import SettingItems from "../components/SettingItems.svelte";

  let ctx = $state<SectionCtx>(emptyContext());
  let root = $state<HTMLElement>();
  const items = $derived(ui.settings ? sectionItems(ui.settingsSection, ui.settings, ctx, actions) : []);

  async function load() {
    ctx = await loadContext();
    await tick();
    ui.focusFirstIfNone();
  }

  $effect(() => {
    void ui.settingsVersion;
    void ui.libraryVersion;
    void ui.collectionsVersion;
    void ui.mode;
    void load();
  });

  // The section follows the focus in the left column (like the tabs).
  $effect(() => {
    const el = root;
    if (!el) return;
    const onFocus = (e: Event) => {
      const s = (e.target as HTMLElement).dataset.sec as SectionId | undefined;
      if (s && s !== ui.settingsSection) ui.settingsSection = s;
    };
    el.addEventListener("gu-focus", onFocus);
    return () => el.removeEventListener("gu-focus", onFocus);
  });
</script>

<div class="scroller" bind:this={root}>
  <div class="inner settings">
    <div class="p-head"><h1>{t("settings.title")}</h1></div>
    <div class="set-cols">
      <nav class="set-nav">
        {#each SECTIONS as s (s)}
          <button
            class="fx set-sec"
            class:on={ui.settingsSection === s}
            data-sec={s}
            tabindex="-1"
            onclick={() => (ui.settingsSection = s)}>{t(`settings.sec.${s}`)}</button
          >
        {/each}
      </nav>
      <div class="set-panel">
        {#if items.length}<SettingItems {items} />{/if}
      </div>
    </div>
  </div>
</div>
```

- [ ] **Step 6: Page, rubrique courante, modale**

Dans `ui/src/lib/ui.svelte.ts` :

1. `import { SECTIONS, type SectionId } from "./settings/items";`
2. `NewPage` : ajouter `| { kind: "settings" }`.
3. `Modal` : ajouter `| { kind: "report"; title: string; text: string; lines: string[] }`.
4. Champ, après `settingsVersion` : `settingsSection = $state<SectionId>("interface");`
5. Méthode, après `reloadTheme` :

```ts
  /** LB / RB on the settings screen. */
  async cycleSection(step: number): Promise<void> {
    const i = SECTIONS.indexOf(this.settingsSection);
    this.settingsSection = SECTIONS[(i + step + SECTIONS.length) % SECTIONS.length];
    await tick();
    const el = document.querySelector<HTMLElement>(`#views .view:not([hidden]) [data-sec="${this.settingsSection}"]`);
    if (el) this.focusEl(el);
  }
```

Dans `ui/src/App.svelte` :

1. Imports : `import ReportModal from "./components/ReportModal.svelte";` et `import Settings from "./views/Settings.svelte";`.
2. `cycleTab` commence par :

```ts
    if (ui.top?.kind === "settings") {
      void ui.cycleSection(step);
      return;
    }
```

3. Dans le `{#each ui.pages …}`, avant `{:else}` (la fiche) : `{:else if p.kind === "settings"}<Settings />`.
4. Dans le bloc `#modal`, ajouter `{:else if m.kind === "report"}<ReportModal {m} />`.

Dans `ui/src/components/Hints.svelte`, après `if (!ui.pages.length) out.push([g("tabs"), t("hint.tabs")]);` :

```ts
    if (ui.top?.kind === "settings") out.push([g("tabs"), t("hint.sections")]);
```

- [ ] **Step 7: Style**

À la fin de `ui/src/styles/salon.css` :

```css
/* ---------- Réglages (maquette 5) ---------- */
.settings .p-head { min-height: 0; }
.set-cols { display: grid; grid-template-columns: minmax(180px, 22%) minmax(0, 1fr); gap: 28px; align-items: start; }
.set-nav, .set-items { display: flex; flex-direction: column; gap: 4px; }
.set-sec, .set-item { display: flex; justify-content: space-between; align-items: center; gap: 16px; border: 0; border-radius: calc(12px * var(--rk)); padding: 12px 16px; background: none; color: var(--fg-dim); font: inherit; font-weight: 600; font-size: calc(15px * var(--fs)); text-align: left; cursor: pointer; outline: none; transition: background .2s, color .2s; }
.set-sec.on { background: var(--glass-hi); color: var(--fg); }
.set-panel { padding: 16px; border-radius: calc(20px * var(--rk)); background: var(--glass); backdrop-filter: blur(30px); -webkit-backdrop-filter: blur(30px); min-height: 40vh; }
.set-panel.wide { max-width: 900px; }
.set-item { background: rgba(var(--fg-rgb), .04); color: var(--fg); }
.set-item small { color: var(--fg-dim); font-weight: 500; text-align: right; }
.set-item.info { cursor: default; }
.set-item.danger span { color: var(--heart); }
.set-sec.f, .set-item.f { background: var(--accent); color: var(--on-accent); }
.set-item.f small, .set-item.f.danger span { color: var(--on-accent); }
.set-sep { height: 1px; margin: 8px 4px; background: rgba(var(--fg-rgb), .1); }
.toggle { flex: none; width: 38px; height: 22px; border-radius: 11px; background: rgba(var(--fg-rgb), .2); position: relative; transition: background .2s; }
.toggle::after { content: ""; position: absolute; top: 3px; left: 3px; width: 16px; height: 16px; border-radius: 50%; background: var(--fg); transition: transform .2s; }
.toggle.on { background: #34c759; }
.toggle.on::after { transform: translateX(16px); }
@media (max-width: 760px) { .set-cols { grid-template-columns: minmax(0, 1fr); } .set-nav { flex-direction: row; flex-wrap: wrap; } }
```

- [ ] **Step 8: Textes**

`fr.json` :

```json
  "settings.title": "Réglages",
  "settings.sec.interface": "Interface",
  "settings.sec.home": "Accueil",
  "settings.sec.theme": "Thème et affichage",
  "settings.sec.controls": "Commandes",
  "settings.sec.launch": "Lancement",
  "settings.sec.library": "Bibliothèque",
  "settings.sec.saver": "Écran de veille",
  "settings.sec.parental": "Modes et contrôle parental",
  "settings.sec.events": "Événements (scripts)",
  "settings.sec.about": "À propos",
  "hint.sections": "Rubrique",
  "common.on": "Oui",
  "common.off": "Non",
  "set.language": "Langue",
  "set.language.system": "Celle du système",
  "set.mode": "Mode",
  "set.startFullscreen": "Démarrer en plein écran",
  "set.startWithWindows": "Démarrer avec Windows",
  "set.previews": "Aperçus vidéo",
  "set.previewDelay": "Délai avant l'aperçu",
  "set.previewSound": "Son des aperçus",
  "set.previewSound.auto": "Après la première action",
  "set.previewSound.always": "Toujours",
  "set.previewSound.never": "Jamais",
  "set.minutes": "{n} min",
  "set.never": "Jamais",
  "set.saver.delay": "Démarrer après",
  "set.saver.kind": "Afficher",
  "set.saver.kind.video": "Des vidéos",
  "set.saver.kind.slideshow": "Un diaporama",
  "set.saver.source": "Jeux montrés",
  "set.saver.source.all": "Tous les jeux",
  "set.saver.source.favorites": "Les favoris"
```

`en.json` :

```json
  "settings.title": "Settings",
  "settings.sec.interface": "Interface",
  "settings.sec.home": "Home",
  "settings.sec.theme": "Theme and display",
  "settings.sec.controls": "Controls",
  "settings.sec.launch": "Launching",
  "settings.sec.library": "Library",
  "settings.sec.saver": "Screensaver",
  "settings.sec.parental": "Modes and parental control",
  "settings.sec.events": "Events (scripts)",
  "settings.sec.about": "About",
  "hint.sections": "Section",
  "common.on": "On",
  "common.off": "Off",
  "set.language": "Language",
  "set.language.system": "The system's",
  "set.mode": "Mode",
  "set.startFullscreen": "Start in full screen",
  "set.startWithWindows": "Start with Windows",
  "set.previews": "Preview videos",
  "set.previewDelay": "Delay before the preview",
  "set.previewSound": "Preview sound",
  "set.previewSound.auto": "After the first action",
  "set.previewSound.always": "Always",
  "set.previewSound.never": "Never",
  "set.minutes": "{n} min",
  "set.never": "Never",
  "set.saver.delay": "Start after",
  "set.saver.kind": "Show",
  "set.saver.kind.video": "Videos",
  "set.saver.kind.slideshow": "A slideshow",
  "set.saver.source": "Games shown",
  "set.saver.source.all": "All games",
  "set.saver.source.favorites": "Favorites"
```

- [ ] **Step 9: Vérifier**

Run: `npm --prefix ui run check && npm --prefix ui test`
Expected: PASS. (La page s'ouvre par le menu rapide à la tâche 19 ; pour l'essayer avant, appeler `ui.open({ kind: "settings" })` depuis la console de développement après avoir exposé `window.ui = ui` temporairement — ne pas le committer.)

- [ ] **Step 10: Commit**

```bash
git add ui
git commit -m "feat(ui): settings screen with sections, setting lines, Interface and Screensaver sections"
```

---

### Task 15: Interface : rubriques Lancement, Bibliothèque, Modes, Événements, À propos ; éditeur des consoles

**Files:**
- Modify: `ui/src/lib/settings/actions.ts`, `ui/src/lib/settings/sections.ts`, `ui/src/lib/settings/sections.test.ts`
- Create: `ui/src/views/SystemsEditor.svelte`
- Create: `ui/src/lib/reorder.ts`, `ui/src/lib/reorder.test.ts`
- Modify: `ui/src/lib/ui.svelte.ts`, `ui/src/App.svelte`, `ui/src/styles/salon.css`
- Modify: `ui/src/lib/i18n/fr.json`, `ui/src/lib/i18n/en.json`

- [ ] **Step 1: Écrire les tests (ils échouent)**

Créer `ui/src/lib/reorder.test.ts` :

```ts
import { describe, expect, it } from "vitest";
import { moveItem, systemOrder } from "./reorder";

describe("reorder", () => {
  it("moves one step, never out of the list", () => {
    expect(moveItem(["a", "b", "c"], 0, 1)).toEqual(["b", "a", "c"]);
    expect(moveItem(["a", "b", "c"], 2, 1)).toEqual(["a", "b", "c"]);
    expect(moveItem(["a", "b", "c"], 0, -1)).toEqual(["a", "b", "c"]);
  });

  it("the console order stored is the shown consoles in their new order", () => {
    expect(systemOrder(["md", "snes", "nes"], ["nes"])).toEqual(["md", "snes"]);
  });
});
```

Dans `ui/src/lib/settings/sections.test.ts`, ajouter :

```ts
  it("Launching, Library, Events and About have their lines", () => {
    const full = {
      ...settings,
      launch: { exitCombo: true, killAfterS: 6, pcKillAfterS: 12, selfExitEmulators: ["retroarch"], pauseInterface: true, minimizeOnLaunch: false, returnToFront: true, trackPlaytime: true, emulatorLogs: {} },
      esde: { writeBack: true },
      esdeDataDir: null,
      esdeInstallDir: null,
      romDir: null,
      pcGames: { steam: true, epic: true, ubisoft: true, exclude: [], hideEsdeDuplicates: true },
      library: { purgeMissingAfterDays: 30, hiddenSystems: ["nes"], systemOrder: [] },
      kid: { maxAge: null, collections: [] },
      events: { timeoutS: 10 },
      updates: { enabled: false, endpoint: "" },
    } as unknown as Settings;
    const ctx = {
      ...emptyContext(),
      systems: [
        { id: "snes", fullName: "Super Nintendo", manufacturer: "Nintendo", gameCount: 3, hidden: false },
        { id: "nes", fullName: "NES", manufacturer: "Nintendo", gameCount: 1, hidden: true },
      ],
      scripts: [{ event: "game-start", scripts: ["mode-jeu.bat"] }],
      about: { version: "0.1.0", configDir: "C:\\cfg", logDir: "C:\\logs", portable: false, updatesReady: false },
    };
    const ids = (id: Parameters<typeof sectionItems>[0]) => sectionItems(id, full, ctx, noActions).map((i) => i.id);
    expect(ids("launch")).toContain("killAfterS");
    expect(ids("launch")).toContain("writeBack");
    const lib = sectionItems("library", full, ctx, noActions);
    expect(lib.find((i) => i.id === "systems")).toMatchObject({ value: "1 / 2" });
    expect(ids("events")).toEqual(["ev:game-start", "timeout", "folder"]);
    expect(ids("about")[0]).toBe("version");
    expect(ids("parental")).toEqual(["mode", "code", "maxAge", "kidCollections"]);
  });
```

Run: `npm --prefix ui test`
Expected: FAIL.

- [ ] **Step 2: Réordonner**

Créer `ui/src/lib/reorder.ts` :

```ts
/** `list` with item `i` moved by `delta` (one step); unchanged at the ends. */
export function moveItem<T>(list: T[], i: number, delta: number): T[] {
  const j = i + delta;
  if (i < 0 || i >= list.length || j < 0 || j >= list.length) return list;
  const out = [...list];
  [out[i], out[j]] = [out[j], out[i]];
  return out;
}

/** `library.systemOrder`: the consoles shown, in the order of the editor. */
export function systemOrder(ids: string[], hidden: string[]): string[] {
  return ids.filter((id) => !hidden.includes(id));
}
```

- [ ] **Step 3: Actions**

Dans `ui/src/lib/settings/actions.ts`, ajouter les imports

```ts
import type { SystemEntry } from "../bindings/SystemEntry";
import { emulatorOptions } from "../launch";
```

(et `plural` ajouté à l'import existant de `../i18n`)

et, dans l'objet `actions` :

```ts
  openSystemsEditor: () => ui.open({ kind: "systems_editor" }),
  reimport: async () => {
    await api.reimport();
    ui.importing = true;
    ui.notify(t("set.reimport.started"));
  },
  /** A list of words in settings.json (`launch.selfExitEmulators`): A removes, "Add…" types. */
  editList: async (path: string, title: string, current: string[], canAdd = true) => {
    const show = async (list: string[]): Promise<void> => {
      await ui.openModal({
        kind: "choice",
        title,
        options: [
          ...list.map((v) => ({ id: `x:${v}`, label: v, detail: t("set.list.remove") })),
          ...(canAdd ? [{ id: "add", label: t("set.list.add") }] : []),
        ],
        pick: async (id) => {
          if (id === "add") {
            await ui.askText(title, "", async (v) => {
              const next = [...list.filter((x) => x !== v.toLowerCase()), v.toLowerCase()];
              if (await ui.setSetting(path, next)) await show(next);
            });
            return;
          }
          const next = list.filter((x) => x !== id.slice(2));
          if (await ui.setSetting(path, next)) await show(next);
        },
      });
    };
    await show(current);
  },
  /** A folder typed with the keyboard, or "detect automatically" (null). */
  editPath: async (path: string, title: string, current: string | null) => {
    await ui.openModal({
      kind: "choice",
      title,
      options: [
        { id: "type", label: t("set.path.type"), detail: current ?? undefined },
        { id: "auto", label: t("set.path.auto"), on: current === null },
      ],
      pick: async (id) => {
        if (id === "auto") {
          await ui.closeModal();
          await ui.setSetting(path, null);
          return;
        }
        await ui.askText(
          title,
          current ?? "",
          async (v) => {
            if (await ui.setSetting(path, v)) await ui.closeModal();
          },
          260,
        );
      },
    });
  },
  /** Settings › Launching › Emulators per console: a console, then its emulator. */
  systemEmulators: async (systems: SystemEntry[]) => {
    await ui.openModal({
      kind: "choice",
      title: t("set.emulators"),
      options: systems.filter((s) => !s.hidden).map((s) => ({ id: s.id, label: s.fullName })),
      pick: async (id) => {
        const choice = await api.systemEmulatorChoice(id).catch(() => null);
        if (!choice) {
          ui.notify(t("set.emulators.none"));
          return;
        }
        await ui.openModal({
          kind: "choice",
          title: t("set.emulators.for", { name: systems.find((s) => s.id === id)?.fullName ?? id }),
          options: emulatorOptions(choice),
          pick: async (label) => {
            try {
              await api.setSystemEmulator(id, label || null);
            } catch (e) {
              ui.notify(ui.errorText(e));
            }
            await ui.closeModal();
          },
        });
      },
    });
  },
  /** Collections shown in Kid mode: A ticks or unticks; none ticked = all. */
  kidCollections: async (all: { name: string; label: string }[], current: string[]) => {
    const show = async (list: string[], keep?: string): Promise<void> => {
      await ui.openModal({
        kind: "choice",
        title: t("set.kid.collections"),
        keep,
        options: all.map((c) => ({ id: c.name, label: c.label, on: list.includes(c.name) })),
        pick: async (name) => {
          const next = list.includes(name) ? list.filter((x) => x !== name) : [...list, name];
          if (await ui.setSetting("kid.collections", next)) await show(next, name);
        },
      });
    };
    await show(current);
  },
  /** Runs the scripts of an event now (after a confirmation) and shows what they did. */
  testEvent: async (event: string, scripts: string[]) => {
    if (!scripts.length) {
      ui.notify(t("set.events.none"));
      return;
    }
    if (!(await ui.confirm(t("set.events.confirm", { n: scripts.length, event }), t("set.events.run")))) return;
    try {
      const runs = await api.testEvent(event);
      const lines = runs.map((r) =>
        [
          r.script,
          r.error ? t("set.events.error", { e: r.error }) : r.timedOut ? t("set.events.timeout") : t("set.events.code", { c: r.exitCode ?? "?" }),
          ...r.toasts.map((m) => `  « ${m} »`),
        ].join(" · "),
      );
      await ui.openModal({ kind: "report", title: t("set.events.report", { event }), text: "", lines });
    } catch (e) {
      ui.notify(ui.errorText(e));
    }
  },
  checkUpdate: async () => {
    try {
      const u = await api.checkUpdate();
      if (!u) {
        ui.notify(t("error.update_none"));
        return;
      }
      if (await ui.confirm(t("set.update.found", { v: u.version }), t("set.update.install"))) {
        ui.notify(t("set.update.installing"));
        await api.installUpdate();
      }
    } catch (e) {
      ui.notify(ui.errorText(e));
    }
  },
  resetSettings: async () => {
    if (!(await ui.confirm(t("set.reset.confirm"), t("set.reset.yes")))) return;
    try {
      const before = ui.settings?.language;
      const r = await api.resetSettings();
      ui.applySettings(r.settings);
      ui.inputMap = await api.inputMap();
      await ui.reloadTheme();
      if (r.reimport) ui.importing = true;
      ui.notify(t("set.reset.done"));
      if (before !== r.settings.language) location.reload();
    } catch (e) {
      ui.notify(ui.errorText(e));
    }
  },
  plural,
```

- [ ] **Step 4: Rubriques**

Dans `ui/src/lib/settings/sections.ts`, ajouter `plural` à l'import de `../i18n` (avec `locale, t`) puis, avant `type Builder` :

```ts
function launchItems(s: Settings, c: SectionCtx, a: Actions): Item[] {
  const secs = (list: number[]) => list.map((n) => ({ value: n, label: `${n} s` }));
  return [
    toggle("exitCombo", t("set.exitCombo"), "launch.exitCombo"),
    { kind: "choice", id: "killAfterS", label: t("set.killAfter"), path: "launch.killAfterS", options: secs([3, 6, 10, 15, 30]) },
    { kind: "choice", id: "pcKillAfterS", label: t("set.pcKillAfter"), path: "launch.pcKillAfterS", options: secs([6, 12, 20, 30, 60]) },
    {
      kind: "action",
      id: "selfExit",
      label: t("set.selfExit"),
      value: s.launch.selfExitEmulators.join(", ") || t("set.none"),
      run: () => a.editList("launch.selfExitEmulators", t("set.selfExit"), s.launch.selfExitEmulators),
    },
    { kind: "sep", id: "sep1" },
    toggle("pauseInterface", t("set.pauseInterface"), "launch.pauseInterface"),
    toggle("minimizeOnLaunch", t("set.minimizeOnLaunch"), "launch.minimizeOnLaunch"),
    toggle("returnToFront", t("set.returnToFront"), "launch.returnToFront"),
    toggle("trackPlaytime", t("set.trackPlaytime"), "launch.trackPlaytime"),
    toggle("writeBack", t("set.writeBack"), "esde.writeBack"),
    { kind: "sep", id: "sep2" },
    {
      kind: "action",
      id: "emulators",
      label: t("set.emulators"),
      value: plural("meta.systems", c.systems.filter((x) => !x.hidden).length),
      run: () => a.systemEmulators(c.systems),
    },
  ];
}

function libraryItems(s: Settings, c: SectionCtx, a: Actions): Item[] {
  const path = (id: string, key: "esdeDataDir" | "esdeInstallDir" | "romDir"): Item => ({
    kind: "action",
    id,
    label: t(`set.${key}`),
    value: s[key] ?? t("set.path.auto"),
    run: () => a.editPath(key, t(`set.${key}`), s[key]),
  });
  const shown = c.systems.filter((x) => !s.library.hiddenSystems.includes(x.id)).length;
  return [
    path("esdeDataDir", "esdeDataDir"),
    path("esdeInstallDir", "esdeInstallDir"),
    path("romDir", "romDir"),
    { kind: "action", id: "systems", label: t("set.systems"), value: `${shown} / ${c.systems.length}`, run: a.openSystemsEditor },
    { kind: "sep", id: "sep1" },
    toggle("steam", "Steam", "pcGames.steam"),
    toggle("epic", "Epic Games", "pcGames.epic"),
    toggle("ubisoft", "Ubisoft Connect", "pcGames.ubisoft"),
    toggle("dupes", t("set.hideEsdeDuplicates"), "pcGames.hideEsdeDuplicates"),
    {
      kind: "action",
      id: "exclude",
      label: t("set.pcExclude"),
      value: plural("meta.games", s.pcGames.exclude.length),
      run: () => a.editList("pcGames.exclude", t("set.pcExclude"), s.pcGames.exclude, false),
    },
    { kind: "sep", id: "sep2" },
    {
      kind: "choice",
      id: "purge",
      label: t("set.purge"),
      path: "library.purgeMissingAfterDays",
      options: [7, 30, 90, 365].map((n) => ({ value: n, label: t("set.days", { n }) })),
    },
    { kind: "action", id: "reimport", label: t("set.reimport"), run: a.reimport },
    {
      kind: "action",
      id: "warnings",
      label: t("set.warnings"),
      value: String(c.warnings.length),
      run: () => a.report(t("set.warnings"), c.warnings.length ? "" : t("set.warnings.none"), c.warnings.slice(0, 200)),
    },
  ];
}

function parentalItems(s: Settings, c: SectionCtx, a: Actions): Item[] {
  const cols = c.collections.filter((x) => !x.hidden).map((x) => ({ name: x.name, label: collectionName(x) }));
  return [
    { kind: "action", id: "mode", label: t("set.mode"), value: t(`mode.${s.interface.mode}`), run: a.changeMode },
    { kind: "action", id: "code", label: t(c.hasCode ? "menu.code.change" : "menu.code.set"), run: a.newCode },
    {
      kind: "choice",
      id: "maxAge",
      label: t("set.kid.maxAge"),
      path: "kid.maxAge",
      options: [
        { value: null, label: t("set.kid.maxAge.none") },
        ...[3, 7, 12, 16].map((n) => ({ value: n, label: t("set.kid.maxAge.n", { n }) })),
      ],
    },
    {
      kind: "action",
      id: "kidCollections",
      label: t("set.kid.collections"),
      value: s.kid.collections.length ? String(s.kid.collections.length) : t("set.all"),
      run: () => a.kidCollections(cols, s.kid.collections),
    },
  ];
}

function eventsItems(_s: Settings, c: SectionCtx, a: Actions): Item[] {
  return [
    ...c.scripts.map(
      (e): Item => ({
        kind: "action",
        id: `ev:${e.event}`,
        label: e.event,
        value: e.scripts.length ? plural("set.scripts", e.scripts.length) : t("set.none"),
        run: () => a.testEvent(e.event, e.scripts),
      }),
    ),
    {
      kind: "choice",
      id: "timeout",
      label: t("set.events.timeoutS"),
      path: "events.timeoutS",
      options: [5, 10, 20, 30, 60].map((n) => ({ value: n, label: `${n} s` })),
    },
    { kind: "action", id: "folder", label: t("set.events.folder"), run: () => a.openFolder("scripts") },
  ];
}

function aboutItems(s: Settings, c: SectionCtx, a: Actions): Item[] {
  const ab = c.about;
  return [
    { kind: "info", id: "version", label: "GameUnite", value: ab ? `${ab.version}${ab.portable ? ` · ${t("set.portable")}` : ""}` : "" },
    { kind: "action", id: "config", label: t("set.openConfig"), value: ab?.configDir ?? "", run: () => a.openFolder("config") },
    { kind: "action", id: "logs", label: t("set.openLogs"), run: () => a.openFolder("logs") },
    { kind: "sep", id: "sep1" },
    toggle("updates", t("set.updates"), "updates.enabled"),
    {
      kind: "action",
      id: "endpoint",
      label: t("set.updates.endpoint"),
      value: s.updates.endpoint || t("set.none"),
      run: () => a.editPath("updates.endpoint", t("set.updates.endpoint"), s.updates.endpoint || null),
    },
    { kind: "action", id: "check", label: t("set.update.check"), value: ab?.updatesReady ? "" : t("error.updates_off"), run: a.checkUpdate },
    { kind: "sep", id: "sep2" },
    { kind: "action", id: "reset", label: t("set.reset"), danger: true, run: a.resetSettings },
  ];
}
```

`editPath` sur `updates.endpoint` : « détection automatique » y pose `null`, refusé (`setting_invalid`) ; c'est voulu, le message s'affiche. Puis compléter `BUILDERS` :

```ts
const BUILDERS: Partial<Record<SectionId, Builder>> = {
  interface: interfaceItems,
  launch: launchItems,
  library: libraryItems,
  saver: saverItems,
  parental: parentalItems,
  events: eventsItems,
  about: aboutItems,
};
```

- [ ] **Step 5: Éditeur des consoles**

Dans `ui/src/lib/ui.svelte.ts`, `NewPage` : ajouter `| { kind: "systems_editor" }`.

Créer `ui/src/views/SystemsEditor.svelte` (A affiche ou masque, Y saisit une console : ↑ ↓ la déplacent, A ou B la posent) :

```svelte
<script lang="ts">
  import { tick } from "svelte";
  import { api } from "../lib/api";
  import type { Nav } from "../lib/bindings/Nav";
  import type { SystemEntry } from "../lib/bindings/SystemEntry";
  import { plural, t } from "../lib/i18n";
  import { moveItem, systemOrder } from "../lib/reorder";
  import { ui } from "../lib/ui.svelte";

  let list = $state<SystemEntry[]>([]);
  let hidden = $state<string[]>([]);
  let grab = $state<number | null>(null);
  let focused: number | null = null;
  let root = $state<HTMLElement>();

  async function load() {
    list = await api.systemList().catch(() => []);
    hidden = [...(ui.settings?.library.hiddenSystems ?? [])];
    await tick();
    ui.focusFirstIfNone();
  }
  $effect(() => {
    void load();
  });

  async function focusRow(i: number) {
    await tick();
    const el = root?.querySelector<HTMLElement>(`[data-sys-row="${i}"]`);
    if (el) ui.focusEl(el);
  }

  async function saveOrder() {
    await ui.setSetting("library.systemOrder", systemOrder(list.map((s) => s.id), hidden));
  }

  async function toggle(i: number) {
    const id = list[i].id;
    const next = hidden.includes(id) ? hidden.filter((x) => x !== id) : [...hidden, id];
    if (await ui.setSetting("library.hiddenSystems", next)) hidden = next;
  }

  function hook(n: Nav): boolean {
    if (grab !== null) {
      if (n === "up" || n === "down") {
        const d = n === "up" ? -1 : 1;
        const moved = moveItem(list, grab, d);
        if (moved !== list) {
          list = moved;
          grab += d;
          void focusRow(grab);
        }
      } else if (n === "accept" || n === "back") {
        grab = null;
        void saveOrder();
      }
      return true;
    }
    if (n === "favorite" && focused !== null) {
      grab = focused;
      return true;
    }
    return false;
  }

  $effect(() => {
    ui.navHook = hook;
    return () => {
      if (ui.navHook === hook) ui.navHook = null;
    };
  });

  $effect(() => {
    const el = root;
    if (!el) return;
    const onFocus = (e: Event) => {
      const r = (e.target as HTMLElement).dataset.sysRow;
      focused = r === undefined ? null : Number(r);
    };
    el.addEventListener("gu-focus", onFocus);
    return () => el.removeEventListener("gu-focus", onFocus);
  });
</script>

<div class="scroller" bind:this={root}>
  <div class="inner settings">
    <div class="p-head">
      <div class="eyebrow soft">{t("settings.title")} › {t("settings.sec.library")}</div>
      <h1>{t("set.systems")}</h1>
      <p class="note">{t("set.systems.help")}</p>
    </div>
    <div class="set-panel wide">
      <div class="set-items">
        {#each list as s, i (s.id)}
          <button class="fx set-item" class:grab={grab === i} data-sys-row={i} tabindex="-1" onclick={() => toggle(i)}>
            <span>{grab === i ? "⇅" : "≡"} {s.fullName}</span>
            <small>{plural("meta.games", s.gameCount)}</small>
            <i class="toggle" class:on={!hidden.includes(s.id)}></i>
          </button>
        {/each}
      </div>
    </div>
  </div>
</div>
```

Dans `ui/src/App.svelte` : `import SystemsEditor from "./views/SystemsEditor.svelte";` et, dans le `{#each ui.pages …}`, `{:else if p.kind === "systems_editor"}<SystemsEditor />` avant `{:else}`.

À la fin de `ui/src/styles/salon.css` :

```css
.set-item.grab { outline: 2px dashed var(--accent); outline-offset: 2px; }
.set-item .toggle { margin-left: 4px; }
```

- [ ] **Step 6: Textes**

`fr.json` :

```json
  "set.none": "Aucun",
  "set.all": "Toutes",
  "set.days": "{n} jours",
  "set.list.add": "Ajouter…",
  "set.list.remove": "A : retirer",
  "set.path.type": "Saisir le dossier…",
  "set.path.auto": "Détection automatique",
  "set.exitCombo": "Combo pour quitter un jeu",
  "set.killAfter": "Délai avant arrêt forcé",
  "set.pcKillAfter": "Délai avant arrêt forcé (jeux PC)",
  "set.selfExit": "Émulateurs qui gèrent eux-mêmes la sortie",
  "set.pauseInterface": "Mettre l'interface en pause pendant une partie",
  "set.minimizeOnLaunch": "Réduire GameUnite pendant une partie",
  "set.returnToFront": "Revenir au premier plan à la fin d'une partie",
  "set.trackPlaytime": "Compter le temps de jeu",
  "set.writeBack": "Rester compatible ES-DE (réécrire les gamelists)",
  "set.emulators": "Émulateurs par console",
  "set.emulators.for": "Émulateur pour {name}",
  "set.emulators.none": "Cette console n'a qu'un émulateur",
  "set.esdeDataDir": "Dossier ES-DE",
  "set.esdeInstallDir": "Installation d'ES-DE",
  "set.romDir": "Dossier des ROMs",
  "set.systems": "Consoles affichées et ordre",
  "set.systems.help": "A affiche ou masque une console (et ses jeux). Y la saisit : ↑ ↓ la déplacent, A ou B la posent.",
  "set.hideEsdeDuplicates": "Masquer les jeux PC en double dans ES-DE",
  "set.pcExclude": "Jeux PC exclus",
  "set.purge": "Oublier un jeu absent après",
  "set.reimport": "Réimporter maintenant",
  "set.reimport.started": "Import en cours…",
  "set.warnings": "Fichiers illisibles au dernier import",
  "set.warnings.none": "Aucun fichier illisible.",
  "set.kid.maxAge": "Mode Enfant : âge maximal",
  "set.kid.maxAge.none": "Seulement « adapté aux enfants »",
  "set.kid.maxAge.n": "{n} ans et moins",
  "set.kid.collections": "Collections visibles en mode Enfant",
  "set.scripts.one": "{n} script",
  "set.scripts.other": "{n} scripts",
  "set.events.none": "Aucun script pour cet événement",
  "set.events.confirm": "Lancer maintenant les {n} script(s) de {event} ?",
  "set.events.run": "Lancer",
  "set.events.report": "Scripts de {event}",
  "set.events.error": "erreur : {e}",
  "set.events.timeout": "délai dépassé",
  "set.events.code": "code {c}",
  "set.events.timeoutS": "Délai maximal d'un script",
  "set.events.folder": "Ouvrir le dossier des scripts",
  "set.portable": "portable",
  "set.openConfig": "Ouvrir le dossier de configuration",
  "set.openLogs": "Ouvrir les journaux",
  "set.updates": "Mises à jour automatiques",
  "set.updates.endpoint": "Adresse des mises à jour",
  "set.update.check": "Rechercher une mise à jour",
  "set.update.found": "GameUnite {v} est disponible. L'installer et redémarrer ?",
  "set.update.install": "Installer",
  "set.update.installing": "Téléchargement de la mise à jour…",
  "set.reset": "Réinitialiser les réglages",
  "set.reset.confirm": "Remettre tous les réglages par défaut ? Le mode et le code sont gardés.",
  "set.reset.yes": "Réinitialiser",
  "set.reset.done": "Réglages réinitialisés"
```

`en.json` :

```json
  "set.none": "None",
  "set.all": "All",
  "set.days": "{n} days",
  "set.list.add": "Add…",
  "set.list.remove": "A: remove",
  "set.path.type": "Type the folder…",
  "set.path.auto": "Detect automatically",
  "set.exitCombo": "Combo to leave a game",
  "set.killAfter": "Delay before a forced stop",
  "set.pcKillAfter": "Delay before a forced stop (PC games)",
  "set.selfExit": "Emulators that handle the exit themselves",
  "set.pauseInterface": "Pause the interface during a game",
  "set.minimizeOnLaunch": "Minimize GameUnite during a game",
  "set.returnToFront": "Come back to the front when a game ends",
  "set.trackPlaytime": "Count play time",
  "set.writeBack": "Stay compatible with ES-DE (rewrite the gamelists)",
  "set.emulators": "Emulators per console",
  "set.emulators.for": "Emulator for {name}",
  "set.emulators.none": "This console has only one emulator",
  "set.esdeDataDir": "ES-DE folder",
  "set.esdeInstallDir": "ES-DE installation",
  "set.romDir": "ROMs folder",
  "set.systems": "Consoles shown and order",
  "set.systems.help": "A shows or hides a console (and its games). Y picks it up: ↑ ↓ move it, A or B put it down.",
  "set.hideEsdeDuplicates": "Hide the PC games duplicated in ES-DE",
  "set.pcExclude": "Excluded PC games",
  "set.purge": "Forget a missing game after",
  "set.reimport": "Import again now",
  "set.reimport.started": "Importing…",
  "set.warnings": "Unreadable files at the last import",
  "set.warnings.none": "No unreadable file.",
  "set.kid.maxAge": "Kid mode: maximum age",
  "set.kid.maxAge.none": "Only \"suitable for kids\"",
  "set.kid.maxAge.n": "{n} and under",
  "set.kid.collections": "Collections shown in Kid mode",
  "set.scripts.one": "{n} script",
  "set.scripts.other": "{n} scripts",
  "set.events.none": "No script for this event",
  "set.events.confirm": "Run the {n} script(s) of {event} now?",
  "set.events.run": "Run",
  "set.events.report": "Scripts of {event}",
  "set.events.error": "error: {e}",
  "set.events.timeout": "timed out",
  "set.events.code": "code {c}",
  "set.events.timeoutS": "Longest a script may run",
  "set.events.folder": "Open the scripts folder",
  "set.portable": "portable",
  "set.openConfig": "Open the configuration folder",
  "set.openLogs": "Open the logs",
  "set.updates": "Automatic updates",
  "set.updates.endpoint": "Update address",
  "set.update.check": "Check for an update",
  "set.update.found": "GameUnite {v} is available. Install it and restart?",
  "set.update.install": "Install",
  "set.update.installing": "Downloading the update…",
  "set.reset": "Reset the settings",
  "set.reset.confirm": "Put every setting back to its default? The mode and the code are kept.",
  "set.reset.yes": "Reset",
  "set.reset.done": "Settings reset"
```

- [ ] **Step 7: Vérifier**

Run: `npm --prefix ui run check && npm --prefix ui test`
Expected: PASS.

- [ ] **Step 8: Commit**

```bash
git add ui
git commit -m "feat(ui): Launching, Library, Modes, Events and About sections, consoles editor"
```

---

### Task 16: Interface : rubrique Commandes, remappage, capture

**Files:**
- Modify: `ui/src/lib/settings/actions.ts`, `ui/src/lib/settings/sections.ts`, `ui/src/lib/settings/sections.test.ts`
- Create: `ui/src/components/CaptureModal.svelte`
- Create: `ui/src/views/SettingsSub.svelte`
- Modify: `ui/src/lib/ui.svelte.ts`, `ui/src/App.svelte`
- Modify: `ui/src/lib/i18n/fr.json`, `ui/src/lib/i18n/en.json`

- [ ] **Step 1: Écrire les tests (ils échouent)**

Dans `ui/src/lib/settings/sections.test.ts`, ajouter `import { subItems } from "./sections";` (avec les autres) et :

```ts
  it("Controls: glyphs, pads, keyboard, exit combo; a pad lists its 10 actions", () => {
    const s = {
      ...settings,
      input: { nintendoConfirmEast: true, glyphs: "auto", profiles: {}, keyboard: {}, exitButtons: ["select", "start"] },
      launch: { exitCombo: true },
    } as unknown as Settings;
    const map = { profiles: { xbox: { accept: "south", favorite: "north" } }, customized: [] };
    const ids = sectionItems("controls", s, { ...emptyContext(), inputMap: map }, noActions).map((i) => i.id);
    expect(ids).toEqual(["glyphs", "confirmEast", "sep1", "pad:xbox", "pad:playstation", "pad:nintendo", "pad:generic", "keyboard", "sep2", "exitCombo", "exitButtons"]);
    const pad = subItems("pad:xbox", s, map, noActions);
    expect(pad.filter((i) => i.kind === "action" && i.id.startsWith("act:")).length).toBe(10);
    expect(pad.find((i) => i.id === "act:accept")).toMatchObject({ value: "A" });
    expect(subItems("keyboard", s, map, noActions).find((i) => i.id === "key:favorite")).toMatchObject({ value: "F" });
  });
```

Run: `npm --prefix ui test`
Expected: FAIL.

- [ ] **Step 2: Capture**

Créer `ui/src/components/CaptureModal.svelte` :

```svelte
<script lang="ts">
  import { onMount } from "svelte";
  import { api, events } from "../lib/api";
  import { t } from "../lib/i18n";
  import { FIXED, keyName } from "../lib/keymap";
  import { ui, type Modal } from "../lib/ui.svelte";

  let { m }: { m: Extract<Modal, { kind: "capture" }> } = $props();
  let left = $state(8);
  let finished = false;

  /** Closes the dialog, then hands the button (or key) over; null: cancelled. */
  async function finish(v: string | null) {
    if (finished) return;
    finished = true;
    await ui.closeModal();
    if (v) await m.done(v);
  }

  onMount(() => {
    const timer = setInterval(() => {
      left -= 1;
      if (left <= 0) void finish(null);
    }, 1000);
    let unlisten: Promise<() => void> | null = null;
    if (m.target === "pad") {
      void api.inputCapture(true);
      unlisten = events.padButton((p) => void finish(p.btn));
    } else {
      ui.captureKey = (e) => {
        if (e.key === "Escape") void finish(null);
        else if (!FIXED[e.key] && !["Shift", "Control", "Alt", "Meta"].includes(e.key)) void finish(keyName(e));
      };
    }
    return () => {
      clearInterval(timer);
      if (m.target === "pad") void api.inputCapture(false);
      unlisten?.then((f) => f());
      ui.captureKey = null;
    };
  });
</script>

<div class="panel capture-modal" role="dialog" aria-label={m.title}>
  <h2>{m.title}</h2>
  <p>{t(m.target === "pad" ? "capture.pad.help" : "capture.key.help", { n: left })}</p>
  <div class="actions">
    <button class="fx chipb" tabindex="-1" onclick={() => finish(null)}>{t("common.cancel")}</button>
  </div>
</div>
```

- [ ] **Step 3: Actions**

Dans `ui/src/lib/settings/actions.ts`, ajouter les imports

```ts
import type { Btn } from "../bindings/Btn";
import type { PadKind } from "../bindings/PadKind";
import { buttonLabel } from "../glyphs";
import { assignKey, keyMap, type KeyAction } from "../keymap";
```

et, dans `actions` :

```ts
  openSub: (sub: string, title: string) => ui.open({ kind: "settings_sub", sub, title }),
  /** The next button pressed on any pad does `action` on this kind of pad (swapped). */
  capturePad: (kind: PadKind, action: string) =>
    ui.openModal({
      kind: "capture",
      title: t("capture.pad", { action: t(`set.action.${action}`) }),
      target: "pad",
      done: async (btn) => {
        try {
          ui.inputMap = await api.remapPad(kind, action, btn);
        } catch (e) {
          ui.notify(ui.errorText(e));
        }
      },
    }),
  resetPad: async (kind: PadKind) => {
    try {
      ui.inputMap = await api.resetPad(kind);
      ui.notify(t("set.pad.reset.done"));
    } catch (e) {
      ui.notify(ui.errorText(e));
    }
  },
  /** The next key typed does `action` alone. */
  captureKey: (action: KeyAction) =>
    ui.openModal({
      kind: "capture",
      title: t("capture.key", { action: t(`set.action.${action}`) }),
      target: "key",
      done: async (key) => {
        await ui.setSetting("input.keyboard", assignKey(keyMap(ui.settings?.input.keyboard), action, key));
      },
    }),
  resetKeys: () => ui.setSetting("input.keyboard", {}),
  /** Two distinct buttons, one after the other. */
  pickExitButtons: async (labels: PadKind, buttons: Btn[]) => {
    const pick = (title: string, without: Btn | null, done: (b: Btn) => void | Promise<void>) =>
      ui.openModal({
        kind: "choice",
        title,
        options: buttons.filter((b) => b !== without).map((b) => ({ id: b, label: buttonLabel(labels, b) })),
        pick: (id) => done(id as Btn),
      });
    await pick(t("set.exitButtons.first"), null, (a) =>
      pick(t("set.exitButtons.second"), a, async (b) => {
        await ui.closeModal();
        await ui.setSetting("input.exitButtons", [a, b]);
      }),
    );
  },
```

- [ ] **Step 4: Rubrique et sous-pages**

Dans `ui/src/lib/settings/sections.ts` :

1. Imports : `import type { Btn } from "../bindings/Btn";`, `import type { InputMap } from "../bindings/InputMap";`, `import type { PadKind } from "../bindings/PadKind";`, `import { buttonLabel, defaultActions } from "../glyphs";`, `import { KEY_ACTIONS, keyMap, prettyKey } from "../keymap";`.
2. Ajouter à `SectionCtx` le champ `inputMap: InputMap | null;`, à `emptyContext()` `inputMap: null,`, et dans `loadContext` lire `api.inputMap().catch(() => null)` avec les autres et le rendre dans l'objet.
3. Avant `type Builder` :

```ts
const PADS: PadKind[] = ["xbox", "playstation", "nintendo", "generic"];
const REMAP_ACTIONS = ["accept", "back", "favorite", "sound", "tab_prev", "tab_next", "page_prev", "page_next", "menu", "select"];
export const REMAP_BUTTONS: Btn[] = ["south", "east", "west", "north", "lb", "rb", "lt", "rt", "start", "select", "l3", "r3"];

/** Whose button names to print for `kind` (the glyph style can force one). */
function labelsFor(s: Settings, kind: PadKind): PadKind {
  return s.input.glyphs === "auto" ? kind : s.input.glyphs;
}

function controlsItems(s: Settings, c: SectionCtx, a: Actions): Item[] {
  const labels = labelsFor(s, "xbox");
  return [
    {
      kind: "choice",
      id: "glyphs",
      label: t("set.glyphs"),
      path: "input.glyphs",
      options: (["auto", "xbox", "playstation", "nintendo", "generic"] as const).map((v) => ({ value: v, label: t(`set.glyphs.${v}`) })),
    },
    toggle("confirmEast", t("set.confirmEast"), "input.nintendoConfirmEast"),
    { kind: "sep", id: "sep1" },
    ...PADS.map(
      (k): Item => ({
        kind: "action",
        id: `pad:${k}`,
        label: t(`set.pad.${k}`),
        value: t(c.inputMap?.customized.includes(k) ? "set.pad.custom" : "set.pad.default"),
        run: () => a.openSub(`pad:${k}`, t(`set.pad.${k}`)),
      }),
    ),
    { kind: "action", id: "keyboard", label: t("set.keyboard"), run: () => a.openSub("keyboard", t("set.keyboard")) },
    { kind: "sep", id: "sep2" },
    toggle("exitCombo", t("set.exitCombo"), "launch.exitCombo"),
    {
      kind: "action",
      id: "exitButtons",
      label: t("set.exitButtons"),
      value: t("set.exitButtons.value", {
        a: buttonLabel(labels, s.input.exitButtons[0] as Btn),
        b: buttonLabel(labels, s.input.exitButtons[1] as Btn),
      }),
      run: () => a.pickExitButtons(labels, REMAP_BUTTONS),
    },
  ];
}

/** Sub-pages of the settings (`pad:<kind>`, `keyboard`). */
export function subItems(sub: string, s: Settings, map: InputMap | null, a: Actions): Item[] {
  if (sub === "keyboard") {
    const keys = keyMap(s.input.keyboard);
    return [
      ...KEY_ACTIONS.map(
        (k): Item => ({
          kind: "action",
          id: `key:${k}`,
          label: t(`set.action.${k}`),
          value: keys[k].map(prettyKey).join(" · ") || t("set.none"),
          run: () => a.captureKey(k),
        }),
      ),
      { kind: "sep", id: "sep" },
      { kind: "action", id: "reset", label: t("set.keys.reset"), run: a.resetKeys },
    ];
  }
  const kind = sub.slice(4) as PadKind;
  const actions = map?.profiles[kind] ?? defaultActions(kind, s.input.nintendoConfirmEast);
  const labels = labelsFor(s, kind);
  return [
    ...REMAP_ACTIONS.map(
      (n): Item => ({
        kind: "action",
        id: `act:${n}`,
        label: t(`set.action.${n}`),
        value: actions[n] ? buttonLabel(labels, actions[n] as Btn) : "—",
        run: () => a.capturePad(kind, n),
      }),
    ),
    { kind: "sep", id: "sep" },
    { kind: "action", id: "reset", label: t("set.pad.reset"), run: () => a.resetPad(kind) },
  ];
}
```

et `controls: controlsItems,` dans `BUILDERS`.

Créer `ui/src/views/SettingsSub.svelte` :

```svelte
<script lang="ts">
  import { t } from "../lib/i18n";
  import { actions } from "../lib/settings/actions";
  import { subItems } from "../lib/settings/sections";
  import { ui } from "../lib/ui.svelte";
  import SettingItems from "../components/SettingItems.svelte";

  let { sub, title }: { sub: string; title: string } = $props();
  const items = $derived(ui.settings ? subItems(sub, ui.settings, ui.inputMap, actions) : []);
</script>

<div class="scroller">
  <div class="inner settings">
    <div class="p-head">
      <div class="eyebrow soft">{t("settings.title")} › {t("settings.sec.controls")}</div>
      <h1>{title}</h1>
      <p class="note">{t(sub === "keyboard" ? "set.keyboard.help" : "set.pad.help")}</p>
    </div>
    <div class="set-panel wide"><SettingItems {items} /></div>
  </div>
</div>
```

- [ ] **Step 5: Branchements**

Dans `ui/src/lib/ui.svelte.ts`, `NewPage` : ajouter `| { kind: "settings_sub"; sub: string; title: string }`.

Dans `ui/src/App.svelte` : imports `CaptureModal` et `SettingsSub` ; dans `{#each ui.pages …}`, `{:else if p.kind === "settings_sub"}<SettingsSub sub={p.sub} title={p.title} />` avant `{:else}` ; dans `#modal`, `{:else if m.kind === "capture"}<CaptureModal {m} />`.

- [ ] **Step 6: Textes**

`fr.json` :

```json
  "set.glyphs": "Boutons affichés",
  "set.glyphs.auto": "Selon la manette branchée",
  "set.glyphs.xbox": "Xbox",
  "set.glyphs.playstation": "PlayStation",
  "set.glyphs.nintendo": "Nintendo",
  "set.glyphs.generic": "Générique",
  "set.confirmEast": "Manettes Nintendo : A (à droite) pour valider",
  "set.pad.xbox": "Manette Xbox",
  "set.pad.playstation": "Manette PlayStation",
  "set.pad.nintendo": "Manette Nintendo",
  "set.pad.generic": "Autres manettes",
  "set.pad.custom": "Personnalisée",
  "set.pad.default": "Par défaut",
  "set.pad.help": "A sur une action, puis appuie sur le bouton voulu : il échange avec celui qui l'avait. La croix et le stick gauche servent toujours à naviguer.",
  "set.pad.reset": "Revenir aux boutons par défaut",
  "set.pad.reset.done": "Boutons par défaut",
  "set.keyboard": "Clavier",
  "set.keyboard.help": "A sur une action, puis tape la touche voulue. Entrée, Échap et les flèches marchent toujours.",
  "set.keys.reset": "Revenir aux touches par défaut",
  "set.exitButtons": "Boutons du combo",
  "set.exitButtons.value": "{a} + {b} deux fois",
  "set.exitButtons.first": "Premier bouton du combo",
  "set.exitButtons.second": "Second bouton du combo",
  "set.action.accept": "Ouvrir, choisir",
  "set.action.back": "Retour",
  "set.action.favorite": "Favori",
  "set.action.sound": "Son des aperçus",
  "set.action.tab_prev": "Onglet précédent",
  "set.action.tab_next": "Onglet suivant",
  "set.action.page_prev": "Lettre précédente",
  "set.action.page_next": "Lettre suivante",
  "set.action.menu": "Menu rapide",
  "set.action.select": "Surprends-moi",
  "set.action.fullscreen": "Plein écran",
  "capture.pad": "Bouton pour « {action} »",
  "capture.key": "Touche pour « {action} »",
  "capture.pad.help": "Appuie sur le bouton voulu ({n} s). Échap pour annuler.",
  "capture.key.help": "Tape la touche voulue ({n} s). Échap pour annuler."
```

`en.json` :

```json
  "set.glyphs": "Buttons shown",
  "set.glyphs.auto": "From the gamepad plugged in",
  "set.glyphs.xbox": "Xbox",
  "set.glyphs.playstation": "PlayStation",
  "set.glyphs.nintendo": "Nintendo",
  "set.glyphs.generic": "Generic",
  "set.confirmEast": "Nintendo pads: A (right) confirms",
  "set.pad.xbox": "Xbox controller",
  "set.pad.playstation": "PlayStation controller",
  "set.pad.nintendo": "Nintendo controller",
  "set.pad.generic": "Other controllers",
  "set.pad.custom": "Customized",
  "set.pad.default": "Default",
  "set.pad.help": "A on an action, then press the button you want: it swaps with the one that had it. The d-pad and the left stick always navigate.",
  "set.pad.reset": "Back to the default buttons",
  "set.pad.reset.done": "Default buttons",
  "set.keyboard": "Keyboard",
  "set.keyboard.help": "A on an action, then type the key you want. Enter, Escape and the arrows always work.",
  "set.keys.reset": "Back to the default keys",
  "set.exitButtons": "Combo buttons",
  "set.exitButtons.value": "{a} + {b} twice",
  "set.exitButtons.first": "First button of the combo",
  "set.exitButtons.second": "Second button of the combo",
  "set.action.accept": "Open, choose",
  "set.action.back": "Back",
  "set.action.favorite": "Favorite",
  "set.action.sound": "Preview sound",
  "set.action.tab_prev": "Previous tab",
  "set.action.tab_next": "Next tab",
  "set.action.page_prev": "Previous letter",
  "set.action.page_next": "Next letter",
  "set.action.menu": "Quick menu",
  "set.action.select": "Surprise me",
  "set.action.fullscreen": "Full screen",
  "capture.pad": "Button for \"{action}\"",
  "capture.key": "Key for \"{action}\"",
  "capture.pad.help": "Press the button you want ({n} s). Escape to cancel.",
  "capture.key.help": "Type the key you want ({n} s). Escape to cancel."
```

- [ ] **Step 7: Vérifier**

Run: `npm --prefix ui run check && npm --prefix ui test`
Expected: PASS.

- [ ] **Step 8: Commit**

```bash
git add ui
git commit -m "feat(ui): Controls section, gamepad and keyboard remapping with capture, exit combo buttons"
```

---

### Task 17: Interface : rubrique Thème et affichage

**Files:**
- Modify: `ui/src/lib/theme.ts`, `ui/src/lib/theme.test.ts`
- Modify: `ui/src/lib/settings/actions.ts`, `ui/src/lib/settings/sections.ts`, `ui/src/lib/settings/sections.test.ts`
- Modify: `ui/src/views/Settings.svelte`
- Modify: `ui/src/lib/i18n/fr.json`, `ui/src/lib/i18n/en.json`

- [ ] **Step 1: Écrire les tests (ils échouent)**

Dans `ui/src/lib/theme.test.ts`, ajouter `textOn` à l'import et :

```ts
  it("text on an accent: dark on light colors, white on dark ones", () => {
    expect(textOn("#f4f5f7")).toBe("#0b0c10");
    expect(textOn("#ffd23f")).toBe("#0b0c10");
    expect(textOn("#4d2aa0")).toBe("#ffffff");
  });
```

Dans `ui/src/lib/settings/sections.test.ts` :

```ts
  it("Theme: Salon can only be duplicated; a user theme has its own lines", () => {
    const s = { ...settings, display: { theme: "salon", density: "auto", textScale: 100, overscan: 0 } } as unknown as Settings;
    const salon = { id: "salon", name: "Salon", builtin: true, theme: {} } as never;
    const ids = (theme: unknown) =>
      sectionItems("theme", s, { ...emptyContext(), theme: theme as never }, noActions).map((i) => i.id);
    expect(ids(salon)).toEqual(["theme", "duplicate", "sep2", "density", "textScale", "overscan"]);
    const mine = {
      id: "bleu",
      name: "Bleu",
      builtin: false,
      theme: {
        colors: { accent: "#4da3ff", background: "#0b0c10", favorite: "#ff5a6e" },
        sizes: { tile: 100 },
        radius: 100,
        backdrop: { blur: 18, dim: 0.75 },
        anchor: 55,
        videos: true,
        animations: "normal",
      },
    };
    expect(ids(mine)).toEqual([
      "theme", "duplicate", "sep1", "accent", "background", "favorite", "sizes", "radius", "blur", "dim", "anchor", "videos", "animations", "delete",
      "sep2", "density", "textScale", "overscan",
    ]);
    const accent = sectionItems("theme", s, { ...emptyContext(), theme: mine as never }, noActions).find((i) => i.id === "accent");
    expect(accent).toMatchObject({ value: "Bleu" });
  });
```

Run: `npm --prefix ui test`
Expected: FAIL.

- [ ] **Step 2: Texte sur l'accent**

À la fin de `ui/src/lib/theme.ts` :

```ts
/** Color of a text written on `hex`: dark on light colors, white on dark ones. */
export function textOn(hex: string): string {
  const h = hex.replace("#", "");
  const full = h.length === 3 ? [...h].map((c) => c + c).join("") : h;
  const [r, g, b] = [0, 2, 4].map((i) => parseInt(full.slice(i, i + 2), 16) / 255);
  const lum = 0.2126 * r + 0.7152 * g + 0.0722 * b;
  return lum > 0.5 ? "#0b0c10" : "#ffffff";
}
```

- [ ] **Step 3: Actions**

Dans `ui/src/lib/settings/actions.ts`, ajouter `import { applyTheme } from "../theme";` et, dans `actions` :

```ts
  /** A copy of the active theme, then switched to it. */
  duplicateTheme: (from: string, name: string) =>
    ui.askText(
      t("theme.dup.title"),
      t("theme.dup.name", { name }),
      async (v) => {
        try {
          const id = await api.duplicateTheme(from, v);
          await ui.closeModal();
          if (await ui.setSetting("display.theme", id)) {
            ui.settingsVersion++;
            ui.notify(t("theme.dup.done", { name: v }));
          }
        } catch (e) {
          ui.notify(ui.errorText(e));
        }
      },
      40,
    ),
  /** One value of the active (user) theme; the interface follows at once. */
  themeValue: async (path: string, value: unknown) => {
    const id = ui.theme?.id;
    if (!id) return;
    try {
      const v = await api.setThemeValue(id, path, value);
      applyTheme(v);
      ui.theme = v;
      ui.homeVersion++;
    } catch (e) {
      ui.notify(ui.errorText(e));
    }
  },
  /** A list of values for a theme line; `set` applies the one picked. */
  themeChoice: (title: string, options: { value: unknown; label: string; on: boolean }[], set: (v: unknown) => Promise<void>) =>
    ui.openModal({
      kind: "choice",
      title,
      options: options.map((o, i) => ({ id: String(i), label: o.label, on: o.on })),
      pick: async (id) => {
        await ui.closeModal();
        await set(options[Number(id)].value);
      },
    }),
  deleteTheme: async (id: string, name: string) => {
    if (!(await ui.confirm(t("theme.delete.confirm", { name }), t("theme.delete.yes")))) return;
    try {
      await api.deleteTheme(id);
      ui.applySettings(await api.settings());
      await ui.reloadTheme();
      ui.settingsVersion++;
      ui.notify(t("theme.delete.done", { name }));
    } catch (e) {
      ui.notify(ui.errorText(e));
    }
  },
```

- [ ] **Step 4: Rubrique**

Dans `ui/src/lib/settings/sections.ts` :

1. Imports : `import type { ThemeView } from "../bindings/ThemeView";` et `import { textOn } from "../theme";`.
2. `SectionCtx` : ajouter `theme: ThemeView | null;` ; `emptyContext()` : `theme: null,` ; dans `loadContext`, rendre `theme: null` (l'écran y met `ui.theme`, voir l'étape 5).
3. Avant `type Builder` :

```ts
const ACCENTS: [string, string][] = [
  ["#f4f5f7", "white"], ["#4da3ff", "blue"], ["#3ddc84", "green"], ["#ffd23f", "yellow"],
  ["#ff8a3d", "orange"], ["#ff5a6e", "red"], ["#b18cff", "purple"], ["#ff7ac6", "pink"],
];
const BACKGROUNDS: [string, string][] = [
  ["#0b0c10", "night"], ["#161a22", "slate"], ["#0b1426", "navy"], ["#0d1a14", "forest"], ["#1c0d12", "wine"], ["#1e1f24", "grey"],
];

function themeItems(s: Settings, c: SectionCtx, a: Actions): Item[] {
  const v = c.theme;
  const pct = (n: number) => `${n} %`;
  const same = (x: unknown, y: unknown) => JSON.stringify(x) === JSON.stringify(y);
  const items: Item[] = [
    {
      kind: "choice",
      id: "theme",
      label: t("set.theme"),
      path: "display.theme",
      options: c.themes.map((x) => ({ value: x.id, label: x.name, detail: x.builtin ? t("set.theme.builtin") : undefined })),
    },
    { kind: "action", id: "duplicate", label: t("set.theme.duplicate"), run: () => a.duplicateTheme(s.display.theme, v?.name ?? "Salon") },
  ];
  if (v && !v.builtin) {
    const tm = v.theme;
    const line = (id: string, label: string, list: { value: unknown; label: string }[], current: unknown, set: (x: unknown) => Promise<void>): Item => ({
      kind: "action",
      id,
      label,
      value: list.find((o) => same(o.value, current))?.label ?? String(current),
      run: () => a.themeChoice(label, list.map((o) => ({ ...o, on: same(o.value, current) })), set),
    });
    const colors = (list: [string, string][]) => list.map(([hex, name]) => ({ value: hex, label: t(`color.${name}`) }));
    items.push(
      { kind: "sep", id: "sep1" },
      line("accent", t("set.theme.accent"), colors(ACCENTS), tm.colors.accent, async (x) => {
        await a.themeValue("colors.accent", x);
        await a.themeValue("colors.accentText", textOn(String(x)));
      }),
      line("background", t("set.theme.background"), colors(BACKGROUNDS), tm.colors.background, (x) => a.themeValue("colors.background", x)),
      line("favorite", t("set.theme.favorite"), colors(ACCENTS), tm.colors.favorite, (x) => a.themeValue("colors.favorite", x)),
      line("sizes", t("set.theme.sizes"), [80, 90, 100, 115, 130].map((n) => ({ value: n, label: pct(n) })), tm.sizes.tile, async (x) => {
        for (const k of ["tile", "poster", "system"]) await a.themeValue(`sizes.${k}`, x);
      }),
      line("radius", t("set.theme.radius"), [0, 50, 100, 150].map((n) => ({ value: n, label: pct(n) })), tm.radius, (x) => a.themeValue("radius", x)),
      line("blur", t("set.theme.blur"), [0, 10, 18, 30].map((n) => ({ value: n, label: `${n} px` })), tm.backdrop.blur, (x) => a.themeValue("backdrop.blur", x)),
      line("dim", t("set.theme.dim"), [0.5, 0.65, 0.75, 0.85].map((n) => ({ value: n, label: pct(Math.round(n * 100)) })), tm.backdrop.dim, (x) => a.themeValue("backdrop.dim", x)),
      line("anchor", t("set.theme.anchor"), [45, 55, 65].map((n) => ({ value: n, label: pct(n) })), tm.anchor, (x) => a.themeValue("anchor", x)),
      line("videos", t("set.theme.videos"), [{ value: true, label: t("common.on") }, { value: false, label: t("common.off") }], tm.videos, (x) => a.themeValue("videos", x)),
      line(
        "animations",
        t("set.theme.animations"),
        (["normal", "reduced"] as const).map((x) => ({ value: x, label: t(`set.theme.animations.${x}`) })),
        tm.animations,
        (x) => a.themeValue("animations", x),
      ),
      { kind: "action", id: "delete", label: t("set.theme.delete"), danger: true, run: () => a.deleteTheme(v.id, v.name) },
    );
  }
  items.push(
    { kind: "sep", id: "sep2" },
    {
      kind: "choice",
      id: "density",
      label: t("set.density"),
      path: "display.density",
      options: (["auto", "compact", "normal", "large"] as const).map((d) => ({ value: d, label: t(`set.density.${d}`) })),
    },
    { kind: "choice", id: "textScale", label: t("set.textScale"), path: "display.textScale", options: [85, 100, 115, 130].map((n) => ({ value: n, label: pct(n) })) },
    {
      kind: "choice",
      id: "overscan",
      label: t("set.overscan"),
      path: "display.overscan",
      options: [0, 1, 2, 3, 4, 5].map((n) => ({ value: n, label: n ? pct(n) : t("set.none") })),
    },
  );
  return items;
}
```

et `theme: themeItems,` dans `BUILDERS`.

- [ ] **Step 5: Thème et manettes à jour sur l'écran**

Dans `ui/src/views/Settings.svelte`, remplacer la ligne `const items = …` par :

```ts
  const items = $derived(
    ui.settings
      ? sectionItems(ui.settingsSection, ui.settings, { ...ctx, theme: ui.theme, inputMap: ui.inputMap ?? ctx.inputMap }, actions)
      : [],
  );
```

- [ ] **Step 6: Textes**

`fr.json` :

```json
  "set.theme": "Thème",
  "set.theme.builtin": "fourni",
  "set.theme.duplicate": "Dupliquer ce thème…",
  "set.theme.accent": "Couleur d'accent",
  "set.theme.background": "Couleur du fond",
  "set.theme.favorite": "Couleur des favoris",
  "set.theme.sizes": "Taille des vignettes",
  "set.theme.radius": "Arrondi des coins",
  "set.theme.blur": "Flou du fond",
  "set.theme.dim": "Luminosité du fond flou",
  "set.theme.anchor": "Hauteur de la rangée active",
  "set.theme.videos": "Vidéos du thème",
  "set.theme.animations": "Animations",
  "set.theme.animations.normal": "Normales",
  "set.theme.animations.reduced": "Réduites",
  "set.theme.delete": "Supprimer ce thème…",
  "set.density": "Densité",
  "set.density.auto": "Automatique",
  "set.density.compact": "Compacte",
  "set.density.normal": "Normale",
  "set.density.large": "Grande",
  "set.textScale": "Taille du texte",
  "set.overscan": "Marges de sécurité (télé)",
  "theme.dup.title": "Nom du nouveau thème",
  "theme.dup.name": "{name} perso",
  "theme.dup.done": "Thème « {name} » créé",
  "theme.delete.confirm": "Supprimer le thème « {name} » ? Son dossier est gardé à côté.",
  "theme.delete.yes": "Supprimer",
  "theme.delete.done": "Thème « {name} » supprimé",
  "color.white": "Blanc",
  "color.blue": "Bleu",
  "color.green": "Vert",
  "color.yellow": "Jaune",
  "color.orange": "Orange",
  "color.red": "Rouge",
  "color.purple": "Violet",
  "color.pink": "Rose",
  "color.night": "Nuit",
  "color.slate": "Ardoise",
  "color.navy": "Marine",
  "color.forest": "Forêt",
  "color.wine": "Bordeaux",
  "color.grey": "Gris"
```

`en.json` :

```json
  "set.theme": "Theme",
  "set.theme.builtin": "built in",
  "set.theme.duplicate": "Duplicate this theme…",
  "set.theme.accent": "Accent color",
  "set.theme.background": "Background color",
  "set.theme.favorite": "Favorites color",
  "set.theme.sizes": "Tile size",
  "set.theme.radius": "Corner rounding",
  "set.theme.blur": "Background blur",
  "set.theme.dim": "Brightness of the blurred background",
  "set.theme.anchor": "Height of the active row",
  "set.theme.videos": "Theme videos",
  "set.theme.animations": "Animations",
  "set.theme.animations.normal": "Normal",
  "set.theme.animations.reduced": "Reduced",
  "set.theme.delete": "Delete this theme…",
  "set.density": "Density",
  "set.density.auto": "Automatic",
  "set.density.compact": "Compact",
  "set.density.normal": "Normal",
  "set.density.large": "Large",
  "set.textScale": "Text size",
  "set.overscan": "Safe margins (TV)",
  "theme.dup.title": "Name of the new theme",
  "theme.dup.name": "My {name}",
  "theme.dup.done": "Theme \"{name}\" created",
  "theme.delete.confirm": "Delete the theme \"{name}\"? Its folder is kept aside.",
  "theme.delete.yes": "Delete",
  "theme.delete.done": "Theme \"{name}\" deleted",
  "color.white": "White",
  "color.blue": "Blue",
  "color.green": "Green",
  "color.yellow": "Yellow",
  "color.orange": "Orange",
  "color.red": "Red",
  "color.purple": "Purple",
  "color.pink": "Pink",
  "color.night": "Night",
  "color.slate": "Slate",
  "color.navy": "Navy",
  "color.forest": "Forest",
  "color.wine": "Wine",
  "color.grey": "Grey"
```

- [ ] **Step 7: Vérifier**

Run: `npm --prefix ui run check && npm --prefix ui test`
Expected: PASS.

- [ ] **Step 8: Commit**

```bash
git add ui
git commit -m "feat(ui): Theme and display section: choose, duplicate, colors, sizes, blur, density, text size, safe margins"
```

---

### Task 18: Interface : éditeur d'accueil

**Files:**
- Create: `ui/src/lib/homeedit.ts`, `ui/src/lib/homeedit.test.ts`
- Create: `ui/src/views/HomeEditor.svelte`
- Modify: `ui/src/lib/settings/actions.ts`, `ui/src/lib/settings/sections.ts`, `ui/src/lib/settings/sections.test.ts`
- Modify: `ui/src/lib/ui.svelte.ts`, `ui/src/App.svelte`, `ui/src/components/Hints.svelte`, `ui/src/styles/salon.css`
- Modify: `ui/src/lib/i18n/fr.json`, `ui/src/lib/i18n/en.json`

- [ ] **Step 1: Écrire les tests (ils échouent)**

Créer `ui/src/lib/homeedit.test.ts` :

```ts
import { beforeEach, describe, expect, it } from "vitest";
import { setLanguage } from "./i18n";
import { choicesFor, newRow, optionValue, rowLabel, rowOptions, setOption, ROW_TYPES } from "./homeedit";

const names = { collections: new Map([["Canapé", "Canapé"]]), systems: new Map([["snes", "Super Nintendo"]]) };

describe("home editor", () => {
  beforeEach(() => setLanguage("fr"));

  it("the same row types as the core", () => {
    expect(ROW_TYPES.length).toBe(12);
    expect(rowOptions("collection")[0]).toBe("collection");
    expect(rowOptions("filter")).toContain("genres");
    expect(rowOptions("systems")).toEqual(["title", "visibleInKidMode"]);
  });

  it("new rows are complete and usable", () => {
    expect(newRow("filter").filter?.minRating).toBe(0.8);
    expect(newRow("system", "snes")).toMatchObject({ system: "snes", sort: "rating" });
    expect(newRow("because_you_played")).toMatchObject({ basedOn: 1, excludePlayed: true });
  });

  it("labels and values", () => {
    expect(rowLabel(newRow("collection", "Canapé"), names)).toBe("Canapé");
    expect(rowLabel(newRow("system", "snes"), names)).toBe("Super Nintendo");
    expect(rowLabel({ ...newRow("favorites"), title: "Mes jeux" }, names)).toBe("Mes jeux");
    const r = newRow("random");
    expect(optionValue(r, "limit", names)).toBe("Automatique");
    expect(optionValue({ ...r, limit: 12 }, "limit", names)).toBe("12");
    expect(optionValue(r, "visibleInKidMode", names)).toBe("Non");
    expect(choicesFor("minRating").map((c) => c.label)).toEqual(["Tous", "3/5", "3.5/5", "4/5", "4.5/5"]);
  });

  it("filter options go inside the filter", () => {
    const f = setOption(setOption(newRow("filter"), "genres", ["RPG"]), "minRating", 0.9);
    expect(f.filter).toMatchObject({ genre: ["RPG"], minRating: 0.9 });
    expect(f.minRating).toBeNull();
    expect(setOption(newRow("never_played"), "minRating", 0.7).minRating).toBe(0.7);
    expect(setOption(newRow("random"), "shape", "wide").shape).toBe("wide");
  });
});
```

Dans `ui/src/lib/settings/sections.test.ts`, remplacer la ligne `expect(ids("parental")).toEqual(["mode", "code", "maxAge", "kidCollections"]);` par `expect(ids("parental")).toEqual(["mode", "code", "maxAge", "kidCollections", "kidRows"]);` et ajouter :

```ts
  it("Home: the editor and the default home", () => {
    expect(sectionItems("home", settings, emptyContext(), noActions).map((i) => i.id)).toEqual(["rows", "reset"]);
  });
```

Run: `npm --prefix ui test`
Expected: FAIL.

- [ ] **Step 2: Rangées de l'éditeur**

Créer `ui/src/lib/homeedit.ts` :

```ts
import type { RowSpec } from "./bindings/RowSpec";
import { t } from "./i18n";

/** Same list as the core (`gu_library::ROW_TYPES`). */
export const ROW_TYPES = [
  "continue",
  "favorites",
  "because_you_played",
  "systems",
  "top_rated",
  "collection",
  "collections",
  "never_played",
  "random",
  "filter",
  "system",
  "recently_added",
] as const;

export type RowOption =
  | "title"
  | "shape"
  | "limit"
  | "basedOn"
  | "excludePlayed"
  | "perSystemMax"
  | "collection"
  | "minRating"
  | "system"
  | "sort"
  | "days"
  | "genres"
  | "systems"
  | "minPlayers"
  | "visibleInKidMode";

/** Names shown for a collection (by name) and a console (by id). */
export type Names = { collections: Map<string, string>; systems: Map<string, string> };

const GAMES: RowOption[] = ["title", "shape", "limit"];

/** Settings of a row, by type (spec §10.1). */
export function rowOptions(type: string): RowOption[] {
  switch (type) {
    case "continue":
    case "favorites":
    case "random":
      return [...GAMES, "visibleInKidMode"];
    case "because_you_played":
      return [...GAMES, "basedOn", "excludePlayed", "visibleInKidMode"];
    case "top_rated":
      return [...GAMES, "perSystemMax", "visibleInKidMode"];
    case "collection":
      return ["collection", ...GAMES, "visibleInKidMode"];
    case "never_played":
      return [...GAMES, "minRating", "visibleInKidMode"];
    case "system":
      return ["system", "sort", ...GAMES, "visibleInKidMode"];
    case "recently_added":
      return [...GAMES, "days", "visibleInKidMode"];
    case "filter":
      return ["title", "genres", "systems", "minRating", "minPlayers", "shape", "limit", "visibleInKidMode"];
    case "systems":
    case "collections":
      return ["title", "visibleInKidMode"];
    default:
      return ["visibleInKidMode"];
  }
}

const emptyFilter = () => ({ genre: [] as string[], manufacturer: [] as string[], system: [] as string[], minRating: null, minPlayers: null });

/** A complete row of this type, ready to show. */
export function newRow(type: string, subject?: string): RowSpec {
  const r: RowSpec = {
    type,
    title: null,
    shape: null,
    limit: null,
    basedOn: null,
    excludePlayed: false,
    perSystemMax: null,
    collection: null,
    minRating: null,
    filter: null,
    system: null,
    sort: null,
    days: null,
    visibleInKidMode: false,
    reshuffle: null,
  };
  if (type === "collection") r.collection = subject ?? null;
  if (type === "system") {
    r.system = subject ?? null;
    r.sort = "rating";
  }
  if (type === "filter") r.filter = { ...emptyFilter(), minRating: 0.8 };
  if (type === "never_played") r.minRating = 0.8;
  if (type === "because_you_played") {
    r.basedOn = 1;
    r.excludePlayed = true;
  }
  if (type === "recently_added") r.days = 14;
  return r;
}

export const typeLabel = (type: string): string => t(`homeedit.type.${type}`);

export function rowLabel(r: RowSpec, n: Names): string {
  if (r.title) return r.title;
  const name =
    r.type === "collection"
      ? (n.collections.get(r.collection ?? "") ?? r.collection ?? "")
      : r.type === "system"
        ? (n.systems.get(r.system ?? "") ?? r.system ?? "")
        : r.type === "because_you_played"
          ? t("homeedit.lastPlayed")
          : "";
  return t(`home.row.${r.type}`, { name });
}

const stars = (r: number) => `${Math.round(r * 50) / 10}/5`;

/** Values offered for an option (collection, console and genres come from the library). */
export function choicesFor(o: RowOption): { value: unknown; label: string }[] {
  const auto = { value: null, label: t("homeedit.auto") };
  const any = { value: null, label: t("homeedit.any") };
  switch (o) {
    case "shape":
      return [auto, { value: "poster", label: t("homeedit.shape.poster") }, { value: "wide", label: t("homeedit.shape.wide") }];
    case "limit":
      return [auto, ...[6, 12, 18, 24, 30, 60].map((n) => ({ value: n, label: String(n) }))];
    case "basedOn":
      return [1, 2, 3].map((n) => ({ value: n, label: t(`homeedit.basedOn.${n}`) }));
    case "perSystemMax":
      return [any, ...[1, 2, 3, 5].map((n) => ({ value: n, label: String(n) }))];
    case "minRating":
      return [any, ...[0.6, 0.7, 0.8, 0.9].map((n) => ({ value: n, label: stars(n) }))];
    case "sort":
      return ["rating", "recent", "name", "added"].map((s) => ({ value: s, label: t(`homeedit.sort.${s}`) }));
    case "days":
      return [7, 14, 30, 60].map((n) => ({ value: n, label: t("set.days", { n }) }));
    case "minPlayers":
      return [any, ...[2, 3, 4].map((n) => ({ value: n, label: `${n}+` }))];
    default:
      return [];
  }
}

/** The value of an option as stored (filter options live in `filter`). */
export function optionRaw(r: RowSpec, o: RowOption): unknown {
  switch (o) {
    case "genres":
      return r.filter?.genre ?? [];
    case "systems":
      return r.filter?.system ?? [];
    case "minPlayers":
      return r.filter?.minPlayers ?? null;
    case "minRating":
      return (r.type === "filter" ? r.filter?.minRating : r.minRating) ?? null;
    default:
      return r[o] ?? null;
  }
}

export function optionValue(r: RowSpec, o: RowOption, n: Names): string {
  const v = optionRaw(r, o);
  switch (o) {
    case "title":
      return (v as string | null) ?? t("homeedit.title.default");
    case "excludePlayed":
    case "visibleInKidMode":
      return t(v ? "common.on" : "common.off");
    case "collection":
      return n.collections.get(v as string) ?? String(v ?? "—");
    case "system":
      return n.systems.get(v as string) ?? String(v ?? "—");
    case "genres":
    case "systems": {
      const list = v as string[];
      return list.length ? list.map((x) => (o === "systems" ? (n.systems.get(x) ?? x) : x)).join(", ") : t("homeedit.any");
    }
    default:
      return choicesFor(o).find((c) => JSON.stringify(c.value) === JSON.stringify(v))?.label ?? String(v ?? "—");
  }
}

/** The row with one option changed. */
export function setOption(r: RowSpec, o: RowOption, v: unknown): RowSpec {
  const f = r.filter ?? emptyFilter();
  switch (o) {
    case "genres":
      return { ...r, filter: { ...f, genre: v as string[] } };
    case "systems":
      return { ...r, filter: { ...f, system: v as string[] } };
    case "minPlayers":
      return { ...r, filter: { ...f, minPlayers: v as number | null } };
    case "minRating":
      return r.type === "filter" ? { ...r, filter: { ...f, minRating: v as number | null } } : { ...r, minRating: v as number | null };
    default:
      return { ...r, [o]: v };
  }
}
```

(`stars(0.7)` donne `3.5/5` : les étiquettes ne passent pas par la locale, la valeur est courte.)

- [ ] **Step 3: La vue**

Dans `ui/src/lib/ui.svelte.ts` : `NewPage` reçoit `| { kind: "home_editor" }` ; ajouter `import type { Action } from "./glyphs";` et le champ `extraHints = $state<[Action, string][]>([]);` (aides en plus, posées par une vue).

Dans `ui/src/components/Hints.svelte`, avant `return out;` :

```ts
    for (const [a, label] of ui.extraHints) out.push([g(a), label]);
```

Créer `ui/src/views/HomeEditor.svelte` :

```svelte
<script lang="ts">
  import { onMount, tick } from "svelte";
  import { api } from "../lib/api";
  import type { CollectionRow } from "../lib/bindings/CollectionRow";
  import type { HomeSpec } from "../lib/bindings/HomeSpec";
  import type { Nav } from "../lib/bindings/Nav";
  import type { SystemRow } from "../lib/bindings/SystemRow";
  import { collectionName } from "../lib/collections";
  import {
    choicesFor,
    newRow,
    optionRaw,
    optionValue,
    rowLabel,
    rowOptions,
    setOption,
    typeLabel,
    ROW_TYPES,
    type Names,
    type RowOption,
  } from "../lib/homeedit";
  import { t } from "../lib/i18n";
  import { moveItem } from "../lib/reorder";
  import type { Item } from "../lib/settings/items";
  import { ui } from "../lib/ui.svelte";
  import SettingItems from "../components/SettingItems.svelte";

  type Opt = { value: unknown; label: string };

  let spec = $state<HomeSpec>({ rows: [] });
  let cols = $state<CollectionRow[]>([]);
  let systems = $state<SystemRow[]>([]);
  let sel = $state(0);
  let grab = $state<number | null>(null);
  let focusedRow: number | null = null;
  let root = $state<HTMLElement>();

  const names = $derived<Names>({
    collections: new Map(cols.map((c) => [c.name, collectionName(c)])),
    systems: new Map(systems.map((s) => [s.id, s.fullName])),
  });

  onMount(async () => {
    [spec, cols, systems] = await Promise.all([
      api.homeSpec(),
      api.collections(true).catch(() => [] as CollectionRow[]),
      api.systems().catch(() => [] as SystemRow[]),
    ]);
    await tick();
    ui.focusFirstIfNone();
  });

  /** Saves home.json; the home behind follows. False when the core refused. */
  async function save(next: HomeSpec, focus?: number): Promise<boolean> {
    try {
      await api.setHomeSpec(next);
    } catch (e) {
      ui.notify(ui.errorText(e));
      return false;
    }
    spec = next;
    ui.homeVersion++;
    if (focus !== undefined) {
      await tick();
      const el = root?.querySelector<HTMLElement>(`[data-row="${focus}"]`);
      if (el) ui.focusEl(el);
    }
    return true;
  }

  async function remove(i: number) {
    if (spec.rows.length <= 1) {
      ui.notify(t("error.home_empty"));
      return;
    }
    if (!(await ui.confirm(t("homeedit.delete.confirm", { name: rowLabel(spec.rows[i], names) }), t("homeedit.delete")))) return;
    const rows = spec.rows.filter((_, j) => j !== i);
    sel = Math.min(i, rows.length - 1);
    await save({ rows }, sel);
  }

  /** While a row is held, ↑ ↓ move it and A or B put it down; Y deletes the focused row. */
  function hook(n: Nav): boolean {
    if (grab !== null) {
      if (n === "up" || n === "down") {
        const d = n === "up" ? -1 : 1;
        const rows = moveItem(spec.rows, grab, d);
        if (rows !== spec.rows) {
          grab += d;
          sel = grab;
          void save({ rows }, grab);
        }
      } else if (n === "accept" || n === "back") {
        grab = null;
      }
      return true;
    }
    if (n === "favorite" && focusedRow !== null) {
      void remove(focusedRow);
      return true;
    }
    return false;
  }

  $effect(() => {
    ui.navHook = hook;
    ui.extraHints = [["favorite", t("homeedit.delete")]];
    return () => {
      if (ui.navHook === hook) ui.navHook = null;
      ui.extraHints = [];
    };
  });

  $effect(() => {
    const el = root;
    if (!el) return;
    const onFocus = (e: Event) => {
      const r = (e.target as HTMLElement).dataset.row;
      focusedRow = r === undefined ? null : Number(r);
      if (focusedRow !== null) sel = focusedRow;
    };
    el.addEventListener("gu-focus", onFocus);
    return () => el.removeEventListener("gu-focus", onFocus);
  });

  const collectionChoices = (): Opt[] => cols.filter((c) => c.kind !== "auto").map((c) => ({ value: c.name, label: collectionName(c) }));
  const systemChoices = (): Opt[] => systems.map((s) => ({ value: s.id, label: s.fullName }));
  const same = (a: unknown, b: unknown) => JSON.stringify(a ?? null) === JSON.stringify(b ?? null);

  function pickFrom(title: string, list: Opt[], done: (v: unknown) => Promise<unknown>, current?: unknown) {
    return ui.openModal({
      kind: "choice",
      title,
      options: list.map((o, i) => ({ id: String(i), label: o.label, on: same(o.value, current) })),
      pick: async (id) => {
        await done(list[Number(id)].value);
      },
    });
  }

  /** A list where A ticks or unticks (genres, consoles of a filter row). */
  async function multi(title: string, list: { value: string; label: string }[], current: string[], set: (v: string[]) => Promise<boolean>) {
    const show = async (cur: string[], keep?: string): Promise<void> => {
      await ui.openModal({
        kind: "choice",
        title,
        keep,
        options: list.map((o) => ({ id: o.value, label: o.label, on: cur.includes(o.value) })),
        pick: async (id) => {
          const next = cur.includes(id) ? cur.filter((x) => x !== id) : [...cur, id];
          if (await set(next)) await show(next, id);
        },
      });
    };
    await show(current);
  }

  async function add() {
    await ui.openModal({
      kind: "choice",
      title: t("homeedit.add"),
      options: ROW_TYPES.map((ty) => ({ id: ty, label: typeLabel(ty) })),
      pick: async (ty) => {
        const finish = async (subject?: unknown) => {
          await ui.closeModal();
          const rows = [...spec.rows, newRow(ty, subject as string | undefined)];
          sel = rows.length - 1;
          await save({ rows }, sel);
        };
        if (ty === "collection") await pickFrom(t("homeedit.opt.collection"), collectionChoices(), finish);
        else if (ty === "system") await pickFrom(t("homeedit.opt.system"), systemChoices(), finish);
        else await finish();
      },
    });
  }

  async function resetAll() {
    if (!(await ui.confirm(t("homeedit.reset.confirm"), t("homeedit.reset")))) return;
    try {
      await api.resetHome();
      spec = await api.homeSpec();
      sel = 0;
      ui.homeVersion++;
      ui.notify(t("homeedit.reset.done"));
    } catch (e) {
      ui.notify(ui.errorText(e));
    }
  }

  async function editOption(i: number, opt: RowOption) {
    const row = spec.rows[i];
    const apply = (v: unknown) => save({ rows: spec.rows.map((r, j) => (j === i ? setOption(r, opt, v) : r)) });
    const close = async (v: unknown) => {
      await ui.closeModal();
      await apply(v);
    };
    switch (opt) {
      case "title":
        await ui.openModal({
          kind: "choice",
          title: t("homeedit.opt.title"),
          options: [
            { id: "default", label: t("homeedit.title.default"), on: !row.title },
            { id: "type", label: t("homeedit.title.type"), detail: row.title ?? undefined },
          ],
          pick: async (id) => {
            if (id === "default") return close(null);
            await ui.askText(t("homeedit.opt.title"), row.title ?? rowLabel(row, names), async (v) => {
              if (await apply(v)) await ui.closeModal();
            });
          },
        });
        return;
      case "excludePlayed":
      case "visibleInKidMode":
        await apply(!row[opt]);
        return;
      case "collection":
        await pickFrom(t("homeedit.opt.collection"), collectionChoices(), close, row.collection);
        return;
      case "system":
        await pickFrom(t("homeedit.opt.system"), systemChoices(), close, row.system);
        return;
      case "genres": {
        const genres = await api.genres({}).catch(() => []);
        await multi(
          t("homeedit.opt.genres"),
          genres.slice(0, 40).map((g) => ({ value: g.name, label: g.name })),
          row.filter?.genre ?? [],
          apply,
        );
        return;
      }
      case "systems":
        await multi(t("homeedit.opt.systems"), systems.map((s) => ({ value: s.id, label: s.fullName })), row.filter?.system ?? [], apply);
        return;
      default:
        await pickFrom(t(`homeedit.opt.${opt}`), choicesFor(opt), close, optionRaw(row, opt));
    }
  }

  const optItems = $derived.by((): Item[] => {
    const r = spec.rows[sel];
    if (!r) return [];
    return rowOptions(r.type).map((o) => ({
      kind: "action",
      id: `opt:${o}`,
      label: t(`homeedit.opt.${o}`),
      value: optionValue(r, o, names),
      run: () => editOption(sel, o),
    }));
  });
</script>

<div class="scroller" bind:this={root}>
  <div class="inner settings home-editor">
    <div class="p-head">
      <div class="eyebrow soft">{t("settings.title")} › {t("settings.sec.home")}</div>
      <h1>{t("homeedit.title")}</h1>
      <p class="note">{t("homeedit.help")}</p>
    </div>
    <div class="set-cols even">
      <div class="set-panel">
        <div class="set-items">
          {#each spec.rows as r, i (i)}
            <button
              class="fx set-item"
              class:grab={grab === i}
              class:sel={sel === i}
              data-row={i}
              tabindex="-1"
              onclick={() => (grab = grab === i ? null : i)}
            >
              <span>{grab === i ? "⇅" : "≡"} {rowLabel(r, names)}</span>
              <small>{typeLabel(r.type)}{r.shape ? ` · ${t(`homeedit.shape.${r.shape}`)}` : ""}</small>
            </button>
          {/each}
          <div class="set-sep"></div>
          <button class="fx set-item" data-item="add" tabindex="-1" onclick={add}><span>＋ {t("homeedit.add")}</span></button>
          <button class="fx set-item" data-item="reset" tabindex="-1" onclick={resetAll}><span>{t("homeedit.reset")}</span></button>
        </div>
      </div>
      <div class="set-panel">
        {#if spec.rows[sel]}
          <div class="eyebrow soft">{t("homeedit.selected")}</div>
          <h2 class="set-h">{rowLabel(spec.rows[sel], names)}</h2>
          <SettingItems items={optItems} />
        {/if}
      </div>
    </div>
  </div>
</div>
```

Dans `ui/src/App.svelte` : `import HomeEditor from "./views/HomeEditor.svelte";` et `{:else if p.kind === "home_editor"}<HomeEditor />` avant `{:else}`.

À la fin de `ui/src/styles/salon.css` :

```css
.set-cols.even { grid-template-columns: minmax(0, 1fr) minmax(0, 1fr); }
.set-item.sel:not(.f) { box-shadow: inset 3px 0 0 var(--accent); }
.set-h { margin: 6px 0 14px; font-family: var(--display); font-weight: 700; font-size: calc(22px * var(--fs)); }
```

- [ ] **Step 4: Rubrique Accueil et rangées du mode Enfant**

Dans `ui/src/lib/settings/actions.ts`, dans `actions` :

```ts
  openHomeEditor: () => ui.open({ kind: "home_editor" }),
  resetHome: async () => {
    if (!(await ui.confirm(t("homeedit.reset.confirm"), t("homeedit.reset")))) return;
    try {
      await api.resetHome();
      ui.homeVersion++;
      ui.settingsVersion++;
      ui.notify(t("homeedit.reset.done"));
    } catch (e) {
      ui.notify(ui.errorText(e));
    }
  },
```

Dans `ui/src/lib/settings/sections.ts`, avant `type Builder` :

```ts
function homeItems(_s: Settings, c: SectionCtx, a: Actions): Item[] {
  return [
    {
      kind: "action",
      id: "rows",
      label: t("homeedit.title"),
      value: c.home ? plural("homeedit.rows", c.home.rows.length) : "",
      run: a.openHomeEditor,
    },
    { kind: "action", id: "reset", label: t("homeedit.reset"), run: a.resetHome },
  ];
}
```

`home: homeItems,` dans `BUILDERS`, et à la fin de la liste de `parentalItems` :

```ts
    {
      kind: "action",
      id: "kidRows",
      label: t("set.kid.rows"),
      value: c.home ? String(c.home.rows.filter((r) => r.visibleInKidMode).length) : "",
      run: a.openHomeEditor,
    },
```

- [ ] **Step 5: Textes**

`fr.json` :

```json
  "homeedit.title": "Rangées de l'accueil",
  "homeedit.help": "A saisit une rangée : ↑ ↓ la déplacent, A ou B la posent. Y la supprime. À droite, les réglages de la rangée.",
  "homeedit.rows.one": "{n} rangée",
  "homeedit.rows.other": "{n} rangées",
  "homeedit.selected": "Rangée sélectionnée",
  "homeedit.add": "Ajouter une rangée",
  "homeedit.delete": "Supprimer",
  "homeedit.delete.confirm": "Supprimer la rangée « {name} » ?",
  "homeedit.reset": "Revenir à l'accueil par défaut",
  "homeedit.reset.confirm": "Revenir à l'accueil par défaut ? L'accueil actuel est gardé dans home.json.bak.",
  "homeedit.reset.done": "Accueil par défaut",
  "homeedit.lastPlayed": "ton dernier jeu",
  "homeedit.auto": "Automatique",
  "homeedit.any": "Tous",
  "homeedit.title.default": "Titre par défaut",
  "homeedit.title.type": "Saisir un titre…",
  "homeedit.shape.poster": "jaquettes",
  "homeedit.shape.wide": "large",
  "homeedit.basedOn.1": "Le dernier jeu joué",
  "homeedit.basedOn.2": "L'avant-dernier",
  "homeedit.basedOn.3": "Le troisième",
  "homeedit.sort.rating": "Mieux notés",
  "homeedit.sort.recent": "Joués récemment",
  "homeedit.sort.name": "De A à Z",
  "homeedit.sort.added": "Ajoutés récemment",
  "homeedit.opt.title": "Titre",
  "homeedit.opt.shape": "Forme des vignettes",
  "homeedit.opt.limit": "Nombre de jeux",
  "homeedit.opt.basedOn": "Basée sur",
  "homeedit.opt.excludePlayed": "Exclure les jeux déjà lancés",
  "homeedit.opt.perSystemMax": "Jeux par console au plus",
  "homeedit.opt.collection": "Collection",
  "homeedit.opt.minRating": "Note minimale",
  "homeedit.opt.system": "Console",
  "homeedit.opt.sort": "Tri",
  "homeedit.opt.days": "Ajoutés depuis",
  "homeedit.opt.genres": "Genres",
  "homeedit.opt.systems": "Consoles",
  "homeedit.opt.minPlayers": "Joueurs au moins",
  "homeedit.opt.visibleInKidMode": "Visible en mode Enfant",
  "homeedit.type.continue": "Continuer",
  "homeedit.type.favorites": "Favoris",
  "homeedit.type.because_you_played": "Parce que tu as joué à…",
  "homeedit.type.systems": "Consoles",
  "homeedit.type.top_rated": "Mieux notés",
  "homeedit.type.collection": "Une collection",
  "homeedit.type.collections": "Collections",
  "homeedit.type.never_played": "Jamais lancés",
  "homeedit.type.random": "Au hasard",
  "homeedit.type.filter": "Filtre perso",
  "homeedit.type.system": "Une console",
  "homeedit.type.recently_added": "Ajoutés récemment",
  "set.kid.rows": "Rangées visibles en mode Enfant",
  "error.home_empty": "L'accueil doit garder au moins une rangée",
  "error.home_too_many": "30 rangées au plus",
  "error.row_type": "Type de rangée inconnu",
  "error.row_collection": "Choisis la collection de cette rangée",
  "error.row_system": "Choisis la console de cette rangée",
  "error.row_filter": "Cette rangée n'a pas de filtre",
  "error.row_limit": "De 1 à 60 jeux par rangée",
  "error.row_rating": "Note entre 0 et 5"
```

`en.json` :

```json
  "homeedit.title": "Home rows",
  "homeedit.help": "A picks a row up: ↑ ↓ move it, A or B put it down. Y deletes it. On the right, the row's settings.",
  "homeedit.rows.one": "{n} row",
  "homeedit.rows.other": "{n} rows",
  "homeedit.selected": "Selected row",
  "homeedit.add": "Add a row",
  "homeedit.delete": "Delete",
  "homeedit.delete.confirm": "Delete the row \"{name}\"?",
  "homeedit.reset": "Back to the default home",
  "homeedit.reset.confirm": "Back to the default home? The current one is kept in home.json.bak.",
  "homeedit.reset.done": "Default home",
  "homeedit.lastPlayed": "your last game",
  "homeedit.auto": "Automatic",
  "homeedit.any": "Any",
  "homeedit.title.default": "Default title",
  "homeedit.title.type": "Type a title…",
  "homeedit.shape.poster": "covers",
  "homeedit.shape.wide": "wide",
  "homeedit.basedOn.1": "The last game played",
  "homeedit.basedOn.2": "The one before",
  "homeedit.basedOn.3": "The third one",
  "homeedit.sort.rating": "Best rated",
  "homeedit.sort.recent": "Recently played",
  "homeedit.sort.name": "A to Z",
  "homeedit.sort.added": "Recently added",
  "homeedit.opt.title": "Title",
  "homeedit.opt.shape": "Tile shape",
  "homeedit.opt.limit": "Number of games",
  "homeedit.opt.basedOn": "Based on",
  "homeedit.opt.excludePlayed": "Leave out games already played",
  "homeedit.opt.perSystemMax": "Games per console at most",
  "homeedit.opt.collection": "Collection",
  "homeedit.opt.minRating": "Minimum rating",
  "homeedit.opt.system": "Console",
  "homeedit.opt.sort": "Sort",
  "homeedit.opt.days": "Added within",
  "homeedit.opt.genres": "Genres",
  "homeedit.opt.systems": "Consoles",
  "homeedit.opt.minPlayers": "Players at least",
  "homeedit.opt.visibleInKidMode": "Shown in Kid mode",
  "homeedit.type.continue": "Continue",
  "homeedit.type.favorites": "Favorites",
  "homeedit.type.because_you_played": "Because you played…",
  "homeedit.type.systems": "Consoles",
  "homeedit.type.top_rated": "Best rated",
  "homeedit.type.collection": "A collection",
  "homeedit.type.collections": "Collections",
  "homeedit.type.never_played": "Never played",
  "homeedit.type.random": "At random",
  "homeedit.type.filter": "Custom filter",
  "homeedit.type.system": "A console",
  "homeedit.type.recently_added": "Recently added",
  "set.kid.rows": "Rows shown in Kid mode",
  "error.home_empty": "The home must keep at least one row",
  "error.home_too_many": "30 rows at most",
  "error.row_type": "Unknown row type",
  "error.row_collection": "Choose this row's collection",
  "error.row_system": "Choose this row's console",
  "error.row_filter": "This row has no filter",
  "error.row_limit": "1 to 60 games per row",
  "error.row_rating": "Rating between 0 and 5"
```

- [ ] **Step 6: Vérifier**

Run: `npm --prefix ui run check && npm --prefix ui test`
Expected: PASS.

- [ ] **Step 7: Commit**

```bash
git add ui
git commit -m "feat(ui): home editor: move, add, set up and delete rows, back to the default home"
```

---

### Task 19: Interface : menu rapide, aperçus réglables

**Files:**
- Modify: `ui/src/lib/menu.ts`, `ui/src/lib/menu.test.ts`, `ui/src/lib/quickmenu.ts`
- Modify: `ui/src/views/Home.svelte`, `ui/src/views/Game.svelte`
- Modify: `ui/src/lib/i18n/fr.json`, `ui/src/lib/i18n/en.json`

- [ ] **Step 1: Écrire les tests (ils échouent)**

Dans `ui/src/lib/menu.test.ts`, en mode Complet, `"settings"` arrive juste avant `"screensaver"` :

- premier test : `"surprise", "filter", "letter", "add_to_collection", "emulator", "settings", "screensaver", "mode", "code", "quit"` ;
- test « collections » : `"surprise", "group", "hide", "show_hidden", "settings", "screensaver", "mode", "code", "quit"` et `"surprise", "rename", "delete", "move_up", "move_down", "group", "unhide", "hide_hidden", "settings", "screensaver", "mode", "code", "quit"` ;
- Kiosque et Enfant : inchangé (pas de Réglages).

et ajouter :

```ts
  it("a PC game can be excluded", () => {
    const e = menuEntries({ ...base, game: { id: 1, name: "Hades", collections: 0, pc: "steam:1145360" } });
    expect(e.slice(0, 4)).toEqual(["surprise", "add_to_collection", "emulator", "exclude_pc"]);
    expect(menuEntries({ ...base, mode: "kiosk", game: { id: 1, name: "Hades", collections: 0, pc: "steam:1" } })).not.toContain("exclude_pc");
  });
```

Run: `npm --prefix ui test`
Expected: FAIL.

- [ ] **Step 2: Entrées du menu**

Dans `ui/src/lib/menu.ts` : ajouter `| "settings"` et `| "exclude_pc"` à `MenuAction` ; dans `MenuCtx`, `game?: { id: number; name: string; collections: number; pc?: string };` (`pc` : clé `steam:<appid>` d'un jeu de boutique) ; dans `menuEntries`, après `out.push("emulator");` :

```ts
    if (c.game.pc) out.push("exclude_pc");
```

et remplacer `out.push("screensaver", "mode");` par :

```ts
  if (full) out.push("settings");
  out.push("screensaver", "mode");
```

Dans `ui/src/lib/quickmenu.ts` :

1. Dans `openQuickMenu`, `game:` devient :

```ts
    game: target.game
      ? {
          ...target.game,
          collections: gameCols.length,
          pc: gameDetail?.summary.systemId === "pcgames" ? gameDetail.path : undefined,
        }
      : undefined,
```

2. Dans `run`, avant `case "screensaver":` :

```ts
    case "settings":
      await ui.closeModal();
      await ui.open({ kind: "settings" });
      return;
    case "exclude_pc": {
      await ui.closeModal();
      const g = c.game;
      if (!g?.pc || !ui.settings) return;
      if (!(await ui.confirm(t("menu.exclude_pc.confirm", { name: g.name }), t("menu.exclude_pc.yes")))) return;
      if (await ui.setSetting("pcGames.exclude", [...ui.settings.pcGames.exclude, g.pc])) {
        ui.notify(t("menu.exclude_pc.done", { name: g.name }));
      }
      return;
    }
```

- [ ] **Step 3: Aperçus réglables**

Dans `ui/src/views/Home.svelte`, remplacer `ui.preview = has(g, "video") ? { id: g.id, delay: 1300 } : null;` par :

```ts
      ui.preview = ui.previewsOn && has(g, "video") ? { id: g.id, delay: ui.previewDelay } : null;
```

Dans `ui/src/views/Game.svelte`, remplacer `const ok = active && !ui.inGame && !!g && has(g, "video");` par `const ok = active && !ui.inGame && ui.previewsOn && !!g && has(g, "video");` et `pl.play(id, 800, ui.sound)` par `pl.play(id, Math.min(800, ui.previewDelay), ui.sound)`.

- [ ] **Step 4: Textes**

`fr.json` :

```json
  "menu.settings": "Réglages…",
  "menu.exclude_pc": "Exclure de GameUnite…",
  "menu.exclude_pc.confirm": "Ne plus afficher {name} ? Il revient par Réglages › Bibliothèque › Jeux PC exclus.",
  "menu.exclude_pc.yes": "Exclure",
  "menu.exclude_pc.done": "{name} est exclu"
```

`en.json` :

```json
  "menu.settings": "Settings…",
  "menu.exclude_pc": "Leave out of GameUnite…",
  "menu.exclude_pc.confirm": "Stop showing {name}? It comes back through Settings › Library › Excluded PC games.",
  "menu.exclude_pc.yes": "Leave out",
  "menu.exclude_pc.done": "{name} is left out"
```

- [ ] **Step 5: Vérifier dans l'application**

Run: `npm --prefix ui run check && npm --prefix ui test && npm run tauri dev`
Expected: tests PASS ; dans l'application, Menu → Réglages… ouvre l'écran ; LB / RB changent de rubrique ; un réglage changé s'enregistre (`%APPDATA%\GameUnite\settings.json`) ; « Aperçus vidéo » décoché : plus de vidéo sur l'accueil.

- [ ] **Step 6: Commit**

```bash
git add ui
git commit -m "feat(ui): Settings and Leave out in the quick menu, previews follow the settings and the theme"
```

---

### Task 20: (Seulement si le jalon 4 est fusionné) Rubrique Scraper et jeux masqués

Sauter cette tâche si `crates/gu-app/src/settings.rs` n'a pas de `ScraperSettings` (le jalon 4 n'est pas là). Elle sera faite à la fin du jalon 4.

**Files:**
- Modify: `crates/gu-app/src/settings.rs`, `crates/gu-app/src/settings_edit.rs`
- Modify: `ui/src/lib/settings/items.ts`, `ui/src/lib/settings/sections.ts`, `ui/src/lib/settings/actions.ts`, `ui/src/lib/settings/sections.test.ts`
- Modify: `ui/src/lib/i18n/fr.json`, `ui/src/lib/i18n/en.json`

- [ ] **Step 1: Types exportés et effet**

Dans `crates/gu-app/src/settings.rs`, ajouter `TS` et `#[ts(export)]` à `ScraperSettings` (le jalon 4 l'a déjà fait pour `ScrapeField`) ; `LibrarySettings` garde `show_hidden_games` du jalon 4 **et** `hidden_systems`, `system_order` de ce plan (résoudre ainsi le conflit de fusion éventuel). Dans `validate`, ajouter :

```rust
    if !(1..=365).contains(&s.scraper.retry_days) {
        return bad("scraper.retryDays");
    }
```

Dans `crates/gu-app/src/settings_edit.rs`, porter `EFFECTS` à 10 entrées avec `("library.showHiddenGames", Effect::Restriction),`, et ajouter au test `sets_a_value_by_path_with_its_effects` :

```rust
        let (_, fx) = apply_setting(&cur, "library.showHiddenGames", json!(true)).unwrap();
        assert_eq!(fx, vec![Effect::Restriction]);
```

Run: `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p gu-app`
Expected: PASS ; `ScraperSettings.ts` apparaît.

- [ ] **Step 2: Rubrique**

Dans `ui/src/lib/settings/items.ts`, `SECTIONS` devient `["interface", "home", "theme", "controls", "launch", "library", "scraper", "saver", "parental", "events", "about"]`.

Dans `ui/src/lib/settings/actions.ts` :

```ts
  openScraper: () => ui.open({ kind: "scraper" }),
  /** An ordered list (sources, regions, languages): A moves the entry picked to the top. */
  reorderList: async (path: string, title: string, current: string[], label: (v: string) => string) => {
    const show = async (list: string[]): Promise<void> => {
      await ui.openModal({
        kind: "choice",
        title,
        options: list.map((v, i) => ({ id: v, label: `${i + 1}. ${label(v)}`, detail: i ? t("set.list.top") : undefined })),
        pick: async (id) => {
          const next = [id, ...list.filter((x) => x !== id)];
          if (await ui.setSetting(path, next)) await show(next);
        },
      });
    };
    await show(current);
  },
  /** A set of words (media kinds, fields): A ticks or unticks. */
  toggleList: async (path: string, title: string, all: { value: string; label: string }[], current: string[]) => {
    const show = async (cur: string[], keep?: string): Promise<void> => {
      await ui.openModal({
        kind: "choice",
        title,
        keep,
        options: all.map((o) => ({ id: o.value, label: o.label, on: cur.includes(o.value) })),
        pick: async (id) => {
          const next = cur.includes(id) ? cur.filter((x) => x !== id) : [...cur, id];
          if (await ui.setSetting(path, next)) await show(next, id);
        },
      });
    };
    await show(current);
  },
```

Dans `ui/src/lib/settings/sections.ts`, avant `type Builder` :

```ts
const SOURCES = ["screenscraper", "launchbox", "libretro"];
const REGIONS = ["fr", "eu", "us", "wor", "jp"];
const LANGUAGES = ["fr", "en"];
const MEDIA = ["cover", "back", "fanart", "screenshot", "titlescreen", "marquee", "3dbox", "physical", "video", "manual", "miximage"];

function scraperItems(s: Settings, _c: SectionCtx, a: Actions): Item[] {
  const sc = s.scraper;
  return [
    { kind: "action", id: "screen", label: t("set.scraper.screen"), run: a.openScraper },
    {
      kind: "choice",
      id: "overwrite",
      label: t("set.scraper.fill"),
      path: "scraper.overwrite",
      options: [
        { value: false, label: t("set.scraper.fill.empty") },
        { value: true, label: t("set.scraper.fill.all") },
      ],
    },
    toggle("duringGame", t("set.scraper.duringGame"), "scraper.duringGame"),
    {
      kind: "choice",
      id: "retryDays",
      label: t("set.scraper.retryDays"),
      path: "scraper.retryDays",
      options: [7, 30, 90].map((n) => ({ value: n, label: t("set.days", { n }) })),
    },
    { kind: "sep", id: "sep1" },
    {
      kind: "action",
      id: "sources",
      label: t("set.scraper.sources"),
      value: sc.sources.map((x) => t(`set.scraper.source.${x}`)).join(" › "),
      run: () => a.reorderList("scraper.sources", t("set.scraper.sources"), sc.sources.length ? sc.sources : SOURCES, (x) => t(`set.scraper.source.${x}`)),
    },
    {
      kind: "action",
      id: "regions",
      label: t("set.scraper.regions"),
      value: sc.regions.join(" › "),
      run: () => a.reorderList("scraper.regions", t("set.scraper.regions"), sc.regions.length ? sc.regions : REGIONS, (x) => t(`set.scraper.region.${x}`)),
    },
    {
      kind: "action",
      id: "languages",
      label: t("set.scraper.languages"),
      value: sc.languages.join(" › "),
      run: () => a.reorderList("scraper.languages", t("set.scraper.languages"), sc.languages.length ? sc.languages : LANGUAGES, (x) => (x === "fr" ? "Français" : "English")),
    },
    {
      kind: "action",
      id: "media",
      label: t("set.scraper.media"),
      value: String(sc.media.length),
      run: () => a.toggleList("scraper.media", t("set.scraper.media"), MEDIA.map((m) => ({ value: m, label: t(`media.${m}`) })), sc.media),
    },
  ];
}
```

`scraper: scraperItems,` dans `BUILDERS`, et dans `libraryItems`, après la ligne `dupes` : `toggle("showHidden", t("set.showHiddenGames"), "library.showHiddenGames"),`.

(Les noms `media.<kind>` existent depuis le jalon 4 pour l'écran Scraper ; s'il leur a donné d'autres clés, reprendre les siennes.)

Ajouter au test de sections :

```ts
  it("Scraper: the screen first, then what to fill", () => {
    const s = { ...settings, scraper: { sources: ["screenscraper", "launchbox", "libretro"], regions: ["fr"], languages: ["fr"], media: ["cover"], fields: [], overwrite: false, duringGame: false, retryDays: 30 } } as unknown as Settings;
    expect(sectionItems("scraper", s, emptyContext(), noActions).map((i) => i.id)).toEqual([
      "screen", "overwrite", "duringGame", "retryDays", "sep1", "sources", "regions", "languages", "media",
    ]);
  });
```

- [ ] **Step 3: Textes**

`fr.json` :

```json
  "settings.sec.scraper": "Scraper",
  "set.list.top": "A : mettre en premier",
  "set.showHiddenGames": "Afficher les jeux masqués",
  "set.scraper.screen": "Ouvrir l'écran Scraper",
  "set.scraper.fill": "Remplir",
  "set.scraper.fill.empty": "Seulement les champs vides",
  "set.scraper.fill.all": "Tout (sauf les champs verrouillés)",
  "set.scraper.duringGame": "Continuer pendant une partie",
  "set.scraper.retryDays": "Réessayer un jeu introuvable après",
  "set.scraper.sources": "Sources, dans l'ordre",
  "set.scraper.source.screenscraper": "ScreenScraper",
  "set.scraper.source.launchbox": "LaunchBox",
  "set.scraper.source.libretro": "libretro",
  "set.scraper.regions": "Régions, dans l'ordre",
  "set.scraper.region.fr": "France",
  "set.scraper.region.eu": "Europe",
  "set.scraper.region.us": "États-Unis",
  "set.scraper.region.wor": "Monde",
  "set.scraper.region.jp": "Japon",
  "set.scraper.languages": "Langues, dans l'ordre",
  "set.scraper.media": "Images et médias récupérés"
```

`en.json` :

```json
  "settings.sec.scraper": "Scraper",
  "set.list.top": "A: put first",
  "set.showHiddenGames": "Show hidden games",
  "set.scraper.screen": "Open the Scraper screen",
  "set.scraper.fill": "Fill in",
  "set.scraper.fill.empty": "Only empty fields",
  "set.scraper.fill.all": "Everything (but locked fields)",
  "set.scraper.duringGame": "Keep going during a game",
  "set.scraper.retryDays": "Try a game not found again after",
  "set.scraper.sources": "Sources, in order",
  "set.scraper.source.screenscraper": "ScreenScraper",
  "set.scraper.source.launchbox": "LaunchBox",
  "set.scraper.source.libretro": "libretro",
  "set.scraper.regions": "Regions, in order",
  "set.scraper.region.fr": "France",
  "set.scraper.region.eu": "Europe",
  "set.scraper.region.us": "United States",
  "set.scraper.region.wor": "World",
  "set.scraper.region.jp": "Japan",
  "set.scraper.languages": "Languages, in order",
  "set.scraper.media": "Images and media fetched"
```

- [ ] **Step 4: Vérifier et committer**

Run: `npm --prefix ui run check && npm --prefix ui test`
Expected: PASS.

```bash
export PATH="$HOME/.cargo/bin:$PATH"; cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings
git add crates ui
git commit -m "feat: Scraper section and hidden games in the settings screen"
```

---

### Task 21: Vérifications, documentation

**Files:**
- Create: `docs/verifications/jalon-5.md`
- Modify: `docs/superpowers/specs/2026-11-11-gameunite-design.md`
- Modify: `README.md`

- [ ] **Step 1: Tout vérifier**

```bash
export PATH="$HOME/.cargo/bin:$PATH"
cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
git diff --exit-code -- ui/src/lib/bindings
npm --prefix ui run check && npm --prefix ui test && npm --prefix ui run build
npm run tauri build && ls target/release/bundle/nsis/
```

Expected : tout passe, aucun écart dans `bindings`, l'installateur existe.

- [ ] **Step 2: Vérifications manuelles**

Créer `docs/verifications/jalon-5.md` :

```markdown
# Jalon 5 — vérifications manuelles

À faire sur le PC de Wabfall (3440 × 1440) puis sur la télé (1080p), à la manette Xbox, PS4 et Pro Controller, puis au clavier.

## Réglages
- [ ] Menu → Réglages… ouvre l'écran ; absent en mode Kiosque et Enfant.
- [ ] LB / RB passent d'une rubrique à l'autre ; B revient.
- [ ] Langue → English : l'interface se recharge en anglais ; retour en français.
- [ ] Délai d'arrêt forcé à 10 s : `settings.json` le dit (`launch.killAfterS`), une sortie forcée le respecte.
- [ ] Aperçus vidéo décochés : plus de vidéo sur l'accueil ni sur la fiche ; son « Toujours » : l'aperçu a le son dès le lancement.
- [ ] Démarrer en plein écran : au lancement suivant, GameUnite est en plein écran.
- [ ] Démarrer avec Windows coché : valeur `GameUnite` dans `HKCU\…\CurrentVersion\Run` ; GameUnite démarre à l'ouverture de session ; décoché : la valeur disparaît.
- [ ] Réinitialiser les réglages : tout revient, sauf le mode et le code.

## Bibliothèque
- [ ] Consoles affichées : masquer une console, ses jeux disparaissent de la recherche et de l'accueil ; Y saisit une console, ↑ ↓ la déplacent : l'onglet Consoles suit après l'import.
- [ ] Menu d'un jeu Steam → Exclure de GameUnite : il disparaît ; il revient en le retirant de « Jeux PC exclus ».
- [ ] Fichiers illisibles : la liste correspond au journal du dernier import.

## Accueil
- [ ] Éditeur : A saisit une rangée, ↑ ↓ la déplacent, A la pose ; l'accueil derrière change aussitôt.
- [ ] Ajouter une rangée « Une collection » (Canapé), forme large, 12 jeux : elle apparaît.
- [ ] Ajouter « Filtre perso » : genres RPG, note 4/5 : la rangée ne montre que des RPG bien notés.
- [ ] Y supprime une rangée (avec confirmation) ; la dernière rangée ne se supprime pas.
- [ ] Revenir à l'accueil par défaut ; `home.json.bak` garde l'ancien.
- [ ] `home.json` modifié à la main (une rangée retirée) : l'accueil suit en 2 s, sans redémarrer.

## Thèmes et affichage
- [ ] Dupliquer Salon (« Salon perso ») : le dossier `%APPDATA%\GameUnite\themes\salon-perso\` existe.
- [ ] Accent bleu : vignettes, boutons et onglets qui ont le focus passent en bleu, texte lisible dessus.
- [ ] Taille des vignettes 130 %, coins 0 %, flou 30 px : l'interface suit sans redémarrer.
- [ ] Police : un `.woff2` copié dans le dossier du thème et déclaré dans `theme.json` (`fonts.display`) s'affiche dans les titres.
- [ ] `theme.css` avec `.tile { outline: 2px solid red; }` : appliqué.
- [ ] `theme.json` cassé à la main : message « Thème illisible », Salon est utilisé.
- [ ] Densité Grande puis Compacte ; texte 130 % ; marges 3 % sur la télé : rien n'est rogné, aucun défilement horizontal.
- [ ] Supprimer le thème : retour à Salon, le dossier est renommé `salon-perso.deleted-<date>`.

## Commandes
- [ ] Manette Xbox : Favori sur X → Y prend « Son » ; les aides affichent X pour Favori.
- [ ] Menu sur R3 : il s'ouvre au relâchement de R3 seul ; Start fait l'ancienne action de R3 (aucune).
- [ ] Revenir aux boutons par défaut.
- [ ] Clavier : Favori sur G ; F ne fait plus rien ; Entrée, Échap et flèches marchent toujours.
- [ ] Glyphes « PlayStation » forcés avec une manette Xbox : les aides montrent ✕ ○ △ □.
- [ ] Combo de sortie sur LB + RB : deux appuis en 3 s ferment le jeu ; Select + Start ne le fait plus.
- [ ] Capture : 8 s sans rien presser ferme la fenêtre sans rien changer ; Échap annule.

## Événements et à propos
- [ ] Un script `scripts\game-start\essai.bat` qui écrit `gameunite-toast: bonjour` : « Tester » montre le code 0 et « bonjour ».
- [ ] À propos : version, ouvrir les dossiers de configuration et des journaux.
- [ ] Rechercher une mise à jour (mises à jour désactivées) : message « Mises à jour désactivées ».

## Installateur
- [ ] `GameUnite_0.1.0_x64-setup.exe` installe sans demande d'administrateur, dans `%LOCALAPPDATA%\Programs\GameUnite` (ou le dossier proposé), raccourci dans le menu Démarrer « GameUnite ».
- [ ] Désinstallation par Paramètres › Applications : `%APPDATA%\GameUnite` (réglages, base) reste.
- [ ] L'artefact `gameunite-setup` de la CI contient le même installateur.
```

- [ ] **Step 3: Décisions dans la spec**

À la fin de `docs/superpowers/specs/2026-11-11-gameunite-design.md`, ajouter une section `## 21. Décisions prises pendant le jalon 5` reprenant, en une ligne chacune, les décisions de ce plan (écran Réglages et chemin des réglages, langue qui recharge, aperçus, démarrage, consoles masquées par `settings.json` sans migration, éditeur et validation de `home.json`, format des thèmes et variables CSS, densité/texte/marges, profils de manette par échange, capture, clavier, glyphes, combo réglable, « Dossiers d'émulateurs supplémentaires » et « Sons de l'interface » reportés, mise à jour branchée mais désactivée, NSIS par utilisateur), puis tout écart constaté pendant l'exécution. Si le jalon 4 est déjà fusionné, la numérotation suit la sienne (`## 22.`).

- [ ] **Step 4: README**

Dans `README.md`, ajouter une section « Réglages, thèmes et installation » : Réglages par le menu rapide, `settings.json` et `home.json` dans `%APPDATA%\GameUnite` (ou `data\` en mode portable), format d'un thème (`themes\<id>\theme.json`, `theme.css`, polices ; exemple minimal), installateur NSIS par utilisateur produit par `npm run tauri build` (`target\release\bundle\nsis\`), mises à jour désactivées tant que le dépôt est privé (comment les activer plus tard : `createUpdaterArtifacts`, `TAURI_SIGNING_PRIVATE_KEY`, `latest.json` publié, `updates.endpoint`).

- [ ] **Step 5: Commit et fin de branche**

```bash
git add docs README.md
git commit -m "docs: milestone 5 decisions, manual checks and README"
git log --oneline origin/main..HEAD
```

Puis suivre `superpowers:finishing-a-development-branch` (pousser `jalon-5` et ouvrir la PR seulement avec l'accord de Wabfall) et supprimer le worktree une fois fusionné (`git worktree remove ../GameUnite-jalon5`, depuis la copie principale).
