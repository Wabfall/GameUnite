# GameUnite — conception de la v1

Date : 11/11/2026. Statut : validée en brainstorming, à relire avant le plan du jalon 1.

Maquettes :
- prototype interactif (accueil, consoles, collections, favoris, recherche, fiche, vidéos) : `docs/maquettes/prototype/` (code) et l'artifact « Salon de jeux » (version avec la vraie ludothèque) ;
- écrans ajoutés par la v1 : `docs/maquettes/ecrans-v1.html` (12 écrans, illustrations neutres).

## 1. Résumé

GameUnite est une interface de salon pour lancer ses jeux : émulateurs et jeux PC, à la manette, sur une télé, un écran de bureau ou en streaming (Moonlight). Le style est celui de l'Apple TV : fond plein écran de ce qui a le focus, aperçus vidéo, rangées horizontales, fiche de jeu. Elle remplace ES-DE, dont elle lit les fichiers et reprend les fonctions les plus utilisées, sans en dépendre.

C'est un logiciel générique : il doit marcher sur n'importe quel PC Windows avec ou sans ES-DE. L'installation de Wabfall (NAS, Syncthing, Apollo, scripts `pc/*.py` du dépôt ref-configs) n'est qu'un cas d'usage, branché par des scripts d'événements et la ligne de commande, jamais codé en dur.

## 2. Objectifs et non-objectifs

