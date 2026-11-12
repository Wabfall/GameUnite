# GameUnite — émulation unifiée : installation, manettes, qualité, succès

Date : 12/11/2026. Complète la spec v1 (`2026-11-11-gameunite-design.md`), qu'elle ne modifie pas : tout ce qui suit vient après la v1.

## 1. Résumé

Ce qui est pénible dans l'émulation, ce n'est pas de lancer un jeu (GameUnite le fait déjà comme ES-DE), c'est tout ce qu'il faut régler dans chaque émulateur, un par un, avec ses propres fichiers et ses propres pièges. GameUnite prend ces réglages en charge, pour tous les émulateurs à la fois :

1. **Installation** : installer, mettre à jour et désinstaller les émulateurs depuis l'interface, à la manette, à partir de leur source officielle, uniquement quand leur licence et leurs auteurs le permettent. Les BIOS, firmwares et clés ne sont jamais téléchargés : GameUnite vérifie seulement ce qui est présent et aide à le ranger.
2. **Manettes** : la manette branchée marche dans tous les émulateurs, joueurs 1 à 4, gyroscope compris, avec les mêmes raccourcis partout (sauver, charger, avance rapide…).
3. **Qualité graphique** : GameUnite choisit la définition interne et les réglages de chaque émulateur selon la carte graphique, l'écran (ou le flux Moonlight) et le jeu (patchs écran large de la base de l'émulateur). Le joueur n'a rien à chercher ; il peut seulement dire « plus beau » ou « plus fluide » pour un jeu.
4. **Succès RetroAchievements** : un seul compte, saisi une fois dans GameUnite, transmis à tous les émulateurs qui gèrent les succès ; les succès de chaque jeu sur sa fiche.

Les trois derniers reposent sur un socle commun : une description de chaque émulateur (où il est, où sont ses fichiers, dans quel format) et un moteur d'écriture de configuration qui ne casse rien.

GameUnite reste gratuit et open source : chaque choix ci-dessous est fait pour rester en règle avec les licences des émulateurs, les souhaits de leurs auteurs et le droit (section 9).

## 2. Objectifs et non-objectifs