Objectifs de la v1 :
- parcourir 3 000 jeux à 60 images/s sur le PC, démarrage en moins de 2 s base en cache ;
- tout faire à la manette (Xbox, PlayStation, Switch Pro), le clavier et la souris marchant aussi ;
- lire une installation ES-DE existante sans rien perdre ni rien casser, et pouvoir revenir à ES-DE ;
- lancer les jeux exactement comme ES-DE (mêmes règles d'émulateurs, mêmes variables) et les jeux PC (Steam, Epic, Ubisoft) ;
- reprendre les fonctions d'ES-DE les plus utilisées (section 8) ;
- être adaptable : accueil composable, thèmes, commandes, densité d'affichage, scripts d'événements.

Non-objectifs de la v1 :
- macOS, Linux/Steam Deck (v2), Android (v3) : le code reste portable (section 4.4), mais seule la cible Windows est construite et testée ;
- ajouter des jeux (téléchargement, gestion des ROMs) : GameUnite lit ce qui existe ;
- synchroniser des sauvegardes : c'est le rôle d'outils externes, branchables par événements ;
- comptes, réseau, télémétrie : rien ne sort du poste, hors scraper et images Steam à la demande ;
- thèmes ES-DE (XML) : non pris en charge, GameUnite a son propre format de thème.

## 3. Décisions

| Sujet | Décision |
|---|---|
| Socle | Tauri 2 : cœur en Rust, interface dans la WebView2 de Windows (pas de Chromium embarqué) |
| Interface | Svelte 5 + TypeScript + Vite, CSS sans framework, variables CSS pour les thèmes |
| Manettes | Lues dans le cœur Rust (`gilrs`), y compris en arrière-plan ; l'interface ne lit pas l'API Gamepad |
| Base | SQLite locale (`rusqlite`, embarquée), source de vérité des données de GameUnite |
| ES-DE | Lu nativement (gamelists, médias, collections, systèmes, règles d'émulateurs) ; réécriture optionnelle des gamelists (activée par défaut) |
| Langue | Code, identifiants et commits en anglais ; interface en français et en anglais dès la v1 ; spec et docs utilisateur en français |
| Plateforme v1 | Windows 10/11 x64 |
| Dépôt | GitHub privé `Wabfall/GameUnite`, licence choisie avant toute publication |
| Découpage | 5 jalons, un plan d'implémentation chacun (section 13) |

## 4. Architecture

```
┌──────────────────────── GameUnite.exe ────────────────────────┐
│  Interface (WebView2, Svelte)                                 │
│   vues · moteur de focus · thèmes · i18n                      │
│        ▲ commandes Tauri typées      │ événements             │
│        │ (requête → réponse)         ▼ (cœur → interface)     │
│  Cœur Rust (src-tauri)                                        │
│   app ─┬─ library (SQLite)        ┌─ input (gilrs, combos)    │
│        ├─ esde (lecture/écriture) ├─ media (cache, protocole) │
│        ├─ pcgames (Steam, Epic,   ├─ scraper                  │
│        │   Ubisoft)               ├─ events (scripts)         │
│        └─ launcher (commandes,    └─ settings, i18n, logs     │
│            processus, temps de jeu)                           │
└───────────────────────────────────────────────────────────────┘
        │ lit / écrit                         │ lance
   ES-DE (gamelists, médias,            émulateurs, Steam,
   es_systems, es_find_rules)           Epic, Ubisoft
```

### 4.1 Crates Rust

Un espace de travail Cargo ; chaque crate a une responsabilité et des tests propres. Les crates « métier » ne dépendent pas de Tauri : on les teste et on pourra les réutiliser (ligne de commande, v2 multiplateforme) sans l'interface.

| Crate | Rôle | Dépend de |
|---|---|---|
| `gu-core` | Types partagés (`GameId`, `System`, `Game`, `MediaKind`…), erreurs, chemins de configuration | — |
| `gu-library` | Base SQLite : schéma, migrations, requêtes (listes, filtres, recherche, rangées d'accueil) | `gu-core` |
| `gu-esde` | Lecture et écriture des formats ES-DE | `gu-core` |
| `gu-pcgames` | Détection des jeux Steam, Epic, Ubisoft | `gu-core` |
| `gu-launcher` | Résolution des commandes, lancement, surveillance des processus, sortie forcée | `gu-core`, `gu-esde` |
| `gu-media` | Vignettes réduites, cache disque, résolution des chemins d'images et de vidéos | `gu-core` |
| `gu-scraper` | ScreenScraper, LaunchBox, miniatures libretro ; file de travail et quota | `gu-core`, `gu-library` |
| `gu-input` | Manettes (`gilrs`), répétition, combos, mappage, glyphes | `gu-core` |
| `gu-events` | Scripts d'événements | `gu-core` |
| `gameunite` (src-tauri) | Application : assemble les crates, commandes et événements Tauri, fenêtre, ligne de commande | toutes |

Bibliothèques prévues : `rusqlite` (feature `bundled`), `quick-xml`, `serde`/`serde_json`, `gilrs`, `sysinfo`, `image` (+ encodeur WebP), `notify` (surveillance des dossiers), `keyring` (identifiants du scraper), `reqwest` (scraper), `tracing` + `tracing-appender` (journal), `windows` (premier plan, fenêtres, registre).

### 4.2 Échanges cœur ↔ interface

- **Commandes** (interface → cœur, réponse typée) : `home_rows()`, `list_games(query)`, `game(id)`, `similar(id)`, `systems()`, `collections()`, `search(text)`, `toggle_favorite(id)`, `launch(id, options)`, `settings_get/set`, `collection_edit(...)`, `game_edit(id, fields)`, `scrape(scope)`, etc. Les types sont générés vers TypeScript (`specta` + `tauri-specta`) pour qu'interface et cœur ne divergent jamais.
- **Événements** (cœur → interface) : `nav` (commande de navigation venue de la manette), `pad_changed` (manette branchée, type pour les glyphes), `game_started`, `game_ended` (durée, code de sortie, message de script), `library_changed` (après import ou scraping), `scrape_progress`, `toast`.
- **Médias** : protocole interne `gu://media/<clé>` servi par le cœur (vignettes du cache, images et vidéos d'origine avec requêtes partielles pour la lecture vidéo). Aucun accès direct de l'interface au disque.

### 4.3 Fichiers et dossiers

- Configuration : `%APPDATA%\GameUnite\` (`settings.json`, `home.json`, `themes\`, `scripts\`, `gameunite.db`) ; en mode portable (fichier `portable.txt` à côté de l'exécutable), tout est dans `data\` à côté de l'exécutable.
- Cache : `%LOCALAPPDATA%\GameUnite\cache\` (vignettes, images Steam), effaçable sans perte.
- Journal : `%LOCALAPPDATA%\GameUnite\logs\gameunite-<date>.log`, 14 jours gardés.

### 4.4 Portabilité (préparer la v2 sans la construire)

Tout ce qui est propre à Windows (registre, premier plan des fenêtres, `WM_CLOSE`, chemins `%APPDATA%`) est isolé derrière un module `platform` par crate, avec une implémentation Windows seulement en v1. Les règles ES-DE sont lues pour la plateforme courante (`resources/systems/windows/`), le code accepte déjà `linux` et `macos`.

## 5. Bibliothèque

### 5.1 Identité d'un jeu

- ROM ou jeu en dossier : `(system, chemin relatif au dossier du système)`, par exemple `("snes", "Super Metroid (Europe).zip")`. Un renommage de fichier donne un nouveau jeu ; les données propres (favori, temps de jeu, choix d'émulateur) sont rattachées par le nom de fichier sans extension quand l'ancien chemin a disparu au même import (cas des conversions ISO → CHD).
- Jeu PC : `("steam", appid)`, `("epic", app_name)`, `("ubisoft", install_id)`.

### 5.2 Schéma SQLite (v1)

- `systems(id, name, full_name, manufacturer, year, rom_dir, extensions, platform_ids, sort_order, hidden, alt_emulator)`
- `games(id, system_id, path, name, sort_name, description, release_date, developer, publisher, genre, players_min, players_max, rating, age_rating, kid_friendly, hidden, source, added_at, updated_at, is_dir, launch_uri, alt_emulator, folderlink)` ; `age_rating` = âge minimal (PEGI ou équivalent), rempli par le scraper quand la source le donne ; index sur `system_id`, `sort_name`, `rating`
- `game_user(game_id, favorite, play_count, playtime_s, last_played, emulator_override, disc_choice)` : données de l'utilisateur, jamais écrasées par un import
- `game_locks(game_id, field)` : champs modifiés à la main, que l'import et le scraper n'écrasent plus
- `media(game_id, kind, path, width, height, mtime)` ; `kind` ∈ cover, back, fanart, screenshot, titlescreen, marquee (logo), 3dbox, physical, video, manual, miximage
- `collections(id, name, kind, rules_json, sort_order, group_name)` ; `kind` ∈ custom, auto, filter
- `collection_games(collection_id, game_id, position)`
- `play_sessions(game_id, started_at, ended_at, exit_code, emulator)`
- `scrape_state(game_id, source, status, matched_by, last_try, retry_after)`
- `games_fts` : table FTS5 sur nom, développeur, éditeur, genre, console, pour la recherche

Migrations numérotées, appliquées au démarrage ; sauvegarde `gameunite.db.bak-<date>` avant chaque migration.

### 5.3 Import ES-DE

Détection, dans l'ordre : chemin réglé à la main ; `%USERPROFILE%\ES-DE` ; installation portable (dossier `ES-DE` à côté de `ES-DE.exe`, y compris l'installation Scoop `persist\es-de\ES-DE`). Dans le dossier trouvé :
- `settings/es_settings.xml` : `ROMDirectory`, `MediaDirectory`, `CollectionSystemsCustom` (ordre des collections) ;
- `gamelists/<système>/gamelist.xml` : tous les champs ES-DE (`name`, `desc`, `rating` 0-1, `releasedate`, `developer`, `publisher`, `genre`, `players`, `favorite`, `hidden`, `kidgame`, `playcount`, `lastplayed`, `playtime`, `altemulator`, `folderlink`, et `<alternativeEmulator>` en tête de fichier) ; les champs inconnus sont conservés tels quels à la réécriture ;
- `downloaded_media/<système>/<type>/<nom>.<ext>` : nom du fichier sans extension, sauf pour les jeux en dossier (`Demon's Souls.ps3.jpg`) ; extensions png, jpg, webp, mp4, pdf ;
- `collections/custom-<nom>.cfg` : un chemin `%ROMPATH%/<système>/<fichier>` par ligne ;
- `custom_systems/es_systems.xml` et `es_find_rules.xml`, fusionnés avec ceux livrés par ES-DE (`resources/systems/windows/` de l'installation) ; un système ou une règle personnalisée remplace celle d'origine de même nom, comme dans ES-DE.

Un fichier XML illisible ou une image corrompue est ignoré et journalisé ; le reste de l'import continue. Les jeux d'un dossier de ROMs absents des gamelists sont ajoutés avec leur nom de fichier, comme ES-DE. Les fichiers ignorés par ES-DE (extensions hors liste du système, dossiers `_hidden` marqués `<hidden>`) le sont aussi.

Import complet au premier démarrage, puis incrémental : surveillance des dossiers (`notify`) et comparaison des dates de modification au démarrage. Un import ne touche jamais `game_user` ni les champs verrouillés.

### 5.4 Réécriture vers ES-DE (option « Rester compatible ES-DE », activée par défaut)

Favori, masqué, adapté aux enfants, nombre de parties, dernière partie, temps de jeu, émulateur alternatif par jeu et champs modifiés dans l'éditeur sont réécrits dans le `gamelist.xml` du système, et les collections perso dans leur `custom-<nom>.cfg`. Règles :
- jamais pendant qu'ES-DE tourne (processus `ES-DE.exe` détecté) : les écritures attendent, regroupées ;
- écriture dans un fichier temporaire puis remplacement atomique, sauvegarde `gamelist.xml.bak-gameunite` gardée (une seule, la dernière) ;
- l'ordre des entrées et les champs inconnus sont préservés ; seuls les champs gérés changent.

### 5.5 Jeux PC

- Steam : `SteamPath` du registre (`HKCU\Software\Valve\Steam`), `steamapps/libraryfolders.vdf`, `appmanifest_<appid>.acf` de chaque bibliothèque ; outils et redistribuables exclus (liste d'appids et `StateFlags`). Images : cache local de Steam (`appcache/librarycache/<appid>/`), sinon CDN Steam (`library_600x900`, `library_hero`, `logo`), mises en cache.
- Epic : manifestes `%ProgramData%\Epic\EpicGamesLauncher\Data\Manifests\*.item`.
- Ubisoft Connect : `HKLM\SOFTWARE\WOW6432Node\Ubisoft\Launcher\Installs\<id>`.
- Fiches : boutique Steam en français (`appdetails`), mises en cache ; Epic et Ubisoft par le scraper (LaunchBox).
- Les jeux PC forment un système d'identifiant `pcgames` (nom « PC » ; `pc` est le système DOS d'ES-DE) ; une option permet d'en exclure (liste « pas jouable à la manette », réglable).

## 6. Lancement

### 6.1 Résolution de la commande

Reprise du comportement d'ES-DE :
- le système fournit une ou plusieurs `<command label="…">` ; la première est celle par défaut ; `<alternativeEmulator>` du gamelist change le défaut du système, `<altemulator>` celui d'un jeu, et le choix fait dans GameUnite (`emulator_override`) passe avant tout ;
- `%EMULATOR_<NOM>%` est cherché avec les règles `es_find_rules.xml` : `winregistrypath`, `winregistryvalue`, `systempath`, `staticpath` (avec `%ESPATH%`), dans cet ordre de règles ; `%CORE_<NOM>%<fichier>` par la règle `corepath` (`%EMUPATH%` = dossier de l'émulateur) ;
- variables prises en charge : `%ROM%`, `%ROMRAW%`, `%ROMPATH%`, `%BASENAME%`, `%FILENAME%`, `%ESPATH%`, `%EMUDIR%`, `%GAMEDIR%`, `%STARTDIR%`, `%RUNINBACKGROUND%`, `%HIDEWINDOW%`, `%INJECT%`, `%ESCAPESPECIALS%` ; une variable inconnue est une erreur explicite (pas de lancement silencieusement faux) ;
- jeux en dossier : `<folderlink>` du gamelist, sinon règles d'ES-DE (dossier `.ps3`, `.wua`…) ;
- multi-disques : le `.m3u` est le jeu ; les disques du `.m3u` sont masqués de la liste ;
- jeux PC : `steam://rungameid/<appid>`, `com.epicgames.launcher://apps/<app>?action=launch&silent=true`, `uplay://launch/<id>/0`, ou exécutable direct si réglé.

Chaque résolution est testable sans lancer : `gameunite --resolve <système/jeu>` affiche la commande, l'émulateur trouvé et la règle utilisée.

### 6.2 Pendant la partie

- Le jeu est lancé dans un objet de tâche Windows (job object) quand c'est possible, pour suivre ses processus enfants. Pour Steam, Epic et Ubisoft, le lanceur ne fait que transmettre : la partie est le processus dont l'exécutable est sous le dossier d'installation du jeu (attente 3 min au plus de son apparition).
- L'interface est mise en pause : vidéos arrêtées, rendu figé, manettes ignorées par l'interface, fenêtre réduite si l'option est active. Le cœur garde une consommation négligeable (scrutation des processus toutes les 2 s, manettes à 60 Hz pour le combo).
- Combo de sortie, réglable (défaut : Select + Start deux fois en 3 s, l'action partant au relâchement ; un appui avec LB ou RB enfoncé ne compte pas, pour ne pas gêner le combo de Moonlight) : `WM_CLOSE` aux fenêtres du jeu, arrêt forcé après un délai réglable (6 s par défaut, 12 s pour un jeu PC). Une liste d'émulateurs « qui gèrent eux-mêmes la sortie » (RetroArch par défaut) est exclue.
- Fin de partie : session enregistrée (`play_sessions`, `game_user`), GameUnite revient au premier plan sur le jeu joué (contournement de la protection de premier plan de Windows par `AllowSetForegroundWindow` et entrée simulée si nécessaire), écran « Retour de partie » (maquette 12).
- Échec : un émulateur introuvable est signalé avant le lancement avec les chemins essayés ; une fermeture en moins de 3 s affiche le code de sortie et les dernières lignes du journal de l'émulateur si son chemin est connu (table par émulateur, extensible dans les réglages), et propose l'émulateur alternatif (maquette 11).

### 6.3 Scripts d'événements

Comme ES-DE : `scripts\<événement>\*` (`.bat`, `.cmd`, `.ps1`, `.py`, `.exe`), exécutés dans l'ordre alphabétique, sans fenêtre, avec un délai maximal (10 s, réglable ; au-delà, journalisé et ignoré). Événements : `startup`, `quit`, `game-start`, `game-end`, `screensaver-start`, `screensaver-end`, `library-updated`. Arguments : chemin du jeu, nom, système, nom complet du système (comme ES-DE), plus des variables d'environnement `GU_GAME_ID`, `GU_SYSTEM`, `GU_EMULATOR`, `GU_PLAYTIME_S` (fin de jeu). Une ligne `gameunite-toast: <message>` écrite par un script sur sa sortie s'affiche dans l'interface. `game-start` peut bloquer le lancement s'il sort avec le code 2 (et un message), pour un script de préparation qui échoue.

Chez Wabfall, `pc/mode-jeu.py`, `pc/manette-bascule.py` et la synchronisation des sauvegardes s'y branchent ; GameUnite n'en sait rien.

### 6.4 Ligne de commande

- `gameunite` : ouvre l'interface (instance unique : un second lancement passe ses arguments à la première) ;
- `gameunite --continue` : relance le dernier jeu joué, puis ouvre l'interface à la fin ;
- `gameunite --launch <système>/<fichier>` ou `--launch steam:<appid>` ;
- `gameunite --resolve <jeu>` : affiche la commande sans lancer ;
- `gameunite --import` : import ES-DE et jeux PC sans interface ;
- `gameunite --list recent|favorites|collection:<nom> --json` : pour des outils externes (tuiles Apollo).

Ces commandes remplacent `pc/jouer.py` et alimentent `pc/apollo-apps.py`.

## 7. Interface

### 7.1 Vues

Reprises du prototype validé (`docs/maquettes/prototype/`) :
- **Accueil** : présentation de ce qui a le focus (logo ou nom, console, année, genre, joueurs, note, favori, dernière partie et temps de jeu, début de la description), fond plein écran, rangées horizontales ; la rangée qui a le focus se place à 55 % de la hauteur, celles du dessus s'effacent.
- **Consoles** (par constructeur), **Collections** (par groupe), **Favoris** (filtre par console), **Recherche** (clavier à l'écran utilisable à la manette, clavier physique, suggestions ; une lettre tapée depuis n'importe quel onglet ouvre la recherche).
- **Page de console / de collection** : en-tête, filtres rapides (Tous, Favoris, Mieux notés, Plus récents, De A à Z, Jamais lancés), grille de jaquettes.
- **Fiche de jeu** : boutons Continuer ou Jouer, Nouvelle partie, Favori, Manuel ; sélecteur d'émulateur et de disque ; description, développeur, éditeur, sortie, joueurs, temps de jeu, lancements ; raccourcis vers la console et les collections ; rangée « Dans le même esprit » (score : collections communes × 3, genres communs × 2, note × 2, même console + 0,5, favori + 0,5).
- **Réglages**, **éditeur d'accueil**, **menu rapide**, **écran de veille**, **saisie du code**, **éditeur de fiche**, **scraper**, **erreur de lancement**, **retour de partie** : `docs/maquettes/ecrans-v1.html`.

### 7.2 Moteur de focus

Repris du prototype, en module TypeScript testé :
- navigation spatiale entre les éléments focusables de la vue active (et de la barre d'onglets pour une vue racine) : candidats dans le demi-plan de la direction, score `écart principal + écart secondaire × 4` à l'horizontale, `écart principal × 1,2 + écart secondaire × 0,6` à la verticale ;
- mémoire de position par rangée (on retrouve la vignette qu'on avait quittée) et par vue ;
- répétition : 360 ms avant la première répétition, puis toutes les 105 ms ;
- défilement : une rangée défile pour garder la vignette visible avec une marge ; une grille garde l'élément dans la bande 120 px – (hauteur − 70 px) ;
- souris : le survol donne le focus sans défiler, avec inclinaison et reflet sur les vignettes ; toucher : balayage vertical sur l'accueil, défilement natif ailleurs.

### 7.3 Commandes par défaut

| Bouton | Action |
|---|---|
| Croix, stick gauche | Naviguer |
| A | Ouvrir, choisir |
| B | Retour ; depuis une vue racine, va aux onglets puis à l'accueil |
| Y | Favori |
| X | Son des aperçus |
| LB / RB | Onglet précédent / suivant |
| LT / RT | Lettre précédente / suivante dans une liste triée par nom |
| Menu (Start) | Menu rapide |
| Vue (Select) | Surprends-moi, au relâchement et seulement si aucun autre bouton n'a été pressé entre-temps (pour ne pas gêner les combos de Moonlight) |

Glyphes selon la manette branchée (Xbox, PlayStation, Nintendo, avec l'inversion A/B de Nintendo par défaut réglable). Clavier : flèches, Entrée, Échap, Retour arrière, Tab / Maj+Tab, F favori, M son, R Surprends-moi, Menu contextuel ou F10 menu rapide.

### 7.4 Aperçus vidéo

Sur l'accueil, la vidéo du jeu qui a le focus démarre après 1,3 s, en fondu au-dessus de l'illustration ; la description s'efface 2,5 s plus tard ; à la fin, retour à l'illustration. Sur la fiche, après 0,8 s. Son : coupé jusqu'à la première action de l'utilisateur (règle des WebView), puis actif avec montée progressive, réglable (toujours coupé, toujours actif). Les vidéos sont lues depuis leur fichier d'origine par le protocole `gu://media`, sans recompression.

### 7.5 Performances

- Vignettes réduites à la volée par le cœur (240 px pour les jaquettes, 560 px pour les vignettes larges, 1 280 px pour les fonds ; JPEG q85 pour les images opaques, WebP sans perte quand il y a de la transparence) et mises en cache ; l'interface ne reçoit jamais d'image d'origine de plusieurs Mo sauf en fond de fiche.
- Grilles et rangées virtualisées au-delà de 60 éléments.
- Une seule vidéo à la fois ; décodage matériel de WebView2.
- Données de liste paginées par le cœur ; recherche par FTS5.
- Budget : 60 images/s en navigation sur le PC de Wabfall (RTX 5070) et sur un PC modeste de référence (iGPU Intel UHD 630) ; mémoire de l'interface sous 400 Mo.

## 8. Fonctions reprises d'ES-DE

| Fonction | Comportement dans GameUnite | Jalon |
|---|---|---|
| Collections automatiques | Tous les jeux, Favoris, Derniers joués (50), Multijoueur (3 joueurs et plus) ; chacune peut être masquée | 3 |
| Collections perso | Créées, renommées, supprimées ; jeux ajoutés et retirés depuis le menu rapide ; ordre et groupe réglables ; importées et réécrites au format `custom-*.cfg` | 3 |
| Filtres et tris | Genre, joueurs, note minimale, console, favoris, jamais lancés, texte ; tris par nom, note, date de sortie, dernière partie, temps de jeu, nombre de parties ; un filtre s'enregistre en collection « filtre » réutilisable comme rangée | 3 |
| Saut par lettre | LT / RT dans une liste triée par nom, lettre affichée en grand, réglette de position | 3 |
| Surprends-moi | Jeu au hasard dans la vue affichée (filtres compris) ou dans tout le catalogue depuis l'accueil ; ouvre sa fiche | 3 |
| Émulateur alternatif | Par console (réglages) et par jeu (fiche, menu rapide), lu et réécrit au format ES-DE | 2 |
| Multi-disques, jeux en dossier | `.m3u`, `folderlink`, dossiers `.ps3` / `.wua` | 2 |
| Écran de veille | Après N minutes sans action (10 par défaut), jamais pendant une partie : vidéos au hasard ou diaporama d'illustrations, source réglable (tout, favoris, une collection) ; A lance le jeu affiché | 3 |
| Modes Complet / Kiosque / Enfant | Kiosque : ni réglages, ni édition, ni masquage. Enfant : en plus, seuls les jeux `kid_friendly` (ou, si la règle d'âge est active, ceux dont `age_rating` est inférieur ou égal à l'âge réglé) et les rangées autorisées. Code de 4 boutons pour en sortir, 30 s de blocage après 3 erreurs | 3 |
| Masquer un jeu | Menu rapide ou éditeur ; une option des réglages les affiche à nouveau | 4 |
| Éditeur de fiche | Nom, description, genre, joueurs, note, date, développeur, éditeur, adapté aux enfants, masqué, jaquette ; un champ modifié est verrouillé | 4 |
| Scraper | Section 9 | 4 |
| Manuels | PDF de `downloaded_media/<système>/manuals/` ou téléchargés par le scraper, lus dans un lecteur à la manette (pdf.js : page suivante/précédente, zoom, défilement au stick) | 4 |
| Scripts d'événements | Section 6.3 | 2 |

## 9. Scraper

- Sources, dans l'ordre réglable : ScreenScraper (compte de l'utilisateur, identifiants dans le gestionnaire d'identifiants de Windows ; GameUnite demande ses propres identifiants de développeur à ScreenScraper avant toute diffusion), base publique LaunchBox (`Metadata.zip`, mise en cache), miniatures libretro (jaquettes, captures, écrans titres).
- Correspondance : somme de contrôle (CRC/MD5/SHA1) pour les cartouches, identifiant interne quand il est lisible (série PS1/PS2, identifiant de disque GameCube/Wii, code NDS, title ID Switch/3DS), puis nom normalisé. La méthode est enregistrée (`matched_by`) et affichée.
- Langue et région : français d'abord, puis Europe, puis USA, puis monde (réglable).
- Champs : tous ceux de la fiche (section 5.2), dont la classification d'âge ; médias : jaquette, dos, illustration, capture, écran titre, logo, boîte 3D, support, vidéo, manuel (types réglables).
- Ne remplit que les champs vides et les images absentes, sauf demande explicite ; jamais un champ verrouillé.
- Quota : suivi depuis les réponses de ScreenScraper ; à court de quota, le travail s'arrête et reprend le lendemain là où il s'était arrêté, sans marquer d'« introuvable ». Un jeu vraiment introuvable est réessayé au bout de 30 jours.
- Médias écrits dans `downloaded_media` au format ES-DE quand la compatibilité ES-DE est active (sinon dans le dossier de médias de GameUnite), pour qu'ES-DE en profite aussi.
- Tourne en arrière-plan, suivi dans l'écran Scraper et par un indicateur discret ailleurs ; jamais pendant une partie (réglable).

## 10. Adaptabilité

### 10.1 Accueil composable (`home.json`)

```json
{
  "rows": [
    { "type": "continue", "title": "Continuer", "shape": "wide", "limit": 12 },
    { "type": "favorites", "shape": "poster", "limit": 18 },
    { "type": "because_you_played", "basedOn": 1, "shape": "poster", "excludePlayed": true },
    { "type": "systems" },
    { "type": "top_rated", "shape": "wide", "perSystemMax": 2, "limit": 16 },
    { "type": "collection", "collection": "Canapé", "shape": "wide" },
    { "type": "collections" },
    { "type": "never_played", "minRating": 0.8, "shape": "wide" },
    { "type": "random", "limit": 12, "reshuffle": "startup" },
    { "type": "filter", "title": "RPG Nintendo bien notés", "filter": { "genre": ["RPG"], "manufacturer": ["Nintendo"], "minRating": 0.8 } },
    { "type": "system", "system": "switch", "sort": "recent" },
    { "type": "recently_added", "days": 14 }
  ]
}
```

Chaque rangée a aussi `visibleInKidMode` (faux par défaut) et `title` (sinon titre par défaut traduit). L'éditeur d'accueil (maquette 6) écrit ce fichier ; une modification à la main est relue à chaud.

### 10.2 Thèmes

Un thème est un dossier `themes/<nom>/` :
- `theme.json` : nom, version, auteur ; couleurs (fond, verre, texte, accent, favori) ; polices (affichage, texte ; fichiers fournis dans le thème, jamais téléchargées) ; tailles (vignette large, jaquette, console) ; formes par type de rangée ; rayon des coins ; intensité du flou et des dégradés du fond ; position de l'ancre des rangées ; vidéos activées ; animations (normales, réduites) ;
- `theme.css` optionnel, chargé après le thème de base, pour ce que les variables ne couvrent pas.

Le thème « Salon » (celui du prototype) est fourni. « Dupliquer » crée une copie modifiable depuis les réglages (couleurs, tailles, flou) ; les thèmes fournis ne sont jamais modifiés. Un thème invalide est signalé et remplacé par « Salon ».

### 10.3 Affichage

Densité automatique selon la taille de la fenêtre (télé 16:9, ultra-large 21:9, 16:10, petit écran), réglable : taille du texte, taille des vignettes, marges de sécurité pour les télés qui rognent l'image (overscan, 0 à 5 %).

### 10.4 Commandes

Chaque action est remappable (manette et clavier) ; profils enregistrés par type de manette. Combo de sortie de jeu réglable (section 6.2).

## 11. Réglages

Rubriques (maquette 5), toutes aussi dans `settings.json` :
- **Interface** : langue, mode (Complet, Kiosque, Enfant), code, démarrage en plein écran, démarrage avec Windows, sons de l'interface, aperçus vidéo (délai, son).
- **Accueil** : éditeur de rangées.
- **Thème** : choix, duplication, réglages du thème personnel, densité, overscan.
- **Commandes** : mappage manette et clavier, glyphes, inversion A/B Nintendo, combo de sortie.
- **Lancement** : émulateurs par console, dossiers d'émulateurs supplémentaires, délai d'arrêt forcé, émulateurs qui gèrent la sortie, pause de l'interface, retour au premier plan, temps de jeu, compatibilité ES-DE.
- **Bibliothèque** : dossier ES-DE, dossier des ROMs, consoles affichées et ordre, jeux PC (sources, exclusions), jeux masqués visibles, réimport.
- **Scraper** : sources et ordre, compte ScreenScraper, langue et région, types de médias, champs à remplir.
- **Écran de veille** : délai, type, source.
- **Modes et contrôle parental** : rangées et collections visibles en mode Enfant, règle d'âge.
- **Événements** : liste des scripts trouvés par événement, test d'un script, délai maximal.
- **À propos** : version, journal, dossier de configuration, réinitialisation.

## 12. Erreurs, journal, sécurité

- Erreurs typées dans le cœur (`thiserror`), message utilisateur traduit et détail technique dans le journal ; aucune erreur ne fait planter l'interface : une vue qui échoue affiche un état « impossible de charger » avec une action pour réessayer.
- Import : fichiers illisibles ignorés et listés dans le journal et dans Réglages › Bibliothèque.
- Écritures de fichiers : temporaire puis remplacement atomique, sauvegarde, jamais pendant qu'ES-DE tourne.
- Sécurité Tauri : capacités minimales ; le protocole `gu://media` ne sert que les dossiers de médias connus ; aucune URL distante chargée dans la WebView ; identifiants du scraper dans le gestionnaire d'identifiants de Windows, jamais dans `settings.json` ni dans le journal.
- Scripts d'événements : exécutés seulement depuis le dossier `scripts\` de la configuration.

## 13. Jalons

Chaque jalon a son plan d'implémentation (`docs/superpowers/plans/`), se termine par une version utilisable et une liste de vérifications manuelles.

1. **Bibliothèque et interface** — espace Cargo et projet Tauri ; `gu-core`, `gu-library` (schéma, migrations, FTS), `gu-esde` (lecture seule), `gu-pcgames` (Steam, Epic, Ubisoft), `gu-media` (cache de vignettes, protocole), `gu-input` (navigation à la manette) ; interface : moteur de focus, Accueil (rangées de `home.json` par défaut), Consoles, Collections, Favoris, Recherche, pages console et collection avec filtres rapides, fiche, aperçus vidéo, thème Salon, français et anglais ; lancement simple : première partie de `gu-launcher` (commande par défaut du système, règles d'émulateurs et variables résolues), sans émulateur alternatif, surveillance ni temps de jeu ; favoris enregistrés en base. *Critère : la ludothèque de Wabfall s'affiche entière, fluide, et un jeu de chaque console se lance.*
2. **Lancement complet** — `gu-launcher` (toutes les variables, émulateurs alternatifs, multi-disques, dossiers, jeux PC), surveillance et temps de jeu, combo de sortie, retour au premier plan, écrans d'erreur et de retour de partie, `gu-events`, ligne de commande, réécriture ES-DE (favoris, parties, temps de jeu, émulateur). *Critère : une semaine d'usage sans ES-DE, en direct et en streaming Apollo ; `--continue` remplace `jouer.py`.*
3. **Salon et navigation** — menu rapide, filtres et tris complets, filtres enregistrés, saut par lettre, Surprends-moi, collections automatiques, collections perso (édition, réécriture `.cfg`), écran de veille, modes Kiosque et Enfant.
4. **Gestion** — éditeur de fiche et verrous, masquer, `gu-scraper` (trois sources, quota, reprise), manuels PDF.
5. **Personnalisation et diffusion** — éditeur d'accueil, thèmes (duplication, réglages), densité et overscan, remappage, démarrage avec Windows, installateur (MSI/NSIS de Tauri), mise à jour (`tauri-plugin-updater`, désactivée tant que le dépôt est privé).

Découpage du jalon 1 : **1a** (cœur Rust et `gameunite-cli`, plan `2026-11-11-jalon-1a-coeur.md`) puis **1b** (interface Tauri, plan `2026-11-11-jalon-1b-interface.md`). La lecture des émulateurs alternatifs d'ES-DE est avancée en 1a.

Après la v1 : macOS et Linux/Steam Deck (v2), Android avec lancement par intents (v3, en reprenant les commandes Android d'ES-DE).

## 14. Tests

- **Rust** : tests unitaires par crate. Jeux d'essai dans `tests/fixtures/` : extraits anonymisés de vrais `gamelist.xml`, `es_systems.xml`, `es_find_rules.xml`, `custom-*.cfg`, `libraryfolders.vdf`, `appmanifest_*.acf`, manifestes Epic, `.m3u` ; cas limites (XML cassé, image corrompue, champs inconnus à préserver, jeu en dossier, variables inconnues). La réécriture ES-DE est testée aller-retour (lecture → écriture → lecture : rien de perdu, seuls les champs gérés changent).
- **Interface** : Vitest pour le moteur de focus (grilles, rangées décalées, mémoire), la composition de l'accueil, les filtres, l'i18n (aucune clé manquante entre français et anglais).
- **Intégration** : `gameunite --resolve` et `--import` lancés sur les jeux d'essai en CI.
- **Manuel** : liste de vérifications par jalon (manettes Xbox, PS4, Pro Controller ; streaming Apollo depuis le Mac et le téléphone ; retour après une partie ; écran ultra-large 3440 × 1440 et télé 1080p).
- **CI** : GitHub Actions sous Windows : `cargo fmt --check`, `cargo clippy -D warnings`, `cargo test`, `npm run check` (svelte-check), `npm test`, build Tauri.

## 15. Organisation du dépôt

```
GameUnite/
  Cargo.toml                 espace de travail
  crates/
    gu-core/ gu-library/ gu-esde/ gu-pcgames/ gu-launcher/
    gu-media/ gu-scraper/ gu-input/ gu-events/
  src-tauri/                 application Tauri (crate gameunite)
  ui/                        interface Svelte 5 + TypeScript (Vite)
    src/lib/focus/           moteur de focus
    src/lib/i18n/            fr.json, en.json
    src/views/               Accueil, Consoles, Collections, Favoris, Recherche, Fiche, Réglages…
  themes/salon/              thème fourni
  tests/fixtures/            jeux d'essai
  docs/
    superpowers/specs/       cette spec
    superpowers/plans/       un plan par jalon
    maquettes/               prototype et écrans
  .github/workflows/ci.yml
```

## 16. Migration chez Wabfall (après le jalon 2)

- `pc/jouer.py` → `gameunite --continue` / `--launch` ; `pc/apollo-apps.py` lit `gameunite --list … --json` ; applications Apollo « ES-DE » et « Continuer » pointées sur GameUnite.
- `pc/retour-esde.py` → combo de sortie intégré (tâche planifiée « Retour-ESDE » désactivée).
- `pc/mode-jeu.py debut|fin` → scripts `game-start` / `game-end` (ou prep-cmd d'Apollo, inchangées).
- `pc/es-de-nouveautes.py` → rangée `recently_added`.
- ES-DE reste installé tant que GameUnite n'a pas tenu une semaine sans lui ; la compatibilité ES-DE permet de revenir en arrière.

## 17. Décisions prises pendant le jalon 1a

- Identifiant du système des jeux de boutiques (Steam, Epic, Ubisoft) : `pcgames` ; `pc` reste le système DOS d'ES-DE.
- Vignettes : JPEG q85 pour les images opaques, WebP sans perte quand l'image a de la transparence (la section 7.5 prévoyait du WebP partout).
- Jeux en dossier avec `<folderlink>` (Wii U, Xbox 360 au format GOD) : importés comme des jeux, lancés avec `<chemin>/<folderlink>`.
- `%INJECT%` est géré dès le 1a (nécessaire à Xenia).
- Les entrées Epic et Steam dont le dossier d'installation est absent sont ignorées.
- `load_sources` avertit quand le dossier des ROMs n'existe pas.

### À faire avant le jalon 2 (revue finale du 1a)

- Fait au jalon 2 : un jeu absent d'un import est supprimé avec ses données (`ON DELETE CASCADE` sur `game_user`, `play_sessions`) : sans gravité tant qu'elles viennent d'ES-DE, mais à remplacer par une suppression douce (`missing_since`, purge après N jours) avant que GameUnite écrive ses propres sessions (jalon 2). Le pool du PC change souvent (`roms-pool.ps1 remove`).
- Fait au jalon 2 : choix d'émulateur fait dans GameUnite (`emulator_override`, section 6.1) : prévu au jalon 2, pas encore pris en compte.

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

## 20. Décisions prises pendant le jalon 3

- Collections automatiques : quatre lignes `kind = 'auto'` créées par la migration 0004 (`auto:all`, `auto:favorites`, `auto:recent`, `auto:multiplayer`) ; noms techniques traduits par l'interface, masquables, ni renommables ni supprimables, en tête de l'ordre. « Derniers joués » = 50 derniers lancés ; « Multijoueur » = 3 joueurs et plus.
- Collections « filtre » : `kind = 'filter'`, `rules_json = {"filter": GameFilter, "sort": SortBy}` ; une requête sur une collection auto ou filtre est réécrite en conditions, seule une collection perso fait une jointure sur `collection_games`. Elles servent de rangée d'accueil par leur nom.
- Origine d'une collection perso : `collections.source` vaut `esde` (lue ou déjà écrite) ou `gameunite` (créée ou renommée, pas encore écrite). L'import ne remplace que les collections `esde`, saute celles dont une écriture est en attente, garde les jeux des boutiques et ignore une collection ES-DE qui porte le nom d'une collection GameUnite.
- Réécriture ES-DE : file `esde_dirty_collections(name)` (nom vide = ordre seul), écrite par le fil ES-DE du jalon 2, jamais pendant qu'ES-DE tourne : retraits d'abord, puis fichiers `custom-<nom>.cfg` (temporaire et `.bak-gameunite`), puis `CollectionSystemsCustom` (sauvegarde `es_settings.xml.bak-gameunite`). Une collection qu'ES-DE masquait reste masquée ; sans ES-DE ou avec `esde.writeBack` à faux, rien n'est écrit.
- Noms de collection : 1 à 60 caractères, sans espace au début ni à la fin, sans `\ / : * ? " < > | ,` ni caractère de contrôle, uniques sans tenir compte de la casse ; refus renvoyés en codes (`name_invalid`, `name_taken`, `not_editable`, `not_found`, `mode_locked`).
- Filtres et tris : `GameQuery` gagne `genres`, `systems`, `text`, `with_art`, `with_video` ; `GameFilter` est l'état du panneau et le contenu d'une collection filtre. Les listes sont filtrées et triées par le cœur ; le tri par nom ignore les accents (`sort_name`, recalculé au prochain import).
- Pastilles d'une liste : Tous, Favoris, Mieux notés, Jamais lancés, une par console sur Favoris, « Filtre perso » quand aucune ne correspond, « Tri : … », « Filtrer… » et « Surprends-moi ». Console : tri par nom par défaut ; collection : son ordre ; favoris : nom.
- Saut par lettre : LT / RT dans une liste triée par nom (sinon un message le dit), lettre sans accent, `#` pour le reste, lettre en grand 0,8 s, réglette à droite ; « Aller à la lettre… » passe au tri par nom si besoin.
- Select et Menu : émis par `gu-input` au relâchement, seulement si aucun autre bouton ni direction n'a été pressé pendant l'appui ; les combos de Moonlight et de sortie ne les déclenchent pas. Clavier : R, F10, Page précédente / suivante.
- Surprends-moi : un jeu au hasard de la liste affichée (filtres compris) dans une liste, de tout le catalogue visible ailleurs ; ouvre sa fiche.
- Menu rapide : fenêtre de choix titrée par ce qui a le focus ; entrées selon le contexte et le mode ; en Kiosque et Enfant, seules restent Surprends-moi, filtres, lettre, écran de veille, Mode… et Quitter.
- Modes : `interface.mode` (`full`, `kiosk`, `kid`) et `interface.code` (4 touches parmi 9) dans `settings.json`. Enfant applique une restriction à toutes les requêtes, cache les rangées non `visibleInKidMode`, limite `game(id)` et `kid.collections` ; toute édition est refusée en Kiosque et Enfant. Quitter Kiosque ou Enfant demande le code ; 3 erreurs bloquent 30 s dans le cœur.
- Écran de veille : `screensaver.delayMin` (10 ; 0 = jamais), `kind` (`video` ou `slideshow`) et `source` (`all`, `favorites`, `collection:<nom>`) dans `settings.json` jusqu'à l'écran Réglages du jalon 5. Démarre après le délai sans action, jamais pendant une partie ni fenêtre cachée ; vidéos sans son ou diaporama, A lance le jeu affiché, tout autre bouton revient ; scripts `screensaver-start` / `screensaver-end` sans attente.
- Écran Collections : groupes dans l'ordre de leur première collection, collections automatiques en tête du groupe par défaut, collections masquées en grisé quand « Afficher les collections masquées » est actif.
- Pendant l'exécution : le plan a été suivi ; les tests du jalon 1b qui supposaient une seule collection ont été adaptés aux collections automatiques.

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

## 22. Décisions prises pendant le jalon 5

- Écran Réglages (menu rapide, mode Complet seulement) : rubriques à gauche, réglages à droite, LB / RB changent de rubrique ; chaque ligne est une clé de `settings.json` changée par son chemin (`launch.killAfterS`), avec contrôle de type, bornes et effets.
- Langue : le changement recharge l'interface (`location.reload()`).
- Aperçus : `interface.previews`, `interface.previewDelayMs` (1300, la fiche plafonne à 800 ms) et `interface.previewSound` (`auto`, `always`, `never`) ; un thème peut couper les vidéos.
- Démarrage : `interface.startFullscreen` et `interface.startWithWindows` (valeur `GameUnite` de `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`, réécrite au lancement si l'exécutable a bougé).
- Consoles : `library.hiddenSystems` et `library.systemOrder` appliqués après chaque import (`apply_system_prefs`), sans migration ; changer l'un des deux relance un import.
- Accueil : `home.json` exporté et validé (`HomeSpec::check`), enregistrement compact avec `home.json.bak`, relecture à chaud toutes les 2 s (`home_changed`).
- Thèmes : dossier `themes\<id>\` avec `theme.json`, `theme.css` et polices ; Salon intégré (`include_str!`), thèmes utilisateur dans `<configuration>\themes\`, traduits en variables CSS ; dupliquer, modifier et supprimer (dossier renommé, jamais effacé).
- Affichage : densité (`auto`, `compact`, `normal`, `large`), texte 80 à 140 % (`--fs`), marges de sécurité 0 à 5 % (`body.overscan` et `#app` en `transform`).
- Manettes : un profil complet par type (`input.profiles`), assigner une action à un bouton échange avec le bouton qui l'avait ; croix et stick gauche restent la navigation ; profil absent = défaut.
- Capture : mode capture du cœur (8 s au plus), bouton ou touche envoyé tel quel ; clavier remappable (`input.keyboard`), Échap, Entrée et flèches toujours actifs.
- Glyphes : `input.glyphs` (`auto` ou style forcé) ; les aides affichent le bouton réellement associé (`input_map`).
- Combo de sortie : `launch.exitCombo` et `input.exitButtons` (deux boutons distincts, Select + Start par défaut), deux appuis en 3 s ; un appui avec LB / RB hors combo ne compte pas.
- Reportés : « Dossiers d'émulateurs supplémentaires » (couverts par un `es_find_rules.xml` d'ES-DE) ; « Sons de l'interface » faits après la v1 (README, « Sons, aperçus et veille »).
- Mise à jour : `tauri-plugin-updater` branché avec clé de signature, mais `updates.enabled` faux et `updates.endpoint` vide tant que le dépôt est privé ; artefacts de mise à jour non produits.
- Installateur : NSIS par utilisateur (`currentUser`, sans droits d'administrateur), français et anglais, WebView2 amorcé s'il manque, publié comme artefact par la CI.