Objectifs :
- un émulateur absent se règle en un appui : « Installer » depuis l'écran d'erreur de lancement, depuis les réglages ou depuis l'assistant du premier lancement ;
- brancher une manette (Xbox, PlayStation, Switch Pro, manette virtuelle d'Apollo/Moonlight) suffit : le prochain jeu lancé la reconnaît, quel que soit l'émulateur ;
- aucun réglage graphique à faire pour avoir un rendu net et fluide sur sa machine ;
- ne jamais perdre un réglage fait à la main dans un émulateur, et pouvoir rendre la main à tout moment (retour aux fichiers d'origine) ;
- chaque écriture se voit avant d'être faite (`--dry-run` en ligne de commande, comme les scripts de Wabfall).

Non-objectifs :
- télécharger des jeux, des BIOS, des firmwares ou des clés, sous quelque forme que ce soit (même « depuis un lien fourni ») ;
- héberger ou redistribuer un binaire d'émulateur (GameUnite télécharge chez l'auteur, comme Scoop) ;
- modifier un émulateur (patch binaire, build maison) ;
- les mods de jeux (packs de textures, mods Switch, packs graphiques Cemu) : trop variables, trop d'origines ; peut-être plus tard ;
- shaders et décors RetroArch (Mega Bezel…) : affaire de goût, pas de « meilleur réglage » ;
- macOS, Linux, Android : comme la v1, le code reste portable mais seule la cible Windows est construite.

## 3. Décisions

| Sujet | Décision |
|---|---|
| Ordre | Socle (E0), installation (E1), manettes (E2), qualité (E3), succès (E4) ; E4 peut passer avant E2 s'il le faut, il ne dépend que de E0 |
| Principe d'écriture | Les domaines (manettes, qualité, succès) calculent des **intentions** (`fichier, clé, valeur`) ; seul le socle écrit, avec sauvegarde et registre des clés possédées |
| Réglage fait à la main | Une clé que GameUnite a écrite et que l'utilisateur a changée depuis n'est plus touchée ; elle apparaît « modifiée à la main » avec « Reprendre la main » |
| Émulateur en cours | Rien n'est écrit tant que son processus tourne |
| Moment | Juste avant chaque lancement, pour l'émulateur lancé seulement (quelques millisecondes), et sur demande depuis les réglages |
| Activation | Par émulateur et par domaine (manettes, qualité, succès) ; activé d'office pour un émulateur installé par GameUnite, demandé une fois pour un émulateur déjà présent |
| Catalogue | Fichier `catalog/emulators.json` du dépôt, embarqué dans l'exécutable ; versions et SHA-256 figés ; mise à jour à distance signée (ed25519), désactivée tant que le dépôt est privé |
| Politique d'installation | `direct` (téléchargement automatique), `guide` (page officielle ouverte, GameUnite installe le fichier que l'utilisateur a téléchargé), `configurer` (jamais installé, seulement réglé s'il est déjà là) |
| Emplacement | `%LOCALAPPDATA%\GameUnite\emulators\<id>\`, en mode portable de l'émulateur quand il existe (réglages connus, à côté de l'exécutable) |
| Manettes | Identité vue par SDL 3 (`SDL3.dll` officiel, licence zlib, livré avec GameUnite et chargé dynamiquement) ; la navigation de l'interface reste sur `gilrs` |
| Disposition | Positionnelle (le bouton du bas de la manette est le bouton du bas de la console émulée), sauf une manette Nintendo sur une console Nintendo : par étiquette (A = A), comme les profils vérifiés de ref-configs |
| Qualité | Quatre niveaux (Léger, Moyen, Élevé, Très élevé) déduits de la carte graphique ; définition interne calculée sur la hauteur de l'écran cible ; réglage par jeu ±1 niveau |
| Améliorations par jeu | Seulement celles livrées par l'émulateur ou par son projet (base de PCSX2, codes de Dolphin, patchs RPCS3) ; écran large activé d'office, 60 fps sur demande (peut changer la vitesse du jeu) |
| Succès | API web officielle (nom + clé d'API web) pour l'affichage ; jeton de connexion obtenu une fois (mot de passe jamais stocké) et écrit dans les émulateurs ; mode hardcore désactivé par défaut |
| Identification des jeux | Bibliothèque `rcheevos` (MIT), sa partie `rhash`, compilée avec `cc` ; CHD lus par la crate `chd` (BSD-3) |
| Secrets | Gestionnaire d'identifiants de Windows (comme ScreenScraper) : clé d'API web, jeton RetroAchievements |
| Licence de GameUnite | GPL-3.0-or-later recommandée (compatible avec rcheevos, SDL, chd et l'esprit des émulateurs) ; à trancher avant publication (déjà dans le reste à faire de la v1) |

## 4. Architecture

```
                       interface Svelte
     Réglages › Émulateurs · Manettes · Qualité · Succès · fiche de jeu
                              │ commandes Tauri / événements
┌─────────────────────────────┴───────────────────────────────────────┐
│ gu-app : prepare.rs (avant chaque lancement), emulators.rs (tâches)  │
├──────────┬─────────────┬──────────────┬──────────────┬──────────────┤
│gu-install│  gu-pads    │  gu-quality  │  gu-cheevos  │ gu-launcher  │
│catalogue,│ SDL 3, ordre│ matériel,    │ API web, rc_ │ (règles de   │
│télécharg.│ des joueurs │ niveaux,     │ hash, cache, │ recherche +  │
│BIOS      │ → intentions│ → intentions │ → intentions │ émulateurs   │
│          │             │              │              │ installés)   │
├──────────┴─────────────┴──────────────┴──────────────┴──────────────┤
│ gu-emu : émulateurs connus, détection, fichiers de config,            │
│          éditeurs (ini, Qt, cfg RetroArch, yaml, toml, xml, json),     │
│          registre des clés possédées, sauvegardes, « rendre la main » │
└───────────────────────────────────────────────────────────────────────┘
```

### 4.1 Nouvelles crates

| Crate | Rôle | Dépend de |
|---|---|---|
| `gu-emu` | Émulateurs connus (identité, exécutables, dispositions d'installation, fichiers de config), détection, éditeurs de formats, application des intentions avec registre et sauvegardes | `gu-core` |
| `gu-install` | Catalogue, téléchargement (reprise, vérification SHA-256), extraction (zip, 7z), installation portable, mises à jour, désinstallation, cœurs RetroArch, fichiers système (BIOS) | `gu-core`, `gu-emu` |
| `gu-pads` | Manettes vues par SDL 3 (nom, GUID selon le pilote, fabricant, capteurs), ordre des joueurs, intentions de mappage et de raccourcis par émulateur | `gu-core`, `gu-emu` |
| `gu-quality` | Matériel (DXGI, écran), cible d'affichage, niveau, intentions de qualité par émulateur, améliorations par jeu | `gu-core`, `gu-emu` |
| `gu-cheevos` | Compte, API web, `rc_hash` (C), correspondance jeu ↔ RetroAchievements, cache, intentions de connexion des émulateurs | `gu-core`, `gu-emu`, `gu-library` |

Toutes sont sans Tauri et testées seules. Le réseau passe par le trait `Http` de `gu-scraper`, déplacé dans une petite crate `gu-http` (réexportée par `gu-scraper` sous le même nom `http`, rien ne change pour lui) et complété d'un POST de formulaire et d'un téléchargement avec reprise, SDL par un trait `PadSource`, DXGI par un trait `HardwareProbe` : les tests n'ont besoin ni de réseau, ni de manette, ni de carte graphique.

### 4.2 Intentions et application

Un domaine ne touche jamais un fichier. Il rend une liste d'intentions :

```rust
pub struct Intent {
    pub file: ConfigFile,      // id d'émulateur + rôle du fichier (ex. dolphin/gfx)
    pub key: KeyPath,          // section + clé (ini), chemin (yaml/json/toml/xml), clé (cfg)
    pub value: Value,          // texte, ou Absent pour supprimer
    pub domain: Domain,        // Pads, Quality, Cheevos
    pub reason: String,        // « Définition ×4 pour 1440 lignes », affiché en simulation
}
```

`gu-emu::apply(intents, registry, dry_run)` :
1. regroupe par fichier, refuse tout si le processus de l'émulateur tourne ;
2. lit le fichier avec l'éditeur de son format (qui garde ordre, commentaires, fins de ligne et encodage) ;
3. pour chaque clé : si GameUnite l'a déjà écrite et que la valeur actuelle n'est plus la sienne → **modifiée à la main**, ignorée et signalée ; sinon, si la valeur change → écrite, et le registre note la valeur d'origine (la première fois) et la valeur écrite ;
4. sauvegarde du fichier d'origine la première fois que GameUnite y écrit (`<fichier>.gameunite-origine`), puis écriture atomique (temporaire + remplacement) ;
5. rend un rapport : écrites, inchangées, modifiées à la main, erreurs.

Le registre (`config_dir\emulators\<id>\registre.json`) garde, par fichier et par clé : valeur d'origine (ou absente), dernière valeur écrite, domaine, date. « Rendre la main » (par émulateur, par domaine ou en tout) remet les valeurs d'origine des clés encore à GameUnite et vide le registre. « Reprendre la main » sur une clé modifiée à la main la remet dans le registre avec sa valeur actuelle comme nouvelle origine.

### 4.3 Émulateurs connus (`gu-emu`)

Chaque émulateur est décrit en Rust (tables statiques testées), avec :
- `id` stable (`retroarch`, `pcsx2`, `dolphin`, `duckstation`, `ppsspp`, `melonds`, `azahar`, `cemu`, `rpcs3`, `xemu`, `xenia`, `flycast`, `mame`, `vita3k`, `shadps4`, `eden`, `ryujinx`) ;
- noms d'exécutables (débuts, minuscules, comme `window.rs` et `logs.rs`, qui seront rebranchés sur cette table) ;
- noms de règles ES-DE correspondantes (`RETROARCH`, `PCSX2`, `DOLPHIN`…), pour relier un lancement à un émulateur ;
- dispositions d'installation : **portable** (marqueur à côté de l'exécutable : `portable.txt` pour Dolphin, PCSX2, DuckStation, Xenia ; dossier `user\` pour Eden et Azahar ; RetroArch, RPCS3 et Cemu le sont par défaut), **Scoop** (`scoop\persist\<nom>`), **installée** (`%APPDATA%`, `Documents`) ; la disposition est détectée à partir de l'exécutable trouvé ;
- fichiers de config par rôle, avec leur format et leur chemin dans chaque disposition (ex. `pcsx2/main` → `inis\PCSX2.ini`, format ini « clé = valeur ») ;
- versions connues : un adaptateur peut dépendre de la version (lue dans les métadonnées de l'exécutable ou dans le catalogue) ; une version plus récente que la dernière testée est réglée quand même, avec un avertissement dans le rapport.

Formats gérés par des éditeurs qui ne réécrivent que les lignes touchées : ini (`clé = valeur` et `clé=valeur`, clés répétées), ini Qt (`clé\default=true` à passer à `false` avec la valeur, sinon la valeur est ignorée : piège noté chez Wabfall), cfg RetroArch (`clé = "valeur"`), YAML (RPCS3 ; édition de chemins scalaires dans le texte, sans tout reformater), TOML (xemu, Xenia, avec `toml_edit`), XML (Cemu), JSON (Ryujinx, `serde_json` avec ordre préservé).

### 4.4 Avant chaque lancement (`gu-app::prepare`)

Dans `play::start`, entre la résolution de la commande et le script `game-start` :
1. l'émulateur est identifié par l'exécutable résolu (table de `gu-emu`) ; inconnu → rien ;
2. pour chaque domaine activé sur cet émulateur : intentions calculées (manettes branchées, niveau de qualité et réglage du jeu, compte RetroAchievements) ;
3. `apply` ; un refus (émulateur déjà ouvert) ou une erreur n'empêche jamais le lancement : le jeu part avec les réglages présents, et un toast le dit ;
4. le rapport est gardé pour l'écran « Dernier lancement » des réglages et dans le journal.

Budget : moins de 50 ms hors première identification d'un jeu pour les succès (calcul de l'empreinte, mis en cache).

### 4.5 Ligne de commande

Options de `gameunite.exe`, dans le style de celles de la v1 (`--import`, `--resolve`…) :
- `--emulators` (liste et état), `--install <id>`, `--update [<id>]`, `--uninstall <id> [--keep-data]`, `--bios [<système>]`, `--bios-import <dossier>` ;
- `--pads` (manettes vues, joueurs, GUID par pilote) ;
- `--prepare <système/jeu> [--dry-run]` (intentions et rapport, sans lancer) ;
- `--release <id> [--domain pads|quality|cheevos]` (rendre la main) ;
- `--quality` (carte graphique, écran, niveau, définitions calculées) ;
- `--display 1920x1080@60` et `--display clear` (cible d'affichage temporaire, pour un script de streaming) ;
- `--cheevos-login` (nom, clé d'API web et mot de passe lus sur l'entrée standard), `--cheevos-logout`, `--cheevos-status`.

### 4.6 Fichiers

- `config_dir\emulators\<id>\registre.json`, `config_dir\emulators\etat.json` (domaines activés, réponses données) ;
- `%LOCALAPPDATA%\GameUnite\emulators\<id>\` (programmes) ; `...\emulators\_telechargements\` (temporaire, reprise) ;
- `cache_dir\cheevos\` (listes de jeux par console, badges) ; `cache_dir\quality\` (base de patchs RPCS3) ;
- base SQLite : migrations `0006_quality.sql` (E3) et `0007_cheevos.sql` (E4), section 8.4.

## 5. E1 — Installation des émulateurs

### 5.1 Catalogue

`catalog/emulators.json`, embarqué à la compilation, validé par un test (schéma, URL en `https://`, SHA-256 de 64 caractères, licence SPDX, politique cohérente). Par émulateur :

```json
{
  "id": "pcsx2",
  "name": "PCSX2",
  "systems": ["ps2"],
  "license": "GPL-3.0-or-later",
  "licenseUrl": "https://github.com/PCSX2/pcsx2/blob/master/COPYING.GPLv3",
  "homepage": "https://pcsx2.net",
  "policy": "direct",
  "policyNote": "",
  "windows-x64": {
    "version": "2.4.0",
    "url": "https://github.com/PCSX2/pcsx2/releases/download/v2.4.0/pcsx2-v2.4.0-windows-x64-Qt.7z",
    "sha256": "…",
    "size": 0,
    "archive": "7z",
    "root": "",
    "exe": "pcsx2-qt.exe",
    "portable": [{ "touch": "portable.txt" }]
  }
}
```

Les valeurs ci-dessus sont un exemple de forme : versions, URL et empreintes réelles sont écrites par l'outil de mise à jour du catalogue, jamais à la main.

Mise à jour du catalogue : un binaire de maintenance `catalog-refresh` (dans `gu-install`, non livré) lit `catalog/sources.toml` (dépôt GitHub et motif d'asset, ou modèle d'URL pour les sites des auteurs), interroge l'API des releases, télécharge chaque nouvel asset, calcule SHA-256 et taille, et réécrit `emulators.json`. Lancé à la main ou par une CI hebdomadaire qui ouvre une PR : une nouvelle version d'émulateur passe toujours par une relecture humaine.

Mise à jour à distance (quand le dépôt sera public) : GameUnite télécharge `emulators.json` et `emulators.json.sig` depuis le dépôt, vérifie la signature ed25519 avec la clé publique compilée dans l'exécutable, et ne retient la copie distante que si elle est valide et plus récente (`catalogVersion`). Sans cela, seul le catalogue embarqué compte.

### 5.2 Catalogue initial (Windows x64)

| Émulateur | Systèmes | Licence | Politique | Source |
|---|---|---|---|---|
| RetroArch (+ cœurs) | consoles 8/16/32 bits, arcade, portables | GPL-3.0 (cœurs : variables, affichées) | direct | buildbot.libretro.com (stable ; cœurs : nightly, vérifiés par l'index du buildbot) |
| PCSX2 | PS2 | GPL-3.0 | direct | GitHub PCSX2/pcsx2 |
| Dolphin | GameCube, Wii | GPL-2.0-or-later | direct | dl.dolphin-emu.org (versions stables) |
| PPSSPP | PSP | GPL-2.0-or-later | direct | ppsspp.org |
| melonDS | DS | GPL-3.0 | direct | GitHub melonDS-emu/melonDS |
| Azahar | 3DS | GPL-2.0 | direct | GitHub azahar-emu/azahar |
| Cemu | Wii U | MPL-2.0 | direct | GitHub cemu-project/Cemu |
| RPCS3 | PS3 | GPL-2.0 | direct | GitHub RPCS3/rpcs3-binaries-win |
| xemu | Xbox | GPL-2.0 | direct | GitHub xemu-project/xemu |
| Xenia Canary | Xbox 360 | BSD-3-Clause | direct | GitHub xenia-canary/xenia-canary-releases |
| Flycast | Dreamcast, Naomi | GPL-2.0 | direct | GitHub flyinghead/flycast |
| Vita3K | PS Vita | GPL-2.0 | direct | GitHub Vita3K/Vita3K |
| shadPS4 | PS4 | GPL-2.0 | direct | GitHub shadps4-emu/shadPS4 |
| MAME | arcade | GPL-2.0-or-later | direct | GitHub mamedev/mame (archive auto-extractible, exécutée après vérification de l'empreinte) |
| DuckStation | PS1 | CC-BY-NC-ND-4.0 | **guide** | page officielle : son auteur n'autorise pas le reconditionnement ni la distribution par des tiers |
| Eden, Ryujinx et dérivés | Switch | GPL | **configurer** | jamais téléchargés : poursuites et demandes de retrait de Nintendo contre les émulateurs Switch (Yuzu 2024, Eden 2026) ; s'ils sont déjà installés, GameUnite les règle |

Chaque entrée garde un lien vers la licence, le site et, quand l'auteur en a un, la page de dons ; l'écran de l'émulateur les affiche. Avant d'ajouter un émulateur `direct`, on vérifie et on note dans `policyNote` : licence qui permet la redistribution, source officielle publique, pas d'opposition connue de l'auteur, pas de procédure en cours. Le moindre doute → `guide` ou `configurer`. Cette liste est revue à chaque mise à jour du catalogue.

### 5.3 Installation

1. Téléchargement dans `_telechargements\<id>-<version>.part` avec reprise (`Range`), progression envoyée à l'interface ; SHA-256 calculé au fil de l'eau ; empreinte différente → fichier supprimé, erreur, rien d'installé.
2. Extraction dans `_telechargements\<id>-<version>\` (zip : crate `zip` ; 7z : crate `sevenz-rust2` ; auto-extractible : exécuté avec ses options silencieuses vers ce dossier, seulement si l'empreinte est bonne) ; aucun chemin hors du dossier (protection « zip slip »).
3. Première installation : déplacement vers `emulators\<id>\`, puis marqueurs portables. Mise à jour : copie par-dessus des fichiers de l'archive seulement (les fichiers de l'utilisateur, saves et réglages, ne sont jamais supprimés), puis suppression des fichiers de l'ancienne version absents de la nouvelle, d'après le manifeste d'installation (`emulators\<id>\.gameunite-fichiers.json`).
4. Inscription : GameUnite ajoute ses propres règles de recherche en tête de celles d'ES-DE (section 5.6) ; l'émulateur est aussitôt utilisable pour toutes les consoles qui l'appellent.
5. Domaines activés d'office pour cet émulateur ; premier réglage appliqué tout de suite (manettes, qualité, succès).

Rien n'est installé pendant qu'une partie tourne ; une mise à jour attend que l'émulateur soit fermé.

### 5.4 Installation guidée (`guide`)

GameUnite explique pourquoi (texte de `policyNote`), ouvre la page officielle dans le navigateur, puis surveille le dossier Téléchargements pendant 15 min à la recherche d'un fichier au nom attendu (`assetPattern` du catalogue). Trouvé (ou choisi à la main dans un sélecteur de fichier) : empreinte comparée au catalogue si elle y est (sinon avertissement), puis mêmes étapes 2 à 5. GameUnite ne fait qu'installer, à la demande de l'utilisateur, ce qu'il a téléchargé lui-même chez l'auteur.

### 5.5 Cœurs RetroArch

Les cœurs nécessaires sont ceux des commandes ES-DE des consoles qui ont des jeux. Source : `https://buildbot.libretro.com/nightly/windows/x86_64/latest/<cœur>_libretro.dll.zip` ; intégrité : TLS et CRC32 de l'index `.index-extended` du buildbot (le buildbot ne publie pas de SHA-256). Licence lue dans le fichier `info\<cœur>.info` de RetroArch et affichée ; les cœurs « non commerciaux » sont acceptés (GameUnite est gratuit) mais signalés. Un cœur manquant au lancement, avec un RetroArch géré par GameUnite : l'écran d'erreur propose « Installer le cœur ».

### 5.6 Recherche des émulateurs installés

`gu-launcher::find_emulator` reçoit, en plus des règles d'ES-DE, une liste « GameUnite » (`id` → chemin de l'exécutable installé, et pour RetroArch le dossier `cores`) consultée en premier pour les noms de règles de l'émulateur. Un émulateur installé ailleurs reste trouvé par les règles d'ES-DE, comme aujourd'hui.

### 5.7 Fichiers système (BIOS, firmwares, clés)

Jamais téléchargés. L'écran « Fichiers système » liste, par console qui a des jeux : fichiers attendus, dossier où l'émulateur choisi les lit, état (présent et reconnu par son MD5, présent mais inconnu, absent), et à quoi ils servent (« sans ce fichier, Beetle Saturn ne démarre rien »). Table embarquée, construite à partir des fichiers `info` des cœurs RetroArch et de la documentation de chaque émulateur autonome (noms, MD5, dossier) ; les MD5 sont des faits, pas des fichiers. Action « Importer depuis un dossier » : GameUnite parcourt un dossier choisi par l'utilisateur, reconnaît les fichiers par leur MD5 et les copie au bon endroit (jamais de déplacement ni de suppression). Firmware PS3, clés Switch et Wii U : explication et ouverture du dossier attendu, rien d'automatique.

### 5.8 Assistant du premier lancement

Après l'import de la ludothèque : « Ces consoles ont des jeux mais pas d'émulateur », avec l'émulateur conseillé par console (celui de la commande par défaut d'ES-DE, s'il est `direct`) et un bouton « Tout installer ». Repoussable, et repris dans Réglages › Émulateurs.

## 6. E2 — Manettes

### 6.1 Identité des manettes

`gu-pads` charge `SDL3.dll` (fourni à côté de l'exécutable, release officielle de libsdl-org, licence zlib) avec `libloading`, initialise le sous-système gamepad avec `SDL_HINT_JOYSTICK_ALLOW_BACKGROUND_EVENTS`, puis lit pour chaque manette : nom, GUID, fabricant, produit, type (`SDL_GetGamepadType` : Xbox, PS4, PS5, Switch Pro…), présence d'accéléromètre et de gyroscope. Deux passes, `SDL_HINT_JOYSTICK_RAWINPUT` à 1 puis à 0, donnent les deux GUID (RawInput et XInput) : selon le pilote qu'ils utilisent, les émulateurs ne voient pas le même (piège vérifié chez Wabfall : Eden voit le GUID XInput, xemu et RPCS3 le GUID RawInput). Sans `SDL3.dll` ou en cas d'échec : manettes inconnues, domaine Manettes inactif, signalé dans les réglages.

### 6.2 Joueurs

Ordre par défaut : ordre de branchement. L'écran Réglages › Commandes › Joueurs montre les manettes branchées avec leur numéro ; « Appuyer sur un bouton pour devenir joueur 1 » réordonne. L'ordre choisi est mémorisé par GUID + nom (une manette rebranchée reprend sa place). Jusqu'à 4 joueurs (8 pour RetroArch, mais l'interface s'arrête à 4).

### 6.3 Ce qui est écrit

- **Mappage** : positionnel (par étiquette pour une manette Nintendo sur une console Nintendo), pour chaque joueur, avec la manette de ce joueur ; sticks, gâchettes, vibrations ; gyroscope transmis quand la manette en a et que l'émulateur sait l'utiliser (Eden, Ryujinx, Cemu, Dolphin pour le pointeur Wiimote, Azahar).
- **Raccourcis communs** (identiques partout, modificateur réglable, Select par défaut ; touches clavier entre parenthèses) : menu de l'émulateur Select + haut (F1), sauver Select + RB (F2), charger Select + LB (F4), emplacement −/+ Select + ←/→ (F6/F7), avance rapide Select + RT (Espace), rembobiner Select + LT, pause Select + bouton de gauche (P), capture Select + bouton de droite (F8). Quitter reste le combo de GameUnite (Select + Start deux fois), qui marche partout ; les raccourcis « quitter » des émulateurs et leurs confirmations de fermeture sont retirés pour éviter les doublons. Un raccourci que l'émulateur ne sait pas faire est simplement absent ; l'écran Joueurs affiche le mémo par émulateur.

### 6.4 Adaptateurs

| Émulateur | Fichiers | Ce qui identifie la manette |
|---|---|---|
| RetroArch | `retroarch.cfg` | pilote `sdl2`, `input_playerN_joypad_index` ; mappage par les profils `autoconfig` de RetroArch ; raccourcis `input_*_btn` + `input_enable_hotkey_btn` |
| PCSX2 | `inis\PCSX2.ini` `[Pad1..4]`, `[Hotkeys]` | `SDL-<n>/…` (n = index SDL) |
| DuckStation | `settings.ini` `[Pad1..4]`, `[Hotkeys]` | `SDL-<n>/…` |
| Dolphin | `Config\GCPadNew.ini`, `WiimoteNew.ini`, `Hotkeys.ini`, `Dolphin.ini` (`SIDevice`, `BackgroundInput`) | `XInput/<n>/Gamepad` pour une manette XInput, sinon `SDL/<n>/<nom>` ; une seule manette par profil (le profil mélangé ne répondait pas à la manette virtuelle d'Apollo) |
| Azahar | `user\config\qt-config.ini` `[Controls]` | `engine:sdl,guid:<GUID>,port:<n>` |
| Eden | `user\config\qt-config.ini` `[Controls]` | `guid:<GUID XInput sans CRC>,port:<n>` (ports numérotés par GUID) |
| Ryujinx (si présent) | `Config.json` `input_config` | `<index>-<GUID au format .NET>` |
| Cemu | `controllerProfiles\controllerN.xml` | `<index>_<GUID SDL avec CRC>` ; constante Pro Controller de Cemu 2.6 périmée : mappage écrit en entier |
| RPCS3 | `config\input_configs\global\Default.yml` | `Device: <nom SDL> <n>` ; une manette Microsoft s'appelle « XInput Controller » chez lui ; aucune clé inconnue (sinon tout le fichier est ignoré) |
| xemu | `xemu.toml` `[input.bindings]` | `port1 = '<GUID RawInput>'` |
| PPSSPP, Xenia | — | XInput natif : rien à écrire pour une manette XInput ; avertissement pour une autre manette |
| melonDS, Flycast, MAME, Vita3K, shadPS4 | — | v1 : non gérés (liste « à venir » dans l'écran) |

Chaque adaptateur est testé sur des fichiers réels (copies anonymisées des configs de Wabfall et des fichiers neufs créés par chaque émulateur) : entrée, manettes simulées, sortie attendue.

## 7. E3 — Qualité graphique

### 7.1 Matériel et cible

- Carte graphique par DXGI (`IDXGIFactory6::EnumAdapterByGpuPreference`, haute performance) : nom, fabricant, mémoire vidéo dédiée.
- Écran : celui de la fenêtre de GameUnite (`MonitorFromWindow`, `EnumDisplaySettings`) : définition et fréquence.
- Cible temporaire (streaming) : `gameunite --display 1920x1080@60`, effacée par `--display clear` ou au redémarrage de GameUnite. Chez Wabfall, `mode-jeu.py debut/fin` appellera `--display` avec la définition du client Moonlight à la place de ses `ECHELLES`.

### 7.2 Niveau

| Niveau | Règle par défaut | Sur-échantillonnage visé |
|---|---|---|
| Léger | GPU intégré, ou moins de 3 Go de mémoire vidéo | ×1 (la définition de l'écran, sans plus) |
| Moyen | 3 à 6 Go | ×1 |
| Élevé | 6 à 11 Go | ×1,5 |
| Très élevé | 12 Go et plus | ×2 |

Réglable : Automatique (défaut) ou niveau forcé. Par jeu (menu rapide et fiche) : « Plus fluide » (−1 niveau), « Automatique », « Plus beau » (+1), enregistré en base.

### 7.3 Définition interne

Facteur = arrondi supérieur de (hauteur cible × sur-échantillonnage) ÷ hauteur native de la console, borné par le maximum du niveau pour cet émulateur. Hauteurs natives : PS1 240, N64 240, 3DS 240 (écran du haut), DS 192, PSP 272, PS2 448, GameCube et Wii 528, Dreamcast et Xbox 480, Wii U, PS3, Xbox 360 et Switch 720. Exemple : écran 1440 lignes, Très élevé, PS2 → 1440 × 2 ÷ 448 = 6,4 → ×7, borné à ×6 ; le même jeu streamé en 1080p sur un niveau Élevé → 1080 × 1,5 ÷ 448 = 3,6 → ×4.

Émulateurs et réglages écrits (v1) :

| Émulateur | Définition | Toujours (sauf Léger) |
|---|---|---|
| PCSX2 | `upscale_multiplier` (max ×8) | filtrage anisotrope 16x, mélange précis « élevé » ; patchs écran large et désentrelacement de sa base (`EnableWideScreenPatches`, `EnableNoInterlacingPatches`) |
| DuckStation | `ResolutionScale` (max ×8) | PGXP, couleurs 24 bits ; écran large selon sa base de jeux |
| Dolphin | `InternalResolution` (max ×6) | anisotrope 16x, ubershaders hybrides, codes écran large de sa base `Sys\GameSettings` |
| Azahar | `resolution_factor` (max ×10) | — |
| Eden, Ryujinx | `resolution_setup` / mise à l'échelle (×1 à ×3) | filtre de mise à l'échelle adapté |
| Cemu | — (définition par packs graphiques, hors périmètre) | API Vulkan, compilation de shaders asynchrone |
| RPCS3 | `Resolution Scale` (100 à 300 %) | shaders asynchrones avec interpréteur ; patchs d'écran large et de résolution de sa base (`patch.yml` officiel) |
| xemu | `render_scale` (×1 à ×4) | — |
| Xenia | `draw_resolution_scale_x/y` (×1 à ×3) | — |
| PPSSPP | `InternalResolution` (max ×8) | — |
| RetroArch | options des cœurs 3D : Beetle PSX HW, Mupen64Plus-Next, Flycast, PPSSPP | pilote vidéo Vulkan (sauf GPU qui ne le gère pas) ; consoles 2D : mise à l'échelle entière désactivée, image nette, pas de shader |

Le pilote graphique choisi (Vulkan, Direct3D) dépend de l'émulateur et du fabricant (Vulkan par défaut ; Direct3D 12 pour Dolphin et PCSX2 sur un GPU Intel intégré, réputé plus stable). Synchronisation verticale activée partout.

### 7.4 Améliorations par jeu

- **Écran large** : activé d'office là où l'émulateur ou son projet fournit un patch (PCSX2 : interrupteur global de sa base ; Dolphin : codes `16:9`/`Widescreen` de `Sys\GameSettings\<id>.ini`, activés dans `User\GameSettings\<id>.ini` ; RPCS3 : patchs dont le nom contient « widescreen », « 16:9 », « 21:9 » pour la version exacte du jeu, base téléchargée depuis l'API officielle de RPCS3 et vérifiée par son SHA-256). Désactivable par jeu.
- **60 fps** : jamais d'office (certains patchs changent la vitesse du jeu ou cassent des scènes) ; proposé dans la fiche quand la base en contient un (« Unlock FPS », « 60 FPS », « 60fps »), avec cette mise en garde.
- Les noms de patchs reconnus et exclus (« cheat », « infinite », « debug »…) sont une liste testée.

### 7.5 Ce qui n'est pas fait

Pas de banc d'essai automatique, pas de détection du VRR, pas de génération d'images (Smooth Motion, Lossless Scaling), pas de HDR : chacun de ces points dépend trop du pilote et de l'écran. Le réglage « Plus fluide » couvre le cas d'un jeu qui rame.

## 8. E4 — Succès RetroAchievements

### 8.1 Compte

Réglages › Succès : nom d'utilisateur et clé d'API web (copiée de la page des réglages du site ; un QR code vers cette page aide sur une télé) pour l'affichage ; « Connecter les émulateurs » demande le mot de passe une fois, obtient un jeton de connexion par la même requête que les émulateurs (`dorequest.php?r=login2`, en-tête `User-Agent: GameUnite/<version>`), oublie le mot de passe et garde le jeton dans le gestionnaire d'identifiants. RetroDECK procède de la même façon ; on demandera tout de même confirmation à l'équipe de RetroAchievements avant publication (section 11).

### 8.2 Émulateurs connectés

| Émulateur | Écrit |
|---|---|
| RetroArch | `cheevos_enable`, `cheevos_username`, `cheevos_token`, `cheevos_hardcore_mode_enable` |
| PCSX2 | `[Achievements]` `Enabled`, `Username`, `Token`, `LoginTimestamp`, `ChallengeMode` |
| DuckStation | `[Cheevos]` `Enabled`, `Username`, `Token`, `LoginTimestamp`, `ChallengeMode` |
| Dolphin | `RetroAchievements.ini` `Enabled`, `Username`, `ApiToken`, `HardcoreEnabled` |
| PPSSPP | `[Achievements]` `AchievementsEnable`, `AchievementsUserName` + jeton dans `PSP\SYSTEM\ppsspp_retroachievements.dat` |

Hardcore désactivé par défaut (réglage global ; le hardcore coupe les sauvegardes d'état et le rembobinage). Un jeton refusé (expiré) est signalé : « Reconnecter » redemande le mot de passe.

### 8.3 Succès d'un jeu

- Empreinte du jeu par `rc_hash` (`rcheevos/src/rhash`, compilé avec `cc`, licence MIT) selon la console RetroAchievements ; lecture des CHD par la crate `chd` (fonctions de lecture de piste passées à `rc_hash`) ; mise en cache par chemin, taille et date du fichier.
- Correspondance empreinte → jeu par la liste des jeux de la console avec leurs empreintes (`API_GetGameList.php?i=<console>&h=1&f=1`), mise en cache 30 jours.
- Fiche du jeu : bloc « Succès » (gagnés / total, points, liste avec badges, gagnés en couleur, verrouillés en gris, date) par `API_GetGameInfoAndUserProgress.php` ; cache 10 minutes, rafraîchi au retour d'une partie. Badges dans le cache des médias.
- Accueil : nouveau type de rangée « Succès en cours » (jeux commencés, triés par dernière partie, avec la progression), à partir de `API_GetUserCompletionProgress.php`.
- Correspondance consoles ES-DE → identifiants de consoles RetroAchievements : table embarquée et testée.
- Jeux sans succès connus (traductions, romhacks : empreinte différente) : bloc absent, rien d'affiché.

### 8.4 Base de données

`0006_quality.sql` (E3) :

```sql
ALTER TABLE games ADD COLUMN quality_bias INTEGER NOT NULL DEFAULT 0;   -- -1, 0, +1
ALTER TABLE games ADD COLUMN widescreen INTEGER;                         -- NULL = auto, 0, 1
ALTER TABLE games ADD COLUMN fps_patch INTEGER NOT NULL DEFAULT 0;
```

`0007_cheevos.sql` (E4) :

```sql
CREATE TABLE ra_hash (
  game_id INTEGER PRIMARY KEY REFERENCES games(id) ON DELETE CASCADE,
  size INTEGER NOT NULL, mtime INTEGER NOT NULL,
  hash TEXT,            -- NULL : console non gérée ou fichier illisible
  ra_game_id INTEGER    -- NULL : pas de jeu RetroAchievements pour cette empreinte
);
```

## 9. Rester en règle

- **Aucune redistribution** : GameUnite ne contient et n'héberge aucun émulateur (seule exception : `SDL3.dll`, bibliothèque sous licence zlib qui le permet, et `rcheevos`, MIT, compilé dedans) ; il télécharge chez l'auteur, au moment où l'utilisateur le demande.
- **Souhaits des auteurs** respectés au-delà de la lettre des licences (DuckStation en `guide`).
- **Rien de protégé** : ni jeux, ni BIOS, ni firmwares, ni clés, ni liens vers eux ; l'aide aux fichiers système se limite à vérifier et ranger ce que l'utilisateur possède.
- **Prudence juridique** : pas d'installation automatique d'émulateurs visés par des procédures (Switch) ; la liste est revue à chaque mise à jour du catalogue.
- **Crédits visibles** : licence, site et page de dons de chaque émulateur dans l'interface ; fichier `THIRD-PARTY.md` pour SDL, rcheevos, chd.
- **Services tiers** : API RetroAchievements utilisée selon sa documentation, avec cache et en-tête identifiant GameUnite ; confirmation demandée à l'équipe pour l'usage du jeton (section 11).

## 10. Interface

- **Réglages › Émulateurs** (nouvelle rubrique) : un émulateur par ligne (icône, version installée, mise à jour disponible, politique, domaines gérés) ; fiche d'un émulateur : Installer / Mettre à jour / Désinstaller (avec ou sans ses données), licence et liens, dossier, domaines (Manettes, Qualité, Succès) activables, clés modifiées à la main, « Rendre la main » ; sous-écran **Fichiers système** ; assistant « Consoles sans émulateur ». Progression des téléchargements dans la barre du haut (comme le scraper).
- **Réglages › Commandes** : nouvelle section **Joueurs** (manettes, ordre, mémo des raccourcis, modificateur).
- **Réglages › Qualité** (nouvelle rubrique) : carte graphique et écran détectés, niveau (Automatique ou forcé), écran large d'office, aperçu « ce que GameUnite réglera » par console.
- **Réglages › Succès** (nouvelle rubrique) : compte, connexion des émulateurs, hardcore, état par émulateur.
- **Fiche de jeu** : bloc Succès ; menu rapide : Qualité (Plus fluide / Automatique / Plus beau), Écran large, 60 fps (si un patch existe).
- **Écran d'erreur de lancement** : « Installer <émulateur> » / « Installer le cœur » quand le catalogue le permet.
- Tout reste faisable à la manette (saisie de la clé d'API au clavier à l'écran, ou par QR code vers une page du site).

## 11. Points à confirmer avant de publier

1. Usage du jeton RetroAchievements obtenu par `login2` et écrit dans les émulateurs : demander à l'équipe de RetroAchievements (Discord des développeurs) ; repli prévu si refus : GameUnite active les succès dans chaque émulateur et l'utilisateur s'y connecte une fois lui-même.
2. Pour chaque émulateur `direct` : relecture de sa licence et de ses conditions de distribution au moment de l'ajout (noté dans `policyNote`).
3. Licence de GameUnite (GPL-3.0-or-later recommandée).

## 12. Jalons

Chaque jalon a son plan (`docs/superpowers/plans/2026-11-12-emulation-e<N>-*.md`) et se termine par une version utilisable et une liste de vérifications manuelles.

- **E0 — Socle** : `gu-http` (déplacé de `gu-scraper`), `gu-emu` (émulateurs connus, détection, éditeurs, `apply`, registre, rendre la main), `window.rs`/`logs.rs` rebranchés sur la table, `gu-app::prepare` (sans domaine encore), options `--prepare` et `--release`. *Critère : `gameunite prepare` reconnaît l'émulateur de chaque console chez Wabfall ; une intention de test écrite puis rendue laisse les fichiers identiques à l'octet.*
- **E1 — Installation** : catalogue et `catalog-refresh`, téléchargement et installation, mises à jour, désinstallation, guide, cœurs RetroArch, règles de recherche GameUnite, fichiers système, assistant, écrans. *Critère : sur un Windows neuf avec seulement des ROMs, chaque console qui a des jeux se lance après « Tout installer » et l'import des BIOS depuis un dossier.*
- **E2 — Manettes** : `gu-pads`, adaptateurs, joueurs, raccourcis communs, écran Joueurs. *Critère : Xbox, PS4, Switch Pro et manette Moonlight marchent sans réglage dans chaque émulateur géré ; deux manettes = deux joueurs dans Dolphin, PCSX2 et RetroArch.*
- **E3 — Qualité** : `gu-quality`, niveaux, définition, améliorations, réglage par jeu, cible d'affichage, écrans. *Critère : sur le PC de Wabfall, les réglages calculés valent ceux de `emulateurs-boost.ps1` (à un cran près) ; en streaming 1080p, ceux de `ECHELLES`.*
- **E4 — Succès** : `gu-cheevos`, compte et jeton, connexion des émulateurs, `rc_hash`, fiche, rangée d'accueil. *Critère : un succès débloqué dans RetroArch et dans PCSX2 apparaît sur la fiche au retour de la partie.*

## 13. Tests

- Unitaires dans chaque crate : éditeurs de formats (aller-retour à l'octet près sur des fichiers réels), `apply` (modifiée à la main, rendre la main, émulateur ouvert), calcul de définition, choix du niveau, adaptateurs (fichiers réels en entrée, sortie attendue), catalogue (schéma), téléchargement (faux `Http` : reprise, mauvaise empreinte), extraction (zip slip), correspondances de consoles RetroAchievements, `rc_hash` sur de petites ROMs libres (homebrew) et sur des en-têtes de disques construits dans le test.
- Bout en bout (`e2e/`, Playwright sur le vrai exécutable) : installation d'un faux émulateur depuis un catalogue de test servi en local, écran Émulateurs, bloc Succès avec une API simulée.
- Manuel, par jalon : liste dans `docs/verifications/emulation-e<N>.md` (manettes réelles, streaming Apollo, PC neuf en machine virtuelle pour E1).

## 14. Chez Wabfall

Ce que GameUnite reprend de ref-configs, une fois chaque jalon vérifié (le domaine désactivé dans GameUnite tant que ce n'est pas le cas) :
- E2 remplace `pc/manette-bascule.py` (et sa surveillance), `pc/dolphin-manettes.py` pour les profils de base ; les profils Wiimote par jeu (`JEUX_WIIMOTE`) restent dans ref-configs tant que GameUnite n'a pas de réglages de manette par jeu ;
- E3 remplace `pc/emulateurs-boost.ps1` pour la qualité et les `ECHELLES` de `pc/mode-jeu.py` (qui appellera `gameunite --display`) ; restent dans ref-configs : Mega Bezel, packs de textures, mods Switch, packs Cemu, patchs 60 fps choisis à la main ;
- E4 remplace la connexion manuelle dans chaque émulateur ;
- E1 ne change rien à son installation Scoop : ses émulateurs sont trouvés comme aujourd'hui et réglés en disposition Scoop.

## 15. Décisions prises pendant E0

- `window.rs` et `logs.rs` de `gu-launcher` gardent leurs tables ; un test vérifie que tout émulateur qu'ils connaissent est aussi dans `gu-emu::KNOWN` (pas de dépendance de `gu-launcher` vers `gu-emu`).
- Une installation Scoop est une installation portable : le dossier `current` de Scoop relie `persist` par des jonctions.
- JSON réécrit en ordre alphabétique des clés (Ryujinx l'accepte) ; les autres formats ne changent que les lignes touchées.
- Domaines désactivés par défaut pour tout émulateur (`etat.json`) ; E1 les active à l'installation, E2 pose la question pour les émulateurs déjà là.

## 16. D�cisions prises pendant E1

- Les �mulateurs install�s sont ajout�s en t�te des r�gles de recherche d'ES-DE au chargement des sources : `gu-launcher` n'a pas chang�.
- Crit�re du jalon : � Windows neuf avec ES-DE et des ROMs, sans �mulateur � (GameUnite lit les syst�mes d'ES-DE ; sans ES-DE, il n'a pas de syst�mes).
- Le catalogue distant sign� est pr�t mais d�sactiv� (`REMOTE_URL` vide) tant que le d�p�t est priv�.
- Installation guid�e : `portable.txt` pos� pour l'�mulateur install� (DuckStation lit ses r�glages � c�t� de lui).

## 17. Décisions prises pendant E2

- `Value::Many` représente les clés INI répétées : PCSX2 et DuckStation écrivent un même raccourci plusieurs fois (manette puis clavier). Les éditeurs TOML et JSON refusent cette valeur (`NotScalar`).
- Les parties numériques d'un chemin JSON indexent les tableaux : Ryujinx range ses joueurs dans `input_config`, un tableau (`input_config › 0 › id`, etc.).
- Les adaptateurs sont écrits à partir des configurations vérifiées de ref-configs. Les gabarits sont dans `crates/gu-pads/templates/` ; les tests travaillent sur des copies des fichiers réels dans `crates/gu-pads/tests/fixtures/`.
- Passes SDL : RetroArch, RPCS3 et xemu s'appuient sur la passe RawInput ; Eden prend le GUID de la passe XInput sans CRC ; Azahar, Cemu et Ryujinx prennent le GUID brut de la passe RawInput ; PCSX2, DuckStation et RetroArch écrivent l'index SDL. Dolphin écrit `XInput/<emplacement>/Gamepad` pour une manette XInput, sinon `SDL/0/<nom>`. RPCS3 écrit le nom vu par SDL (« XInput Controller » pour Microsoft) suivi de son rang.
- Ryujinx : `id = "<rang parmi les manettes de même GUID>-<GUID brut au format .NET Guid>"` ; le GUID brut garde son CRC et les trois premiers groupes sont inversés comme le fait .NET (`SDL2GamepadDriver.GenerateGamepadId`).
- xemu : `gamepad_id` se trouve dans `[input] gamepad_mappings = [ { gamepad_id = '…' } ]`, un tableau de tables en ligne que l'éditeur TOML de gu-emu ne sait pas adresser. GameUnite écrit donc seulement `[input.bindings] portN` (GUID brut) et laisse `gamepad_id` tel quel ; un TODO le reprendra quand l'éditeur saura modifier un tableau de tables.
- Cemu : le gabarit SDL vient de la sauvegarde vérifiée `controller0.xml.bak-20261027-sdl` (API `SDLController`, uuid `<index>_<GUID>`), pas du profil courant, qui est en DSU + XInput. Les joueurs 2 à 4 utilisent un second gabarit « Wii U Pro Controller ».
- DuckStation : son `settings.ini` de test est presque vide (seulement `[Main]` et `[AutoUpdater]`), donc les noms de raccourcis (`FastForward`, `Rewind`, `SaveSelectedSaveState`…) n'ont pas été vérifiés sur un fichier réel ; les tests ne contrôlent que la forme écrite.
- Dolphin : `SIDevice0` est absent du `Dolphin.ini` par défaut et ajouté par GameUnite ; les profils fournis contiennent déjà `SIDevice1` à `SIDevice3` dans `[Core]`. `BackgroundInput` est écrit dans `[Input]`.
- Azahar n'a qu'un joueur : toutes les lignes `guid:` de `[Controls]` prennent le GUID brut de la manette 1. Eden écrit `player_N_type = 0` et une ligne `\default=false` pour chaque clé du gabarit.
- RPCS3 : seuls `Handler: SDL` et `Device` sont écrits ; les correspondances (`Config:`) restent celles que RPCS3 a écrites. Un bloc `Player N Input` absent n'est pas créé par l'éditeur YAML.
- Les confirmations de fermeture sont désactivées pour PCSX2, DuckStation, Dolphin, Eden et Azahar ; RetroArch gère sa propre sortie.
- Les profils Wiimote par jeu (Nunchuk, Horizontale, MotionPlus) restent dans ref-configs.

## 18. Décisions prises pendant E3

- Maximums par niveau calés sur les valeurs vérifiées de ref-configs : PCSX2 6x, Dolphin 5x, Eden 3x, Azahar jusqu'à 9x ; les tests de `scale.rs` encodent ces valeurs.
- Azahar reste à 1 pour 1 sur l'écran du haut quel que soit le niveau : son preset calcule avec le sur-échantillonnage « Moyen » (`ceil(h/240)`).
- Seul l'écran principal est lu (GDI), pas l'écran de la fenêtre : `--display` couvre le streaming.
- Dolphin : les codes sont écrits dans `[OnFrame_Enabled]` avec une ligne nue `$<nom>` ; cela demande `Format::IniList` dans `gu-emu` (Bool(true) = ligne présente, Absent = retirée). Vérifié sur le format de `Sys/GameSettings` et les fichiers `GameSettings` de ref-configs.
- Le YAML garde deux modes : `Format::Yaml` (E0/E2) refuse toujours un parent absent, pour ne pas créer de bloc `Player N Input` partiel dans les manettes RPCS3 ; `Format::YamlCreate` (E3) crée les parents des clés de `patch_config.yml` et met les clés entre guillemets quand RPCS3 l'exige.
- Source de `patch.yml` retenue : API officielle `https://rpcs3.net/compatibility?patch&api=v1&v=1.2`, SHA-256 du champ JSON vérifié, cache d'une semaine dans `cache/quality/rpcs3-patch.yml` ; repli sur la copie que RPCS3 télécharge lui-même dans `<rpcs3>/patches/patch.yml`. Le HTTP est optionnel : sans réseau, le lancement utilise le repli et ne bloque jamais.
- PCSX2 sans patch 60 fps en v1 : ses patchs 60 fps vivent dans `patches.zip`, hors de la base `patch.yml` de RPCS3 ; le menu rapide ne propose que l'écran large.
- Sur-échantillonnage en streaming : il est conservé (Très élevé en 1080p donne PCSX2 ×5, contre ×4 dans `ECHELLES`). « Plus fluide » sur le jeu, ou un niveau forcé Élevé, redonne ×4 sans changer de règle ; le critère E3 tolère un cran d'écart.
- Préférences par jeu dans `games` (`quality_bias`, `widescreen`, `fps_patch`) : elles survivent aux réimports et ne passent pas par l'écrivain ES-DE.
- Les fichiers par jeu de Dolphin utilisent un rôle `game` avec `{GAME}` dans `FileDef.rel` et le registre `game:<id>` ; `release` reconnaît les anciennes entrées sans suffixe.

## 19. Décisions prises pendant E4

- rcheevos est épinglé au tag `v12.5.0`. L'API de hachage retenue est l'API classique (`rc_hash_generate_from_file` et `rc_hash_generate_from_buffer`) ; un lecteur de fichiers Rust remplace `fopen` pour les chemins Unicode, et un lecteur CD Rust remplace le lecteur par défaut pour les CHD (repli sur le lecteur rcheevos pour les BIN/CUE et ISO).
- rcheevos 12.5 hache l'archive elle-même quand on lui passe un .zip pour une console connue : gu-cheevos décompresse donc le premier fichier utile du ZIP et hache son contenu. C'est ce que fait aussi le test de hachage.
- CHD : chd 0.4.0 lit les hunks ; les métadonnées CHTR/CHT2 donnent les pistes, les 4 trames de bourrage de la première piste sont sautées, et un secteur est lu sur 2352 octets dans une trame de 2448. Le type de piste 7 est l'audio ; FIRST_DATA, LAST, LARGEST et la première piste de la seconde session sont résolus dans la table de pistes.
- Champs de l'API vérifiés : DateEarned / DateEarnedHardcore (progression), Results / NumAwarded / MaxPossible (complétion), Hashes (liste des jeux). Les URL des badges passent par media.retroachievements.org (ou le serveur de test).
- Écriture du jeton login2 dans les émulateurs : à demander à l'équipe RetroAchievements avant publication (spec §11.1). D'ici là, les clés « activer » restent écrites et l'utilisateur peut se connecter une fois dans chaque émulateur.
- La rangée « Succès en cours » est construite dans src-tauri après Library::home_rows : la bibliothèque préserve la rangée vide pour garder sa place, puis l'application la remplit ou la retire (pas de compte, pas de réseau ou aucun jeu commencé).
- Les tests de bout en bout remplacent l'API par GU_TEST_RA_SITE (debug seulement) et gardent les identifiants en mémoire avec GU_TEST_SECRETS : ils ne touchent pas au gestionnaire d'identifiants Windows.
- Les badges sont téléchargés par `cheevos_badge` dans `cache/cheevos/badges` puis servis par la route `badge/<nom>.png` du protocole ; aucune URL distante n'est chargée dans la WebView.
